use chrono::{DateTime, Local};
use gpui::{AnyElement, App, div, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

const LINE_HEIGHT: f32 = 1.0;
const LINE_ALPHA: u8 = 35;
const LABEL_OPACITY: f32 = 0.85;

fn label_for(at: DateTime<Local>) -> String {
    let day = at.date_naive();
    let today = Local::now().date_naive();
    if day == today {
        return t("chat:dateSeparator.today");
    }
    if today.pred_opt() == Some(day) {
        return t("chat:dateSeparator.yesterday");
    }
    mutualzz_client::date_format::format_naive_date("MMMM D, YYYY", day)
}

pub fn bridge_date_separator(at: DateTime<Local>, cx: &App) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let line_color = with_alpha(text_colors.muted, LINE_ALPHA);
    let line = || div().flex_1().min_w_0().h(px(LINE_HEIGHT)).bg(line_color);
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(theme_spacing(1.5))
        .px(theme_spacing(2.0))
        .my(theme_spacing(1.0))
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .child(line())
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .opacity(LABEL_OPACITY)
                .typography(TypographyLevel::BodySm)
                .text_color(text_colors.accent)
                .child(label_for(at)),
        )
        .child(line())
        .into_any_element()
}
