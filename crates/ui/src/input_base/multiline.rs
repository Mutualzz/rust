use std::collections::HashMap;

use gpui::{
    AvailableSpace, BorderStyle, Corners, Edges, Font, Hsla, Size as GpuiSize, TextStyle,
    TruncateFrom, px, quad, transparent_black,
};

use super::decorations::{
    InlineBox, InputLineStyle, InputTextMetrics, TextLayer, inline_boxes, text_layers,
};

const MARKDOWN_PLACEHOLDER_OPACITY: f32 = 0.75;
const PLACEHOLDER_ELLIPSIS: &str = "…";
const BOX_BORDER_WIDTH: f32 = 1.0;

use super::*;

enum RowItem {
    Text {
        range: Range<usize>,
        line: Box<ShapedLine>,
        x: Pixels,
    },
    Atom {
        range: Range<usize>,
        x: Pixels,
        size: GpuiSize<Pixels>,
    },
}

struct RowBox {
    left: Pixels,
    right: Pixels,
    style: InlineBox,
}

struct Row {
    start: usize,
    end: usize,
    caret_end: usize,
    soft: bool,
    top: Pixels,
    height: Pixels,
    left: Pixels,
    font_size: Pixels,
    line_height: Pixels,
    items: Vec<RowItem>,
    boxes: Vec<RowBox>,
}

impl Row {
    fn width(&self) -> Pixels {
        let item_right = self.items.last().map_or(self.left, |item| match item {
            RowItem::Text { line, x, .. } => *x + line.width,
            RowItem::Atom { x, size, .. } => *x + size.width,
        });
        self.boxes
            .iter()
            .map(|row_box| row_box.right)
            .fold(item_right, Pixels::max)
    }

    fn x_for_offset(&self, offset: usize) -> Pixels {
        for item in &self.items {
            match item {
                RowItem::Text { range, line, x } => {
                    if offset <= range.end {
                        let local = offset.clamp(range.start, range.end) - range.start;
                        return *x + line.x_for_index(local);
                    }
                }
                RowItem::Atom { range, x, size } => {
                    if offset <= range.start {
                        return *x;
                    }
                    if offset < range.end {
                        return *x + size.width;
                    }
                }
            }
        }
        self.width()
    }

    fn offset_for_x(&self, target: Pixels) -> usize {
        for item in &self.items {
            match item {
                RowItem::Text { range, line, x } => {
                    if target < *x + line.width {
                        let local = line.closest_index_for_x((target - *x).max(px(0.0)));
                        return (range.start + local).min(self.caret_end);
                    }
                }
                RowItem::Atom { range, x, size } => {
                    if target < *x + size.width {
                        return if target < *x + size.width / 2.0 {
                            range.start
                        } else {
                            range.end
                        };
                    }
                }
            }
        }
        self.caret_end
    }
}

#[derive(Clone)]
struct AtomSize {
    range: Range<usize>,
    size: GpuiSize<Pixels>,
}

enum Piece {
    Text(Range<usize>),
    Atom(AtomSize),
    BoxStart(InlineBox),
    BoxEnd,
}

struct LineBox {
    top: Pixels,
    bottom: Pixels,
    style: InputLineStyle,
}

#[derive(Default)]
pub(super) struct LayoutDecor {
    lines: Vec<Option<InputLineStyle>>,
    boxes: Vec<(Range<usize>, InlineBox)>,
    layers: Vec<(Range<usize>, Vec<TextLayer>)>,
}

struct RowBuilder<'layout> {
    text: &'layout str,
    runs: &'layout [TextRun],
    font_size: Pixels,
    line_height: Pixels,
    left: Pixels,
    wrap_width: Pixels,
    rows: Vec<Row>,
    top: Pixels,
    start: usize,
    pieces: Vec<Piece>,
    width: Pixels,
    open_box: Option<InlineBox>,
}

impl RowBuilder<'_> {
    fn shape(&self, range: &Range<usize>, window: &mut Window) -> ShapedLine {
        window.text_system().shape_line(
            SharedString::from(self.text[range.clone()].to_owned()),
            self.font_size,
            &slice_runs(self.runs, range),
            None,
        )
    }

    fn measure(&self, range: &Range<usize>, window: &mut Window) -> Pixels {
        if range.is_empty() {
            return px(0.0);
        }
        self.shape(range, window).width
    }

    fn finish_row(&mut self, end: usize, soft: bool, window: &mut Window) {
        let pieces = std::mem::take(&mut self.pieces);
        let mut items = Vec::new();
        let mut boxes = Vec::new();
        let mut x = self.left;
        let mut height = self.line_height;
        let mut pending_text: Option<Range<usize>> = None;
        let mut box_start = self.open_box.map(|style| (style, self.left));
        let flush = |pending: &mut Option<Range<usize>>,
                     items: &mut Vec<RowItem>,
                     x: &mut Pixels,
                     builder: &Self,
                     window: &mut Window| {
            if let Some(range) = pending.take() {
                let line = builder.shape(&range, window);
                let width = line.width;
                items.push(RowItem::Text {
                    range,
                    line: Box::new(line),
                    x: *x,
                });
                *x += width;
            }
        };
        for piece in pieces {
            match piece {
                Piece::Text(range) => {
                    pending_text = Some(match pending_text.take() {
                        Some(pending) => pending.start..range.end,
                        None => range,
                    });
                }
                Piece::Atom(atom) => {
                    flush(&mut pending_text, &mut items, &mut x, self, window);
                    height = height.max(atom.size.height);
                    items.push(RowItem::Atom {
                        range: atom.range,
                        x,
                        size: atom.size,
                    });
                    x += atom.size.width;
                }
                Piece::BoxStart(style) => {
                    flush(&mut pending_text, &mut items, &mut x, self, window);
                    box_start = Some((style, x));
                    x += style.padding_x;
                }
                Piece::BoxEnd => {
                    flush(&mut pending_text, &mut items, &mut x, self, window);
                    if let Some((style, left)) = box_start.take() {
                        x += style.padding_x;
                        boxes.push(RowBox {
                            left,
                            right: x,
                            style,
                        });
                    }
                }
            }
        }
        flush(&mut pending_text, &mut items, &mut x, self, window);
        if let Some((style, left)) = box_start {
            boxes.push(RowBox {
                left,
                right: x,
                style,
            });
        }
        let caret_end = if soft {
            self.text[self.start..end]
                .chars()
                .next_back()
                .filter(|character| character.is_whitespace())
                .map_or(end, |character| end - character.len_utf8())
        } else {
            end
        };
        self.rows.push(Row {
            start: self.start,
            end,
            caret_end,
            soft,
            top: self.top,
            height,
            left: self.left,
            font_size: self.font_size,
            line_height: self.line_height,
            items,
            boxes,
        });
        self.top += height;
        self.start = end;
        self.width = px(0.0);
    }

    fn push_text_unit(&mut self, range: Range<usize>, window: &mut Window) {
        let trimmed_end = range.start + self.text[range.clone()].trim_end().len();
        let fit_width = self.measure(&(range.start..trimmed_end), window);
        let full_width = self.measure(&range, window);
        if !self.pieces.is_empty() && self.width + fit_width > self.wrap_width {
            self.finish_row(range.start, true, window);
        }
        if self.pieces.is_empty() && fit_width > self.wrap_width {
            self.push_broken_word(range, window);
            return;
        }
        self.pieces.push(Piece::Text(range));
        self.width += full_width;
    }

    fn push_text(&mut self, range: Range<usize>, window: &mut Window) {
        for unit in wrap_units(self.text, range) {
            self.push_text_unit(unit, window);
        }
    }

    fn push_broken_word(&mut self, range: Range<usize>, window: &mut Window) {
        let mut segment_start = range.start;
        let mut width = px(0.0);
        let graphemes: Vec<(usize, &str)> = self.text[range.clone()]
            .grapheme_indices(true)
            .map(|(index, grapheme)| (range.start + index, grapheme))
            .collect();
        for (index, grapheme) in graphemes {
            let grapheme_range = index..index + grapheme.len();
            let grapheme_width = if grapheme.trim().is_empty() {
                px(0.0)
            } else {
                self.measure(&grapheme_range, window)
            };
            if width + grapheme_width > self.wrap_width && index > segment_start {
                self.pieces.push(Piece::Text(segment_start..index));
                self.finish_row(index, true, window);
                segment_start = index;
                width = px(0.0);
            }
            width += grapheme_width;
        }
        if segment_start < range.end {
            self.pieces.push(Piece::Text(segment_start..range.end));
            self.width += width;
        }
    }

    fn push_atom(&mut self, atom: AtomSize, window: &mut Window) {
        if !self.pieces.is_empty() && self.width + atom.size.width > self.wrap_width {
            self.finish_row(atom.range.start, true, window);
        }
        self.width += atom.size.width;
        self.pieces.push(Piece::Atom(atom));
    }

    fn push_box_start(&mut self, style: InlineBox) {
        self.width += style.padding_x;
        self.open_box = Some(style);
        self.pieces.push(Piece::BoxStart(style));
    }

    fn push_box_end(&mut self) {
        if let Some(style) = self.open_box.take() {
            self.width += style.padding_x;
            self.pieces.push(Piece::BoxEnd);
        }
    }
}

fn wrap_units(text: &str, range: Range<usize>) -> Vec<Range<usize>> {
    let mut units = Vec::new();
    let mut unit_start = range.start;
    let mut previous_whitespace = false;
    for (index, character) in text[range.clone()].char_indices() {
        let absolute = range.start + index;
        let whitespace = character.is_whitespace();
        if previous_whitespace && !whitespace && absolute > unit_start {
            units.push(unit_start..absolute);
            unit_start = absolute;
        }
        previous_whitespace = whitespace;
    }
    if unit_start < range.end {
        units.push(unit_start..range.end);
    }
    units
}

enum LineEvent {
    BoxEnd,
    BoxStart(InlineBox),
    Atom(AtomSize),
}

impl LineEvent {
    fn order(&self) -> u8 {
        match self {
            LineEvent::BoxEnd => 0,
            LineEvent::BoxStart(_) => 1,
            LineEvent::Atom(_) => 2,
        }
    }
}

fn line_events(
    line: &Range<usize>,
    atoms: &[AtomSize],
    boxes: &[(Range<usize>, InlineBox)],
) -> Vec<(usize, LineEvent)> {
    let mut events: Vec<(usize, LineEvent)> = Vec::new();
    for atom in atoms
        .iter()
        .filter(|atom| atom.range.start >= line.start && atom.range.end <= line.end)
    {
        events.push((atom.range.start, LineEvent::Atom(atom.clone())));
    }
    for (range, style) in boxes {
        let start = range.start.max(line.start);
        let end = range.end.min(line.end);
        if end <= start {
            continue;
        }
        events.push((start, LineEvent::BoxStart(*style)));
        events.push((end, LineEvent::BoxEnd));
    }
    events.sort_by_key(|(position, event)| (*position, event.order()));
    events
}

pub(super) struct MultilineLayout {
    pub(super) content: SharedString,
    display_text: SharedString,
    runs: Vec<TextRun>,
    rows: Vec<Row>,
    line_boxes: Vec<LineBox>,
    layers: Vec<(Range<usize>, Vec<TextLayer>)>,
    line_height: Pixels,
}

impl MultilineLayout {
    #[allow(clippy::too_many_arguments)]
    fn shape(
        content: SharedString,
        display_text: SharedString,
        runs: &[TextRun],
        atoms: &[AtomSize],
        decor: LayoutDecor,
        font_size: Pixels,
        wrap_width: Pixels,
        line_height: Pixels,
        window: &mut Window,
    ) -> Self {
        let wrap_width = wrap_width.max(px(1.0));
        let mut builder = RowBuilder {
            text: &display_text,
            runs,
            font_size,
            line_height,
            left: px(0.0),
            wrap_width,
            rows: Vec::new(),
            top: px(0.0),
            start: 0,
            pieces: Vec::new(),
            width: px(0.0),
            open_box: None,
        };
        let mut line_boxes = Vec::new();
        let mut line_start = 0;
        for (line_index, line) in display_text.split('\n').enumerate() {
            let line_end = line_start + line.len();
            let line_style = decor.lines.get(line_index).copied().flatten();
            let style = line_style.unwrap_or_default();
            builder.font_size = style.font_size.unwrap_or(font_size);
            builder.line_height = style.line_height.unwrap_or(line_height);
            builder.left = style.inset_left();
            builder.wrap_width =
                (wrap_width - style.inset_left() - style.inset_right()).max(px(1.0));
            let line_top = builder.top;
            builder.top += style.inset_top();
            builder.start = line_start;
            builder.open_box = None;
            let range = line_start..line_end;
            let mut cursor = line_start;
            for (position, event) in line_events(&range, atoms, &decor.boxes) {
                if position > cursor {
                    builder.push_text(cursor..position, window);
                    cursor = position;
                }
                match event {
                    LineEvent::BoxEnd => builder.push_box_end(),
                    LineEvent::BoxStart(inline_box) => builder.push_box_start(inline_box),
                    LineEvent::Atom(atom) => {
                        if atom.range.start < cursor {
                            continue;
                        }
                        cursor = atom.range.end;
                        builder.push_atom(atom, window);
                    }
                }
            }
            if cursor < line_end {
                builder.push_text(cursor..line_end, window);
            }
            builder.push_box_end();
            builder.finish_row(line_end, false, window);
            builder.top += style.inset_bottom();
            if let Some(style) = line_style {
                line_boxes.push(LineBox {
                    top: line_top,
                    bottom: builder.top,
                    style,
                });
            }
            line_start = line_end + 1;
        }
        Self {
            content,
            display_text: display_text.clone(),
            runs: runs.to_vec(),
            rows: builder.rows,
            line_boxes,
            layers: decor.layers,
            line_height,
        }
    }

    pub(super) fn caret_height(&self, offset: usize) -> Pixels {
        self.rows
            .get(self.row_index_for_offset(offset))
            .map_or(self.line_height, |row| row.line_height)
    }

    pub(super) fn height(&self) -> Pixels {
        let rows_bottom = self
            .rows
            .last()
            .map_or(self.line_height, |last| last.top + last.height);
        self.line_boxes
            .iter()
            .map(|line_box| line_box.bottom)
            .fold(rows_bottom, Pixels::max)
    }

    fn row_index_for_offset(&self, offset: usize) -> usize {
        self.rows
            .iter()
            .rposition(|row| row.start <= offset)
            .unwrap_or(0)
    }

    fn text_top(row: &Row) -> Pixels {
        row.top + (row.height - row.line_height) / 2.0
    }

    pub(super) fn position_for_offset(&self, offset: usize) -> Point<Pixels> {
        let Some(row) = self.rows.get(self.row_index_for_offset(offset)) else {
            return point(px(0.0), px(0.0));
        };
        point(row.x_for_offset(offset), Self::text_top(row))
    }

    pub(super) fn offset_for_position(&self, position: Point<Pixels>) -> usize {
        let Some(row) = self
            .rows
            .iter()
            .rev()
            .find(|row| row.top <= position.y)
            .or(self.rows.first())
        else {
            return 0;
        };
        row.offset_for_x(position.x.max(px(0.0)))
    }

    pub(super) fn row_bounds(&self, offset: usize, _width: Pixels) -> (usize, usize) {
        self.rows
            .get(self.row_index_for_offset(offset))
            .map_or((0, 0), |row| (row.start, row.caret_end))
    }

    pub(super) fn vertical_offset(&self, offset: usize, rows: i32) -> Option<usize> {
        let index = self.row_index_for_offset(offset);
        let current = self.rows.get(index)?;
        let target_index = usize::try_from(index as i64 + rows as i64).ok()?;
        let target = self.rows.get(target_index)?;
        Some(target.offset_for_x(current.x_for_offset(offset)))
    }

    pub(super) fn selection_rects(
        &self,
        range: &Range<usize>,
        width: Pixels,
    ) -> Vec<Bounds<Pixels>> {
        let mut rects = Vec::new();
        for row in &self.rows {
            if row.end < range.start || (row.soft && row.end == range.start) {
                continue;
            }
            if row.start > range.end {
                break;
            }
            let left = if range.start >= row.start {
                row.x_for_offset(range.start)
            } else {
                row.left
            };
            let right = if range.end <= row.end {
                row.x_for_offset(range.end)
            } else {
                width
            };
            if right > left {
                rects.push(Bounds::from_corners(
                    point(left, row.top),
                    point(right, row.top + row.height),
                ));
            }
        }
        rects
    }

    fn atom_origins(&self) -> HashMap<usize, Point<Pixels>> {
        let mut origins = HashMap::new();
        for row in &self.rows {
            for item in &row.items {
                if let RowItem::Atom { range, x, size } = item {
                    origins.insert(
                        range.start,
                        point(*x, row.top + (row.height - size.height) / 2.0),
                    );
                }
            }
        }
        origins
    }

    fn paint_line_boxes(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        for line_box in &self.line_boxes {
            let style = line_box.style;
            if style.background.is_none() && style.border_color.is_none() {
                continue;
            }
            window.paint_quad(quad(
                Bounds::from_corners(
                    point(bounds.left(), bounds.top() + line_box.top),
                    point(bounds.right(), bounds.top() + line_box.bottom),
                ),
                Corners {
                    top_left: style.radius_top,
                    top_right: style.radius_top,
                    bottom_left: style.radius_bottom,
                    bottom_right: style.radius_bottom,
                },
                style.background.unwrap_or(transparent_black()),
                Edges {
                    top: style.border_top,
                    right: style.border_right,
                    bottom: style.border_bottom,
                    left: style.border_left,
                },
                style.border_color.unwrap_or(transparent_black()),
                BorderStyle::Solid,
            ));
        }
    }

    fn paint_inline_boxes(&self, origin: Point<Pixels>, window: &mut Window) {
        for row in &self.rows {
            let top = Self::text_top(row);
            for row_box in &row.boxes {
                let style = row_box.style;
                window.paint_quad(quad(
                    Bounds::from_corners(
                        point(origin.x + row_box.left, origin.y + top),
                        point(origin.x + row_box.right, origin.y + top + row.line_height),
                    ),
                    style.radius,
                    style.background.unwrap_or(transparent_black()),
                    if style.border.is_some() {
                        px(BOX_BORDER_WIDTH)
                    } else {
                        px(0.0)
                    },
                    style.border.unwrap_or(transparent_black()),
                    BorderStyle::Solid,
                ));
            }
        }
    }

    fn paint_layers(
        &self,
        row: &Row,
        item_range: &Range<usize>,
        line: &ShapedLine,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for (layer_range, layers) in &self.layers {
            let start = layer_range.start.max(item_range.start);
            let end = layer_range.end.min(item_range.end);
            if end <= start {
                continue;
            }
            let x = position.x + line.x_for_index(start - item_range.start);
            for layer in layers {
                let runs: Vec<TextRun> = slice_runs(&self.runs, &(start..end))
                    .into_iter()
                    .map(|run| TextRun {
                        color: layer.color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                        ..run
                    })
                    .collect();
                let shaped = window.text_system().shape_line(
                    SharedString::from(self.display_text[start..end].to_owned()),
                    row.font_size,
                    &runs,
                    None,
                );
                let origin = point(x + layer.offset.x, position.y + layer.offset.y);
                if layer.blur > px(0.0) {
                    let shadow = gpui::TextShadow {
                        offset_x: px(0.0),
                        offset_y: px(0.0),
                        blur: layer.blur,
                        color: layer.color,
                    };
                    window.with_glyph_shadow(shadow, |window| {
                        let _ = shaped.paint(
                            origin,
                            row.line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    });
                } else {
                    let _ =
                        shaped.paint(origin, row.line_height, TextAlign::Left, None, window, cx);
                }
            }
        }
    }

    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let origin = bounds.origin;
        self.paint_line_boxes(bounds, window);
        self.paint_inline_boxes(origin, window);
        for row in &self.rows {
            let top = Self::text_top(row);
            for item in &row.items {
                if let RowItem::Text { range, line, x } = item {
                    let position = point(origin.x + *x, origin.y + top);
                    if !self.layers.is_empty() {
                        self.paint_layers(row, range, line, position, window, cx);
                    }
                    let _ =
                        line.paint(position, row.line_height, TextAlign::Left, None, window, cx);
                }
            }
        }
    }
}

struct ShapeInput {
    content: SharedString,
    display_text: SharedString,
    runs: Vec<TextRun>,
    decor: LayoutDecor,
    animating: bool,
    font_size: Pixels,
    line_height: Pixels,
}

fn single_line_placeholder(
    placeholder: SharedString,
    font: Font,
    font_size: Pixels,
    letter_spacing: gpui::LetterSpacing,
    width: Pixels,
    window: &Window,
    cx: &App,
) -> SharedString {
    let run = TextRun {
        len: placeholder.len(),
        letter_spacing,
        font: font.clone(),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let runs = [run];
    let shaped_width = window
        .text_system()
        .shape_line(placeholder.clone(), font_size, &runs, None)
        .width;
    if shaped_width <= width {
        return placeholder;
    }
    let mut line_wrapper = cx.text_system().line_wrapper(font, font_size);
    line_wrapper
        .truncate_line(
            placeholder,
            width,
            PLACEHOLDER_ELLIPSIS,
            &runs,
            TruncateFrom::End,
        )
        .0
}

fn shape_input(
    input: &InputState,
    misspelled: &[Range<usize>],
    style: &TextStyle,
    width: Pixels,
    window: &Window,
    cx: &App,
) -> ShapeInput {
    let content = input.content.clone();
    let font_size = style.font_size.to_pixels(window.rem_size());
    let (display_text, color) = if content.is_empty() {
        let placeholder = input.placeholder.clone().unwrap_or_default();
        let muted = cx.theme().typography.colors.muted;
        if input.atoms.is_some() && !placeholder.is_empty() {
            (
                single_line_placeholder(
                    placeholder,
                    style.font(),
                    font_size,
                    style.letter_spacing,
                    width,
                    window,
                    cx,
                ),
                muted.opacity(MARKDOWN_PLACEHOLDER_OPACITY),
            )
        } else {
            (placeholder, muted)
        }
    } else {
        (content.clone(), style.color)
    };
    let run = TextRun {
        len: display_text.len(),
        letter_spacing: if input.atoms.is_some() {
            style.letter_spacing
        } else {
            gpui::LetterSpacing::default()
        },
        font: style.font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let mut animating = false;
    let (runs, decor) = match input.atoms.as_ref().filter(|_atoms| !content.is_empty()) {
        Some(atoms) => {
            let decorations = atoms.decorations(&content, input.hover_offset, cx);
            animating = decorations.iter().any(|(_range, style)| style.animated);
            let runs = crate::spellcheck::decorated_runs(
                &super::decorations::styled_runs(&run, display_text.len(), &decorations, true),
                display_text.len(),
                input.marked_range.as_ref(),
                misspelled,
            );
            let decor = LayoutDecor {
                lines: atoms.line_styles(
                    &content,
                    InputTextMetrics {
                        font_size,
                        line_height: style.line_height_in_pixels(window.rem_size()),
                    },
                    cx,
                ),
                boxes: inline_boxes(&decorations),
                layers: text_layers(&decorations),
            };
            (runs, decor)
        }
        None if content.is_empty() => (vec![run], LayoutDecor::default()),
        None => (
            crate::spellcheck::decorated_runs(
                std::slice::from_ref(&run),
                display_text.len(),
                input.marked_range.as_ref(),
                misspelled,
            ),
            LayoutDecor::default(),
        ),
    };
    ShapeInput {
        content,
        display_text,
        runs,
        decor,
        animating,
        font_size,
        line_height: style.line_height_in_pixels(window.rem_size()),
    }
}

fn cached_atom_sizes(input: &InputState, line_height: Pixels) -> Vec<AtomSize> {
    input
        .atom_ranges()
        .into_iter()
        .map(|range| {
            let size = input
                .atom_sizes
                .get(&input.content[range.clone()])
                .copied()
                .unwrap_or_else(|| gpui::size(line_height, line_height));
            AtomSize { range, size }
        })
        .collect()
}

pub(super) struct MultilineElement {
    pub(super) input: Entity<InputState>,
}

pub(super) struct MultilinePrepaint {
    layout: Option<MultilineLayout>,
    atom_elements: Vec<AnyElement>,
    text_fallbacks: HashSet<String>,
    atom_sizes: HashMap<String, GpuiSize<Pixels>>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
}

impl Element for MultilineElement {
    type RequestLayoutState = ();
    type PrepaintState = MultilinePrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        _cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let input = self.input.clone();
        let text_style = window.text_style();
        let layout_id = window.request_measured_layout(
            style,
            move |known_dimensions: GpuiSize<Option<Pixels>>,
                  available_space: GpuiSize<AvailableSpace>,
                  window,
                  cx| {
                let wrap_width = known_dimensions
                    .width
                    .unwrap_or(match available_space.width {
                        AvailableSpace::Definite(width) => width,
                        _ => px(f32::MAX),
                    });
                let state = input.read(cx);
                let shaped = shape_input(state, &[], &text_style, wrap_width, window, cx);
                let line_height = shaped.line_height;
                let atoms = if shaped.content.is_empty() {
                    Vec::new()
                } else {
                    cached_atom_sizes(state, line_height)
                };
                let (min_rows, max_rows) = state.rows;
                let layout = MultilineLayout::shape(
                    shaped.content,
                    shaped.display_text,
                    &shaped.runs,
                    &atoms,
                    shaped.decor,
                    shaped.font_size,
                    wrap_width,
                    line_height,
                    window,
                );
                let mut height = layout.height().max(line_height * min_rows as f32);
                if let Some(max_rows) = max_rows {
                    height = height.min(line_height * max_rows as f32);
                }
                let width = match (known_dimensions.width, available_space.width) {
                    (Some(width), _) => width,
                    (None, AvailableSpace::Definite(width)) => width,
                    (None, _) => Pixels::ZERO,
                };
                GpuiSize { width, height }
            },
        );
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let focused = self.input.read(cx).focus_handle.is_focused(window);
        let misspelled = self
            .input
            .update(cx, |input, cx| input.visible_misspellings(focused, cx));
        let style = window.text_style();
        let input = self.input.read(cx);
        let selected_range = input.selected_range.clone();
        let cursor_offset = input.cursor_offset();
        let atoms = input.atoms.clone();
        let candidate_ranges = if input.content.is_empty() {
            Vec::new()
        } else {
            atoms
                .as_ref()
                .map(|atoms| atoms.ranges(&input.content))
                .unwrap_or_default()
        };
        let shaped = shape_input(input, &misspelled, &style, bounds.size.width, window, cx);
        if shaped.animating {
            window.request_animation_frame();
        }

        let mut text_fallbacks = HashSet::new();
        let mut atom_sizes = HashMap::new();
        let mut rendered = Vec::new();
        if let Some(atoms) = atoms.as_ref() {
            for range in candidate_ranges {
                let source = shaped.content[range.clone()].to_owned();
                match atoms.render(&source, window, cx) {
                    Some(mut element) => {
                        let mut size =
                            element.layout_as_root(AvailableSpace::min_size(), window, cx);
                        if size.width > bounds.size.width
                            && let Some(narrow) = atoms.render(&source, window, cx)
                        {
                            element = div().w(bounds.size.width).child(narrow).into_any_element();
                            size = element.layout_as_root(AvailableSpace::min_size(), window, cx);
                        }
                        atom_sizes.insert(source, size);
                        rendered.push((range, element, size));
                    }
                    None => {
                        text_fallbacks.insert(source);
                    }
                }
            }
        }
        let atom_layout: Vec<AtomSize> = rendered
            .iter()
            .map(|(range, _element, size)| AtomSize {
                range: range.clone(),
                size: *size,
            })
            .collect();
        let layout = MultilineLayout::shape(
            shaped.content,
            shaped.display_text,
            &shaped.runs,
            &atom_layout,
            shaped.decor,
            shaped.font_size,
            bounds.size.width,
            shaped.line_height,
            window,
        );
        let origins = layout.atom_origins();
        let mut atom_elements = Vec::new();
        window.with_text_style(Some(unselectable_text()), |window| {
            for (range, mut element, _size) in rendered {
                if let Some(origin) = origins.get(&range.start) {
                    element.prepaint_at(bounds.origin + *origin, window, cx);
                    atom_elements.push(element);
                }
            }
        });
        let origin = bounds.origin;
        let (cursor, selections) = if selected_range.is_empty() {
            let position = layout.position_for_offset(cursor_offset);
            (
                Some(fill(
                    Bounds::new(
                        point(origin.x + position.x, origin.y + position.y),
                        size(px(CARET_WIDTH), layout.caret_height(cursor_offset)),
                    ),
                    style.color,
                )),
                Vec::new(),
            )
        } else {
            let selection_color = cx.theme().colors.primary.opacity(0.4);
            (
                None,
                layout
                    .selection_rects(&selected_range, bounds.size.width)
                    .into_iter()
                    .map(|rect| {
                        fill(
                            Bounds::new(
                                point(origin.x + rect.origin.x, origin.y + rect.origin.y),
                                rect.size,
                            ),
                            selection_color,
                        )
                    })
                    .collect(),
            )
        };
        MultilinePrepaint {
            layout: Some(layout),
            atom_elements,
            text_fallbacks,
            atom_sizes,
            cursor,
            selections,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let Some(layout) = prepaint.layout.take() else {
            return;
        };
        let atom_elements = &mut prepaint.atom_elements;
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            for selection in prepaint.selections.drain(..) {
                window.paint_quad(selection);
            }
            layout.paint(bounds, window, cx);
            for element in atom_elements.iter_mut() {
                element.paint(window, cx);
            }
            if focus_handle.is_focused(window)
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });
        let text_fallbacks = std::mem::take(&mut prepaint.text_fallbacks);
        let atom_sizes = std::mem::take(&mut prepaint.atom_sizes);
        let sizes_changed = self.input.update(cx, |input, _cx| {
            input.last_multiline = Some(layout);
            input.last_bounds = Some(bounds);
            input.atom_text_fallbacks = text_fallbacks;
            let changed = atom_sizes
                .iter()
                .any(|(source, size)| input.atom_sizes.get(source) != Some(size));
            input.atom_sizes.extend(atom_sizes);
            changed
        });
        if sizes_changed {
            window.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::wrap_units;

    #[test]
    fn wrap_units_keep_trailing_spaces_with_their_word() {
        let text = "hello  big world";
        let units: Vec<&str> = wrap_units(text, 0..text.len())
            .into_iter()
            .map(|range| &text[range])
            .collect();
        assert_eq!(units, ["hello  ", "big ", "world"]);
        assert_eq!(wrap_units(text, 7..10), vec![7..10]);
        assert!(wrap_units(text, 3..3).is_empty());
    }
}
