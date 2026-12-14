use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, FontWeight, ObjectFit, SharedString, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, PaperProps, PaperVariant, StyledNumerals, StyledTypography, icon_slot, paper,
};
use mutualzz_ui_core::{ColorValue, TypographyLevel, theme_spacing};

use std::collections::HashMap;

use mutualzz_client::markdown::{MarkdownRole, parse_markdown_with_role};

use crate::components::channel::channel_icon::{CHANNEL_ICON_SIZE, voice_aware_channel_icon};
use crate::components::icon_button;
use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};
use crate::components::unread_indicator::unread_indicator;

const ITEM_RADIUS: f32 = 6.0;
const ITEM_MIN_HEIGHT: f32 = 28.0;
const CARET_SIZE: f32 = 12.0;
const NSFW_LOCK_SIZE: f32 = 12.0;
const RESERVED_ACTIONS_WIDTH: f32 = 40.0;
const ACTION_ICON_SIZE: f32 = 12.0;
const CATEGORY_WEIGHT: f32 = 400.0;
const CHANNEL_WEIGHT: f32 = 600.0;
const EMPHASIZED_WEIGHT: f32 = 700.0;

#[derive(Debug, Clone)]
pub struct ChannelListEntry {
    pub id: String,
    pub name: String,
    pub channel_type: ChannelType,
    pub has_parent: bool,
    pub icon_url: Option<String>,
    pub rounded_icon: bool,
    pub is_unread: bool,
    pub mention_count: u32,
    pub notification_muted: bool,
    pub active: bool,
    pub is_collapsed: bool,
    pub can_manage: bool,
    pub can_open_settings: bool,
    pub can_invite: bool,
    pub can_connect: bool,
    pub voice_active: bool,
    pub voice_members: Vec<crate::components::voice::member_row::VoiceChannelMember>,
    pub nsfw_locked: bool,
    pub threads: Vec<crate::components::thread::channel_thread_rows::ChannelThreadEntry>,
}

pub struct ChannelRowExtras {
    pub name: Option<AnyElement>,
    pub drag: Option<ChannelRowDrag>,
    pub voice: ChannelVoiceSection,
    pub drop_target: Option<ChannelRowDropTarget>,
}

pub struct ChannelRowDropTarget {
    pub bounds: crate::components::voice::member_drag::ChannelRowBounds,
    pub over: bool,
}

#[derive(Default)]
pub struct ChannelVoiceSection {
    pub elapsed: Option<String>,
    pub rows: Vec<AnyElement>,
}

pub type ChannelClickHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

pub struct ChannelRowDrag {
    pub offset: gpui::Pixels,
    pub dragging: bool,
    pub measure: gpui::AnyElement,
    pub on_begin: crate::components::channel::channel_list::ChannelDragBegin,
    pub suppress_click: crate::components::channel::channel_list::ChannelClickGuard,
}

const DRAGGING_OPACITY: f32 = 0.5;
const DROP_OUTLINE_WIDTH: f32 = 2.0;
const DROP_OUTLINE_REACH: f32 = 4.0;
const DISABLED_OPACITY: f32 = 0.5;
const MUTED_OPACITY: f32 = 0.4;
const HOVER_ACTIONS_MIN_HEIGHT: f32 = 20.0;

pub struct ChannelListItemHandlers {
    pub on_open_channel: ChannelClickHandler,
    pub on_toggle_category: ChannelClickHandler,
    pub on_join_voice: ChannelClickHandler,
    pub on_open_voice_chat: ChannelClickHandler,
    pub on_open_thread: ChannelClickHandler,
}

fn channel_name_color(is_category: bool, hovered: bool, cx: &App) -> gpui::Hsla {
    let text_colors = &cx.theme().typography.colors;
    if is_category && hovered {
        text_colors.primary
    } else {
        text_colors.secondary
    }
}

fn channel_name_weight(entry: &ChannelListEntry) -> f32 {
    if entry.channel_type == ChannelType::Category {
        CATEGORY_WEIGHT
    } else if entry.is_unread || entry.active {
        EMPHASIZED_WEIGHT
    } else {
        CHANNEL_WEIGHT
    }
}

pub fn channel_name_markdown(
    entry: &ChannelListEntry,
    hovered: bool,
    rest: &mutualzz_client::RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let is_category = entry.channel_type == ChannelType::Category;
    let blocks = parse_markdown_with_role(&entry.name, MarkdownRole::Label);
    let text_color = channel_name_color(is_category, hovered, cx);
    markdown_renderer(
        &blocks,
        MarkdownContext {
            key: &format!("channel-name-{}", entry.id),
            rest,
            users: &HashMap::new(),
            member_names: None,
            member_cosmetics: None,
            roles: &[],
            text_color,
            font_weight: Some(FontWeight(channel_name_weight(entry))),
            level: Some(if is_category {
                TypographyLevel::LabelXs
            } else {
                TypographyLevel::LabelSm
            }),
            emoji_only: false,
            font_scale: 1.0,
            on_open_profile: None,
            block_effect: None,
            block_fill: None,
            line_clamp: Some(1),
            line_height: None,
        },
        window,
        cx,
    )
}

fn leading_icon(entry: &ChannelListEntry) -> Option<AnyElement> {
    if entry.channel_type == ChannelType::Voice && !entry.can_connect {
        return Some(
            icon_slot(
                CHANNEL_ICON_SIZE,
                Icon::new(IconName::Lock).weight(Weight::Fill),
            )
            .into_any_element(),
        );
    }
    if let Some(icon_url) = entry.icon_url.clone() {
        let radius = if entry.rounded_icon { 9999.0 } else { 0.0 };
        return Some(
            div()
                .flex()
                .flex_none()
                .size(px(CHANNEL_ICON_SIZE))
                .rounded(px(radius))
                .overflow_hidden()
                .child(
                    img(icon_url)
                        .rounded(px(radius))
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .into_any_element(),
        );
    }
    voice_aware_channel_icon(entry.channel_type, entry.voice_active)
        .map(|icon| icon_slot(CHANNEL_ICON_SIZE, icon).into_any_element())
}

pub fn channel_list_item(
    entry: ChannelListEntry,
    hovered: bool,
    hover_state: Entity<Option<String>>,
    handlers: &ChannelListItemHandlers,
    space_id: &str,
    extras: ChannelRowExtras,
    cx: &App,
) -> impl IntoElement {
    let ChannelRowExtras {
        name,
        drag,
        voice,
        drop_target,
    } = extras;
    let ChannelVoiceSection {
        elapsed: voice_elapsed,
        rows: voice_rows,
    } = voice;
    let (row_offset, row_dragging, row_measure, drag_begin, click_guard) = match drag {
        Some(drag) => (
            drag.offset,
            drag.dragging,
            Some(drag.measure),
            Some(drag.on_begin),
            Some(drag.suppress_click),
        ),
        None => (px(0.0), false, None, None, None),
    };
    let theme = cx.theme();
    let text_colors = theme.typography.colors;
    let is_category = entry.channel_type == ChannelType::Category;
    let is_voice = entry.channel_type == ChannelType::Voice;

    let margin_left = if is_category {
        1.0
    } else if entry.has_parent {
        2.0
    } else {
        1.5
    };
    let margin_right = if is_category { 1.0 } else { 2.5 };
    let padding_inline = if is_category { 1.0 } else { 1.5 };

    let name_color = channel_name_color(is_category, hovered, cx);
    let name_weight = channel_name_weight(&entry);
    let shows_indicator = entry.mention_count > 0 || (entry.is_unread && !entry.active);
    let reserves_actions_width = hovered || (!shows_indicator && voice_elapsed.is_none());

    let entry_id = entry.id.clone();
    let on_open_channel = handlers.on_open_channel.clone();
    let on_toggle_category = handlers.on_toggle_category.clone();
    let on_join_voice = handlers.on_join_voice.clone();
    let on_open_voice_chat = handlers.on_open_voice_chat.clone();
    let thread_rows = matches!(entry.channel_type, ChannelType::Text | ChannelType::Forum)
        .then(|| {
            crate::components::thread::channel_thread_rows::channel_thread_rows(
                &entry.id,
                entry.threads.clone(),
                handlers.on_open_thread.clone(),
                cx,
            )
        })
        .flatten();
    let is_active = entry.active;
    let is_disabled = is_voice && !entry.can_connect;
    let voice_active = entry.voice_active;
    let shows_voice_border = voice_active && !entry.voice_members.is_empty();
    let hover_id = entry.id.clone();
    let drop_row_id = entry.id.clone();
    let drop_outline = theme.colors.primary;

    let inner = paper(
        PaperProps {
            variant: if entry.active {
                PaperVariant::Soft
            } else {
                PaperVariant::Plain
            },
            color: if entry.active {
                ColorValue::Custom(text_colors.primary)
            } else {
                PaperProps::default().color
            },
            surface_role: (entry.active && mutualzz_ui::has_wallpaper()).then_some(
                mutualzz_ui_core::SurfaceRole::Wallpaper(
                    mutualzz_ui_core::WallpaperSurfaceRole::Card,
                ),
            ),
            ..PaperProps::default()
        },
        cx,
    )
    .id(SharedString::from(format!("channel-item-{}", entry.id)))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .on_mouse_down(gpui::MouseButton::Right, {
        let menu_space = space_id.to_owned();
        let menu_channel = entry.id.clone();
        move |event, window, cx| {
            cx.stop_propagation();
            crate::routes::authenticated::open_channel_menu(
                menu_space.clone(),
                menu_channel.clone(),
                event.position,
                window,
                cx,
            );
        }
    })
    .when_some(drag_begin, |row, on_begin| {
        let drag_channel = entry.id.clone();
        row.cursor_grab()
            .on_mouse_down(gpui::MouseButton::Left, move |event, window, cx| {
                on_begin(&drag_channel, event.position, window, cx)
            })
    })
    .w_full()
    .h_full()
    .flex_row()
    .items_center()
    .justify_between()
    .rounded(px(ITEM_RADIUS))
    .px(theme_spacing(padding_inline))
    .when(!is_category, |row| {
        row.py(theme_spacing(1.0)).min_h(px(ITEM_MIN_HEIGHT))
    })
    .when(
        !is_category && entry.notification_muted && !entry.active,
        |row| row.opacity(MUTED_OPACITY),
    )
    .on_hover(move |is_hovered, _window, cx| {
        let is_hovered = *is_hovered;
        let hover_id = hover_id.clone();
        hover_state.update(cx, move |hovered, cx| {
            if is_hovered {
                *hovered = Some(hover_id);
            } else if hovered.as_deref() == Some(hover_id.as_str()) {
                *hovered = None;
            }
            cx.notify();
        });
    })
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .flex_1()
            .min_w_0()
            .gap(theme_spacing(if is_category { 1.0 } else { 1.5 }))
            .when(!is_category, |row| row.children(leading_icon(&entry)))
            .child(
                div()
                    .typography(if is_category {
                        TypographyLevel::LabelXs
                    } else {
                        TypographyLevel::LabelSm
                    })
                    .font_weight(FontWeight(name_weight))
                    .letter_spacing(gpui::px(if is_category { 0.5 } else { 0.0 }))
                    .text_color(name_color)
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .map(|label| match name {
                        Some(name) => label.child(name),
                        None => label.text_ellipsis().child(entry.name.clone()),
                    }),
            )
            .when(entry.nsfw_locked, |row| {
                row.child(icon_slot(
                    NSFW_LOCK_SIZE,
                    Icon::new(IconName::LockSimple)
                        .weight(Weight::Fill)
                        .color(text_colors.secondary),
                ))
            })
            .when(is_category, |row| {
                row.child(icon_slot(
                    CARET_SIZE,
                    Icon::new(if entry.is_collapsed {
                        IconName::CaretDown
                    } else {
                        IconName::CaretRight
                    })
                    .color(text_colors.secondary),
                ))
            }),
    )
    .when(is_category && entry.can_manage, |row| {
        let create_space = space_id.to_owned();
        let parent_id = entry.id.clone();
        row.child(
            mutualzz_ui::IconButton::new(
                SharedString::from(format!("category-create-{}", entry.id)),
                Icon::new(IconName::Plus).weight(Weight::Bold),
                mutualzz_ui::IconButtonProps {
                    size: mutualzz_ui_core::SizeValue::Pixels(ACTION_ICON_SIZE),
                    ..icon_button::default_props(cx)
                },
            )
            .on_click(move |_event, window, cx| {
                cx.stop_propagation();
                crate::routes::authenticated::open_channel_create(
                    create_space.clone(),
                    Some(parent_id.clone()),
                    window,
                    cx,
                );
            }),
        )
    })
    .when(!is_category, |row| {
        row.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .gap(theme_spacing(0.5))
                        .when(reserves_actions_width, |actions| {
                            actions.min_w(px(RESERVED_ACTIONS_WIDTH))
                        })
                        .when(hovered, |actions| {
                            actions.min_h(px(HOVER_ACTIONS_MIN_HEIGHT))
                        })
                        .when_some(
                            voice_elapsed.filter(|_elapsed| !hovered),
                            |actions, elapsed| {
                                actions.child(
                                    div()
                                        .flex_none()
                                        .typography(TypographyLevel::LabelXs)
                                        .text_color(text_colors.muted)
                                        .tabular_numbers()
                                        .child(elapsed),
                                )
                            },
                        )
                        .when(!hovered, |actions| {
                            actions.children(unread_indicator(
                                entry.mention_count,
                                entry.is_unread && !entry.active,
                                cx,
                            ))
                        })
                        .when(hovered && is_voice, |actions| {
                            let chat_channel = entry.id.clone();
                            actions.child(
                                mutualzz_ui::IconButton::new(
                                    SharedString::from(format!("channel-voice-chat-{}", entry.id)),
                                    Icon::new(IconName::ChatCircle).weight(Weight::Fill),
                                    mutualzz_ui::IconButtonProps {
                                        size: mutualzz_ui_core::SizeValue::Pixels(ACTION_ICON_SIZE),
                                        shape: mutualzz_ui_core::ShapeValue::Shape(
                                            mutualzz_ui_core::Shape::Circle,
                                        ),
                                        ..icon_button::default_props(cx)
                                    },
                                )
                                .on_click(
                                    move |_event, window, cx| {
                                        cx.stop_propagation();
                                        on_open_voice_chat(&chat_channel, window, cx);
                                    },
                                ),
                            )
                        })
                        .when(hovered && entry.can_invite, |actions| {
                            let invite_space = space_id.to_owned();
                            let invite_channel = entry.id.clone();
                            actions.child(
                                mutualzz_ui::IconButton::new(
                                    SharedString::from(format!("channel-invite-{}", entry.id)),
                                    Icon::new(IconName::UserPlus).weight(Weight::Fill),
                                    mutualzz_ui::IconButtonProps {
                                        size: mutualzz_ui_core::SizeValue::Pixels(ACTION_ICON_SIZE),
                                        shape: mutualzz_ui_core::ShapeValue::Shape(
                                            mutualzz_ui_core::Shape::Circle,
                                        ),
                                        ..icon_button::default_props(cx)
                                    },
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        cx.stop_propagation();
                                        crate::routes::authenticated::open_space_invite(
                                            invite_space.clone(),
                                            Some(invite_channel.clone()),
                                            cx,
                                        );
                                    },
                                ),
                            )
                        })
                        .when(hovered && entry.can_open_settings, |actions| {
                            let settings_space = space_id.to_owned();
                            let settings_channel = entry.id.clone();
                            actions.child(
                                mutualzz_ui::IconButton::new(
                                    SharedString::from(format!("channel-settings-{}", entry.id)),
                                    Icon::new(IconName::Gear).weight(Weight::Fill),
                                    mutualzz_ui::IconButtonProps {
                                        size: mutualzz_ui_core::SizeValue::Pixels(ACTION_ICON_SIZE),
                                        ..icon_button::default_props(cx)
                                    },
                                )
                                .on_click(
                                    move |_event, window, cx| {
                                        cx.stop_propagation();
                                        crate::routes::authenticated::open_channel_settings(
                                            settings_space.clone(),
                                            settings_channel.clone(),
                                            window,
                                            cx,
                                        );
                                    },
                                ),
                            )
                        }),
                ),
        )
    });

    div()
        .id(SharedString::from(format!("channel-row-{}", entry.id)))
        .flex()
        .flex_col()
        .flex_none()
        .mt(if is_category { px(16.0) } else { px(6.0) })
        .ml(theme_spacing(margin_left))
        .mr(theme_spacing(margin_right))
        .px(theme_spacing(padding_inline))
        .rounded_tl(px(ITEM_RADIUS))
        .rounded_bl(px(ITEM_RADIUS))
        .when(shows_voice_border, |row| {
            row.border_l_2().border_color(theme.colors.success)
        })
        .when(is_disabled, |row| {
            row.cursor_not_allowed().opacity(DISABLED_OPACITY)
        })
        .when(!is_disabled, |row| row.cursor_pointer())
        .relative()
        .top(row_offset)
        .when(row_dragging, |row| row.opacity(DRAGGING_OPACITY))
        .child(inner)
        .children(thread_rows)
        .when(is_voice && !voice_rows.is_empty(), |row| {
            row.child(
                div()
                    .id(SharedString::from(format!(
                        "channel-voice-members-{}",
                        entry.id
                    )))
                    .flex()
                    .flex_col()
                    .flex_none()
                    .mt(theme_spacing(1.25))
                    .gap(theme_spacing(0.125))
                    .pl(theme_spacing(2.0))
                    .on_mouse_down(gpui::MouseButton::Left, |_event, _window, cx| {
                        cx.stop_propagation()
                    })
                    .children(voice_rows),
            )
        })
        .children(row_measure)
        .when_some(drop_target, |row, target| {
            let bounds = target.bounds;
            row.child(
                gpui::canvas(
                    move |row_bounds, _window, _cx| {
                        bounds.borrow_mut().insert(drop_row_id, row_bounds);
                    },
                    |_bounds, (), _window, _cx| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .when(target.over && is_voice, |row| {
                row.child(
                    div()
                        .absolute()
                        .top(-px(DROP_OUTLINE_REACH))
                        .left(-px(DROP_OUTLINE_REACH))
                        .right(-px(DROP_OUTLINE_REACH))
                        .bottom(-px(DROP_OUTLINE_REACH))
                        .rounded(px(ITEM_RADIUS + DROP_OUTLINE_REACH))
                        .border(px(DROP_OUTLINE_WIDTH))
                        .border_color(drop_outline),
                )
            })
        })
        .on_click(move |_event, window, cx| {
            if click_guard.as_ref().is_some_and(|guard| guard(cx)) {
                return;
            }
            if is_category {
                on_toggle_category(&entry_id, window, cx);
                return;
            }
            if is_voice {
                if is_disabled {
                    return;
                }
                if voice_active {
                    on_open_channel(&entry_id, window, cx);
                } else {
                    on_join_voice(&entry_id, window, cx);
                }
                return;
            }
            if is_active {
                return;
            }
            on_open_channel(&entry_id, window, cx);
        })
}
