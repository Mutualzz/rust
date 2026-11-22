use std::collections::HashMap;

use gpui::{AvailableSpace, Font, Hsla, Size as GpuiSize, TextStyle, TruncateFrom, px};

const MARKDOWN_PLACEHOLDER_OPACITY: f32 = 0.75;
const PLACEHOLDER_ELLIPSIS: &str = "…";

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

struct Row {
    start: usize,
    end: usize,
    caret_end: usize,
    soft: bool,
    top: Pixels,
    height: Pixels,
    items: Vec<RowItem>,
}

impl Row {
    fn width(&self) -> Pixels {
        self.items.last().map_or(px(0.0), |item| match item {
            RowItem::Text { line, x, .. } => *x + line.width,
            RowItem::Atom { x, size, .. } => *x + size.width,
        })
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
                        let local = line.closest_index_for_x(target - *x);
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
}

struct RowBuilder<'layout> {
    text: &'layout str,
    runs: &'layout [TextRun],
    font_size: Pixels,
    line_height: Pixels,
    wrap_width: Pixels,
    rows: Vec<Row>,
    top: Pixels,
    start: usize,
    pieces: Vec<Piece>,
    width: Pixels,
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
        let mut x = px(0.0);
        let mut height = self.line_height;
        let mut pending_text: Option<Range<usize>> = None;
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
            }
        }
        flush(&mut pending_text, &mut items, &mut x, self, window);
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
            items,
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

pub(super) struct MultilineLayout {
    pub(super) content: SharedString,
    rows: Vec<Row>,
    line_height: Pixels,
}

impl MultilineLayout {
    #[allow(clippy::too_many_arguments)]
    fn shape(
        content: SharedString,
        display_text: SharedString,
        runs: &[TextRun],
        atoms: &[AtomSize],
        font_size: Pixels,
        wrap_width: Pixels,
        line_height: Pixels,
        window: &mut Window,
    ) -> Self {
        let mut builder = RowBuilder {
            text: &display_text,
            runs,
            font_size,
            line_height,
            wrap_width: wrap_width.max(px(1.0)),
            rows: Vec::new(),
            top: px(0.0),
            start: 0,
            pieces: Vec::new(),
            width: px(0.0),
        };
        let mut line_start = 0;
        let mut remaining_atoms = atoms.iter().peekable();
        for line in display_text.split('\n') {
            let line_end = line_start + line.len();
            builder.start = line_start;
            let mut cursor = line_start;
            while let Some(atom) = remaining_atoms.peek() {
                if atom.range.start >= line_end || atom.range.end > line_end {
                    break;
                }
                let atom = (*atom).clone();
                remaining_atoms.next();
                if atom.range.start < cursor {
                    continue;
                }
                for unit in wrap_units(&display_text, cursor..atom.range.start) {
                    builder.push_text_unit(unit, window);
                }
                cursor = atom.range.end;
                builder.push_atom(atom, window);
            }
            for unit in wrap_units(&display_text, cursor..line_end) {
                builder.push_text_unit(unit, window);
            }
            builder.finish_row(line_end, false, window);
            line_start = line_end + 1;
        }
        Self {
            content,
            rows: builder.rows,
            line_height,
        }
    }

    pub(super) fn line_height(&self) -> Pixels {
        self.line_height
    }

    pub(super) fn height(&self) -> Pixels {
        self.rows
            .last()
            .map_or(self.line_height, |last| last.top + last.height)
    }

    fn row_index_for_offset(&self, offset: usize) -> usize {
        self.rows
            .iter()
            .rposition(|row| row.start <= offset)
            .unwrap_or(0)
    }

    fn text_top(&self, row: &Row) -> Pixels {
        row.top + (row.height - self.line_height) / 2.0
    }

    pub(super) fn position_for_offset(&self, offset: usize) -> Point<Pixels> {
        let Some(row) = self.rows.get(self.row_index_for_offset(offset)) else {
            return point(px(0.0), px(0.0));
        };
        point(row.x_for_offset(offset), self.text_top(row))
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
                px(0.0)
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

    fn paint(&self, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        for row in &self.rows {
            let top = self.text_top(row);
            for item in &row.items {
                if let RowItem::Text { line, x, .. } = item {
                    let _ = line.paint(
                        point(origin.x + *x, origin.y + top),
                        self.line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
            }
        }
    }
}

struct ShapeInput {
    content: SharedString,
    display_text: SharedString,
    runs: Vec<TextRun>,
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
    let runs = if content.is_empty() {
        vec![run]
    } else {
        crate::spellcheck::decorated_runs(
            &run,
            display_text.len(),
            input.marked_range.as_ref(),
            misspelled,
        )
    };
    ShapeInput {
        content,
        display_text,
        runs,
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

        let mut text_fallbacks = HashSet::new();
        let mut atom_sizes = HashMap::new();
        let mut rendered = Vec::new();
        if let Some(atoms) = atoms.as_ref() {
            for range in candidate_ranges {
                let source = shaped.content[range.clone()].to_owned();
                match atoms.render(&source, window, cx) {
                    Some(mut element) => {
                        let size = element.layout_as_root(AvailableSpace::min_size(), window, cx);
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
            shaped.font_size,
            bounds.size.width,
            shaped.line_height,
            window,
        );
        let origins = layout.atom_origins();
        let mut atom_elements = Vec::new();
        for (range, mut element, _size) in rendered {
            if let Some(origin) = origins.get(&range.start) {
                element.prepaint_at(bounds.origin + *origin, window, cx);
                atom_elements.push(element);
            }
        }
        let origin = bounds.origin;
        let (cursor, selections) = if selected_range.is_empty() {
            let position = layout.position_for_offset(cursor_offset);
            (
                Some(fill(
                    Bounds::new(
                        point(origin.x + position.x, origin.y + position.y),
                        size(px(CARET_WIDTH), shaped.line_height),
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
            layout.paint(bounds.origin, window, cx);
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
