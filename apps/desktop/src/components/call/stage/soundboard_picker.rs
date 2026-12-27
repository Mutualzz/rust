use std::collections::HashSet;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Entity, Focusable, FontWeight, ScrollHandle, SharedString, WeakEntity, Window,
    div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::soundboard::{
    MAX_SOUNDBOARD_VOLUME, SOUNDBOARD_SOUNDS_QUERY_KEY, SOUNDBOARD_TOP_QUERY_KEY, SoundSection,
    SoundSectionKind, SoundSectionsInput, SoundboardNotice, is_sound_locked, soundboard_access,
    soundboard_sections,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::Expression;
use mutualzz_ui::{
    ActiveTheme, ButtonColor, IconButton, IconButtonProps, Input, InputProps, InputState, Popover,
    PopoverAlign, PopoverPlacement, PopoverProps, Slider, SliderProps, StyledTypography, Tooltip,
    TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::forum::forum_tags::forum_tag_emoji;
use crate::components::icon_button;
use crate::components::paper::{self, embossed, paper};
use crate::components::space::space_icon::space_icon;
use crate::components::user::user_avatar::user_avatar_without_menu;
use crate::routes::authenticated::ChatView;
use crate::stores::account_settings_store;
use crate::stores::query_client;
use crate::stores::sound_store;
use crate::stores::voice_store::VoiceStore;

const PICKER_WIDTH_REMS: f32 = 36.0;
const PICKER_HEIGHT_REMS: f32 = 28.0;
const VOLUME_PANEL_WIDTH_REMS: f32 = 16.0;
const TILE_HEIGHT_REMS: f32 = 2.5;
const TILE_RADIUS: f32 = 8.0;
const RAIL_ICON_SIZE: f32 = 32.0;
const RAIL_GLYPH_SIZE: f32 = RAIL_ICON_SIZE * 0.7;
const RAIL_RADIUS: f32 = 10.0;
const HEADER_AVATAR_SIZE: f32 = 18.0;
const HEADER_GLYPH_SIZE: f32 = 16.0;
const CARET_SIZE: f32 = 12.0;
const LOCK_SIZE: f32 = 16.0;
const RAIL_LOCK_SIZE: f32 = 14.0;
const RAIL_LOCK_PADDING: f32 = 2.0;
const TILE_EMOJI_SIZE: f32 = 18.0;
const TILE_BACKGROUND_ALPHA: f32 = 0.06;
const TILE_HOVER_ALPHA: f32 = 0.12;
const DIVIDER_ALPHA: f32 = 0.10;
const DIMMED_OPACITY: f32 = 0.4;
const GRID_COLUMNS: u16 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SoundboardPlacement {
    Call,
    UserBar,
}

#[derive(Clone)]
pub struct SoundboardPickerData {
    pub state: Entity<ClientState>,
    pub rest: RestClient,
    pub chat: WeakEntity<ChatView>,
    pub channel_id: Option<String>,
    pub space_id: Option<String>,
    pub deafened: bool,
    pub space_muted: bool,
}

struct SoundboardPickerState {
    open: bool,
    focus_requested: bool,
    search: Entity<InputState>,
    collapsed: HashSet<String>,
    scroll: ScrollHandle,
    volume_open: bool,
    pending: bool,
}

fn sounds_key() -> QueryKey {
    QueryKey::new([SOUNDBOARD_SOUNDS_QUERY_KEY, "@me"])
}

fn top_key(space_id: &str) -> QueryKey {
    QueryKey::new([SOUNDBOARD_TOP_QUERY_KEY, space_id])
}

fn merge_fetched_sounds(sounds: Vec<Expression>, cx: &mut App) -> Vec<Expression> {
    crate::routes::authenticated::merge_soundboard_sounds(sounds.clone(), cx);
    sounds
}

fn ensure_queries(data: &SoundboardPickerData, cx: &mut App) {
    let rest = data.rest.clone();
    query_client::ensure_finished_with_app(
        &sounds_key(),
        QueryOptions::default(),
        move |_cx| {
            let rest = rest.clone();
            async move { rest.soundboard_sounds(None).await }
        },
        merge_fetched_sounds,
        cx,
    );
    if let Some(space_id) = data.space_id.clone() {
        let rest = data.rest.clone();
        query_client::ensure(
            &top_key(&space_id),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move { rest.soundboard_top(&space_id).await }
            },
            cx,
        );
    }
}

fn tile_colors(cx: &App) -> (gpui::Hsla, gpui::Hsla) {
    let primary = cx.theme().typography.colors.primary;
    (
        primary.opacity(TILE_BACKGROUND_ALPHA),
        primary.opacity(TILE_HOVER_ALPHA),
    )
}

fn divider_color(cx: &App) -> gpui::Hsla {
    cx.theme().typography.colors.primary.opacity(DIVIDER_ALPHA)
}

fn tooltip(
    id: impl Into<SharedString>,
    label: &str,
    placement: TooltipPlacement,
    child: impl IntoElement,
) -> Tooltip {
    Tooltip::new(
        id.into(),
        TooltipProps {
            placement,
            ..crate::components::tooltip::props(label)
        },
    )
    .child(child)
}

pub fn soundboard_picker(
    placement: SoundboardPlacement,
    disabled: bool,
    data: &SoundboardPickerData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let in_user_bar = placement == SoundboardPlacement::UserBar;
    let label = t("chat:voice.soundboard.title");
    let id_prefix = if in_user_bar {
        "soundboard-user-bar"
    } else {
        "soundboard-call"
    };
    let trigger_button = IconButton::new(
        SharedString::from(format!("{id_prefix}-trigger")),
        Icon::new(IconName::Smiley).weight(Weight::Fill),
        IconButtonProps {
            size: if in_user_bar {
                icon_button::default_props(cx).size
            } else {
                SizeValue::Size(Size::Lg)
            },
            variant: if in_user_bar {
                Variant::Soft
            } else {
                Variant::Plain
            },
            disabled,
            ..icon_button::default_props(cx)
        },
    )
    .aria_label(label.clone())
    .when(in_user_bar, |button| button.grow());
    let trigger = div()
        .when(in_user_bar, |wrapper| wrapper.flex().flex_1())
        .child(
            tooltip(
                format!("{id_prefix}-tooltip"),
                &label,
                TooltipPlacement::Top,
                trigger_button,
            )
            .when(in_user_bar, |tooltip| tooltip.grow()),
        );
    if disabled {
        return trigger.into_any_element();
    }

    let picker = window.use_keyed_state(
        SharedString::from(format!("{id_prefix}-state")),
        cx,
        |_window, cx| SoundboardPickerState {
            open: false,
            focus_requested: false,
            search: cx
                .new(|cx| InputState::new(cx).with_placeholder(t("chat:voice.soundboard.search"))),
            collapsed: HashSet::new(),
            scroll: ScrollHandle::new(),
            volume_open: false,
            pending: false,
        },
    );
    let open = picker.read(cx).open;
    let open_data = data.clone();
    let open_picker = picker.clone();
    let mut popover = Popover::new(
        SharedString::from(format!("{id_prefix}-popover")),
        PopoverProps {
            placement: Some(if in_user_bar {
                PopoverPlacement::Right
            } else {
                PopoverPlacement::Top
            }),
            align: if in_user_bar {
                PopoverAlign::End
            } else {
                PopoverAlign::Center
            },
            elevation: embossed(5, 2),
            padding: px(0.0),
            full_width: in_user_bar,
            ..PopoverProps::default()
        },
    )
    .open(open)
    .on_open_change(move |next, _window, cx| {
        if next {
            ensure_queries(&open_data, cx);
        } else {
            sound_store::stop_preview(cx);
        }
        open_picker.update(cx, |picker, cx| {
            picker.open = next;
            picker.focus_requested = next;
            if !next {
                picker.volume_open = false;
            }
            cx.notify();
        });
    })
    .trigger(trigger);
    if open {
        popover = popover.child(picker_content(&picker, data, window, cx));
    }
    div()
        .when(in_user_bar, |wrapper| wrapper.flex().flex_1())
        .child(popover)
        .into_any_element()
}

fn picker_content(
    picker: &Entity<SoundboardPickerState>,
    data: &SoundboardPickerData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if picker.read(cx).focus_requested {
        let search_focus = picker.read(cx).search.read(cx).focus_handle(cx);
        picker.update(cx, |picker, _cx| picker.focus_requested = false);
        window.on_next_frame(move |window, cx| window.focus(&search_focus, cx));
    }
    let query = picker.read(cx).search.read(cx).text().to_owned();
    let state = data.state.read(cx);
    let access = data
        .channel_id
        .as_deref()
        .map(|channel_id| soundboard_access(state, channel_id))
        .unwrap_or(mutualzz_client::soundboard::SoundboardAccess {
            can_use_soundboard: true,
            can_use_external: true,
        });
    let current_space_id = data
        .space_id
        .as_deref()
        .filter(|space_id| state.spaces.iter().any(|space| space.id == *space_id));
    let favorites = account_settings_store::messages(cx).favorite_sounds.clone();
    let frequent = cx.global::<VoiceStore>().soundboard.frequent_sound_ids();
    let top: Vec<String> = current_space_id
        .and_then(|space_id| query_client::data::<Vec<String>>(&top_key(space_id), cx))
        .cloned()
        .unwrap_or_default();
    let sections = soundboard_sections(
        state,
        &SoundSectionsInput {
            query: &query,
            current_space_id,
            favorite_sound_ids: &favorites,
            frequent_sound_ids: &frequent,
            top_sound_ids: &top,
            can_use_external: access.can_use_external,
        },
    );
    let loading = query_client::state(&sounds_key(), cx).is_loading();
    let notice = SoundboardNotice::pick(access, data.deafened, data.space_muted);
    let pending = picker.read(cx).pending;
    let play_disabled = data.channel_id.is_none() || notice.is_some() || pending;
    let rem = window.rem_size();
    let divider = divider_color(cx);
    let muted_text = cx.theme().typography.colors.muted;

    let header = div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .p(theme_spacing(2.0))
        .border_b_1()
        .border_color(divider)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(
                            "soundboard-search",
                            &picker.read(cx).search.clone(),
                            InputProps {
                                full_width: true,
                                ..InputProps::default()
                            },
                        )
                        .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                    ),
                )
                .child(volume_button(picker, data, window, cx)),
        )
        .when_some(notice, |header, notice| {
            header.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted_text)
                    .child(t(notice.i18n_key())),
            )
        });

    let collapsed = picker.read(cx).collapsed.clone();
    let scroll = picker.read(cx).scroll.clone();
    let rail = (!sections.is_empty()).then(|| {
        div()
            .id("soundboard-rail")
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .gap(theme_spacing(1.5))
            .py(theme_spacing(2.0))
            .px(theme_spacing(1.5))
            .border_r_1()
            .border_color(divider)
            .overflow_y_scroll()
            .children(
                sections
                    .iter()
                    .enumerate()
                    .map(|(index, section)| rail_button(index, section, picker, data, cx)),
            )
    });

    let mut content: Vec<AnyElement> = Vec::new();
    if !loading && sections.is_empty() {
        let searching = !query.trim().is_empty();
        content.push(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(theme_spacing(0.5))
                .py(theme_spacing(6.0))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if searching {
                            t("chat:voice.soundboard.noResults")
                        } else {
                            t("chat:voice.soundboard.empty")
                        }),
                )
                .when(!searching, |empty| {
                    empty.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted_text)
                            .text_center()
                            .child(t("chat:voice.soundboard.emptyHint")),
                    )
                })
                .into_any_element(),
        );
    }
    for section in &sections {
        let section_id = section.kind.id();
        let is_collapsed = collapsed.contains(&section_id);
        content.push(section_block(
            section,
            is_collapsed,
            current_space_id,
            access.can_use_external,
            play_disabled,
            &favorites,
            picker,
            data,
            window,
            cx,
        ));
    }

    div()
        .flex()
        .flex_col()
        .w(rem * PICKER_WIDTH_REMS)
        .h(rem * PICKER_HEIGHT_REMS)
        .overflow_hidden()
        .child(header)
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .children(rail)
                .child(
                    div()
                        .id("soundboard-sections")
                        .track_scroll(&scroll)
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(theme_spacing(2.0))
                        .p(theme_spacing(2.0))
                        .overflow_y_scroll()
                        .children(content),
                ),
        )
        .into_any_element()
}

fn volume_button(
    picker: &Entity<SoundboardPickerState>,
    data: &SoundboardPickerData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let label = t("chat:voice.soundboard.volume");
    let open = picker.read(cx).volume_open;
    let volume = cx.global::<VoiceStore>().soundboard.soundboard_volume;
    let toggle_picker = picker.clone();
    let close_picker = picker.clone();
    let change_chat = data.chat.clone();
    let commit_chat = data.chat.clone();
    let panel = open.then(|| {
        paper(
            mutualzz_ui::PaperProps {
                elevation: embossed(5, 2),
                ..paper::default_props()
            },
            cx,
        )
        .absolute()
        .top_full()
        .right_0()
        .mt(theme_spacing(1.0))
        .w(window.rem_size() * VOLUME_PANEL_WIDTH_REMS)
        .flex_col()
        .gap(theme_spacing(1.5))
        .px(theme_spacing(2.0))
        .py(theme_spacing(1.5))
        .rounded(px(TILE_RADIUS))
        .occlude()
        .on_mouse_down_out(move |_event, _window, cx| {
            close_picker.update(cx, |picker, cx| {
                picker.volume_open = false;
                cx.notify();
            });
        })
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::SEMIBOLD)
                .child(label.clone()),
        )
        .child(
            Slider::new(
                "soundboard-volume-slider",
                SliderProps {
                    max: MAX_SOUNDBOARD_VOLUME as f32,
                    ..SliderProps::default()
                },
                volume as f32,
            )
            .on_change(move |value, _window, cx| {
                let _ =
                    change_chat.update(cx, |chat, cx| chat.set_soundboard_volume(value, false, cx));
            })
            .on_change_committed(move |value, _window, cx| {
                let _ =
                    commit_chat.update(cx, |chat, cx| chat.set_soundboard_volume(value, true, cx));
            }),
        )
    });
    div()
        .relative()
        .flex_none()
        .child(tooltip(
            "soundboard-volume-tooltip",
            &label,
            TooltipPlacement::Top,
            IconButton::new(
                "soundboard-volume",
                Icon::new(if volume == 0 {
                    IconName::SpeakerSlash
                } else {
                    IconName::SpeakerHigh
                })
                .weight(Weight::Fill),
                IconButtonProps {
                    variant: Variant::Plain,
                    color: ButtonColor::from(if open { Color::Primary } else { Color::Neutral }),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(label.clone())
            .on_click(move |_event, _window, cx| {
                toggle_picker.update(cx, |picker, cx| {
                    picker.volume_open = !picker.volume_open;
                    cx.notify();
                });
            }),
        ))
        .children(panel)
        .into_any_element()
}

fn section_title(
    section: &SoundSection,
    state: &ClientState,
    current_space_id: Option<&str>,
) -> String {
    match &section.kind {
        SoundSectionKind::Favorites => t("chat:voice.soundboard.favorites"),
        SoundSectionKind::Frequent => t("chat:voice.soundboard.frequentlyUsed"),
        SoundSectionKind::Top => {
            let space_name = current_space_id
                .and_then(|space_id| state.spaces.iter().find(|space| space.id == space_id))
                .map(|space| space.name.clone())
                .unwrap_or_default();
            t_args("chat:voice.soundboard.topSounds", &[("space", &space_name)])
        }
        SoundSectionKind::Space(space_id) => state
            .spaces
            .iter()
            .find(|space| &space.id == space_id)
            .map_or_else(|| space_id.clone(), |space| space.name.clone()),
        SoundSectionKind::Personal => t("chat:voice.soundboard.yourSounds"),
    }
}

fn section_icon(
    section: &SoundSection,
    size: f32,
    glyph_size: f32,
    id_suffix: &str,
    data: &SoundboardPickerData,
    cx: &App,
) -> AnyElement {
    let glyph = |name: IconName, weight: Weight| {
        Icon::new(name)
            .weight(weight)
            .size(px(glyph_size))
            .into_any_element()
    };
    let state = data.state.read(cx);
    match &section.kind {
        SoundSectionKind::Favorites => glyph(IconName::Star, Weight::Fill),
        SoundSectionKind::Frequent => glyph(IconName::Clock, Weight::Fill),
        SoundSectionKind::Top => glyph(IconName::TrendUp, Weight::Bold),
        SoundSectionKind::Space(space_id) => {
            let space = state.spaces.iter().find(|space| &space.id == space_id);
            space_icon(
                format!("soundboard-space-{space_id}-{id_suffix}"),
                space.map_or(space_id.as_str(), |space| space.name.as_str()),
                space.and_then(|space| data.rest.space_icon_url(space)),
                false,
                size,
                cx,
            )
            .into_any_element()
        }
        SoundSectionKind::Personal => {
            user_avatar_without_menu(state.current_user.as_ref(), &data.rest, size, false, cx)
                .into_any_element()
        }
    }
}

fn rail_button(
    index: usize,
    section: &SoundSection,
    picker: &Entity<SoundboardPickerState>,
    data: &SoundboardPickerData,
    cx: &App,
) -> AnyElement {
    let title = section_title(section, data.state.read(cx), data.space_id.as_deref());
    let section_id = section.kind.id();
    let jump_picker = picker.clone();
    let background = cx.theme().colors.background.solid();
    tooltip(
        format!("soundboard-rail-{section_id}-tooltip"),
        &title,
        TooltipPlacement::Right,
        div()
            .id(SharedString::from(format!("soundboard-rail-{section_id}")))
            .relative()
            .flex()
            .rounded(px(RAIL_RADIUS))
            .cursor_pointer()
            .aria_label(title.clone())
            .child(section_icon(
                section,
                RAIL_ICON_SIZE,
                RAIL_GLYPH_SIZE,
                "rail",
                data,
                cx,
            ))
            .when(section.locked, |button| {
                button.child(
                    div()
                        .absolute()
                        .right(px(-2.0))
                        .bottom(px(-2.0))
                        .p(px(RAIL_LOCK_PADDING))
                        .rounded_full()
                        .bg(background)
                        .child(
                            Icon::new(IconName::LockSimple)
                                .weight(Weight::Fill)
                                .size(px(RAIL_LOCK_SIZE)),
                        ),
                )
            })
            .on_click(move |_event, _window, cx| {
                jump_picker.update(cx, |picker, cx| {
                    picker.collapsed.remove(&section_id);
                    picker.scroll.scroll_to_top_of_item(index);
                    cx.notify();
                });
            }),
    )
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn section_block(
    section: &SoundSection,
    is_collapsed: bool,
    current_space_id: Option<&str>,
    can_use_external: bool,
    play_disabled: bool,
    favorites: &[String],
    picker: &Entity<SoundboardPickerState>,
    data: &SoundboardPickerData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let title = section_title(section, data.state.read(cx), current_space_id);
    let section_id = section.kind.id();
    let toggle_picker = picker.clone();
    let toggle_id = section_id.clone();
    let secondary = cx.theme().typography.colors.secondary;
    let muted = cx.theme().typography.colors.muted;
    let header_icon = match section.kind {
        SoundSectionKind::Space(_) | SoundSectionKind::Personal => section_icon(
            section,
            HEADER_AVATAR_SIZE,
            HEADER_GLYPH_SIZE,
            "header",
            data,
            cx,
        ),
        _ => section_icon(
            section,
            HEADER_GLYPH_SIZE,
            HEADER_GLYPH_SIZE,
            "header",
            data,
            cx,
        ),
    };
    let tiles: Vec<AnyElement> = if is_collapsed {
        Vec::new()
    } else {
        section
            .sounds
            .iter()
            .map(|sound| {
                sound_tile(
                    &section_id,
                    sound,
                    is_sound_locked(sound, current_space_id, can_use_external),
                    play_disabled,
                    favorites.contains(&sound.id),
                    picker,
                    data,
                    window,
                    cx,
                )
            })
            .collect()
    };
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.0))
        .child(
            div()
                .id(SharedString::from(format!(
                    "soundboard-section-{section_id}"
                )))
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .min_w_0()
                .cursor_pointer()
                .aria_expanded(!is_collapsed)
                .child(header_icon)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::BOLD)
                        .text_color(secondary)
                        .child(title),
                )
                .child(
                    Icon::new(if is_collapsed {
                        IconName::CaretRight
                    } else {
                        IconName::CaretDown
                    })
                    .weight(Weight::Bold)
                    .size(px(CARET_SIZE)),
                )
                .on_click(move |_event, _window, cx| {
                    toggle_picker.update(cx, |picker, cx| {
                        if !picker.collapsed.remove(&toggle_id) {
                            picker.collapsed.insert(toggle_id.clone());
                        }
                        cx.notify();
                    });
                }),
        )
        .when(!is_collapsed && section.locked, |block| {
            block.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("chat:voice.soundboard.externalLocked")),
            )
        })
        .when(!is_collapsed, |block| {
            block.child(
                div()
                    .grid()
                    .grid_cols(GRID_COLUMNS)
                    .gap(theme_spacing(1.0))
                    .children(tiles),
            )
        })
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn sound_tile(
    section_id: &str,
    sound: &Expression,
    locked: bool,
    disabled: bool,
    favorite: bool,
    picker: &Entity<SoundboardPickerState>,
    data: &SoundboardPickerData,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (background, hover_background) = tile_colors(cx);
    let group = SharedString::from(format!("soundboard-tile-{section_id}-{}", sound.id));
    let previewing = sound_store::previewing_sound(cx) == Some(sound.id.as_str());
    let inactive = locked || disabled;
    let emoji = forum_tag_emoji(
        sound.details.emoji_id.as_deref(),
        sound.details.emoji_name.as_deref(),
        TILE_EMOJI_SIZE,
        data.state.read(cx),
        &data.rest,
    );
    let play_label = t_args("chat:voice.soundboard.play", &[("name", &sound.name)]);
    let play_data = data.clone();
    let play_picker = picker.clone();
    let play_sound_id = sound.id.clone();
    let tile = div()
        .id(SharedString::from(format!("{group}-play")))
        .w_full()
        .h(window.rem_size() * TILE_HEIGHT_REMS)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(theme_spacing(1.0))
        .px(theme_spacing(4.0))
        .rounded(px(TILE_RADIUS))
        .bg(background)
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .aria_label(play_label)
        .when(inactive, |tile| tile.cursor_not_allowed())
        .when(!inactive, |tile| {
            tile.cursor_pointer()
                .hover(move |style| style.bg(hover_background))
                .on_click(move |_event, _window, cx| {
                    play_sound(&play_data, &play_picker, play_sound_id.clone(), cx)
                })
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .min_w_0()
                .when(inactive, |content| content.opacity(DIMMED_OPACITY))
                .children(emoji)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .typography(TypographyLevel::BodySm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(sound.name.clone()),
                ),
        )
        .when(locked, |tile| {
            tile.child(
                div().absolute().child(
                    Icon::new(IconName::LockSimple)
                        .weight(Weight::Fill)
                        .size(px(LOCK_SIZE)),
                ),
            )
        });

    let small_props = |color: Option<Color>, cx: &App| IconButtonProps {
        size: SizeValue::Size(Size::Sm),
        color: color.map_or(icon_button::default_props(cx).color, ButtonColor::from),
        ..icon_button::default_props(cx)
    };
    let preview_label = t("chat:voice.soundboard.preview");
    let preview_sound = sound.clone();
    let preview_data = data.clone();
    let preview = (!locked).then(|| {
        div()
            .absolute()
            .left(theme_spacing(0.5))
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .when(!previewing, |slot| {
                slot.opacity(0.0)
                    .group_hover(group.clone(), |style| style.opacity(1.0))
            })
            .child(tooltip(
                format!("{group}-preview-tooltip"),
                &preview_label,
                TooltipPlacement::Top,
                IconButton::new(
                    SharedString::from(format!("{group}-preview")),
                    Icon::new(if previewing {
                        IconName::Stop
                    } else {
                        IconName::SpeakerHigh
                    })
                    .weight(Weight::Fill),
                    small_props(previewing.then_some(Color::Primary), cx),
                )
                .aria_label(preview_label.clone())
                .on_click(move |_event, _window, cx| {
                    cx.stop_propagation();
                    toggle_preview(&preview_data, &preview_sound, cx);
                }),
            ))
    });
    let favorite_label = if favorite {
        t("chat:voice.soundboard.unfavorite")
    } else {
        t("chat:voice.soundboard.favorite")
    };
    let favorite_sound_id = sound.id.clone();
    let favorite_button = div()
        .absolute()
        .right(theme_spacing(0.5))
        .top_0()
        .bottom_0()
        .flex()
        .items_center()
        .opacity(0.0)
        .group_hover(group.clone(), |style| style.opacity(1.0))
        .child(tooltip(
            format!("{group}-favorite-tooltip"),
            &favorite_label,
            TooltipPlacement::Top,
            IconButton::new(
                SharedString::from(format!("{group}-favorite")),
                Icon::new(IconName::Star).weight(if favorite {
                    Weight::Fill
                } else {
                    Weight::Regular
                }),
                small_props(favorite.then_some(Color::Warning), cx),
            )
            .aria_label(favorite_label.clone())
            .on_click(move |_event, _window, cx| {
                cx.stop_propagation();
                let favorites = account_settings_store::messages(cx).favorite_sounds.clone();
                crate::routes::authenticated::patch_message_preferences(
                    mutualzz_protocol::MessagePreferencesPatch {
                        favorite_sounds: Some(mutualzz_client::toggle_favorite(
                            &favorites,
                            &favorite_sound_id,
                        )),
                        ..mutualzz_protocol::MessagePreferencesPatch::default()
                    },
                    cx,
                );
            }),
        ));

    div()
        .group(group.clone())
        .relative()
        .min_w_0()
        .child(tile)
        .children(preview)
        .child(favorite_button)
        .into_any_element()
}

fn play_sound(
    data: &SoundboardPickerData,
    picker: &Entity<SoundboardPickerState>,
    sound_id: String,
    cx: &mut App,
) {
    let Some(channel_id) = data.channel_id.clone() else {
        return;
    };
    picker.update(cx, |picker, cx| {
        picker.pending = true;
        cx.notify();
    });
    let rest = data.rest.clone();
    let chat = data.chat.clone();
    let picker = picker.downgrade();
    let request_sound_id = sound_id.clone();
    let request = Tokio::spawn(cx, async move {
        rest.send_soundboard_sound(&channel_id, &request_sound_id)
            .await
    });
    cx.spawn(async move |cx| {
        let outcome = request.await;
        cx.update(|cx| {
            let _ = picker.update(cx, |picker, cx| {
                picker.pending = false;
                cx.notify();
            });
            match outcome {
                Ok(Ok(())) => {
                    let _ = chat.update(cx, |chat, cx| chat.record_soundboard_play(&sound_id, cx));
                }
                Ok(Err(error)) => crate::components::toast::show_error(
                    mutualzz_client::format_rest_error(
                        &error,
                        &t("chat:voice.soundboard.playFailed"),
                    ),
                    cx,
                ),
                Err(_) => {
                    crate::components::toast::show_error(t("chat:voice.soundboard.playFailed"), cx)
                }
            }
        });
    })
    .detach();
}

fn toggle_preview(data: &SoundboardPickerData, sound: &Expression, cx: &mut App) {
    let was_previewing = sound_store::previewing_sound(cx) == Some(sound.id.as_str());
    sound_store::stop_preview(cx);
    if was_previewing {
        return;
    }
    let sound_id = sound.id.clone();
    let volume = sound.sound_volume();
    let url = data.rest.sound_url(&sound.id, &sound.asset_hash);
    crate::routes::authenticated::with_sound_bytes(url, cx, move |bytes: Arc<[u8]>, cx| {
        sound_store::play_preview(sound_id, bytes, volume, cx);
    });
}
