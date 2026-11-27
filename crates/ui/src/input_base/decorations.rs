use std::ops::Range;

use gpui::{
    FontStyle, FontWeight, Hsla, Pixels, Point, SharedString, StrikethroughStyle, TextRun,
    UnderlineStyle, px,
};

const DECORATION_THICKNESS: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InlineBox {
    pub padding_x: Pixels,
    pub background: Option<Hsla>,
    pub border: Option<Hsla>,
    pub radius: Pixels,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLayer {
    pub offset: Point<Pixels>,
    pub color: Hsla,
    pub blur: Pixels,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputTextStyle {
    pub font_weight: Option<FontWeight>,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub font_family: Option<SharedString>,
    pub color: Option<Hsla>,
    pub background: Option<Hsla>,
    pub inline_box: Option<InlineBox>,
    pub layers: Vec<TextLayer>,
    pub animated: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InputLineStyle {
    pub font_size: Option<Pixels>,
    pub line_height: Option<Pixels>,
    pub padding_left: Pixels,
    pub padding_right: Pixels,
    pub padding_top: Pixels,
    pub padding_bottom: Pixels,
    pub border_left: Pixels,
    pub border_right: Pixels,
    pub border_top: Pixels,
    pub border_bottom: Pixels,
    pub border_color: Option<Hsla>,
    pub background: Option<Hsla>,
    pub radius_top: Pixels,
    pub radius_bottom: Pixels,
}

impl InputLineStyle {
    pub fn inset_left(&self) -> Pixels {
        self.border_left + self.padding_left
    }

    pub fn inset_right(&self) -> Pixels {
        self.border_right + self.padding_right
    }

    pub fn inset_top(&self) -> Pixels {
        self.border_top + self.padding_top
    }

    pub fn inset_bottom(&self) -> Pixels {
        self.border_bottom + self.padding_bottom
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputTextMetrics {
    pub font_size: Pixels,
    pub line_height: Pixels,
}

pub type InputDecoration = (Range<usize>, InputTextStyle);

fn styled_run(
    base: &TextRun,
    len: usize,
    style: Option<&InputTextStyle>,
    boxes_painted: bool,
) -> TextRun {
    let Some(style) = style else {
        return TextRun {
            len,
            ..base.clone()
        };
    };
    let mut font = base.font.clone();
    if let Some(weight) = style.font_weight {
        font.weight = weight;
    }
    if style.italic {
        font.style = FontStyle::Italic;
    }
    if let Some(family) = style.font_family.clone() {
        font.family = family;
    }
    let color = style.color.unwrap_or(base.color);
    let box_fill = if boxes_painted {
        None
    } else {
        style
            .inline_box
            .and_then(|inline_box| inline_box.background)
    };
    TextRun {
        len,
        font,
        color,
        background_color: style.background.or(box_fill).or(base.background_color),
        underline: style
            .underline
            .then_some(UnderlineStyle {
                color: Some(color),
                thickness: px(DECORATION_THICKNESS),
                wavy: false,
            })
            .or(base.underline),
        strikethrough: style
            .strikethrough
            .then_some(StrikethroughStyle {
                color: Some(color),
                thickness: px(DECORATION_THICKNESS),
            })
            .or(base.strikethrough),
        letter_spacing: base.letter_spacing,
    }
}

pub(crate) fn styled_runs(
    base: &TextRun,
    total: usize,
    decorations: &[InputDecoration],
    boxes_painted: bool,
) -> Vec<TextRun> {
    if decorations.is_empty() {
        return vec![TextRun {
            len: total,
            ..base.clone()
        }];
    }
    let mut boundaries = vec![0, total];
    for (range, _style) in decorations {
        boundaries.push(range.start.min(total));
        boundaries.push(range.end.min(total));
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    boundaries
        .windows(2)
        .filter(|pair| pair[1] > pair[0])
        .map(|pair| {
            let style = decorations
                .iter()
                .rev()
                .find(|(range, _style)| range.start <= pair[0] && pair[1] <= range.end)
                .map(|(_range, style)| style);
            styled_run(base, pair[1] - pair[0], style, boxes_painted)
        })
        .collect()
}

pub(crate) fn inline_boxes(decorations: &[InputDecoration]) -> Vec<(Range<usize>, InlineBox)> {
    let mut boxes: Vec<(Range<usize>, InlineBox)> = Vec::new();
    for (range, style) in decorations {
        let Some(inline_box) = style.inline_box else {
            continue;
        };
        match boxes.last_mut() {
            Some((previous, previous_box))
                if previous.end == range.start && *previous_box == inline_box =>
            {
                previous.end = range.end;
            }
            _ => boxes.push((range.clone(), inline_box)),
        }
    }
    boxes
}

pub(crate) fn text_layers(decorations: &[InputDecoration]) -> Vec<(Range<usize>, Vec<TextLayer>)> {
    decorations
        .iter()
        .filter(|(_range, style)| !style.layers.is_empty())
        .map(|(range, style)| (range.clone(), style.layers.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_run() -> TextRun {
        TextRun {
            len: 0,
            font: gpui::font("Rubik"),
            letter_spacing: Default::default(),
            color: gpui::hsla(0.0, 0.0, 1.0, 1.0),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    #[test]
    fn decorations_split_runs_and_lengths_add_up() {
        let runs = styled_runs(
            &base_run(),
            10,
            &[(
                2..5,
                InputTextStyle {
                    font_weight: Some(FontWeight::BOLD),
                    underline: true,
                    ..InputTextStyle::default()
                },
            )],
            true,
        );
        assert_eq!(
            runs.iter().map(|run| run.len).collect::<Vec<_>>(),
            vec![2, 3, 5]
        );
        assert_eq!(runs[1].font.weight, FontWeight::BOLD);
        assert!(runs[1].underline.is_some());
        assert!(runs[0].underline.is_none());
    }

    #[test]
    fn no_decorations_keep_a_single_run() {
        let runs = styled_runs(&base_run(), 7, &[], true);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].len, 7);
    }

    #[test]
    fn boxes_fall_back_to_a_run_fill_when_not_painted() {
        let fill = gpui::hsla(0.5, 0.5, 0.5, 1.0);
        let decorations = [(
            0..3,
            InputTextStyle {
                inline_box: Some(InlineBox {
                    padding_x: px(4.0),
                    background: Some(fill),
                    border: None,
                    radius: px(0.0),
                }),
                ..InputTextStyle::default()
            },
        )];
        assert_eq!(
            styled_runs(&base_run(), 3, &decorations, false)[0].background_color,
            Some(fill)
        );
        assert_eq!(
            styled_runs(&base_run(), 3, &decorations, true)[0].background_color,
            None
        );
    }

    #[test]
    fn adjacent_pieces_of_one_box_are_joined() {
        let inline_box = InlineBox {
            padding_x: px(4.0),
            background: None,
            border: None,
            radius: px(0.0),
        };
        let style = InputTextStyle {
            inline_box: Some(inline_box),
            ..InputTextStyle::default()
        };
        let bold = InputTextStyle {
            font_weight: Some(FontWeight::BOLD),
            ..style.clone()
        };
        let boxes = inline_boxes(&[(0..2, style), (2..5, bold)]);
        assert_eq!(boxes, vec![(0..5, inline_box)]);
    }
}
