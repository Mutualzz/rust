use std::time::Instant;

use gpui::{AnyElement, App, Div, HighlightStyle, Hsla, StyledText, Window, prelude::*};
use mutualzz_protocol::DisplayNameStyle;
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{GradientFill, parse_css_color, parse_linear_gradient};

use crate::components::markdown::text_effect::{EffectPaint, TextEffectKind};

pub enum NameFill {
    Solid(Hsla),
    Gradient(GradientFill),
}

pub fn resolve_name_fill(style: Option<&DisplayNameStyle>) -> Option<NameFill> {
    let color = style?.color.as_deref()?.trim();
    if let Some(gradient) = parse_linear_gradient(color) {
        return Some(NameFill::Gradient(gradient));
    }
    parse_css_color(color).map(NameFill::Solid)
}

pub fn gradient_text(text: &str, fill: &GradientFill) -> StyledText {
    let total = text.chars().count().max(1) as f32;
    let highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = text
        .char_indices()
        .enumerate()
        .filter_map(|(position, (byte_index, character))| {
            let fraction = position as f32 / total + 0.5 / total;
            fill.sample(fraction).map(|color| {
                (
                    byte_index..byte_index + character.len_utf8(),
                    HighlightStyle {
                        color: Some(color),
                        ..HighlightStyle::default()
                    },
                )
            })
        })
        .collect();
    StyledText::new(text.to_owned()).with_highlights(highlights)
}

pub fn profile_display_name(
    text: &str,
    style: Option<&DisplayNameStyle>,
    animating_since: Option<Instant>,
    fallback_color: Option<Hsla>,
    styled: impl Fn() -> Div,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let fill = resolve_name_fill(style);
    let effect = style
        .and_then(|style| style.effect.as_deref())
        .and_then(TextEffectKind::from_name);
    let Some(kind) = effect else {
        return match fill {
            Some(NameFill::Gradient(gradient)) => styled()
                .child(gradient_text(text, &gradient))
                .into_any_element(),
            Some(NameFill::Solid(color)) => styled()
                .text_color(color)
                .child(text.to_owned())
                .into_any_element(),
            None => styled().child(text.to_owned()).into_any_element(),
        };
    };
    let solid = match &fill {
        Some(NameFill::Solid(color)) => Some(*color),
        Some(NameFill::Gradient(gradient)) => gradient.first_color(),
        None => None,
    };
    let effect_color = style
        .and_then(|style| style.effect_color.as_deref())
        .and_then(parse_css_color)
        .or(match fill {
            Some(NameFill::Solid(color)) => Some(color),
            _ => None,
        })
        .unwrap_or(theme.colors.primary);
    let base_text_color = solid
        .or(fallback_color)
        .unwrap_or(theme.typography.colors.primary);
    let paint = EffectPaint {
        kind,
        effect_color,
        base_text_color,
        reduced_motion: mutualzz_ui::reduced_motion(),
        hovered_since: animating_since,
    };
    if paint.needs_frames() {
        window.request_animation_frame();
    }
    let total = text.chars().count();
    let colored = move || match solid {
        Some(color) if !kind.is_animated() => styled().text_color(color),
        _ => styled(),
    };
    paint.paint_piece(colored, text, 0, total)
}
