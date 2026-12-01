use gpui::{App, Div, div, prelude::*};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

const URL_PREFIX: &str = "/invite/";

pub fn vanity_url_prefix(cx: &App) -> Div {
    div()
        .typography(TypographyLevel::BodySm)
        .text_color(cx.theme().typography.colors.muted)
        .whitespace_nowrap()
        .child(URL_PREFIX)
}
