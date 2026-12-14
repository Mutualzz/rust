use gpui::{AnyElement, App, Hsla, div, prelude::*, px, rems};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, icon_slot};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar_undecorated;
use crate::components::voice::headphones_off_icon;
use crate::overlay::types::{OverlayVoiceAvatarSize, OverlayVoiceMember, OverlayVoiceNameDisplay};

#[derive(Clone, Copy)]
pub struct OverlayVoiceDisplay {
    pub names: OverlayVoiceNameDisplay,
    pub avatar_size: OverlayVoiceAvatarSize,
}

const STATUS_ICON_SIZE: f32 = 14.0;
const SPEAKING_OUTLINE_WIDTH: f32 = 2.0;
const NEUTRAL_NAME_COLOR: u32 = 0x99aab5;
const WIDGET_WIDTH_REMS: f32 = 15.0;
const WIDGET_RADIUS: f32 = 8.0;
const WIDGET_ELEVATION: i8 = 2;
const NAME_PILL_ALPHA_PERCENT: u8 = 70;
const NAME_PILL_MAX_WIDTH_REMS: f32 = 12.0;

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
    floating: bool,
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

    let has_status = !status.is_empty();
    let avatar = div()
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
        ));
    let name = show_name.then(|| {
        div()
            .min_w_0()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .typography(TypographyLevel::LabelSm)
            .text_color(name_color)
            .when(floating, |name| name.max_w(rems(NAME_PILL_MAX_WIDTH_REMS)))
            .when(!floating, |name| name.flex_1())
            .child(member.name.clone())
    });

    if floating {
        let pill_background = with_alpha(theme.colors.background.solid(), NAME_PILL_ALPHA_PERCENT);
        return div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(display.avatar_size.row_height()))
            .gap(theme_spacing(1.75))
            .child(avatar)
            .when(show_name || has_status, |row| {
                row.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .min_w_0()
                        .gap(theme_spacing(1.75))
                        .px(theme_spacing(1.0))
                        .py(theme_spacing(0.25))
                        .rounded_full()
                        .bg(pill_background)
                        .children(name)
                        .children(status),
                )
            })
            .into_any_element();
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
                .child(avatar)
                .children(name),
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

pub fn overlay_voice_widget(
    members: &[&OverlayVoiceMember],
    display: OverlayVoiceDisplay,
    interactive: bool,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    if !interactive {
        return div()
            .flex()
            .flex_col()
            .gap(theme_spacing(0.5))
            .children(
                members
                    .iter()
                    .map(|member| overlay_voice_member_row(member, display, true, rest, cx)),
            )
            .into_any_element();
    }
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
    .children(
        members
            .iter()
            .map(|member| overlay_voice_member_row(member, display, false, rest, cx)),
    )
    .into_any_element()
}
