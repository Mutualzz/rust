use gpui::{
    AnyElement, App, CursorStyle, FontWeight, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels,
    SharedString, Window, canvas, div, linear_color_stop, linear_gradient, prelude::*, px, svg,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, IconButton, IconButtonProps, StyledNumerals,
    StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Color, SizeValue, TypographyLevel, Variant, dynamic_elevation, theme_spacing, with_alpha,
};

use crate::components::call::ringing_avatar::{RingingAvatarProps, ringing_avatar};
use crate::components::dm_channel::dm_channel_header::DmHeaderAction;
use crate::components::icon_button;
use crate::components::paper::embossed;
use crate::components::user::user_avatar::user_avatar;
use crate::stores::app_store::AppStore;

const TILE_RADIUS: f32 = 8.0;
const TILE_MAX_WIDTH: f32 = 260.0;
const TILE_AVATAR: f32 = 80.0;
const TILE_AVATAR_FILL: f32 = 96.0;
const BADGE_INSET: f32 = 10.0;
const BADGE_RADIUS: f32 = 4.0;
const NAME_BADGE_ALPHA: u8 = 65;
const MUTE_BADGE_SIZE: f32 = 26.0;
const MUTE_BADGE_ICON: f32 = 14.0;
const MUTE_BADGE_ALPHA: u8 = 92;
const SPEAKING_OUTLINE: f32 = 3.0;
const RINGING_TILE_PADDING_BOTTOM: f32 = 36.0;
const STAGE_GRADIENT_ALPHA: u8 = 72;
const STAGE_AVATAR: f32 = 112.0;
const COMPACT_STAGE_MIN_AVATAR: f32 = 48.0;
const COMPACT_STAGE_MAX_AVATAR: f32 = 72.0;
const COMPACT_STAGE_AVATAR_MARGIN: f32 = 36.0;
const MIN_HEIGHT: f32 = 240.0;
const COMPACT_RINGING_HEIGHT: f32 = 300.0;
const COMPACT_HEIGHT: f32 = 260.0;
const CONTROL_SIZE: f32 = 40.0;
const CONTROL_ICON: f32 = 20.0;
const ANSWER_SIZE: f32 = 56.0;
const ANSWER_SIZE_COMPACT: f32 = 44.0;
const ANSWER_ICON: f32 = 24.0;
const ANSWER_ICON_COMPACT: f32 = 20.0;
const ACCEPT_GAP: f32 = 32.0;
const ACCEPT_GAP_COMPACT: f32 = 20.0;
const HANGUP_WIDTH: f32 = 56.0;
const HANGUP_MARGIN: f32 = 4.0;
const JOIN_PADDING_X: f32 = 20.0;
const RESIZE_BAR_HEIGHT: f32 = 2.0;

pub struct DmCallParticipant {
    pub user_id: String,
    pub display_name: String,
    pub user: Option<User>,
    pub speaking: bool,
    pub muted: bool,
    pub is_self: bool,
    pub camera_feed: Option<mutualzz_voice::video::VideoFeed>,
    pub camera_orientation: Option<u16>,
    pub mobile_client: bool,
}

pub type DmUserAction = std::rc::Rc<dyn Fn(String, &mut App)>;

pub struct DmCallRinging {
    pub user_id: String,
    pub display_name: String,
    pub user: Option<User>,
}

pub struct DmCallActions {
    pub on_accept: DmHeaderAction,
    pub on_decline: DmHeaderAction,
    pub on_toggle_mute: DmHeaderAction,
    pub on_toggle_camera: DmHeaderAction,
    pub on_toggle_screen_share: DmHeaderAction,
    pub on_join: DmHeaderAction,
    pub on_watch: DmUserAction,
    pub on_hangup: DmHeaderAction,
}

pub struct DmCallViewData {
    pub channel_id: String,
    pub ringing_for_me: bool,
    pub outgoing: bool,
    pub in_this_call: bool,
    pub connecting: bool,
    pub self_mute: bool,
    pub camera_enabled: bool,
    pub screen_share_enabled: bool,
    pub elapsed: Option<String>,
    pub stage_user: Option<User>,
    pub stage_name: String,
    pub pending_self: Option<DmCallParticipant>,
    pub participants: Vec<DmCallParticipant>,
    pub ringing_targets: Vec<DmCallRinging>,
    pub screen_tiles: Vec<DmScreenTile>,
    pub rest: RestClient,
    pub actions: DmCallActions,
}

#[derive(Default)]
struct ResizeDrag(Option<(Pixels, f32)>);

pub fn compact_ringing_avatar_size(stage_available: f32) -> f32 {
    (stage_available - COMPACT_STAGE_AVATAR_MARGIN)
        .clamp(COMPACT_STAGE_MIN_AVATAR, COMPACT_STAGE_MAX_AVATAR)
}

fn controls_reserve(ringing_for_me: bool, compact: bool, has_elapsed: bool) -> f32 {
    match (ringing_for_me, compact, has_elapsed) {
        (true, true, _) => 68.0,
        (true, false, _) => 100.0,
        (false, _, true) => 84.0,
        (false, _, false) => 64.0,
    }
}

fn tile(fill: bool, cx: &App) -> gpui::Div {
    let background = dynamic_elevation(cx.theme().colors.surface.solid(), embossed(3, 2));
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .min_w_0()
        .min_h_0()
        .rounded(px(TILE_RADIUS))
        .overflow_hidden()
        .bg(background)
        .map(|tile| {
            if fill {
                tile.flex_1().flex_basis(px(0.0)).h_full()
            } else {
                tile.flex_basis(gpui::relative(0.5))
                    .flex_shrink(1.0)
                    .max_w(px(TILE_MAX_WIDTH))
                    .max_h_full()
                    .aspect_ratio(1.0)
            }
        })
}

fn badge_background(cx: &App) -> gpui::Hsla {
    with_alpha(cx.theme().colors.background.solid(), NAME_BADGE_ALPHA)
}

fn badge_slot(badge: gpui::Div) -> gpui::Div {
    div()
        .absolute()
        .left(px(BADGE_INSET))
        .right(px(BADGE_INSET))
        .bottom(px(BADGE_INSET))
        .flex()
        .flex_row()
        .child(badge.max_w_full().min_w_0())
}

fn name_badge(name: SharedString, cx: &App) -> gpui::Div {
    badge_slot(
        div()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(BADGE_RADIUS))
            .bg(badge_background(cx))
            .typography(TypographyLevel::LabelXs)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().typography.colors.primary)
            .truncate()
            .child(name),
    )
}

fn mute_badge(cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .absolute()
        .right(px(BADGE_INSET))
        .top(px(BADGE_INSET))
        .size(px(MUTE_BADGE_SIZE))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(with_alpha(theme.colors.danger, MUTE_BADGE_ALPHA))
        .shadow(vec![gpui::BoxShadow {
            color: with_alpha(theme.colors.background.solid(), 45),
            offset: gpui::point(px(0.0), px(1.0)),
            blur_radius: px(4.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .child(
            Icon::new(IconName::MicrophoneSlash)
                .weight(Weight::Fill)
                .size(px(MUTE_BADGE_ICON))
                .text_color(gpui::white()),
        )
}

fn participant_tile(
    participant: DmCallParticipant,
    fill: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let success = cx.theme().colors.success;
    let media: AnyElement = match participant.camera_feed {
        Some(feed) => crate::components::voice::video_view::video_view(
            crate::components::voice::video_view::VideoViewProps {
                id: SharedString::from(format!("dm-call-camera-{}", participant.user_id)).into(),
                feed: Some(feed),
                object_fit: gpui::ObjectFit::Cover,
                mirrored: participant.is_self,
                tagged_orientation: participant.camera_orientation,
                mobile_client: participant.mobile_client,
            },
            window,
            cx,
        ),
        None => user_avatar(
            participant.user.as_ref(),
            rest,
            if fill { TILE_AVATAR_FILL } else { TILE_AVATAR },
            false,
            cx,
        )
        .into_any_element(),
    };
    tile(fill, cx)
        .id(SharedString::from(format!(
            "dm-call-tile-{}",
            participant.user_id
        )))
        .child(media)
        .when(participant.speaking, |tile| {
            tile.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(TILE_RADIUS))
                    .border(px(SPEAKING_OUTLINE))
                    .border_color(success),
            )
        })
        .when(participant.muted, |tile| tile.child(mute_badge(cx)))
        .child(name_badge(participant.display_name.into(), cx))
        .into_any_element()
}

fn ringing_tile(
    target: DmCallRinging,
    fill: bool,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme().clone();
    let avatar = ringing_avatar(
        RingingAvatarProps {
            id: "dm-call-ringing-tile",
            user: target.user.as_ref(),
            size: if fill { TILE_AVATAR_FILL } else { TILE_AVATAR },
            pulsing: true,
            dimmed: Some(true),
        },
        rest,
        window,
        cx,
    );
    tile(fill, cx)
        .id(SharedString::from(format!(
            "dm-call-ringing-{}",
            target.user_id
        )))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .min_h_0()
                .pb(px(RINGING_TILE_PADDING_BOTTOM))
                .child(avatar),
        )
        .child(badge_slot(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.15))
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(BADGE_RADIUS))
                .bg(badge_background(cx))
                .child(
                    div()
                        .typography(TypographyLevel::LabelXs)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.typography.colors.primary)
                        .truncate()
                        .child(target.display_name),
                )
                .child(
                    div()
                        .typography(TypographyLevel::LabelXs)
                        .text_color(theme.typography.colors.secondary)
                        .child(t("chat:call.calling")),
                ),
        ))
        .into_any_element()
}

fn circle_icon_button(
    id: &'static str,
    icon: IconName,
    color: Color,
    diameter: f32,
    icon_size: f32,
    on_click: DmHeaderAction,
) -> IconButton {
    IconButton::new(
        id,
        Icon::new(icon).weight(Weight::Fill),
        IconButtonProps {
            variant: Variant::Solid,
            color: ButtonColor::from(color),
            size: SizeValue::Pixels(icon_size),
            ..IconButtonProps::default()
        },
    )
    .fixed_size(px(diameter))
    .on_click(move |_event, window, cx| on_click(window, cx))
}

fn answer_column(
    id: &'static str,
    icon: IconName,
    color: Color,
    label: String,
    compact: bool,
    on_click: DmHeaderAction,
    cx: &App,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .when(!compact, |column| column.gap(theme_spacing(0.75)))
        .child(
            Tooltip::new(
                SharedString::from(format!("{id}-tooltip")),
                crate::components::tooltip::props(&label),
            )
            .child(circle_icon_button(
                id,
                icon,
                color,
                if compact {
                    ANSWER_SIZE_COMPACT
                } else {
                    ANSWER_SIZE
                },
                if compact {
                    ANSWER_ICON_COMPACT
                } else {
                    ANSWER_ICON
                },
                on_click,
            )),
        )
        .when(!compact, |column| {
            column.child(
                div()
                    .typography(TypographyLevel::LabelXs)
                    .text_color(cx.theme().typography.colors.secondary)
                    .child(label),
            )
        })
}

fn resize_bar(window: &mut Window, cx: &mut App) -> AnyElement {
    let drag = window.use_keyed_state("dm-call-resize", cx, |_window, _cx| ResizeDrag::default());
    let surface = cx.theme().colors.surface.solid();
    let resting = embossed(Some(dynamic_elevation(surface, 4)), None);
    let hover = embossed(dynamic_elevation(surface, 6), dynamic_elevation(surface, 2));
    let dragging = drag.read(cx).0.is_some();
    let start_drag = drag.clone();
    let tracking = drag.clone();
    div()
        .id("dm-call-resize-bar")
        .flex_none()
        .w_full()
        .h(px(RESIZE_BAR_HEIGHT))
        .mt(px(-1.0))
        .mb(px(-1.0))
        .cursor(CursorStyle::ResizeRow)
        .when_some(resting, |bar, background| bar.bg(background))
        .hover(move |style| style.bg(hover))
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            let start_height = cx.global::<AppStore>().dm_call_view_height;
            start_drag.update(cx, |drag, _cx| {
                drag.0 = Some((event.position.y, start_height))
            });
        })
        .when(dragging, |bar| {
            bar.child(
                canvas(
                    |_bounds, _window, _cx| {},
                    move |_bounds, _state, window, _cx| {
                        let moving = tracking.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, _phase, window, cx| {
                            let Some((start_y, start_height)) = moving.read(cx).0 else {
                                return;
                            };
                            let height = start_height + f32::from(event.position.y - start_y);
                            cx.update_global::<AppStore, _>(|store, _cx| {
                                store.set_dm_call_view_height(height)
                            });
                            window.refresh();
                        });
                        let releasing = tracking.clone();
                        window.on_mouse_event(move |_event: &MouseUpEvent, _phase, window, cx| {
                            if releasing.read(cx).0.is_none() {
                                return;
                            }
                            releasing.update(cx, |drag, _cx| drag.0 = None);
                            cx.global::<AppStore>().save();
                            window.refresh();
                        });
                    },
                )
                .absolute()
                .size_0(),
            )
        })
        .into_any_element()
}

pub fn dm_call_view(data: DmCallViewData, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme().clone();
    let surface = theme.colors.surface.solid();
    let call_height = cx.global::<AppStore>().dm_call_view_height.max(MIN_HEIGHT);
    let ringing_for_me = data.ringing_for_me;
    let compact = call_height
        < if ringing_for_me {
            COMPACT_RINGING_HEIGHT
        } else {
            COMPACT_HEIGHT
        };
    let stage_available =
        (call_height - controls_reserve(ringing_for_me, compact, data.elapsed.is_some())).max(0.0);
    let ringing_avatar_size = if compact {
        compact_ringing_avatar_size(stage_available)
    } else {
        STAGE_AVATAR
    };
    let participant_count = usize::from(data.pending_self.is_some())
        + data.participants.len()
        + data.ringing_targets.len();
    let fill_pair = participant_count == 2
        && data.screen_tiles.is_empty()
        && !ringing_for_me
        && !data.connecting;
    let show_caller_grid = !ringing_for_me
        && (data.outgoing
            || !data.participants.is_empty()
            || !data.screen_tiles.is_empty()
            || !data.ringing_targets.is_empty());
    let stage_name: SharedString = data.stage_name.clone().into();

    let stage: AnyElement = if ringing_for_me {
        let avatar = ringing_avatar(
            RingingAvatarProps {
                id: "dm-call-stage-avatar",
                user: data.stage_user.as_ref(),
                size: ringing_avatar_size,
                pulsing: true,
                dimmed: Some(true),
            },
            &data.rest,
            window,
            cx,
        );
        let fade = with_alpha(theme.colors.background.solid(), STAGE_GRADIENT_ALPHA);
        div()
            .flex()
            .items_center()
            .justify_center()
            .size_full()
            .min_h_0()
            .px(theme_spacing(0.5))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size_full()
                    .min_h_0()
                    .rounded(px(TILE_RADIUS))
                    .overflow_hidden()
                    .bg(dynamic_elevation(surface, embossed(3, 2)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_full()
                            .min_h_0()
                            .pb(px(if compact { 28.0 } else { 48.0 }))
                            .child(avatar),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.15))
                            .px(theme_spacing(1.0))
                            .py(theme_spacing(if compact { 0.5 } else { 1.0 }))
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(gpui::transparent_black(), 0.0),
                                linear_color_stop(fade, 1.0),
                            ))
                            .child(
                                div()
                                    .typography(if compact {
                                        TypographyLevel::LabelSm
                                    } else {
                                        TypographyLevel::TitleMd
                                    })
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.typography.colors.primary)
                                    .text_center()
                                    .truncate()
                                    .line_height(gpui::relative(1.2))
                                    .child(stage_name.clone()),
                            )
                            .when(!compact, |overlay| {
                                overlay.child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .text_color(theme.typography.colors.secondary)
                                        .text_center()
                                        .child(t("chat:call.incoming")),
                                )
                            }),
                    ),
            )
            .into_any_element()
    } else if show_caller_grid {
        let rest = data.rest.clone();
        let mut tiles: Vec<AnyElement> = Vec::new();
        if let Some(pending_self) = data.pending_self {
            tiles.push(participant_tile(pending_self, fill_pair, &rest, window, cx));
        }
        for participant in data.participants {
            tiles.push(participant_tile(participant, fill_pair, &rest, window, cx));
        }
        for target in data.ringing_targets {
            tiles.push(ringing_tile(target, fill_pair, &rest, window, cx));
        }
        let on_watch = data.actions.on_watch.clone();
        for screen in data.screen_tiles {
            tiles.push(screen_tile(screen, on_watch.clone(), window, cx));
        }
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .gap(theme_spacing(1.0))
            .items_center()
            .justify_center()
            .when(fill_pair, |grid| grid.h_full().flex_1())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .min_h_0()
                    .gap(theme_spacing(1.0))
                    .justify_center()
                    .map(|row| {
                        if fill_pair {
                            row.h_full().items_stretch()
                        } else {
                            row.flex_wrap().items_center()
                        }
                    })
                    .children(tiles),
            )
            .into_any_element()
    } else {
        let avatar = ringing_avatar(
            RingingAvatarProps {
                id: "dm-call-idle-avatar",
                user: data.stage_user.as_ref(),
                size: STAGE_AVATAR,
                pulsing: false,
                dimmed: Some(false),
            },
            &data.rest,
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme_spacing(0.5))
            .h_full()
            .child(avatar)
            .child(
                div()
                    .typography(TypographyLevel::TitleMd)
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.typography.colors.primary)
                    .text_center()
                    .child(stage_name),
            )
            .into_any_element()
    };

    let actions = data.actions;
    let control_soft = dynamic_elevation(surface, embossed(5, 4));
    let controls_row: Vec<AnyElement> = if ringing_for_me {
        vec![
            answer_column(
                "dm-call-decline",
                IconName::PhoneSlash,
                Color::Danger,
                t("chat:call.decline"),
                compact,
                actions.on_decline,
                cx,
            )
            .into_any_element(),
            answer_column(
                "dm-call-accept",
                IconName::Phone,
                Color::Success,
                t("chat:call.accept"),
                compact,
                actions.on_accept,
                cx,
            )
            .ml(px(if compact {
                ACCEPT_GAP_COMPACT
            } else {
                ACCEPT_GAP
            }))
            .into_any_element(),
        ]
    } else {
        let mut row: Vec<AnyElement> = Vec::new();
        if data.in_this_call || data.outgoing {
            let on_toggle_mute = actions.on_toggle_mute.clone();
            let defaults = icon_button::default_props(cx);
            row.push(
                Tooltip::new(
                    "dm-call-mute-tooltip",
                    crate::components::tooltip::props(t("chat:voice.controls.mute")),
                )
                .child(
                    div().rounded_full().bg(control_soft).child(
                        IconButton::new(
                            "dm-call-mute",
                            Icon::new(if data.self_mute {
                                IconName::MicrophoneSlash
                            } else {
                                IconName::Microphone
                            })
                            .weight(Weight::Fill),
                            IconButtonProps {
                                variant: Variant::Soft,
                                color: if data.self_mute {
                                    ButtonColor::from(Color::Danger)
                                } else {
                                    defaults.color
                                },
                                size: SizeValue::Pixels(CONTROL_ICON),
                                ..defaults
                            },
                        )
                        .fixed_size(px(CONTROL_SIZE))
                        .on_click(move |_event, window, cx| on_toggle_mute(window, cx)),
                    ),
                )
                .into_any_element(),
            );
            let on_toggle_camera = actions.on_toggle_camera.clone();
            row.push(
                Tooltip::new(
                    "dm-call-camera-tooltip",
                    crate::components::tooltip::props(if data.camera_enabled {
                        t("chat:voice.controls.disableCamera")
                    } else {
                        t("chat:voice.controls.enableCamera")
                    }),
                )
                .child(
                    div().rounded_full().bg(control_soft).child(
                        IconButton::new(
                            "dm-call-camera",
                            Icon::new(if data.camera_enabled {
                                IconName::VideoCamera
                            } else {
                                IconName::VideoCameraSlash
                            })
                            .weight(Weight::Fill),
                            IconButtonProps {
                                variant: Variant::Soft,
                                color: if data.camera_enabled {
                                    defaults.color
                                } else {
                                    ButtonColor::from(Color::Danger)
                                },
                                size: SizeValue::Pixels(CONTROL_ICON),
                                ..defaults
                            },
                        )
                        .fixed_size(px(CONTROL_SIZE))
                        .on_click(move |_event, window, cx| on_toggle_camera(window, cx)),
                    ),
                )
                .into_any_element(),
            );
            let on_toggle_screen_share = actions.on_toggle_screen_share.clone();
            row.push(
                Tooltip::new(
                    "dm-call-screen-tooltip",
                    crate::components::tooltip::props(if data.screen_share_enabled {
                        t("chat:voice.controls.stopSharing")
                    } else {
                        t("chat:voice.controls.shareScreen")
                    }),
                )
                .child(
                    div().rounded_full().bg(control_soft).child(
                        IconButton::new(
                            "dm-call-screen",
                            Icon::new(IconName::MonitorArrowUp).weight(Weight::Fill),
                            IconButtonProps {
                                variant: Variant::Soft,
                                color: if data.screen_share_enabled {
                                    ButtonColor::from(Color::Success)
                                } else {
                                    defaults.color
                                },
                                size: SizeValue::Pixels(CONTROL_ICON),
                                ..defaults
                            },
                        )
                        .fixed_size(px(CONTROL_SIZE))
                        .on_click(move |_event, window, cx| on_toggle_screen_share(window, cx)),
                    ),
                )
                .into_any_element(),
            );
        }
        if !data.in_this_call && !data.outgoing {
            let on_join = actions.on_join.clone();
            row.push(
                Button::new(
                    "dm-call-join",
                    t("chat:call.join"),
                    ButtonProps {
                        color: ButtonColor::from(Color::Success),
                        shape: mutualzz_ui_core::ShapeValue::Shape(mutualzz_ui_core::Shape::Circle),
                        ..ButtonProps::default()
                    },
                )
                .start_decorator(Icon::new(IconName::Phone).weight(Weight::Fill))
                .padding_x(px(JOIN_PADDING_X))
                .on_click(move |_event, window, cx| on_join(window, cx))
                .into_any_element(),
            );
        }
        if data.in_this_call || data.outgoing {
            let on_hangup = actions.on_hangup.clone();
            row.push(
                Tooltip::new(
                    "dm-call-hangup-tooltip",
                    crate::components::tooltip::props(t("chat:voice.connection.disconnect")),
                )
                .child(
                    div().ml(px(HANGUP_MARGIN)).child(
                        IconButton::with_content(
                            "dm-call-hangup",
                            svg()
                                .path(crate::assets::VOICE_PHONE_HANGUP_ICON)
                                .size(px(CONTROL_ICON))
                                .text_color(gpui::white()),
                            IconButtonProps {
                                variant: Variant::Solid,
                                color: ButtonColor::from(Color::Danger),
                                ..IconButtonProps::default()
                            },
                        )
                        .fixed_size_rect(px(HANGUP_WIDTH), px(CONTROL_SIZE))
                        .on_click(move |_event, window, cx| on_hangup(window, cx)),
                    ),
                )
                .into_any_element(),
            );
        }
        row
    };

    div()
        .id(SharedString::from(format!("dm-call-{}", data.channel_id)))
        .flex()
        .flex_col()
        .w_full()
        .flex_none()
        .h(px(call_height))
        .bg(dynamic_elevation(surface, embossed(1, 0)))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .px(theme_spacing(if compact { 1.0 } else { 1.5 }))
                .pt(theme_spacing(if compact { 0.75 } else { 1.5 }))
                .pb(theme_spacing(if compact { 0.5 } else { 1.0 }))
                .child(stage),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .items_center()
                .gap(theme_spacing(0.75))
                .px(theme_spacing(2.5))
                .py(theme_spacing(if compact && ringing_for_me {
                    1.25
                } else {
                    1.5
                }))
                .bg(dynamic_elevation(surface, embossed(3, 2)))
                .when_some(
                    data.elapsed.filter(|_| !ringing_for_me),
                    |controls, elapsed| {
                        controls.child(
                            div()
                                .typography(TypographyLevel::LabelSm)
                                .text_color(theme.typography.colors.secondary)
                                .tabular_numbers()
                                .child(elapsed),
                        )
                    },
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap(theme_spacing(1.25))
                        .w_full()
                        .children(controls_row),
                ),
        )
        .child(resize_bar(window, cx))
        .into_any_element()
}

pub struct DmScreenTile {
    pub user_id: String,
    pub display_name: String,
    pub is_self: bool,
    pub feed: Option<mutualzz_voice::video::VideoFeed>,
}

const SCREEN_TILE_ASPECT: f32 = 16.0 / 10.0;
const SCREEN_TILE_ICON: f32 = 30.0;

fn screen_tile(
    screen: DmScreenTile,
    on_watch: DmUserAction,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme().clone();
    let surface = theme.colors.surface.solid();
    let content: AnyElement = match screen.feed {
        Some(feed) => div()
            .size_full()
            .bg(theme.colors.background.solid())
            .child(crate::components::voice::video_view::video_view(
                crate::components::voice::video_view::VideoViewProps {
                    id: SharedString::from(format!("dm-call-screen-{}", screen.user_id)).into(),
                    feed: Some(feed),
                    object_fit: gpui::ObjectFit::Contain,
                    mirrored: false,
                    tagged_orientation: None,
                    mobile_client: false,
                },
                window,
                cx,
            ))
            .into_any_element(),
        None => {
            let user_id = screen.user_id.clone();
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(1.25))
                .p(theme_spacing(2.0))
                .child(
                    Icon::new(IconName::Desktop)
                        .weight(Weight::Fill)
                        .size(px(SCREEN_TILE_ICON))
                        .text_color(theme.colors.success),
                )
                .child(
                    div()
                        .typography(TypographyLevel::LabelSm)
                        .text_color(theme.typography.colors.primary)
                        .child(mutualzz_i18n::t_args(
                            "chat:voice.sharingScreen",
                            &[("name", &screen.display_name)],
                        )),
                )
                .when(!screen.is_self, |column| {
                    column.child(
                        Button::new(
                            SharedString::from(format!("dm-call-watch-{}", screen.user_id)),
                            t("chat:voice.watchStream"),
                            ButtonProps {
                                size: SizeValue::Size(mutualzz_ui_core::Size::Sm),
                                color: ButtonColor::from(Color::Success),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| on_watch(user_id.clone(), cx)),
                    )
                })
                .into_any_element()
        }
    };
    div()
        .id(SharedString::from(format!(
            "dm-call-screen-tile-{}",
            screen.user_id
        )))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .min_w_0()
        .w_full()
        .aspect_ratio(SCREEN_TILE_ASPECT)
        .rounded(px(TILE_RADIUS))
        .overflow_hidden()
        .bg(dynamic_elevation(surface, 2))
        .child(content)
        .child(name_badge(screen.display_name.into(), cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_stage_sizes_follow_electron() {
        assert_eq!(compact_ringing_avatar_size(240.0 - 68.0), 72.0);
        assert_eq!(compact_ringing_avatar_size(60.0), 48.0);
        assert_eq!(compact_ringing_avatar_size(100.0), 64.0);
        assert_eq!(controls_reserve(true, true, false), 68.0);
        assert_eq!(controls_reserve(false, false, true), 84.0);
        assert_eq!(controls_reserve(false, false, false), 64.0);
    }
}
