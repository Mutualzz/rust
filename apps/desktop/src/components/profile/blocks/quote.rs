use gpui::{AnyElement, App, Hsla, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{darken, dynamic_elevation, parse_css_color};

use super::{BlockContext, BlockFrame, element_key, profile_markdown};
use crate::components::paper;

const QUOTE_BACKDROP_BLUR: f32 = 10.0;
const ELEVATION: i8 = 1;
const ELEVATION_EMBOSSED: i8 = 5;
const VARIANT_DARKEN: f32 = 0.25;
const ICON_SIZE: f32 = 20.0;
const ATTRIBUTION_OPACITY: f32 = 0.7;

struct QuoteColors {
    background: Hsla,
    border: Hsla,
    accent: Hsla,
}

fn quote_colors(variant: &str, cx: &App) -> QuoteColors {
    let theme = cx.theme();
    let elevation = paper::embossed(ELEVATION_EMBOSSED, ELEVATION);
    match variant {
        "accent" => QuoteColors {
            background: darken(theme.colors.primary, VARIANT_DARKEN),
            border: theme.colors.primary,
            accent: theme.typography.colors.accent,
        },
        "warning" => QuoteColors {
            background: dynamic_elevation(darken(theme.colors.warning, VARIANT_DARKEN), elevation),
            border: theme.colors.warning,
            accent: theme.typography.colors.secondary,
        },
        _ => QuoteColors {
            background: dynamic_elevation(theme.colors.surface.solid(), elevation),
            border: theme.colors.neutral,
            accent: theme.typography.colors.primary,
        },
    }
}

pub struct QuoteContent<'a> {
    pub content: &'a str,
    pub variant: Option<&'a str>,
    pub attribution: Option<&'a str>,
    pub background_color: Option<&'a str>,
}

pub fn quote_block(
    quote: QuoteContent,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = quote_colors(quote.variant.unwrap_or("default"), cx);
    let background = quote
        .background_color
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(parse_css_color)
        .unwrap_or(colors.background);
    let scale = frame.scale;
    let markdown = profile_markdown(
        quote.content,
        &element_key(context, "quote"),
        scale.font_md(),
        frame.text_effect,
        context,
        window,
        cx,
    );
    frame
        .align(div())
        .id(element_key(context, "quote-scroll"))
        .flex()
        .flex_col()
        .gap(scale.spacing(1.0))
        .size_full()
        .p(frame.padding_or(1.5))
        .rounded(frame.radius())
        .when(!frame.glass, |quote| {
            quote
                .bg(background)
                .backdrop_blur(scale.px(QUOTE_BACKDROP_BLUR))
        })
        .when(!frame.hide_outline, |quote| quote.border_1())
        .border_color(colors.border)
        .overflow_y_scroll()
        .child(
            Icon::new(IconName::Quotes)
                .weight(Weight::Fill)
                .size(scale.px(ICON_SIZE))
                .text_color(colors.accent),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .text_size(scale.font_md())
                .child(markdown),
        )
        .children(
            quote
                .attribution
                .filter(|text| !text.is_empty())
                .map(|attribution| {
                    div()
                        .text_size(scale.font_xs())
                        .opacity(ATTRIBUTION_OPACITY)
                        .italic()
                        .child(format!("\u{2014} {attribution}"))
                }),
        )
        .into_any_element()
}
