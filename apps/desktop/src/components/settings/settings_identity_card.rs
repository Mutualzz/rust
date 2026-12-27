use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, div, linear_color_stop, linear_gradient, prelude::*, px,
};
use mutualzz_ui::{ActiveTheme, KeyTarget, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::settings::SettingsAction;

const GAP: f32 = 3.0;
const PADDING: f32 = 3.0;
const RADIUS: f32 = 10.0;
const GRADIENT_ANGLE: f32 = 120.0;
const GRADIENT_ALPHA: f32 = 0.35;
const GRADIENT_END: f32 = 0.75;
const PLAIN_ALPHA: f32 = 0.05;
const HOVER_ALPHA: f32 = 0.06;
const HOVER_GROUP: &str = "settings-identity";

pub struct SettingsIdentityCardProps {
    pub icon: AnyElement,
    pub title: AnyElement,
    pub subtitle: Option<AnyElement>,
    pub accent_color: Option<Hsla>,
    pub on_click: Option<SettingsAction>,
}

fn truncated() -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
}

pub fn settings_identity_card(props: SettingsIdentityCardProps, cx: &App) -> AnyElement {
    let SettingsIdentityCardProps {
        icon,
        title,
        subtitle,
        accent_color,
        on_click,
    } = props;
    let primary_text = cx.theme().typography.colors.primary;
    let muted = cx.theme().typography.colors.muted;
    let card = div()
        .id("settings-identity")
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(GAP))
        .w_full()
        .min_w_0()
        .p(theme_spacing(PADDING))
        .rounded(px(RADIUS))
        .when(accent_color.is_some() && on_click.is_some(), |card| {
            card.group(HOVER_GROUP).child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS))
                    .group_hover(HOVER_GROUP, move |overlay| {
                        overlay.bg(primary_text.opacity(HOVER_ALPHA))
                    }),
            )
        })
        .map(|card| match accent_color {
            Some(accent) => card.bg(linear_gradient(
                GRADIENT_ANGLE,
                linear_color_stop(accent.opacity(GRADIENT_ALPHA), 0.0),
                linear_color_stop(accent.opacity(0.0), GRADIENT_END),
            )),
            None => card.bg(primary_text.opacity(PLAIN_ALPHA)),
        })
        .child(icon)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    truncated()
                        .typography(TypographyLevel::BodyMd)
                        .name_clip_room(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .children(subtitle.map(|subtitle| {
                    truncated()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(subtitle)
                })),
        );
    let Some(on_click) = on_click else {
        return card.into_any_element();
    };
    let key_click = on_click.clone();
    card.cursor_pointer()
        .user_select_none()
        .when(accent_color.is_none(), |card| {
            card.hover(move |style| style.bg(primary_text.opacity(HOVER_ALPHA)))
        })
        .child(
            KeyTarget::new("settings-identity-key")
                .radius(px(RADIUS))
                .on_click(move |_event, window, cx| key_click(window, cx)),
        )
        .on_click(move |_event, window, cx| on_click(window, cx))
        .into_any_element()
}
