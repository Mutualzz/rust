use gpui::{AnyElement, App, Hsla, SharedString, div, prelude::*, px, rems, svg};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, IconButton, PaperProps, PaperVariant, StyledTypography, icon_slot};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::icon_button;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar_undecorated;
use crate::components::voice::headphones_off_icon;
use crate::main_process::overlay::run_action;
use crate::overlay::types::{
    OverlayAction, OverlayVoiceAvatarSize, OverlayVoiceControls, OverlayVoiceMember,
    OverlayVoiceNameDisplay, OverlayVoiceSnapshot,
};

#[derive(Clone, Copy)]
pub struct OverlayVoiceDisplay {
    pub names: OverlayVoiceNameDisplay,
    pub avatar_size: OverlayVoiceAvatarSize,
}

const STATUS_ICON_SIZE: f32 = 14.0;
const CONTROL_ICON_SIZE: f32 = 20.0;
const SPEAKING_OUTLINE_WIDTH: f32 = 2.0;
const NEUTRAL_NAME_COLOR: u32 = 0x99aab5;
const WIDGET_WIDTH_REMS: f32 = 15.0;
const WIDGET_RADIUS: f32 = 8.0;
const WIDGET_ELEVATION: i8 = 2;

fn status_icon(icon: IconName, color: Hsla) -> AnyElement {
    icon_slot(
        STATUS_ICON_SIZE,
        Icon::new(icon).weight(Weight::Fill).color(color),
    )
    .into_any_element()
}

fn overlay_voice_member_row(
    member: &OverlayVoiceMember,
    display: OverlayVoiceDisplay,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let show_name = match display.names {
        OverlayVoiceNameDisplay::Always => true,
        OverlayVoiceNameDisplay::Speaking => member.speaking,
        OverlayVoiceNameDisplay::Never => false,
    };
    let theme = cx.theme();
    let text_color = theme.typography.colors.primary;
    let danger = theme.colors.danger;
    let name_color = member
        .name_color
        .as_deref()
        .and_then(mutualzz_ui_core::parse_color)
        .unwrap_or_else(|| gpui::rgb(NEUTRAL_NAME_COLOR).into());

    let mut status: Vec<AnyElement> = Vec::new();
    if member.self_muted && !member.space_muted {
        status.push(status_icon(IconName::MicrophoneSlash, text_color));
    }
    if member.space_muted {
        status.push(status_icon(IconName::MicrophoneSlash, danger));
    }
    if member.self_deafened {
        status.push(headphones_off_icon(STATUS_ICON_SIZE, text_color));
    }
    if member.space_deafened {
        status.push(headphones_off_icon(STATUS_ICON_SIZE, danger));
    }

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .h(px(display.avatar_size.row_height()))
        .px(theme_spacing(1.0))
        .gap(theme_spacing(1.75))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(1.75))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .rounded_full()
                        .when(member.speaking, |ring| {
                            ring.shadow(vec![gpui::BoxShadow {
                                color: theme.colors.success,
                                offset: gpui::point(px(0.0), px(0.0)),
                                blur_radius: px(0.0),
                                spread_radius: px(SPEAKING_OUTLINE_WIDTH),
                                inset: false,
                            }])
                        })
                        .child(user_avatar_undecorated(
                            member.user.as_ref(),
                            rest,
                            display.avatar_size.avatar_size(),
                            member.member_avatar.as_deref(),
                            cx,
                        )),
                )
                .when(show_name, |row| {
                    row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .typography(TypographyLevel::LabelSm)
                            .text_color(name_color)
                            .child(member.name.clone()),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.75))
                .children(status),
        )
        .into_any_element()
}

fn control_icon(icon: IconName, color: Hsla) -> Icon {
    Icon::new(icon)
        .weight(Weight::Fill)
        .size(px(CONTROL_ICON_SIZE))
        .color(color)
}

fn overlay_voice_controls_row(controls: OverlayVoiceControls, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let primary = theme.typography.colors.primary;
    let danger = theme.colors.danger;
    let mute_label = if controls.muted {
        t("chat:voice.controls.unmute")
    } else {
        t("chat:voice.controls.mute")
    };
    let deafen_label = if controls.deafened {
        t("chat:voice.controls.undeafen")
    } else {
        t("chat:voice.controls.deafen")
    };
    let mute_icon = if controls.muted {
        control_icon(
            IconName::MicrophoneSlash,
            if controls.space_muted {
                danger
            } else {
                primary
            },
        )
        .into_any_element()
    } else {
        control_icon(IconName::Microphone, primary).into_any_element()
    };
    let deafen_icon = if controls.deafened {
        headphones_off_icon(
            CONTROL_ICON_SIZE,
            if controls.space_deafened {
                danger
            } else {
                primary
            },
        )
    } else {
        control_icon(IconName::Headphones, primary).into_any_element()
    };

    div()
        .flex()
        .flex_row()
        .justify_center()
        .gap(theme_spacing(0.25))
        .pt(theme_spacing(0.5))
        .child(
            IconButton::with_content(
                "overlay-toggle-mute",
                mute_icon,
                icon_button::default_props(cx),
            )
            .aria_label(SharedString::from(mute_label))
            .on_click(|_event, _window, cx| run_action(OverlayAction::ToggleMute, cx)),
        )
        .child(
            IconButton::with_content(
                "overlay-toggle-deafen",
                deafen_icon,
                icon_button::default_props(cx),
            )
            .aria_label(SharedString::from(deafen_label))
            .on_click(|_event, _window, cx| run_action(OverlayAction::ToggleDeafen, cx)),
        )
        .child(
            IconButton::with_content(
                "overlay-disconnect",
                svg()
                    .path(crate::assets::VOICE_PHONE_HANGUP_ICON)
                    .size(px(CONTROL_ICON_SIZE))
                    .text_color(primary),
                icon_button::default_props(cx),
            )
            .aria_label(SharedString::from(t("chat:voice.connection.disconnect")))
            .on_click(|_event, _window, cx| run_action(OverlayAction::Disconnect, cx)),
        )
        .into_any_element()
}

pub fn overlay_voice_widget(
    voice: &OverlayVoiceSnapshot,
    members: &[&OverlayVoiceMember],
    display: OverlayVoiceDisplay,
    interactive: bool,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let secondary = cx.theme().typography.colors.secondary;
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            elevation: WIDGET_ELEVATION,
            ..paper::default_props()
        },
        cx,
    )
    .when(display.names != OverlayVoiceNameDisplay::Never, |widget| {
        widget.w(rems(WIDGET_WIDTH_REMS))
    })
    .rounded(px(WIDGET_RADIUS))
    .p(theme_spacing(1.0))
    .flex_col()
    .gap(theme_spacing(0.5))
    .children(voice.channel_name.clone().map(|channel_name| {
        div()
            .px(theme_spacing(1.0))
            .typography(TypographyLevel::LabelXs)
            .text_color(secondary)
            .child(channel_name)
    }))
    .children(
        members
            .iter()
            .map(|member| overlay_voice_member_row(member, display, rest, cx)),
    )
    .when(interactive, |widget| {
        widget.child(overlay_voice_controls_row(voice.controls, cx))
    })
    .into_any_element()
}
