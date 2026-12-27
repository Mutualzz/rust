use mutualzz_i18n::{t, t_args};
use std::cell::Cell;
use std::rc::Rc;

use gpui::{AnyElement, App, Hsla, Pixels, Window, div, prelude::*, px, relative, svg};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::voice::{VoiceConnectionStatus, format_voice_elapsed};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, IconButton, IconButtonProps, PaperProps, PaperVariant, StyledNumerals,
    StyledTypography, Tooltip, resolve_paper_styles,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::small_activity_status::small_activity_status;
use crate::components::status_badge::status_badge_layout;
use crate::components::user::user_avatar::{AvatarBadge, user_avatar_with_badge};

const USER_BAR_WIDTH_FRACTION: f32 = 0.975;
const BAR_RADIUS: f32 = 15.0;
const BAR_MIN_WIDTH: f32 = 160.0;
const BAR_ELEVATION: i8 = 1;
const BAR_ELEVATION_EMBOSSED: i8 = 5;
const ACCOUNT_RADIUS: f32 = 6.0;
const AVATAR_SIZE: f32 = 48.0;
const HOVER_TINT_ALPHA: u8 = 10;
const CONTROL_ICON_SIZE: f32 = 20.0;
const PILL_SUBTITLE_MAX_WIDTH: f32 = 272.0;
const PILL_CHANNEL_RADIUS: f32 = 8.0;
const PILL_CHANNEL_HOVER_OPACITY: f32 = 0.85;
const ACCOUNT_WIDTH_WITH_PILL: f32 = 0.75;

pub type UserBarAction = Rc<dyn Fn(&mut Window, &mut App)>;
pub type UserBarToggle = Rc<dyn Fn(bool, &mut Window, &mut App)>;
pub type OpenAccountMenu = Rc<dyn Fn(gpui::Bounds<gpui::Pixels>, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct UserBar {
    pub account: User,
    pub status: String,
    pub summary: Option<crate::components::presence::ActivitySummary>,
    pub rest: RestClient,
    pub on_open_settings: UserBarAction,
    pub on_open_account: Option<OpenAccountMenu>,
    pub voice: UserBarVoiceControls,
}

pub struct UserBarVoiceControls {
    pub pill: Option<VoicePill>,
    pub effective_self_mute: bool,
    pub space_mute: bool,
    pub effective_self_deaf: bool,
    pub space_deaf: bool,
    pub on_toggle_mute: UserBarAction,
    pub on_toggle_deafen: UserBarAction,
}

pub struct VoicePillChannel {
    pub name: String,
    pub space_name: String,
}

pub struct VoicePill {
    pub status: VoiceConnectionStatus,
    pub subtitle: Option<String>,
    pub space_channel: Option<VoicePillChannel>,
    pub joined_at: Option<i64>,
    pub can_hangup: bool,
    pub on_open_channel: Option<UserBarAction>,
    pub on_hangup: UserBarAction,
    pub camera_enabled: bool,
    pub screen_share_enabled: bool,
    pub screen_share_supports_audio: bool,
    pub screen_share_audio_enabled: bool,
    pub on_toggle_camera: UserBarAction,
    pub on_open_camera_menu: crate::components::call::camera_menu_button::CameraMenuOpener,
    pub on_toggle_screen_share: UserBarAction,
    pub on_toggle_screen_audio: UserBarAction,
    pub noise_suppression: bool,
    pub noise_suppression_pending: bool,
    pub on_set_noise_suppression: UserBarToggle,
    pub soundboard: crate::components::call::stage::soundboard_picker::SoundboardPickerData,
}

fn media_control(
    id: &'static str,
    tooltip: String,
    icon: AnyElement,
    grow: bool,
    on_click: UserBarAction,
    cx: &App,
) -> AnyElement {
    let tooltip = Tooltip::new(
        format!("{id}-tooltip"),
        mutualzz_ui::TooltipProps {
            placement: mutualzz_ui::TooltipPlacement::Top,
            ..crate::components::tooltip::props(tooltip)
        },
    );
    let button = IconButton::with_content(
        id,
        icon,
        IconButtonProps {
            variant: mutualzz_ui_core::Variant::Soft,
            ..icon_button::default_props(cx)
        },
    )
    .on_click(move |_event, window, cx| on_click(window, cx));
    if grow {
        tooltip.grow().child(button.grow()).into_any_element()
    } else {
        tooltip.child(button).into_any_element()
    }
}

fn media_row(pill: &VoicePill, soundboard: Option<AnyElement>, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    let success = theme.colors.success;
    let primary = theme.typography.colors.primary;
    div()
        .flex()
        .flex_row()
        .w_full()
        .gap(theme_spacing(1.25))
        .child(media_control(
            "user-bar-camera",
            if pill.camera_enabled {
                t("chat:voice.controls.disableCamera")
            } else {
                t("chat:voice.controls.enableCamera")
            },
            if pill.camera_enabled {
                fill_icon(IconName::VideoCamera, success)
            } else {
                fill_icon(IconName::VideoCameraSlash, primary)
            },
            true,
            pill.on_toggle_camera.clone(),
            cx,
        ))
        .children(
            crate::components::call::camera_menu_button::camera_menu_button(
                "user-bar-camera-menu",
                mutualzz_ui_core::Variant::Soft,
                pill.on_open_camera_menu.clone(),
                cx,
            ),
        )
        .child(media_control(
            "user-bar-screen",
            if pill.screen_share_enabled {
                t("chat:voice.controls.stopSharing")
            } else {
                t("chat:voice.controls.shareScreen")
            },
            fill_icon(
                IconName::MonitorArrowUp,
                if pill.screen_share_enabled {
                    success
                } else {
                    primary
                },
            ),
            true,
            pill.on_toggle_screen_share.clone(),
            cx,
        ))
        .children(soundboard)
        .when(
            pill.screen_share_enabled && pill.screen_share_supports_audio,
            |row| {
                row.child(media_control(
                    "user-bar-screen-audio",
                    if pill.screen_share_audio_enabled {
                        t("chat:voice.controls.muteStreamAudio")
                    } else {
                        t("chat:voice.controls.unmuteStreamAudio")
                    },
                    if pill.screen_share_audio_enabled {
                        fill_icon(IconName::SpeakerHigh, success)
                    } else {
                        fill_icon(IconName::SpeakerSlash, primary)
                    },
                    false,
                    pill.on_toggle_screen_audio.clone(),
                    cx,
                ))
            },
        )
}

fn voice_pill(
    pill: VoicePill,
    now: Option<i64>,
    channel_name_element: Option<AnyElement>,
    soundboard: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let row = media_row(&pill, soundboard, cx);
    let noise = (pill.status == VoiceConnectionStatus::Connected).then(|| noise_popover(&pill, cx));
    let theme = cx.theme();
    let (title, title_color) = match pill.status {
        VoiceConnectionStatus::Connecting => (
            t("chat:voice.connection.rtcConnecting"),
            theme.colors.warning,
        ),
        VoiceConnectionStatus::Connected => (
            t("chat:voice.connection.voiceConnected"),
            theme.colors.success,
        ),
        VoiceConnectionStatus::Failed => (t("chat:voice.connection.failed"), theme.colors.danger),
        VoiceConnectionStatus::Idle => (t("chat:voice.title"), theme.colors.neutral),
    };
    let elapsed = pill
        .joined_at
        .zip(now)
        .map(|(joined_at, now)| format_voice_elapsed(now - joined_at));
    let text_colors = theme.typography.colors;
    let on_hangup = pill.on_hangup.clone();
    let pill_label = title.to_string();
    let channel_info = div()
        .id("user-bar-voice-channel")
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(title_color)
                .child(title),
        )
        .when_some(pill.subtitle, |column, subtitle| {
            let line = div()
                .typography(TypographyLevel::BodyXs)
                .text_color(text_colors.secondary)
                .font_family(crate::fonts::monospace_font())
                .max_w(px(PILL_SUBTITLE_MAX_WIDTH))
                .overflow_hidden()
                .whitespace_nowrap();
            match (channel_name_element, pill.space_channel) {
                (Some(name_element), Some(channel)) => column.child(
                    line.flex()
                        .flex_row()
                        .min_w_0()
                        .child(div().flex_none().child(name_element))
                        .when(!channel.space_name.is_empty(), |line| {
                            line.child(
                                div()
                                    .flex_shrink_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(format!("\u{a0}/ {}", channel.space_name)),
                            )
                        }),
                ),
                _ => column.child(line.text_ellipsis().child(subtitle)),
            }
        })
        .when_some(elapsed, |column, elapsed| {
            column.child(
                div()
                    .id("user-bar-voice-elapsed")
                    .role(gpui::accesskit::Role::Label)
                    .aria_label(t_args("chat:voice.elapsedInChannel", &[("time", &elapsed)]))
                    .typography(TypographyLevel::LabelXs)
                    .text_color(text_colors.muted)
                    .flex_none()
                    .tabular_numbers()
                    .child(elapsed),
            )
        })
        .when_some(pill.on_open_channel, |column, open| {
            let key_open = open.clone();
            column
                .relative()
                .role(gpui::accesskit::Role::Button)
                .aria_label(pill_label)
                .child(
                    mutualzz_ui::KeyTarget::new("user-bar-voice-channel-key")
                        .radius(px(PILL_CHANNEL_RADIUS))
                        .on_click(move |_event, window, cx| key_open(window, cx)),
                )
                .cursor_pointer()
                .rounded(px(PILL_CHANNEL_RADIUS))
                .hover(|style| style.opacity(PILL_CHANNEL_HOVER_OPACITY))
                .on_click(move |_event, window, cx| open(window, cx))
        });
    let disconnect = Tooltip::new(
        "user-bar-disconnect-tooltip",
        crate::components::tooltip::props(t("chat:voice.connection.disconnect")),
    )
    .child(
        IconButton::with_content(
            "user-bar-disconnect",
            svg()
                .path(crate::assets::VOICE_PHONE_HANGUP_ICON)
                .size(px(CONTROL_ICON_SIZE))
                .text_color(text_colors.primary),
            IconButtonProps {
                disabled: !pill.can_hangup,
                ..icon_button::default_props(cx)
            },
        )
        .on_click(move |_event, window, cx| on_hangup(window, cx)),
    );
    paper(
        PaperProps {
            elevation: crate::components::paper::embossed(BAR_ELEVATION_EMBOSSED, BAR_ELEVATION),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .rounded_t(px(BAR_RADIUS))
    .p(theme_spacing(2.5))
    .gap(theme_spacing(2.5))
    .child(
        div()
            .flex()
            .flex_row()
            .w_full()
            .items_center()
            .justify_between()
            .child(channel_info)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(0.5))
                    .children(noise)
                    .child(disconnect),
            ),
    )
    .child(row)
    .into_any_element()
}

fn voice_control(
    id: &'static str,
    tooltip: &str,
    content: AnyElement,
    on_click: UserBarAction,
    cx: &App,
) -> AnyElement {
    Tooltip::new(
        format!("{id}-tooltip"),
        crate::components::tooltip::props(tooltip),
    )
    .child(
        IconButton::with_content(id, content, icon_button::default_props(cx))
            .on_click(move |_event, window, cx| on_click(window, cx)),
    )
    .into_any_element()
}

fn fill_icon(name: IconName, color: Hsla) -> AnyElement {
    Icon::new(name)
        .weight(Weight::Fill)
        .size(px(CONTROL_ICON_SIZE))
        .color(color)
        .into_any_element()
}

fn control(
    id: &'static str,
    tooltip: &str,
    icon: IconName,
    on_click: Option<UserBarAction>,
    cx: &App,
) -> gpui::AnyElement {
    Tooltip::new(
        format!("{id}-tooltip"),
        crate::components::tooltip::props(tooltip),
    )
    .child(
        IconButton::new(
            id,
            Icon::new(icon).weight(Weight::Fill),
            icon_button::default_props(cx),
        )
        .when_some(on_click, |button, on_click| {
            button.on_click(move |_event, window, cx| on_click(window, cx))
        }),
    )
    .into_any_element()
}

impl RenderOnce for UserBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hover_state = window.use_keyed_state("user-bar-hovered", cx, |_window, _cx| false);
        let hovered = *hover_state.read(cx);
        let bar_width = window
            .use_keyed_state("user-bar-width", cx, |_window, _cx| {
                Rc::new(Cell::new(None::<Pixels>))
            })
            .read(cx)
            .clone();
        let pill_now = self
            .voice
            .pill
            .as_ref()
            .and_then(|pill| pill.joined_at)
            .map(|_joined_at| {
                let clock = window.use_keyed_state("user-bar-voice-clock", cx, |_window, cx| {
                    crate::components::channel::channel_list::VoiceClock::new(cx)
                });
                clock.read(cx);
                crate::components::channel::channel_list::now_millis()
            });
        let soundboard_deafened = self.voice.effective_self_deaf;
        let soundboard = self.voice.pill.as_ref().map(|pill| {
            crate::components::call::stage::soundboard_picker::soundboard_picker(
                crate::components::call::stage::soundboard_picker::SoundboardPlacement::UserBar,
                soundboard_deafened,
                &pill.soundboard,
                window,
                cx,
            )
        });
        let channel_name_element = self
            .voice
            .pill
            .as_ref()
            .and_then(|pill| pill.space_channel.as_ref())
            .map(|channel| channel.name.clone())
            .map(|name| {
                let secondary = cx.theme().typography.colors.secondary;
                crate::components::channel::channel_name::channel_name(
                    "user-bar-voice-channel-name",
                    &name,
                    crate::components::channel::channel_name::ChannelNameLook {
                        level: Some(TypographyLevel::BodyXs),
                        text_color: secondary,
                        hash: false,
                    },
                    window,
                    cx,
                )
            });
        let theme = cx.theme();
        let neutral_tint = with_alpha(theme.colors.neutral, HOVER_TINT_ALPHA);
        let bar_props = PaperProps {
            elevation: crate::components::paper::embossed(BAR_ELEVATION_EMBOSSED, BAR_ELEVATION),
            ..paper::default_props()
        };
        let badge_center = f32::from(theme_spacing(2.5) + theme_spacing(1.0))
            + status_badge_layout(AVATAR_SIZE).center_x;
        let badge_position = bar_width
            .get()
            .map_or(0.0, |width| badge_center / f32::from(width).max(1.0));
        let bar_styles = resolve_paper_styles(theme, &bar_props);
        let bar_background = bar_styles
            .color_at(badge_position)
            .unwrap_or_else(|| theme.colors.surface.solid());
        let cut_color = if hovered {
            bar_background.blend(neutral_tint)
        } else {
            bar_background
        };
        let muted = theme.typography.colors.muted;
        let primary = theme.typography.colors.primary;
        let danger = theme.colors.danger;
        let UserBarVoiceControls {
            pill,
            effective_self_mute,
            space_mute,
            effective_self_deaf,
            space_deaf,
            on_toggle_mute,
            on_toggle_deafen,
        } = self.voice;
        let show_voice_pill = pill.is_some();
        let mute_tooltip = if space_mute {
            t("chat:voice.controls.spaceMuted")
        } else if effective_self_mute {
            t("chat:voice.controls.muted")
        } else {
            t("chat:voice.controls.mute")
        };
        let mute_icon = if effective_self_mute {
            fill_icon(
                IconName::MicrophoneSlash,
                if space_mute { danger } else { primary },
            )
        } else {
            fill_icon(IconName::Microphone, primary)
        };
        let deafen_tooltip = if space_deaf {
            t("chat:voice.controls.spaceDeafened")
        } else if effective_self_deaf {
            t("chat:voice.controls.deafened")
        } else {
            t("chat:voice.controls.deafen")
        };
        let deafen_icon = if effective_self_deaf {
            crate::components::voice::headphones_off_icon(
                CONTROL_ICON_SIZE,
                if space_deaf { danger } else { primary },
            )
        } else {
            fill_icon(IconName::Headphones, primary)
        };

        let account_panel = paper(
            PaperProps {
                variant: if hovered {
                    PaperVariant::Soft
                } else {
                    PaperVariant::Plain
                },
                color: with_alpha(theme.colors.neutral, 90).into(),
                ..PaperProps::default()
            },
            cx,
        )
        .id("user-bar-account")
        .user_select_none()
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            std::time::Duration::from_millis(200),
            gpui::css_ease,
        )
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.5))
        .w(if show_voice_pill {
            relative(ACCOUNT_WIDTH_WITH_PILL)
        } else {
            relative(1.0)
        })
        .px(theme_spacing(1.0))
        .py(theme_spacing(0.25))
        .min_w_0()
        .rounded(px(ACCOUNT_RADIUS))
        .cursor_pointer()
        .on_hover(move |is_hovered, _window, cx| {
            let is_hovered = *is_hovered;
            hover_state.update(cx, |hovered, cx| {
                *hovered = is_hovered;
                cx.notify();
            });
        })
        .child(user_avatar_with_badge(
            Some(&self.account),
            &self.rest,
            AVATAR_SIZE,
            false,
            AvatarBadge {
                member_cosmetics: None,
                member_avatar: None,
                status: &self.status,
                cut_color,
                show_offline: false,
            },
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .min_w_0()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(self.account.display_name().to_owned()),
                        ),
                )
                .when(hovered, |column| {
                    column.child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(self.account.username.clone()),
                    )
                })
                .when(!hovered, |column| {
                    column.children(small_activity_status(
                        self.summary.as_ref(),
                        crate::components::small_activity_status::SmallActivityOptions {
                            show_status: true,
                            ..Default::default()
                        },
                        &self.rest,
                        cx,
                    ))
                }),
        );

        let measured_width = bar_width.clone();
        div()
            .on_children_prepainted(move |children_bounds, window, _cx| {
                let width = children_bounds.first().map(|bounds| bounds.size.width);
                if width != measured_width.get() {
                    measured_width.set(width);
                    window.refresh();
                }
            })
            .flex()
            .flex_col()
            .flex_none()
            .mb(theme_spacing(2.0))
            .ml(theme_spacing(1.0))
            .w(relative(USER_BAR_WIDTH_FRACTION))
            .children(
                pill.map(|pill| voice_pill(pill, pill_now, channel_name_element, soundboard, cx)),
            )
            .child(
                paper(bar_props, cx)
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px(theme_spacing(2.5))
                    .py(theme_spacing(1.25))
                    .gap(theme_spacing(1.25))
                    .w_full()
                    .min_w(px(BAR_MIN_WIDTH))
                    .when(show_voice_pill, |bar| {
                        bar.border_t_0().rounded_b(px(BAR_RADIUS))
                    })
                    .when(!show_voice_pill, |bar| bar.rounded(px(BAR_RADIUS)))
                    .child({
                        let bounds =
                            Rc::new(std::cell::Cell::new(None::<gpui::Bounds<gpui::Pixels>>));
                        let record = bounds.clone();
                        let open_account = self.on_open_account.clone();
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_children_prepainted(move |children_bounds, _window, _cx| {
                                record.set(children_bounds.first().copied());
                            })
                            .child(account_panel.when_some(open_account, |panel, open| {
                                panel.on_click(move |_event, window, cx| {
                                    if let Some(anchor) = bounds.get() {
                                        open(anchor, window, cx);
                                    }
                                })
                            }))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_none()
                            .items_center()
                            .gap(theme_spacing(0.25))
                            .mr(theme_spacing(1.25))
                            .child(voice_control(
                                "user-bar-mute",
                                &mute_tooltip,
                                mute_icon,
                                on_toggle_mute,
                                cx,
                            ))
                            .child(voice_control(
                                "user-bar-deafen",
                                &deafen_tooltip,
                                deafen_icon,
                                on_toggle_deafen,
                                cx,
                            ))
                            .child(
                                div()
                                    .relative()
                                    .flex()
                                    .child(control(
                                        "user-bar-settings",
                                        &t("chat:voice.controls.settings"),
                                        IconName::Gear,
                                        Some(self.on_open_settings),
                                        cx,
                                    ))
                                    .child(crate::components::tour::product_tour::tour_target(
                                        "settings",
                                    )),
                            ),
                    ),
            )
    }
}

const NOISE_POPOVER_WIDTH: f32 = 288.0;
const NOISE_POPOVER_PADDING: f32 = 2.5;
const NOISE_TRIGGER_RADIUS: f32 = 8.0;

fn noise_popover(pill: &VoicePill, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let enabled = pill.noise_suppression;
    let pending = pill.noise_suppression_pending;
    let on_set = pill.on_set_noise_suppression.clone();
    mutualzz_ui::Popover::new(
        "user-bar-noise-suppression",
        mutualzz_ui::PopoverProps {
            placement: Some(mutualzz_ui::PopoverPlacement::Top),
            close_on_interact: false,
            elevation: crate::components::paper::embossed(5, 2),
            padding: theme_spacing(NOISE_POPOVER_PADDING),
            ..mutualzz_ui::PopoverProps::default()
        },
    )
    .trigger(
        Tooltip::new(
            "user-bar-noise-suppression-tooltip",
            mutualzz_ui::TooltipProps {
                placement: mutualzz_ui::TooltipPlacement::Top,
                ..crate::components::tooltip::props(if enabled {
                    t("chat:voice.controls.noiseSuppressionOn")
                } else {
                    t("chat:voice.controls.noiseSuppressionOff")
                })
            },
        )
        .child(
            IconButton::with_content(
                "user-bar-noise-suppression-trigger",
                fill_icon(
                    IconName::Waveform,
                    if enabled {
                        theme.colors.success
                    } else {
                        theme.typography.colors.muted
                    },
                ),
                IconButtonProps {
                    disabled: pending,
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("chat:voice.controls.noiseSuppressionA11y")),
        ),
    )
    .keyboard_trigger(px(NOISE_TRIGGER_RADIUS))
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w(px(NOISE_POPOVER_WIDTH) - theme_spacing(NOISE_POPOVER_PADDING) * 2.0)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(2.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(theme.typography.colors.muted)
                            .child(t("chat:voice.controls.noiseSuppression")),
                    )
                    .child(
                        mutualzz_ui::Switch::new(
                            "user-bar-noise-suppression-switch",
                            mutualzz_ui::SwitchProps {
                                checked: enabled,
                                disabled: pending,
                                ..mutualzz_ui::SwitchProps::default()
                            },
                        )
                        .on_change(move |checked, window, cx| on_set(checked, window, cx)),
                    ),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .whitespace_normal()
                    .child(if pending {
                        t("chat:voice.controls.noiseSuppressionApplying")
                    } else {
                        t("chat:voice.controls.noiseSuppressionDescription")
                    }),
            ),
    )
    .into_any_element()
}
