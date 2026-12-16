use gpui::{AnyElement, App, Div, ObjectFit, Pixels, div, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::presence::small_activity_line;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::presence::activity_icon::activity_icon;
use crate::components::presence::{ActivitySummary, CustomStatus, StatusEmoji};

const STATUS_FONT_SIZE: f32 = 12.0;
const ACTIVITY_ICON_SIZE: f32 = 16.0;
const EMOJI_SIZE: f32 = 20.0;
const EXTRA_COUNT_OPACITY: f32 = 0.85;
const LYRIC_ICON_SIZE: f32 = 14.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct SmallActivityOptions {
    pub vertical: bool,
    pub hide_custom_status: bool,
    pub show_status: bool,
    pub custom_only: bool,
}

fn status_label(status: &str) -> Option<String> {
    match status {
        "online" => Some(t("common:status.online")),
        "idle" => Some(t("common:status.idle")),
        "dnd" => Some(t("common:status.dnd")),
        _ => None,
    }
}

fn row(vertical: bool) -> Div {
    let container = div()
        .flex()
        .items_center()
        .gap(theme_spacing(0.75))
        .min_w_0()
        .w_full();
    if vertical {
        container.flex_col()
    } else {
        container.flex_row()
    }
}

fn ellipsis_text(text: String, cx: &App) -> Div {
    div()
        .typography(TypographyLevel::LabelXs)
        .text_color(cx.theme().typography.colors.accent)
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .min_w_0()
        .flex_1()
        .child(text)
}

fn extra_count(count: usize, cx: &App) -> Option<Div> {
    (count > 0).then(|| {
        div()
            .typography(TypographyLevel::LabelXs)
            .text_color(cx.theme().typography.colors.accent)
            .line_height(gpui::relative(1.0))
            .flex_none()
            .opacity(EXTRA_COUNT_OPACITY)
            .child(format!("+{count}"))
    })
}

pub struct StatusDisplayStyle {
    pub font_size: Pixels,
    pub emoji_size: Pixels,
    pub gap: Pixels,
    pub text_color: gpui::Hsla,
}

pub fn custom_status_display(
    custom: &CustomStatus,
    font_size: f32,
    cx: &App,
) -> Option<AnyElement> {
    custom_status_display_styled(
        custom,
        StatusDisplayStyle {
            font_size: px(font_size),
            emoji_size: px(EMOJI_SIZE),
            gap: theme_spacing(0.75),
            text_color: cx.theme().typography.colors.accent,
        },
    )
}

pub fn custom_status_display_styled(
    custom: &CustomStatus,
    style: StatusDisplayStyle,
) -> Option<AnyElement> {
    let label = (!custom.text.is_empty()).then(|| {
        div()
            .text_size(style.font_size)
            .text_color(style.text_color)
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .child(custom.text.clone())
    });
    let emoji = custom.emoji.as_ref().map(|emoji| match emoji {
        StatusEmoji::Image(url) => img(url.clone())
            .flex_none()
            .size(style.emoji_size)
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        StatusEmoji::Text(text) => div()
            .flex_none()
            .text_size(style.emoji_size)
            .line_height(gpui::relative(1.0))
            .child(text.clone())
            .into_any_element(),
    });
    match (emoji, label) {
        (None, None) => None,
        (None, Some(label)) => Some(label.into_any_element()),
        (Some(emoji), label) => Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(style.gap)
                .min_w_0()
                .child(emoji)
                .children(label)
                .into_any_element(),
        ),
    }
}

pub fn small_activity_status(
    summary: Option<&ActivitySummary>,
    options: SmallActivityOptions,
    rest: &RestClient,
    cx: &App,
) -> Option<AnyElement> {
    let summary = summary?;
    if let Some(line) = summary
        .lyric_line
        .clone()
        .filter(|_| !options.hide_custom_status && !options.custom_only)
    {
        let accent = cx.theme().typography.colors.accent;
        return Some(
            row(false)
                .child(
                    gpui_phosphor::Icon::new(gpui_phosphor::IconName::MusicNotes)
                        .weight(gpui_phosphor::Weight::Fill)
                        .size(px(LYRIC_ICON_SIZE))
                        .color(accent),
                )
                .child(ellipsis_text(line, cx))
                .into_any_element(),
        );
    }
    let custom = summary
        .custom
        .as_ref()
        .filter(|_| !options.hide_custom_status);
    if options.custom_only {
        return custom.and_then(|custom| custom_status_display(custom, STATUS_FONT_SIZE, cx));
    }
    if let Some(custom) = custom {
        let display = custom_status_display(custom, STATUS_FONT_SIZE, cx)?;
        return Some(
            row(options.vertical)
                .child(div().flex().min_w_0().child(display))
                .when(!options.vertical, |container| {
                    container.children(extra_count(summary.activities.len(), cx))
                })
                .into_any_element(),
        );
    }
    let Some(activity) = summary.activities.first() else {
        if summary.custom.is_some() || !options.show_status {
            return None;
        }
        let label = status_label(&summary.status)?;
        return Some(
            div()
                .text_size(px(STATUS_FONT_SIZE))
                .text_color(cx.theme().typography.colors.accent)
                .child(label)
                .into_any_element(),
        );
    };
    let accent = cx.theme().typography.colors.accent;
    Some(
        row(options.vertical)
            .child(activity_icon(
                activity,
                ACTIVITY_ICON_SIZE,
                accent,
                rest,
                cx,
            ))
            .child(ellipsis_text(small_activity_line(activity), cx))
            .children(extra_count(summary.activities.len().saturating_sub(1), cx))
            .into_any_element(),
    )
}
