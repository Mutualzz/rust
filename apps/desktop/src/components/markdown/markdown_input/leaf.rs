use std::ops::Range;
use std::time::Instant;

use gpui::{App, FontWeight, Hsla, SharedString, point, px};
use mutualzz_client::markdown::InputLeaf;
use mutualzz_client::markdown::highlight::{CodeColor, CodeThemeType};
use mutualzz_ui::{
    ActiveTheme, InlineBox, InputDecoration, InputTextStyle, PaperProps, TextLayer,
    resolve_paper_styles,
};
use mutualzz_ui_core::{ThemeKind, hex, theme_spacing};

use crate::components::markdown::text_effect::{EffectPaint, TextEffectKind};
use crate::components::paper;
use crate::fonts::monospace_font;

const INLINE_PAPER_ELEVATION: i8 = 5;
const CODE_PADDING_X: f32 = 1.25;
const SPOILER_PADDING_X: f32 = 0.25;

pub fn code_theme_type(cx: &App) -> CodeThemeType {
    if cx.theme().kind == ThemeKind::Dark {
        CodeThemeType::Dark
    } else {
        CodeThemeType::Light
    }
}

fn code_color(color: CodeColor) -> Hsla {
    gpui::Rgba {
        r: f32::from(color.red) / 255.0,
        g: f32::from(color.green) / 255.0,
        b: f32::from(color.blue) / 255.0,
        a: f32::from(color.alpha) / 255.0,
    }
    .into()
}

fn inline_paper(padding_x: f32, cx: &App) -> InlineBox {
    let styles = resolve_paper_styles(
        cx.theme(),
        &PaperProps {
            elevation: INLINE_PAPER_ELEVATION,
            ..paper::default_props()
        },
    );
    InlineBox {
        padding_x: theme_spacing(padding_x),
        background: styles.background,
        border: styles.border_color,
        radius: px(0.0),
    }
}

fn monospace(enabled: bool) -> Option<SharedString> {
    enabled.then(monospace_font)
}

fn weight(bold: bool) -> Option<FontWeight> {
    bold.then_some(FontWeight::BOLD)
}

fn effect_paint(effect: &str, hovered_since: Option<Instant>, cx: &App) -> Option<EffectPaint> {
    let theme = cx.theme();
    Some(EffectPaint {
        kind: TextEffectKind::from_name(effect)?,
        effect_color: theme.colors.primary,
        base_text_color: theme.typography.colors.primary,
        reduced_motion: mutualzz_ui::reduced_motion(),
        hovered_since,
    })
}

pub fn leaf_style(leaf: &InputLeaf, cx: &App) -> InputTextStyle {
    let secondary = cx.theme().typography.colors.secondary;
    let muted = cx.theme().typography.colors.muted;
    let text_color = leaf
        .color
        .as_deref()
        .map(hex)
        .or_else(|| leaf.small.then_some(muted));
    if leaf.is_marker {
        return InputTextStyle {
            font_weight: Some(FontWeight::NORMAL),
            font_family: monospace(leaf.code_block),
            color: Some(secondary),
            ..InputTextStyle::default()
        };
    }
    if leaf.code {
        return InputTextStyle {
            font_weight: weight(leaf.bold),
            italic: leaf.italic,
            underline: leaf.underline,
            strikethrough: leaf.strikethrough,
            font_family: monospace(true),
            color: text_color,
            inline_box: Some(inline_paper(CODE_PADDING_X, cx)),
            ..InputTextStyle::default()
        };
    }
    if leaf.spoiler {
        return InputTextStyle {
            font_weight: weight(leaf.bold),
            italic: leaf.italic,
            underline: leaf.underline,
            strikethrough: leaf.strikethrough,
            color: Some(secondary),
            inline_box: Some(inline_paper(SPOILER_PADDING_X, cx)),
            ..InputTextStyle::default()
        };
    }
    let layers = leaf
        .effect
        .as_deref()
        .and_then(|effect| effect_paint(effect, None, cx))
        .map(|paint| match paint.kind {
            TextEffectKind::Outline => paint
                .outline_layers()
                .into_iter()
                .map(|(offset_x, offset_y, color)| TextLayer {
                    offset: point(px(offset_x), px(offset_y)),
                    color,
                    blur: px(0.0),
                })
                .collect(),
            _ => paint
                .text_shadows()
                .into_iter()
                .rev()
                .map(|shadow| TextLayer {
                    offset: point(shadow.offset_x, shadow.offset_y),
                    color: shadow.color,
                    blur: shadow.blur,
                })
                .collect(),
        })
        .unwrap_or_default();
    InputTextStyle {
        font_weight: weight(leaf.bold),
        italic: leaf.italic,
        underline: leaf.underline,
        strikethrough: leaf.strikethrough,
        font_family: monospace(leaf.code_block),
        color: leaf.code_color.map(code_color).or(text_color),
        layers,
        ..InputTextStyle::default()
    }
}

pub fn leaf_decorations(
    text: &str,
    range: Range<usize>,
    leaf: &InputLeaf,
    hovered_since: Option<Instant>,
    cx: &App,
) -> Vec<InputDecoration> {
    let style = leaf_style(leaf, cx);
    let paint = leaf
        .effect
        .as_deref()
        .and_then(|effect| effect_paint(effect, hovered_since, cx))
        .filter(|paint| {
            matches!(
                paint.kind,
                TextEffectKind::Rainbow | TextEffectKind::Shimmer
            )
        });
    let (Some(paint), Some(effect_range), false) =
        (paint, leaf.effect_range.clone(), leaf.is_marker)
    else {
        return vec![(range, style)];
    };
    let animated = paint.needs_frames();
    let total = text[effect_range.clone()].chars().count().max(1) as f32;
    let first = text[effect_range.start..range.start].chars().count();
    text[range.clone()]
        .char_indices()
        .enumerate()
        .map(|(position, (byte_index, character))| {
            let fraction = (first + position) as f32 / total + 0.5 / total;
            let start = range.start + byte_index;
            (
                start..start + character.len_utf8(),
                InputTextStyle {
                    color: paint.character_color(fraction).or(style.color),
                    animated,
                    ..style.clone()
                },
            )
        })
        .collect()
}
