pub mod incident_card;
pub mod status_monitor_row;
pub mod status_page;
pub mod uptime_bars;

use gpui::{App, Div, FontWeight, Hsla, SharedString, div, prelude::*, px};
use mutualzz_client::status::{StatusMaintenance, StatusTone, format_window_time};
use mutualzz_i18n::t_args;
use mutualzz_ui::{ActiveTheme, StyledTypography, Surface};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::settings::settings_card::{CARD_RADIUS, settings_card};

const ACCENT_WIDTH: f32 = 4.0;
const OUTLINE_WIDTH: f32 = 1.0;
const SECTION_LABEL_LETTER_SPACING: f32 = 0.04;

pub fn tone_color(tone: StatusTone, cx: &App) -> Hsla {
    let theme = cx.theme();
    match tone {
        StatusTone::Success => theme.colors.success,
        StatusTone::Warning => theme.colors.warning,
        StatusTone::Danger => theme.colors.danger,
        StatusTone::Info => theme.colors.info,
        StatusTone::Muted => theme.typography.colors.muted,
    }
}

pub fn status_card(cx: &App) -> Surface {
    settings_card(cx)
}

pub fn accent_card(color: Hsla, cx: &App) -> Surface {
    settings_card(cx)
        .relative()
        .border_l_0()
        .pl(theme_spacing(4.0) + px(ACCENT_WIDTH))
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(-OUTLINE_WIDTH))
                .bottom(px(-OUTLINE_WIDTH))
                .right(px(-OUTLINE_WIDTH))
                .rounded(px(CARD_RADIUS))
                .border_l(px(ACCENT_WIDTH))
                .border_color(color),
        )
}

pub fn section_label(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .typography(TypographyLevel::BodySm)
        .font_weight(FontWeight::BOLD)
        .text_color(cx.theme().typography.colors.muted)
        .letter_spacing(gpui::LetterSpacing::Em(SECTION_LABEL_LETTER_SPACING))
        .child(text.into().to_uppercase())
}

pub fn with_reason(text: String, reason: Option<&str>) -> String {
    match reason.filter(|reason| !reason.is_empty()) {
        Some(reason) => format!("{text} · {reason}"),
        None => text,
    }
}

pub fn maintenance_window_text(window: &StatusMaintenance, cx: &App) -> Div {
    let text = t_args(
        "common:statusPage.window",
        &[
            ("start", &format_window_time(window.starts_at)),
            ("end", &format_window_time(window.ends_at)),
        ],
    );
    div()
        .typography(TypographyLevel::BodySm)
        .text_color(cx.theme().typography.colors.muted)
        .child(with_reason(text, window.reason.as_deref()))
}
