use gpui::{App, Div, ExternalPaths, FontWeight, div, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

const DROP_OVERLAY_RADIUS: f32 = 6.0;
const DROP_OVERLAY_BORDER: f32 = 2.0;
const DROP_OVERLAY_ALPHA: f32 = 0xcc as f32 / 255.0;

pub fn file_drop_overlay(group: &'static str, cx: &App) -> Div {
    let theme = cx.theme();
    let accent = theme.typography.colors.accent;
    let mut overlay_background = theme.colors.background.solid();
    overlay_background.a *= DROP_OVERLAY_ALPHA;
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(DROP_OVERLAY_RADIUS))
        .border(px(DROP_OVERLAY_BORDER))
        .border_dashed()
        .border_color(accent)
        .bg(overlay_background)
        .invisible()
        .group_drag_over::<ExternalPaths>(group, |style| style.visible())
        .child(
            div()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(accent)
                .child(t("chat:composer.dropFiles")),
        )
}
