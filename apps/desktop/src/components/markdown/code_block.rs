use mutualzz_i18n::t;
use std::time::Duration;

use gpui::{
    AnyElement, App, ClipboardItem, FontWeight, HighlightStyle, Hsla, SharedString, StyledText,
    Window, div, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::markdown::highlight::{CodeThemeType, CodeToken, highlight_code};
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography, Tooltip};
use mutualzz_ui_core::{
    Size, SizeValue, ThemeKind, TypographyLevel, darken, theme_spacing, with_alpha,
};

use crate::components::icon_button;
use crate::fonts::monospace_font;

const COPIED_RESET: Duration = Duration::from_millis(1500);
const MARGIN_EM: f32 = 0.4;
const RADIUS: f32 = 6.0;
const BORDER_ALPHA: u8 = 35;
const HEADER_BORDER_ALPHA: u8 = 20;
const DARK_DARKEN_RATIO: f32 = 0.08;
const HEADER_GAP: f32 = 2.0;
const HEADER_PADDING_Y: f32 = 0.5;
const HEADER_PADDING_RIGHT: f32 = 1.0;
const HEADER_PADDING_LEFT: f32 = 2.5;
const CODE_PADDING_Y_EM: f32 = 0.6;
const CODE_PADDING_X_EM: f32 = 0.75;
const CODE_FONT_SCALE: f32 = 0.875;
const CODE_LINE_HEIGHT: f32 = 1.45;

pub fn code_block(
    key: &str,
    language: Option<&str>,
    code: &str,
    font_size: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let is_dark = theme.kind == ThemeKind::Dark;
    let colors = theme.colors;
    let text_colors = theme.typography.colors;
    let surface = colors.surface.solid();
    let background = if theme.kind == ThemeKind::Dark {
        darken(surface, DARK_DARKEN_RATIO)
    } else {
        surface
    };
    let id = SharedString::from(format!("code-block-{key}-{}", code.len()));
    let copied_state = window.use_keyed_state(id.clone(), cx, |_window, _cx| false);
    let copied = *copied_state.read(cx);
    let code_size = font_size * CODE_FONT_SCALE;
    let code_text = code.to_owned();
    let theme_type = if is_dark {
        CodeThemeType::Dark
    } else {
        CodeThemeType::Light
    };
    let highlighted = highlight_code(code, language, theme_type);

    div()
        .flex()
        .flex_col()
        .w_full()
        .my(px(font_size * MARGIN_EM))
        .rounded(px(RADIUS))
        .overflow_hidden()
        .border_1()
        .border_color(with_alpha(colors.neutral, BORDER_ALPHA))
        .bg(background)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(theme_spacing(HEADER_GAP))
                .pt(theme_spacing(HEADER_PADDING_Y))
                .pb(theme_spacing(HEADER_PADDING_Y))
                .pr(theme_spacing(HEADER_PADDING_RIGHT))
                .pl(theme_spacing(HEADER_PADDING_LEFT))
                .border_b_1()
                .border_color(with_alpha(colors.neutral, HEADER_BORDER_ALPHA))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(text_colors.muted)
                        .font_family(monospace_font())
                        .child(language.map(str::to_lowercase).unwrap_or_default()),
                )
                .child(
                    Tooltip::new(
                        SharedString::from(format!("{id}-tooltip")),
                        crate::components::tooltip::props(&if copied {
                            t("chat:codeBlock.copied")
                        } else {
                            t("chat:codeBlock.copy")
                        }),
                    )
                    .child(
                        IconButton::new(
                            SharedString::from(format!("{id}-copy")),
                            if copied {
                                Icon::new(IconName::Check).weight(Weight::Bold)
                            } else {
                                Icon::new(IconName::Copy)
                            },
                            IconButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                ..icon_button::default_props(cx)
                            },
                        )
                        .aria_label(t(if copied {
                            "chat:codeBlock.copied"
                        } else {
                            "chat:codeBlock.copy"
                        }))
                        .on_click(move |_event, _window, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(code_text.clone()));
                            copied_state.update(cx, |copied, cx| {
                                *copied = true;
                                cx.notify();
                            });
                            let reset_state = copied_state.clone();
                            cx.spawn(async move |cx| {
                                cx.background_executor().timer(COPIED_RESET).await;
                                reset_state.update(cx, |copied, cx| {
                                    *copied = false;
                                    cx.notify();
                                });
                            })
                            .detach();
                        }),
                    ),
                ),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id}-code")))
                .overflow_x_scroll()
                .py(px(font_size * CODE_PADDING_Y_EM))
                .px(px(font_size * CODE_PADDING_X_EM))
                .font_family(monospace_font())
                .font_weight(FontWeight::NORMAL)
                .text_size(px(code_size))
                .line_height(relative(CODE_LINE_HEIGHT))
                .text_color(text_colors.primary)
                .children(code_lines(code, highlighted.as_deref())),
        )
        .into_any_element()
}

fn code_lines(code: &str, highlighted: Option<&Vec<Vec<CodeToken>>>) -> Vec<AnyElement> {
    let Some(lines) = highlighted else {
        return code
            .split('\n')
            .map(|line| {
                div()
                    .whitespace_nowrap()
                    .child(if line.is_empty() {
                        " ".to_owned()
                    } else {
                        line.to_owned()
                    })
                    .into_any_element()
            })
            .collect();
    };
    lines
        .iter()
        .map(|tokens| {
            if tokens.is_empty() {
                return div().whitespace_nowrap().child(" ").into_any_element();
            }
            let mut text = String::new();
            let mut highlights = Vec::new();
            for token in tokens {
                let start = text.len();
                text.push_str(&token.content);
                let color: Hsla = gpui::Rgba {
                    r: f32::from(token.color.red) / 255.0,
                    g: f32::from(token.color.green) / 255.0,
                    b: f32::from(token.color.blue) / 255.0,
                    a: f32::from(token.color.alpha) / 255.0,
                }
                .into();
                highlights.push((
                    start..text.len(),
                    HighlightStyle {
                        color: Some(color),
                        ..HighlightStyle::default()
                    },
                ));
            }
            div()
                .whitespace_nowrap()
                .child(StyledText::new(text).with_highlights(highlights))
                .into_any_element()
        })
        .collect()
}
