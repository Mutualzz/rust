use std::rc::Rc;

use gpui::{
    AnyElement, App, FontWeight, Hsla, ObjectFit, Pixels, Point, SharedString, Window, div,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{ChannelType, User};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, IconButton, PaperProps, PaperVariant,
    StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};
use mutualzz_voice::video::VideoFeed;

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar_without_menu;
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};
use crate::components::voice::video_view::{VideoViewProps, video_view};
use crate::utils::interpolate_nodes::{TemplatePart, interpolate_nodes, name_token};

const TILE_ASPECT: f32 = 16.0 / 9.0;
const BASE_TILE_WIDTH: f32 = 640.0;
const BASE_AVATAR: f32 = 96.0;
const SHRINK_PER_TILE: f32 = 0.12;
const MIN_SHRINK: f32 = 0.35;
const TILE_RADIUS: f32 = 16.0;
const GRID_GAP: f32 = 20.0;
const GRID_PADDING: f32 = 100.0;
const SELECTED_AVATAR: f32 = 256.0;
const SELECTED_MAX_HEIGHT_FRACTION: f32 = 0.9;
const SPEAKING_OUTLINE: f32 = 2.0;
const BADGE_INSET: f32 = 8.0;
const NAME_INSET: f32 = 5.0;
const NAME_RADIUS: f32 = 8.0;
const SCREEN_ICON_RATIO: f32 = 0.35;
const JOIN_PADDING: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceTileKind {
    Participant,
    Screen,
}

pub enum ScreenTileState {
    Starting,
    Available,
    Showing(Option<VideoFeed>),
}

pub struct VoiceTile {
    pub user_id: String,
    pub user: Option<User>,
    pub display_name: String,
    pub accent: Option<Hsla>,
    pub speaking: bool,
    pub minecraft: bool,
    pub is_self: bool,
    pub camera_feed: Option<VideoFeed>,
    pub camera_orientation: Option<u16>,
    pub mobile_client: bool,
    pub screen: Option<ScreenTileState>,
}

pub type TileAction = Rc<dyn Fn(String, VoiceTileKind, &mut App)>;
pub type UserAction = Rc<dyn Fn(String, &mut App)>;
pub type ViewAction = Rc<dyn Fn(&mut Window, &mut App)>;
pub type MenuAction = Rc<dyn Fn(String, Point<Pixels>, &mut Window, &mut App)>;

pub struct VoiceViewActions {
    pub on_join: ViewAction,
    pub on_select: TileAction,
    pub on_clear_selection: ViewAction,
    pub on_watch: UserAction,
    pub on_stop_watching: UserAction,
    pub on_invite: ViewAction,
    pub on_open_chat: ViewAction,
    pub on_context_menu: MenuAction,
}

pub struct VoiceViewData {
    pub channel_name: String,
    pub channel_type: ChannelType,
    pub tiles: Vec<VoiceTile>,
    pub selected: Option<(String, VoiceTileKind)>,
    pub self_in_channel: bool,
    pub self_on_minecraft: bool,
    pub show_chat: bool,
    pub rest: RestClient,
    pub actions: VoiceViewActions,
}

pub fn shrink_factor(tile_count: usize) -> f32 {
    (1.0 - tile_count.saturating_sub(1) as f32 * SHRINK_PER_TILE).clamp(MIN_SHRINK, 1.0)
}

pub fn tile_size(tile_count: usize) -> (f32, f32, f32) {
    let shrink = shrink_factor(tile_count);
    let width = (BASE_TILE_WIDTH * shrink).round();
    (
        width,
        (width / TILE_ASPECT).round(),
        (BASE_AVATAR * shrink).round(),
    )
}

#[derive(Default)]
struct HoverState(bool);

fn participant_content(
    tile: &VoiceTile,
    size: f32,
    selected: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let success = cx.theme().colors.success;
    let Some(feed) = tile.camera_feed.clone() else {
        return div()
            .rounded_full()
            .when(tile.speaking, |avatar| {
                avatar.border(px(SPEAKING_OUTLINE)).border_color(success)
            })
            .child(user_avatar_without_menu(
                tile.user.as_ref(),
                rest,
                size,
                false,
                cx,
            ))
            .into_any_element();
    };
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .size_full()
        .when(selected, |content| content.bg(gpui::black()))
        .child(
            div()
                .size_full()
                .overflow_hidden()
                .when(!selected, |video| video.rounded(px(TILE_RADIUS)))
                .child(video_view(
                    VideoViewProps {
                        id: SharedString::from(format!(
                            "voice-camera-{}-{}",
                            tile.user_id,
                            if selected { "selected" } else { "grid" }
                        ))
                        .into(),
                        feed: Some(feed),
                        object_fit: if selected {
                            ObjectFit::Contain
                        } else {
                            ObjectFit::Cover
                        },
                        mirrored: tile.is_self,
                        tagged_orientation: tile.camera_orientation,
                        mobile_client: tile.mobile_client,
                    },
                    window,
                    cx,
                )),
        )
        .into_any_element()
}

fn screen_content(
    tile: &VoiceTile,
    size: f32,
    selected: bool,
    actions: &VoiceViewActions,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let success = cx.theme().colors.success;
    let icon_size = (size * SCREEN_ICON_RATIO).round();
    match tile.screen.as_ref() {
        Some(ScreenTileState::Starting) => div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme_spacing(2.0))
            .size_full()
            .p(theme_spacing(3.0))
            .bg(gpui::black())
            .child(
                Icon::new(IconName::Desktop)
                    .weight(Weight::Fill)
                    .size(px(icon_size))
                    .text_color(success),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_center()
                    .text_color(success)
                    .child(t("chat:voice.startingScreenShare")),
            )
            .into_any_element(),
        Some(ScreenTileState::Showing(Some(feed))) => {
            let stop = actions.on_stop_watching.clone();
            let user_id = tile.user_id.clone();
            div()
                .relative()
                .size_full()
                .child(
                    div()
                        .size_full()
                        .overflow_hidden()
                        .bg(gpui::black())
                        .when(!selected, |video| video.rounded(px(TILE_RADIUS)))
                        .child(video_view(
                            VideoViewProps {
                                id: SharedString::from(format!(
                                    "voice-screen-{}-{}",
                                    tile.user_id,
                                    if selected { "selected" } else { "grid" }
                                ))
                                .into(),
                                feed: Some(feed.clone()),
                                object_fit: ObjectFit::Contain,
                                mirrored: false,
                                tagged_orientation: None,
                                mobile_client: false,
                            },
                            window,
                            cx,
                        )),
                )
                .when(!tile.is_self, |content| {
                    content.child(
                        div()
                            .absolute()
                            .top(px(BADGE_INSET))
                            .right(px(BADGE_INSET))
                            .child(
                                Button::new(
                                    SharedString::from(format!(
                                        "voice-stop-watching-{}",
                                        tile.user_id
                                    )),
                                    t("chat:voice.stopWatching"),
                                    ButtonProps {
                                        size: SizeValue::Size(Size::Sm),
                                        color: ButtonColor::from(Color::Neutral),
                                        ..crate::components::button::default_props()
                                    },
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        cx.stop_propagation();
                                        stop(user_id.clone(), cx)
                                    },
                                ),
                            ),
                    )
                })
                .into_any_element()
        }
        _ => {
            let watch = actions.on_watch.clone();
            let user_id = tile.user_id.clone();
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(theme_spacing(2.5))
                .size_full()
                .p(theme_spacing(3.0))
                .child(
                    Icon::new(IconName::Desktop)
                        .weight(Weight::Fill)
                        .size(px(icon_size)),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_center()
                        .child(t_args(
                            "chat:voice.sharingScreen",
                            &[("name", &tile.display_name)],
                        )),
                )
                .child(
                    Button::new(
                        SharedString::from(format!("voice-watch-{}", tile.user_id)),
                        t("chat:voice.watchStream"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: ButtonColor::from(Color::Success),
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        cx.stop_propagation();
                        watch(user_id.clone(), cx)
                    }),
                )
                .into_any_element()
        }
    }
}

fn tile_paper(accent: Option<Hsla>, cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Solid,
            color: accent.map_or(Color::Neutral.into(), Into::into),
            ..paper::default_props()
        },
        cx,
    )
}

fn hover_name(
    tile: &VoiceTile,
    kind: VoiceTileKind,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let participant_name = user_display_name(
        UserDisplayNameProps {
            id: SharedString::from(format!(
                "voice-tile-name-{}-{}",
                tile.user_id,
                match kind {
                    VoiceTileKind::Participant => "participant",
                    VoiceTileKind::Screen => "screen",
                }
            )),
            text: &tile.display_name,
            user_id: Some(&tile.user_id),
            style: tile
                .user
                .as_ref()
                .and_then(|user| user.display_name_style.as_ref()),
            fallback_color: None,
        },
        div,
        window,
        cx,
    );
    let name = match kind {
        VoiceTileKind::Participant => div().child(participant_name),
        VoiceTileKind::Screen => {
            let template = t_args("chat:voice.screenLabel", &[("name", &name_token(0))]);
            let mut nodes = [Some(participant_name)];
            div().flex().flex_row().whitespace_nowrap().children(
                interpolate_nodes(&template)
                    .into_iter()
                    .filter_map(|part| match part {
                        TemplatePart::Text(text) => Some(text.to_owned().into_any_element()),
                        TemplatePart::Node(index) => nodes.get_mut(index).and_then(Option::take),
                    }),
            )
        }
    };
    mutualzz_ui::paper(
        PaperProps {
            elevation: paper::embossed(2, -2),
            ..PaperProps::default()
        },
        cx,
    )
    .absolute()
    .bottom(px(NAME_INSET))
    .left(px(NAME_INSET))
    .p(theme_spacing(2.0))
    .rounded(px(NAME_RADIUS))
    .font_weight(FontWeight::BOLD)
    .child(name.typography(TypographyLevel::BodyMd))
    .into_any_element()
}

fn overlay_button(
    id: &'static str,
    tooltip: String,
    placement: TooltipPlacement,
    icon: IconName,
    on_click: ViewAction,
    cx: &App,
) -> AnyElement {
    Tooltip::new(
        SharedString::from(format!("{id}-tooltip")),
        TooltipProps {
            placement,
            ..crate::components::tooltip::props(tooltip)
        },
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon).weight(Weight::Fill),
            icon_button::default_props(cx),
        )
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            on_click(window, cx)
        }),
    )
    .into_any_element()
}

pub fn voice_channel_view(data: VoiceViewData, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme().clone();
    let hovered_state = window.use_keyed_state("voice-channel-view-hover", cx, |_window, _cx| {
        HoverState::default()
    });
    let hovered = hovered_state.read(cx).0;
    let tile_count: usize = data
        .tiles
        .iter()
        .map(|tile| 1 + usize::from(tile.screen.is_some()))
        .sum();
    let (tile_width, tile_height, avatar_size) = tile_size(tile_count);
    let actions = &data.actions;
    let viewport = window.viewport_size();

    let selected = data.selected.as_ref().and_then(|(user_id, kind)| {
        data.tiles
            .iter()
            .find(|tile| tile.user_id == *user_id)
            .map(|tile| (tile, *kind))
    });

    let main: AnyElement = if let Some((tile, kind)) = selected {
        let clear = actions.on_clear_selection.clone();
        let menu = actions.on_context_menu.clone();
        let user_id = tile.user_id.clone();
        let content = match kind {
            VoiceTileKind::Screen => {
                screen_content(tile, SELECTED_AVATAR, true, actions, window, cx)
            }
            VoiceTileKind::Participant => {
                participant_content(tile, SELECTED_AVATAR, true, &data.rest, window, cx)
            }
        };
        div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .size_full()
            .min_h_0()
            .child(
                tile_paper(tile.accent, cx)
                    .id("voice-selected-tile")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .max_h(gpui::relative(SELECTED_MAX_HEIGHT_FRACTION))
                    .max_w(viewport.height * SELECTED_MAX_HEIGHT_FRACTION * TILE_ASPECT)
                    .aspect_ratio(TILE_ASPECT)
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_click(move |_event, window, cx| clear(window, cx))
                    .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                        menu(user_id.clone(), event.position, window, cx)
                    })
                    .child(content),
            )
            .into_any_element()
    } else if data.tiles.is_empty() {
        let join = actions.on_join.clone();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(theme_spacing(2.5))
            .child(
                div()
                    .typography(TypographyLevel::H2)
                    .font_weight(FontWeight::BOLD)
                    .child(data.channel_name.clone()),
            )
            .child(
                div()
                    .typography(TypographyLevel::H6)
                    .child(t("chat:voice.noOneInVoice")),
            )
            .child(
                Button::new(
                    "voice-view-join",
                    t("chat:voice.joinVoice"),
                    ButtonProps {
                        color: ButtonColor::from(Color::Neutral),
                        padding: Some(px(JOIN_PADDING)),
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| join(window, cx)),
            )
            .into_any_element()
    } else {
        let mut grid_tiles: Vec<AnyElement> = Vec::new();
        for tile in &data.tiles {
            let mut kinds = vec![VoiceTileKind::Participant];
            if tile.screen.is_some() {
                kinds.push(VoiceTileKind::Screen);
            }
            for kind in kinds {
                let select = actions.on_select.clone();
                let menu = actions.on_context_menu.clone();
                let select_user = tile.user_id.clone();
                let menu_user = tile.user_id.clone();
                let can_select = data.self_in_channel;
                let content = match kind {
                    VoiceTileKind::Screen => {
                        screen_content(tile, avatar_size, false, actions, window, cx)
                    }
                    VoiceTileKind::Participant => {
                        participant_content(tile, avatar_size, false, &data.rest, window, cx)
                    }
                };
                grid_tiles.push(
                    tile_paper(tile.accent, cx)
                        .id(SharedString::from(format!(
                            "voice-tile-{}-{}",
                            tile.user_id,
                            if kind == VoiceTileKind::Screen {
                                "screen"
                            } else {
                                "participant"
                            }
                        )))
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .w(px(tile_width))
                        .h(px(tile_height))
                        .rounded(px(TILE_RADIUS))
                        .cursor_pointer()
                        .on_click(move |_event, _window, cx| {
                            if can_select {
                                select(select_user.clone(), kind, cx)
                            }
                        })
                        .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
                            menu(menu_user.clone(), event.position, window, cx)
                        })
                        .child(content)
                        .when(
                            tile.minecraft && kind == VoiceTileKind::Participant,
                            |paper| {
                                paper.child(
                                div().absolute().top(px(BADGE_INSET)).right(px(BADGE_INSET)).child(
                                    crate::components::voice::member_row::voice_minecraft_badge(
                                        format!("voice-tile-minecraft-{}", tile.user_id),
                                    ),
                                ),
                            )
                            },
                        )
                        .when(hovered, |paper| {
                            paper.child(hover_name(tile, kind, window, cx))
                        })
                        .into_any_element(),
                );
            }
        }
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .overflow_hidden()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("voice-tile-grid")
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_center()
                    .content_start()
                    .size_full()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(px(GRID_GAP))
                    .p(px(GRID_PADDING))
                    .children(grid_tiles),
            )
            .into_any_element()
    };

    let overlays = hovered.then(|| {
        let mut top = div()
            .absolute()
            .top(theme_spacing(2.0))
            .left_0()
            .w_full()
            .px(theme_spacing(4.0))
            .flex()
            .flex_row()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .children(crate::components::channel::channel_icon::channel_icon(
                        data.channel_type,
                    ))
                    .child(data.channel_name.clone()),
            );
        if !data.show_chat {
            top = top.child(overlay_button(
                "voice-open-chat",
                t("chat:voice.openChat"),
                TooltipPlacement::Left,
                IconName::ChatCircle,
                actions.on_open_chat.clone(),
                cx,
            ));
        }
        let bottom = div()
            .absolute()
            .bottom(theme_spacing(2.0))
            .left_0()
            .w_full()
            .px(theme_spacing(4.0))
            .flex()
            .flex_row()
            .justify_between()
            .child(overlay_button(
                "voice-invite",
                t("chat:voice.invite"),
                TooltipPlacement::Top,
                IconName::UserPlus,
                actions.on_invite.clone(),
                cx,
            ));
        [top.into_any_element(), bottom.into_any_element()]
    });

    let hover_entity = hovered_state.clone();
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .when(data.self_on_minecraft, |view| {
            view.child(
                paper(
                    PaperProps {
                        variant: PaperVariant::Soft,
                        color: Color::Neutral.into(),
                        ..paper::default_props()
                    },
                    cx,
                )
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .px(theme_spacing(2.0))
                .py(theme_spacing(1.0))
                .mx(theme_spacing(2.0))
                .mt(theme_spacing(1.0))
                .rounded(px(NAME_RADIUS))
                .child(crate::components::voice::member_row::voice_minecraft_badge(
                    "voice-view-minecraft".to_owned(),
                ))
                .child(
                    div()
                        .typography(TypographyLevel::LabelSm)
                        .text_color(theme.typography.colors.muted)
                        .child(t("chat:voice.controls.audioInMinecraft")),
                ),
            )
        })
        .child(
            div()
                .id("voice-channel-stage")
                .relative()
                .flex()
                .flex_row()
                .flex_1()
                .justify_center()
                .size_full()
                .min_h_0()
                .overflow_hidden()
                .on_hover(move |hovering, _window, cx| {
                    hover_entity.update(cx, |state, cx| {
                        state.0 = *hovering;
                        cx.notify();
                    });
                })
                .child(main)
                .children(overlays.into_iter().flatten()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_shrink_like_electron() {
        assert_eq!(tile_size(1), (640.0, 360.0, 96.0));
        assert_eq!(tile_size(2), (563.0, 317.0, 84.0));
        assert_eq!(tile_size(20), (224.0, 126.0, 34.0));
    }
}
