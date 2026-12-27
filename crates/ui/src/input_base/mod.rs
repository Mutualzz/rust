use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ClipboardEntry, ClipboardItem, ContentMask, Context,
    CursorStyle, DispatchPhase, ElementId, ElementInputHandler, Entity, EntityInputHandler,
    FocusHandle, Focusable, GlobalElementId, KeyBinding, LayoutId, MouseButton, MouseDownEvent,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine,
    SharedString, Style, TextAlign, TextRun, UTF16Selection, Window, actions, canvas, div, fill,
    point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::use_theme::ActiveTheme;

mod decorations;
mod helpers;
mod multiline;

use multiline::{MultilineElement, MultilineLayout};

pub use decorations::{
    InlineBox, InputDecoration, InputLineStyle, InputTextMetrics, InputTextStyle, TextLayer,
};
pub use helpers::{InputBaseSize, resolve_input_base_size};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputType {
    #[default]
    Text,
    Password,
    Number,
}

actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Newline,
        ShiftNewline,
        Up,
        Down,
        SelectUp,
        SelectDown,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        SelectHome,
        SelectEnd,
        DocumentStart,
        DocumentEnd,
        SelectDocumentStart,
        SelectDocumentEnd,
        DeleteWordLeft,
        DeleteWordRight,
        Undo,
        Redo,
        FocusNext,
        FocusPrevious,
    ]
);

const PLACEHOLDER_OPACITY: f32 = 0.6;
const UNDO_LIMIT: usize = 100;
const TYPING_COALESCE: Duration = Duration::from_millis(1000);

const KEY_CONTEXT: &str = "TextInput";
const MULTILINE_KEY_CONTEXT: &str = "TextArea";
const MASK_CHARACTER: char = '•';
const CARET_WIDTH: f32 = 1.0;

#[cfg(target_os = "macos")]
mod shortcut_keys {
    pub const SELECT_ALL: &str = "cmd-a";
    pub const PASTE: &str = "cmd-v";
    pub const COPY: &str = "cmd-c";
    pub const CUT: &str = "cmd-x";
    pub const UNDO: &str = "cmd-z";
    pub const REDO: &str = "cmd-shift-z";
    pub const REDO_ALTERNATE: &str = "cmd-y";
    pub const WORD_LEFT: &str = "alt-left";
    pub const WORD_RIGHT: &str = "alt-right";
    pub const SELECT_WORD_LEFT: &str = "alt-shift-left";
    pub const SELECT_WORD_RIGHT: &str = "alt-shift-right";
    pub const DELETE_WORD_LEFT: &str = "alt-backspace";
    pub const DELETE_WORD_RIGHT: &str = "alt-delete";
    pub const DOCUMENT_START: &str = "cmd-up";
    pub const DOCUMENT_END: &str = "cmd-down";
    pub const SELECT_DOCUMENT_START: &str = "cmd-shift-up";
    pub const SELECT_DOCUMENT_END: &str = "cmd-shift-down";
}

#[cfg(not(target_os = "macos"))]
mod shortcut_keys {
    pub const SELECT_ALL: &str = "ctrl-a";
    pub const PASTE: &str = "ctrl-v";
    pub const COPY: &str = "ctrl-c";
    pub const CUT: &str = "ctrl-x";
    pub const UNDO: &str = "ctrl-z";
    pub const REDO: &str = "ctrl-shift-z";
    pub const REDO_ALTERNATE: &str = "ctrl-y";
    pub const WORD_LEFT: &str = "ctrl-left";
    pub const WORD_RIGHT: &str = "ctrl-right";
    pub const SELECT_WORD_LEFT: &str = "ctrl-shift-left";
    pub const SELECT_WORD_RIGHT: &str = "ctrl-shift-right";
    pub const DELETE_WORD_LEFT: &str = "ctrl-backspace";
    pub const DELETE_WORD_RIGHT: &str = "ctrl-delete";
    pub const DOCUMENT_START: &str = "ctrl-home";
    pub const DOCUMENT_END: &str = "ctrl-end";
    pub const SELECT_DOCUMENT_START: &str = "ctrl-shift-home";
    pub const SELECT_DOCUMENT_END: &str = "ctrl-shift-end";
}

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some(KEY_CONTEXT)),
        KeyBinding::new("delete", Delete, Some(KEY_CONTEXT)),
        KeyBinding::new("left", Left, Some(KEY_CONTEXT)),
        KeyBinding::new("right", Right, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-left", SelectLeft, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-right", SelectRight, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut_keys::SELECT_ALL, SelectAll, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut_keys::PASTE, Paste, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut_keys::COPY, Copy, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut_keys::CUT, Cut, Some(KEY_CONTEXT)),
        KeyBinding::new("home", Home, Some(KEY_CONTEXT)),
        KeyBinding::new("end", End, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", Newline, Some(MULTILINE_KEY_CONTEXT)),
        KeyBinding::new("shift-enter", ShiftNewline, Some(MULTILINE_KEY_CONTEXT)),
        KeyBinding::new("up", Up, Some(MULTILINE_KEY_CONTEXT)),
        KeyBinding::new("down", Down, Some(MULTILINE_KEY_CONTEXT)),
        KeyBinding::new("shift-up", SelectUp, Some(MULTILINE_KEY_CONTEXT)),
        KeyBinding::new("shift-down", SelectDown, Some(MULTILINE_KEY_CONTEXT)),
        KeyBinding::new("shift-home", SelectHome, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-end", SelectEnd, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut_keys::WORD_LEFT, WordLeft, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut_keys::WORD_RIGHT, WordRight, Some(KEY_CONTEXT)),
        KeyBinding::new(
            shortcut_keys::SELECT_WORD_LEFT,
            SelectWordLeft,
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(
            shortcut_keys::SELECT_WORD_RIGHT,
            SelectWordRight,
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(
            shortcut_keys::DELETE_WORD_LEFT,
            DeleteWordLeft,
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(
            shortcut_keys::DELETE_WORD_RIGHT,
            DeleteWordRight,
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(
            shortcut_keys::DOCUMENT_START,
            DocumentStart,
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(shortcut_keys::DOCUMENT_END, DocumentEnd, Some(KEY_CONTEXT)),
        KeyBinding::new(
            shortcut_keys::SELECT_DOCUMENT_START,
            SelectDocumentStart,
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(
            shortcut_keys::SELECT_DOCUMENT_END,
            SelectDocumentEnd,
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(shortcut_keys::UNDO, Undo, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut_keys::REDO, Redo, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut_keys::REDO_ALTERNATE, Redo, Some(KEY_CONTEXT)),
        KeyBinding::new("tab", FocusNext, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", FocusPrevious, Some(KEY_CONTEXT)),
    ]);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputStateEvent {
    Edited,
}

impl gpui::EventEmitter<InputStateEvent> for InputState {}

#[derive(Clone)]
pub enum PastedFile {
    Path(PathBuf),
    Image(gpui::Image),
}

#[derive(Clone)]
pub struct PastedFilesEvent(pub Vec<PastedFile>);

impl gpui::EventEmitter<PastedFilesEvent> for InputState {}

fn pasted_files(item: &ClipboardItem) -> Vec<PastedFile> {
    let paths: Vec<PastedFile> = item
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
            _ => None,
        })
        .flatten()
        .map(PastedFile::Path)
        .collect();
    if !paths.is_empty() {
        return paths;
    }
    item.entries()
        .iter()
        .filter_map(|entry| match entry {
            ClipboardEntry::Image(image) => Some(PastedFile::Image(image.clone())),
            _ => None,
        })
        .collect()
}

const ATOM_SEPARATOR: &str = " ";

pub trait InputAtoms {
    fn ranges(&self, text: &str) -> Vec<Range<usize>>;
    fn render(&self, source: &str, window: &mut Window, cx: &mut App) -> Option<AnyElement>;

    fn needs_separator(&self, _source: &str, _following: &str) -> bool {
        false
    }

    fn decorations(&self, _text: &str, _hovered: Option<usize>, _cx: &App) -> Vec<InputDecoration> {
        Vec::new()
    }

    fn line_styles(
        &self,
        _text: &str,
        _metrics: InputTextMetrics,
        _cx: &App,
    ) -> Vec<Option<InputLineStyle>> {
        Vec::new()
    }
}

enum LaidSegment {
    Text {
        range: Range<usize>,
        line: Box<ShapedLine>,
        x: Pixels,
    },
    Atom {
        range: Range<usize>,
        x: Pixels,
        width: Pixels,
    },
}

struct LineLayout {
    content: SharedString,
    masked: bool,
    segments: Vec<LaidSegment>,
    width: Pixels,
}

impl LineLayout {
    fn display_index(&self, range: &Range<usize>, offset: usize) -> usize {
        let offset = offset.clamp(range.start, range.end);
        if self.masked {
            self.content[range.start..offset].chars().count() * MASK_CHARACTER.len_utf8()
        } else {
            offset - range.start
        }
    }

    fn content_index(&self, range: &Range<usize>, display_index: usize) -> usize {
        if !self.masked {
            return (range.start + display_index).min(range.end);
        }
        let character_index = display_index / MASK_CHARACTER.len_utf8();
        self.content[range.clone()]
            .char_indices()
            .nth(character_index)
            .map(|(byte_index, _)| range.start + byte_index)
            .unwrap_or(range.end)
    }

    fn x_for_offset(&self, offset: usize) -> Pixels {
        for segment in &self.segments {
            match segment {
                LaidSegment::Text { range, line, x } => {
                    if offset <= range.end {
                        return *x + line.x_for_index(self.display_index(range, offset));
                    }
                }
                LaidSegment::Atom { range, x, width } => {
                    if offset <= range.start {
                        return *x;
                    }
                    if offset < range.end {
                        return *x + *width;
                    }
                }
            }
        }
        self.width
    }

    fn offset_for_x(&self, target: Pixels) -> usize {
        for segment in &self.segments {
            match segment {
                LaidSegment::Text { range, line, x } => {
                    if target < *x + line.width {
                        return self.content_index(range, line.closest_index_for_x(target - *x));
                    }
                }
                LaidSegment::Atom { range, x, width } => {
                    if target < *x + *width {
                        return if target < *x + *width / 2.0 {
                            range.start
                        } else {
                            range.end
                        };
                    }
                }
            }
        }
        self.content.len()
    }
}

fn slice_runs(runs: &[TextRun], range: &Range<usize>) -> Vec<TextRun> {
    let mut sliced = Vec::new();
    let mut run_start = 0;
    for run in runs {
        let run_end = run_start + run.len;
        let start = run_start.max(range.start);
        let end = run_end.min(range.end);
        if start < end {
            sliced.push(TextRun {
                len: end - start,
                ..run.clone()
            });
        }
        run_start = run_end;
    }
    sliced
}

pub struct InputState {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: Option<SharedString>,
    placeholder_color: Option<gpui::Hsla>,
    input_type: InputType,
    password_visible: bool,
    read_only: bool,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<LineLayout>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    hover_offset: Option<usize>,
    word_anchor: Option<Range<usize>>,
    scroll_x: Pixels,
    undo_stack: Vec<EditSnapshot>,
    redo_stack: Vec<EditSnapshot>,
    last_typing_at: Option<Instant>,
    spelling_cache: Option<(SharedString, u64, Vec<Range<usize>>)>,
    atoms: Option<Rc<dyn InputAtoms>>,
    atom_text_fallbacks: HashSet<String>,
    multiline: bool,
    rows: (usize, Option<usize>),
    last_multiline: Option<MultilineLayout>,
    max_length: Option<usize>,
    accepts_pasted_files: bool,
    atom_sizes: std::collections::HashMap<String, gpui::Size<Pixels>>,
    enter_inserts_newline: Option<EnterNewlineRule>,
}

pub type EnterNewlineRule = Rc<dyn Fn(&str, usize) -> bool>;

#[derive(Clone)]
struct EditSnapshot {
    content: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
}

fn unselectable_text() -> gpui::TextStyleRefinement {
    gpui::TextStyleRefinement {
        selectable: Some(false),
        ..Default::default()
    }
}

fn is_whitespace_segment(segment: &str) -> bool {
    segment.chars().all(char::is_whitespace)
}

pub fn previous_word_start(text: &str, offset: usize) -> usize {
    text.split_word_bound_indices()
        .rev()
        .find(|(start, segment)| *start < offset && !is_whitespace_segment(segment))
        .map_or(0, |(start, _segment)| start)
}

pub fn next_word_start(text: &str, offset: usize) -> usize {
    let mut passed_current = false;
    for (start, segment) in text.split_word_bound_indices() {
        let end = start + segment.len();
        if end <= offset {
            continue;
        }
        if start > offset && passed_current && !is_whitespace_segment(segment) {
            return start;
        }
        passed_current = true;
    }
    text.len()
}

pub fn paragraph_range_at(text: &str, offset: usize) -> Range<usize> {
    let offset = offset.min(text.len());
    let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |index| offset + index);
    start..end
}

impl InputState {
    fn snapshot(&self) -> EditSnapshot {
        EditSnapshot {
            content: self.content.clone(),
            selected_range: self.selected_range.clone(),
            selection_reversed: self.selection_reversed,
        }
    }

    fn restore(&mut self, snapshot: EditSnapshot, window: &mut Window, cx: &mut Context<Self>) {
        self.content = snapshot.content;
        let length = self.content.len();
        self.selected_range =
            snapshot.selected_range.start.min(length)..snapshot.selected_range.end.min(length);
        self.selection_reversed = snapshot.selection_reversed;
        self.marked_range = None;
        self.last_typing_at = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.emit(InputStateEvent::Edited);
        cx.notify();
    }

    fn record_undo(&mut self, typing: bool) {
        let now = Instant::now();
        let coalesce = typing
            && self
                .last_typing_at
                .is_some_and(|last| now.duration_since(last) < TYPING_COALESCE);
        if !coalesce {
            self.undo_stack.push(self.snapshot());
            if self.undo_stack.len() > UNDO_LIMIT {
                self.undo_stack.remove(0);
            }
        }
        self.last_typing_at = typing.then_some(now);
        self.redo_stack.clear();
    }

    fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.last_typing_at = None;
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let Some(previous) = self.undo_stack.pop() else {
            return;
        };
        self.redo_stack.push(self.snapshot());
        self.restore(previous, window, cx);
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let Some(next) = self.redo_stack.pop() else {
            return;
        };
        self.undo_stack.push(self.snapshot());
        self.restore(next, window, cx);
    }

    fn snap_out_of_atom(&self, offset: usize, forward: bool) -> usize {
        self.atom_ranges()
            .into_iter()
            .find(|range| range.start < offset && offset < range.end)
            .map_or(
                offset,
                |range| if forward { range.end } else { range.start },
            )
    }

    fn previous_word_offset(&self) -> usize {
        self.snap_out_of_atom(
            previous_word_start(&self.content, self.cursor_offset()),
            false,
        )
    }

    fn next_word_offset(&self) -> usize {
        self.snap_out_of_atom(next_word_start(&self.content, self.cursor_offset()), true)
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.previous_word_offset();
        self.move_to(target, window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.next_word_offset();
        self.move_to(target, window, cx);
    }

    fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.previous_word_offset();
        self.select_to(target, window, cx);
    }

    fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.next_word_offset();
        self.select_to(target, window, cx);
    }

    fn line_start(&self) -> usize {
        if self.multiline {
            self.row_bounds().map_or(0, |(start, _end)| start)
        } else {
            0
        }
    }

    fn line_end(&self) -> usize {
        if self.multiline {
            self.row_bounds()
                .map_or(self.content.len(), |(_start, end)| end)
        } else {
            self.content.len()
        }
    }

    fn select_home(&mut self, _: &SelectHome, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.line_start();
        self.select_to(target, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.line_end();
        self.select_to(target, window, cx);
    }

    fn document_start(&mut self, _: &DocumentStart, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn document_end(&mut self, _: &DocumentEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn select_document_start(
        &mut self,
        _: &SelectDocumentStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(0, window, cx);
    }

    fn select_document_end(
        &mut self,
        _: &SelectDocumentEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.content.len(), window, cx);
    }

    fn delete_word_left(
        &mut self,
        _: &DeleteWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_range.is_empty() {
            let target = self.previous_word_offset();
            if target == self.cursor_offset() {
                return;
            }
            self.select_to(target, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete_word_right(
        &mut self,
        _: &DeleteWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_range.is_empty() {
            let target = self.next_word_offset();
            if target == self.cursor_offset() {
                return;
            }
            self.select_to(target, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn focus_next(&mut self, _: &FocusNext, window: &mut Window, cx: &mut Context<Self>) {
        crate::focus_target::focus_next(window, cx);
    }

    fn focus_previous(&mut self, _: &FocusPrevious, window: &mut Window, cx: &mut Context<Self>) {
        crate::focus_target::focus_previous(window, cx);
    }

    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            content: SharedString::default(),
            placeholder: None,
            placeholder_color: None,
            input_type: InputType::Text,
            password_visible: false,
            read_only: false,
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            hover_offset: None,
            word_anchor: None,
            scroll_x: px(0.0),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_typing_at: None,
            spelling_cache: None,
            atoms: None,
            atom_text_fallbacks: HashSet::new(),
            multiline: false,
            rows: (1, None),
            last_multiline: None,
            max_length: None,
            accepts_pasted_files: false,
            atom_sizes: std::collections::HashMap::new(),
            enter_inserts_newline: None,
        }
    }

    pub fn with_max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    pub fn with_multiline(mut self, min_rows: usize, max_rows: Option<usize>) -> Self {
        self.multiline = true;
        self.rows = (min_rows.max(1), max_rows);
        self
    }

    fn move_vertically(
        &mut self,
        rows: i32,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cursor = self.cursor_offset();
        let target = self
            .last_multiline
            .as_ref()
            .filter(|layout| layout.content == self.content)
            .and_then(|layout| layout.vertical_offset(cursor, rows))
            .unwrap_or(if rows < 0 { 0 } else { self.content.len() });
        if select {
            self.select_to(target, window, cx);
        } else {
            self.move_to(target, window, cx);
        }
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        self.move_vertically(-1, false, window, cx);
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        self.move_vertically(1, false, window, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        self.move_vertically(-1, true, window, cx);
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        self.move_vertically(1, true, window, cx);
    }

    pub fn with_enter_submits(
        mut self,
        newline_when: impl Fn(&str, usize) -> bool + 'static,
    ) -> Self {
        self.enter_inserts_newline = Some(Rc::new(newline_when));
        self
    }

    fn newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(newline_when) = self.enter_inserts_newline.clone()
            && !(self.selected_range.is_empty()
                && newline_when(&self.content, self.cursor_offset()))
        {
            cx.propagate();
            return;
        }
        self.replace_text_in_range(None, "\n", window, cx);
    }

    fn shift_newline(&mut self, _: &ShiftNewline, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, "\n", window, cx);
    }

    fn row_bounds(&self) -> Option<(usize, usize)> {
        let layout = self
            .last_multiline
            .as_ref()
            .filter(|layout| layout.content == self.content)?;
        let width = self.last_bounds?.size.width;
        Some(layout.row_bounds(self.cursor_offset(), width))
    }

    pub fn with_atoms(mut self, atoms: Rc<dyn InputAtoms>) -> Self {
        self.atoms = Some(atoms);
        self
    }

    fn atom_ranges(&self) -> Vec<Range<usize>> {
        let Some(atoms) = self.atoms.as_ref() else {
            return Vec::new();
        };
        if self.masked() || self.content.is_empty() {
            return Vec::new();
        }
        atoms
            .ranges(&self.content)
            .into_iter()
            .filter(|range| {
                !self
                    .atom_text_fallbacks
                    .contains(&self.content[range.clone()])
            })
            .collect()
    }

    pub fn with_pasted_files(mut self) -> Self {
        self.accepts_pasted_files = true;
        self
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn with_placeholder_color(mut self, color: gpui::Hsla) -> Self {
        self.placeholder_color = Some(color);
        self
    }

    pub fn set_placeholder(&mut self, placeholder: Option<SharedString>, cx: &mut Context<Self>) {
        if self.placeholder != placeholder {
            self.placeholder = placeholder;
            cx.notify();
        }
    }

    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        if self.read_only != read_only {
            self.read_only = read_only;
            cx.notify();
        }
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn with_type(mut self, input_type: InputType) -> Self {
        self.input_type = input_type;
        self
    }

    pub fn input_type(&self) -> InputType {
        self.input_type
    }

    pub fn password_visible(&self) -> bool {
        self.password_visible
    }

    pub fn toggle_password_visible(&mut self, cx: &mut Context<Self>) {
        self.password_visible = !self.password_visible;
        cx.notify();
    }

    fn masked(&self) -> bool {
        self.input_type == InputType::Password && !self.password_visible
    }

    pub fn insert_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_selection(None, text, window, cx);
    }

    fn needs_separator(&self, range: &Range<usize>, new_text: &str) -> bool {
        let Some(atoms) = self.atoms.as_ref() else {
            return false;
        };
        let following = format!("{new_text}{}", &self.content[range.end..]);
        self.atom_ranges().into_iter().any(|atom| {
            atom.end == range.start && atoms.needs_separator(&self.content[atom], &following)
        })
    }

    fn replace_selection(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.read_only {
            return false;
        }
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        let separator = if self.needs_separator(&range, new_text) {
            ATOM_SEPARATOR
        } else {
            ""
        };
        let separated_text = format!("{separator}{new_text}");
        let caret_length = if new_text.is_empty() {
            0
        } else {
            separated_text.len()
        };
        let new_text = separated_text.as_str();
        let new_text = match self.max_length {
            Some(max_length) => {
                let kept = self.content[..range.start].encode_utf16().count()
                    + self.content[range.end..].encode_utf16().count();
                truncate_utf16(new_text, max_length.saturating_sub(kept))
            }
            None => new_text,
        };
        if new_text.is_empty() && range.is_empty() {
            return false;
        }
        let typing = range.is_empty()
            && new_text.chars().count() == 1
            && !new_text.chars().all(char::is_whitespace);
        self.record_undo(typing);

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        let caret = range.start + caret_length.min(new_text.len());
        self.selected_range = caret..caret;
        self.selection_reversed = false;
        self.marked_range.take();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
        true
    }

    pub fn move_to_end(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    pub fn selected_range(&self) -> Range<usize> {
        self.selected_range.clone()
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.last_bounds
    }

    pub fn caret_bounds(&self) -> Option<Bounds<Pixels>> {
        let bounds = self.last_bounds?;
        let cursor = self.cursor_offset();
        if self.multiline {
            let layout = self
                .last_multiline
                .as_ref()
                .filter(|layout| layout.content == self.content)?;
            let position = layout.position_for_offset(cursor);
            return Some(Bounds::new(
                bounds.origin + position,
                size(px(CARET_WIDTH), layout.caret_height(cursor)),
            ));
        }
        let layout = self.last_layout.as_ref()?;
        Some(Bounds::new(
            point(
                bounds.left() + layout.x_for_offset(cursor) - self.scroll_x,
                bounds.top(),
            ),
            size(px(CARET_WIDTH), bounds.size.height),
        ))
    }

    pub fn selection_bounds(&self) -> Option<Bounds<Pixels>> {
        if self.selected_range.is_empty() {
            return None;
        }
        let bounds = self.last_bounds?;
        if self.multiline {
            let layout = self
                .last_multiline
                .as_ref()
                .filter(|layout| layout.content == self.content)?;
            return layout
                .selection_rects(&self.selected_range, bounds.size.width)
                .into_iter()
                .map(|rect| Bounds::new(bounds.origin + rect.origin, rect.size))
                .reduce(|union, rect| union.union(&rect));
        }
        let layout = self.last_layout.as_ref()?;
        let start = layout.x_for_offset(self.selected_range.start) - self.scroll_x;
        let end = layout.x_for_offset(self.selected_range.end) - self.scroll_x;
        Some(Bounds::from_corners(
            point(bounds.left() + start, bounds.top()),
            point(bounds.left() + end, bounds.bottom()),
        ))
    }

    pub fn replace_and_select(
        &mut self,
        content: impl Into<SharedString>,
        selection: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only {
            return;
        }
        self.record_undo(false);
        self.content = content.into();
        let length = self.content.len();
        self.selected_range = selection.start.min(length)..selection.end.min(length);
        self.selection_reversed = false;
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_history();
        self.content = SharedString::default();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    pub fn clear_content(&mut self, cx: &mut Context<Self>) {
        self.clear_history();
        self.content = SharedString::default();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        cx.notify();
    }

    pub fn set_content(
        &mut self,
        content: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_history();
        self.content = content.into();
        self.selected_range = self.content.len()..self.content.len();
        self.selection_reversed = false;
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.line_start();
        self.move_to(start, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        let end = self.line_end();
        self.move_to(end, window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let previous = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == previous {
                return;
            }
            self.select_to(previous, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.prevent_text_selection();
        let index = self.index_for_mouse_position(event.position);
        if event.click_count >= 3 {
            self.is_selecting = false;
            self.word_anchor = None;
            let line = if self.multiline {
                paragraph_range_at(&self.content, index)
            } else {
                0..self.content.len()
            };
            self.move_to(line.start, window, cx);
            self.select_to(line.end, window, cx);
            return;
        }
        if event.click_count == 2 {
            let word = self.word_at(index);
            self.is_selecting = true;
            self.word_anchor = Some(word.clone());
            self.move_to(word.start, window, cx);
            self.select_to(word.end, window, cx);
            return;
        }
        self.word_anchor = None;
        self.is_selecting = true;
        if event.modifiers.shift {
            self.select_to(index, window, cx);
        } else {
            self.move_to(index, window, cx)
        }
    }

    fn on_right_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.index_for_mouse_position(event.position);
        let inside_selection = !self.selected_range.is_empty()
            && self.selected_range.start <= index
            && index <= self.selected_range.end;
        if !inside_selection {
            self.move_to(index, window, cx);
        }
        window.focus(&self.focus_handle, cx);
        let masked = self.masked();
        let selection_text = if masked {
            String::new()
        } else {
            self.content[self.selected_range.clone()].to_string()
        };
        let has_selection = !selection_text.is_empty();
        let misspelled = self
            .misspelled_ranges(cx)
            .into_iter()
            .find(|range| range.start <= index && index <= range.end)
            .map(|range| (range.clone(), self.content[range].to_string()));
        let request = crate::editable_context_menu::EditableContextMenuRequest {
            misspelled,
            position: event.position,
            selection_text,
            can_cut: has_selection,
            can_copy: has_selection,
            can_paste: cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .is_some_and(|text| !text.is_empty()),
            input: cx.weak_entity(),
        };
        cx.defer_in(window, move |_input, window, cx| {
            crate::editable_context_menu::request_editable_context_menu(request, window, cx);
        });
    }

    fn spellcheck_applies(&self) -> bool {
        !self.masked() && !self.read_only && self.input_type != InputType::Password
    }

    pub fn misspelled_ranges(&mut self, cx: &App) -> Vec<Range<usize>> {
        if !self.spellcheck_applies() {
            return Vec::new();
        }
        let Some(generation) = crate::spellcheck::spellcheck_generation(cx) else {
            return Vec::new();
        };
        if let Some((text, cached_generation, ranges)) = &self.spelling_cache
            && *text == self.content
            && *cached_generation == generation
        {
            return ranges.clone();
        }
        let ranges = crate::spellcheck::check_text(&self.content, cx);
        self.spelling_cache = Some((self.content.clone(), generation, ranges.clone()));
        ranges
    }

    fn visible_misspellings(&mut self, focused: bool, cx: &App) -> Vec<Range<usize>> {
        let cursor = self.cursor_offset();
        let selecting_word = self.selected_range.is_empty();
        self.misspelled_ranges(cx)
            .into_iter()
            .filter(|range| !(focused && selecting_word && range.end == cursor))
            .collect()
    }

    pub fn replace_range(
        &mut self,
        range: Range<usize>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = range.start.min(self.content.len());
        let end = range.end.min(self.content.len());
        self.selected_range = start..end;
        self.selection_reversed = false;
        self.replace_text_in_range(None, text, window, cx);
    }

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        self.copy(&Copy, cx);
    }

    pub fn cut_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cut(&Cut, window, cx);
    }

    pub fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paste(&Paste, window, cx);
    }

    fn word_at(&self, index: usize) -> Range<usize> {
        self.atom_ranges()
            .into_iter()
            .find(|range| range.start <= index && index < range.end)
            .unwrap_or_else(|| word_range_at(&self.content, index))
    }

    fn track_hover(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.multiline || self.atoms.is_none() || self.content.is_empty() {
            return;
        }
        let offset = Some(self.index_for_mouse_position(event.position));
        if self.hover_offset != offset {
            self.hover_offset = offset;
            cx.notify();
        }
    }

    fn clear_hover(
        &mut self,
        _event: &MouseExitEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.hover_offset.take().is_some() {
            cx.notify();
        }
    }

    fn stop_selecting(&mut self, cx: &mut Context<Self>) {
        self.is_selecting = false;
        self.word_anchor = None;
        cx.notify();
    }

    fn drag_select(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_selecting {
            return;
        }
        let index = self.index_for_mouse_position(position);
        match self.word_anchor.clone() {
            Some(anchor) => {
                let word = self.word_at(index);
                if word.start < anchor.start {
                    self.selected_range = word.start..anchor.end;
                    self.selection_reversed = true;
                } else {
                    self.selected_range = anchor.start..word.end.max(anchor.end);
                    self.selection_reversed = false;
                }
                window.notify_text_selection_changed(&self.focus_handle);
                cx.notify();
            }
            None => self.select_to(index, window, cx),
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        if self.accepts_pasted_files {
            let files = pasted_files(&item);
            if !files.is_empty() {
                cx.emit(PastedFilesEvent(files));
                return;
            }
        }
        let Some(text) = item.text() else {
            return;
        };
        if self.input_type == InputType::Number {
            let pasted = text.trim();
            if !number_paste_allowed(pasted) {
                return;
            }
            if self.replace_selection(None, pasted, window, cx) {
                cx.emit(InputStateEvent::Edited);
            }
            return;
        }
        let pasted = if self.multiline {
            text.replace("\r\n", "\n")
        } else {
            text.replace('\n', " ")
        };
        self.replace_text_in_range(None, &pasted, window, cx);
    }

    fn copy_action(&mut self, action: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            cx.propagate();
            return;
        }
        self.copy(action, cx);
    }

    fn copy(&mut self, _: &Copy, cx: &mut Context<Self>) {
        if !self.masked() && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.masked() && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        if self.multiline {
            let (Some(bounds), Some(layout)) =
                (self.last_bounds.as_ref(), self.last_multiline.as_ref())
            else {
                return 0;
            };
            return layout
                .offset_for_position(position - bounds.origin)
                .min(self.content.len());
        }
        let (Some(bounds), Some(layout)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        layout
            .offset_for_x(position.x - bounds.left() + self.scroll_x)
            .min(self.content.len())
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for character in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += character.len_utf16();
            utf8_offset += character.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for character in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += character.len_utf8();
            utf16_offset += character.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        if let Some(atom) = self
            .atom_ranges()
            .into_iter()
            .find(|range| range.start < offset && offset <= range.end)
        {
            return atom.start;
        }
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(index, _)| (index < offset).then_some(index))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        if let Some(atom) = self
            .atom_ranges()
            .into_iter()
            .find(|range| range.start <= offset && offset < range.end)
        {
            return atom.end;
        }
        self.content
            .grapheme_indices(true)
            .find_map(|(index, _)| (index > offset).then_some(index))
            .unwrap_or(self.content.len())
    }
}

impl EntityInputHandler for InputState {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.input_type == InputType::Number
            && !new_text.is_empty()
            && !number_key_allowed(&self.content, self.selected_range.start, new_text)
        {
            return;
        }
        if self.replace_selection(range_utf16, new_text, window, cx) {
            cx.emit(InputStateEvent::Edited);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let mut range = range;
        if !new_text.is_empty() && self.needs_separator(&range, new_text) {
            let mut content = self.content.to_string();
            content.insert_str(range.start, ATOM_SEPARATOR);
            self.content = content.into();
            range = range.start + ATOM_SEPARATOR.len()..range.end + ATOM_SEPARATOR.len();
        }
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.marked_range = if new_text.is_empty() {
            None
        } else {
            Some(range.start..range.start + new_text.len())
        };
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        window.notify_text_input_changed(&self.focus_handle);
        cx.emit(InputStateEvent::Edited);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if self.multiline {
            let layout = self
                .last_multiline
                .as_ref()
                .filter(|layout| layout.content == self.content)?;
            let range = self.range_from_utf16(&range_utf16);
            let start = layout.position_for_offset(range.start);
            return Some(Bounds::new(
                point(bounds.left() + start.x, bounds.top() + start.y),
                size(px(1.0), layout.caret_height(range.start)),
            ));
        }
        let last_layout = self.last_layout.as_ref()?;
        if last_layout.content != self.content {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() + last_layout.x_for_offset(range.start) - self.scroll_x,
                bounds.top(),
            ),
            point(
                bounds.left() + last_layout.x_for_offset(range.end) - self.scroll_x,
                bounds.bottom(),
            ),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let line_point = self.last_bounds?.localize(&point)?;
        if self.multiline {
            let layout = self
                .last_multiline
                .as_ref()
                .filter(|layout| layout.content == self.content)?;
            return Some(self.offset_to_utf16(layout.offset_for_position(line_point)));
        }
        let last_layout = self.last_layout.as_ref()?;
        if last_layout.content != self.content {
            return None;
        }
        let offset = last_layout.offset_for_x(line_point.x + self.scroll_x);
        Some(self.offset_to_utf16(offset))
    }
}

struct TextElement {
    input: Entity<InputState>,
}

struct PrepaintState {
    layout: Option<LineLayout>,
    atom_elements: Vec<AnyElement>,
    text_fallbacks: HashSet<String>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    scroll: Pixels,
}

struct AtomPlacement {
    range: Range<usize>,
    element: AnyElement,
    size: gpui::Size<Pixels>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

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
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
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
        let input = self.input.read(cx);
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let previous_scroll = input.scroll_x;
        let content = input.content.clone();
        let masked = input.masked();
        let placeholder = input.placeholder.clone();
        let placeholder_color = input.placeholder_color;
        let marked_range = input.marked_range.clone();
        let atoms = input.atoms.clone();
        let candidate_ranges = if masked || content.is_empty() {
            Vec::new()
        } else {
            atoms
                .as_ref()
                .map(|atoms| atoms.ranges(&content))
                .unwrap_or_default()
        };
        let style = window.text_style();
        let colors = cx.theme().colors;

        let (display_text, text_color) = if content.is_empty() {
            (
                placeholder.unwrap_or_default(),
                placeholder_color.unwrap_or_else(|| style.color.opacity(PLACEHOLDER_OPACITY)),
            )
        } else if masked {
            (
                MASK_CHARACTER
                    .to_string()
                    .repeat(content.chars().count())
                    .into(),
                style.color,
            )
        } else {
            (content.clone(), style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            letter_spacing: gpui::LetterSpacing::default(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if content.is_empty() || masked {
            vec![run]
        } else {
            let decorations = atoms
                .as_ref()
                .map(|atoms| atoms.decorations(&content, None, cx))
                .unwrap_or_default();
            crate::spellcheck::decorated_runs(
                &decorations::styled_runs(&run, display_text.len(), &decorations, false),
                display_text.len(),
                marked_range.as_ref(),
                &misspelled,
            )
        };

        let mut text_fallbacks = HashSet::new();
        let mut placements = Vec::new();
        if let Some(atoms) = atoms.as_ref() {
            for range in candidate_ranges {
                let source = &content[range.clone()];
                match atoms.render(source, window, cx) {
                    Some(mut element) => {
                        let size = element.layout_as_root(AvailableSpace::min_size(), window, cx);
                        placements.push(AtomPlacement {
                            range,
                            element,
                            size,
                        });
                    }
                    None => {
                        text_fallbacks.insert(source.to_owned());
                    }
                }
            }
        }

        let font_size = style.font_size.to_pixels(window.rem_size());
        let shape = |range: Range<usize>, window: &mut Window| {
            window.text_system().shape_line(
                SharedString::from(display_text[range.clone()].to_owned()),
                font_size,
                &slice_runs(&runs, &range),
                None,
            )
        };
        let mut segments = Vec::new();
        let mut atom_elements = Vec::new();
        let mut pending_atoms: Vec<(AnyElement, Point<Pixels>)> = Vec::new();
        let mut text_start = 0;
        let mut x = px(0.0);
        let total_length = content.len();
        for placement in placements {
            if text_start < placement.range.start {
                let range = text_start..placement.range.start;
                let line = shape(range.clone(), window);
                let width = line.width;
                segments.push(LaidSegment::Text {
                    range,
                    line: Box::new(line),
                    x,
                });
                x += width;
            }
            let origin = point(
                bounds.left() + x,
                bounds.top() + (bounds.size.height - placement.size.height) / 2.0,
            );
            pending_atoms.push((placement.element, origin));
            segments.push(LaidSegment::Atom {
                range: placement.range.clone(),
                x,
                width: placement.size.width,
            });
            x += placement.size.width;
            text_start = placement.range.end;
        }
        if text_start < total_length || segments.is_empty() {
            let range = if content.is_empty() {
                0..0
            } else {
                text_start..total_length
            };
            let line = if content.is_empty() || masked {
                window
                    .text_system()
                    .shape_line(display_text.clone(), font_size, &runs, None)
            } else {
                shape(range.clone(), window)
            };
            let width = line.width;
            segments.push(LaidSegment::Text {
                range,
                line: Box::new(line),
                x,
            });
            x += width;
        }
        let layout = LineLayout {
            content: content.clone(),
            masked,
            segments,
            width: x,
        };
        let visible_width = bounds.size.width - px(CARET_WIDTH);
        let cursor_x = layout.x_for_offset(cursor);
        let mut scroll = previous_scroll;
        if cursor_x - scroll > visible_width {
            scroll = cursor_x - visible_width;
        }
        if cursor_x < scroll {
            scroll = cursor_x;
        }
        let max_scroll = (layout.width - visible_width).max(px(0.0));
        let scroll = scroll.clamp(px(0.0), max_scroll);
        window.with_text_style(Some(unselectable_text()), |window| {
            for (mut element, origin) in pending_atoms {
                element.prepaint_at(point(origin.x - scroll, origin.y), window, cx);
                atom_elements.push(element);
            }
        });

        let (selection, cursor) = if selected_range.is_empty() {
            let cursor_position = cursor_x - scroll;
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + cursor_position, bounds.top()),
                        size(px(CARET_WIDTH), bounds.bottom() - bounds.top()),
                    ),
                    style.color,
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + layout.x_for_offset(selected_range.start) - scroll,
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + layout.x_for_offset(selected_range.end) - scroll,
                            bounds.bottom(),
                        ),
                    ),
                    colors.primary.opacity(0.4),
                )),
                None,
            )
        };

        PrepaintState {
            layout: Some(layout),
            atom_elements,
            text_fallbacks,
            cursor,
            selection,
            scroll,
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
        let scroll = prepaint.scroll;
        let line_height = window.line_height();
        let cursor = prepaint
            .cursor
            .take()
            .filter(|_| focus_handle.is_focused(window));
        let selection = prepaint.selection.take();
        let atom_elements = &mut prepaint.atom_elements;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = selection {
                window.paint_quad(selection)
            }
            for segment in &layout.segments {
                if let LaidSegment::Text { line, x, .. } = segment {
                    let _ = line.paint(
                        point(bounds.left() + *x - scroll, bounds.top()),
                        line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
            }
            for element in atom_elements.iter_mut() {
                element.paint(window, cx);
            }
            if let Some(cursor) = cursor {
                window.paint_quad(cursor);
            }
        });

        let text_fallbacks = std::mem::take(&mut prepaint.text_fallbacks);
        self.input.update(cx, |input, _cx| {
            input.last_layout = Some(layout);
            input.last_bounds = Some(bounds);
            input.scroll_x = scroll;
            input.atom_text_fallbacks = text_fallbacks;
        });
    }
}

impl Render for InputState {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let multiline = self.multiline;
        let selecting = self.is_selecting;
        div()
            .flex()
            .flex_grow(1.0)
            .w_full()
            .min_w_0()
            .key_context(if multiline {
                "TextInput TextArea"
            } else {
                KEY_CONTEXT
            })
            .when(multiline, |input| {
                input
                    .on_action(cx.listener(Self::newline))
                    .on_action(cx.listener(Self::shift_newline))
                    .on_action(cx.listener(Self::up))
                    .on_action(cx.listener(Self::down))
                    .on_action(cx.listener(Self::select_up))
                    .on_action(cx.listener(Self::select_down))
            })
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy_action))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::document_start))
            .on_action(cx.listener(Self::document_end))
            .on_action(cx.listener(Self::select_document_start))
            .on_action(cx.listener(Self::select_document_end))
            .on_action(cx.listener(Self::delete_word_left))
            .on_action(cx.listener(Self::delete_word_right))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::focus_next))
            .on_action(cx.listener(Self::focus_previous))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_right_mouse_down))
            .on_mouse_move(cx.listener(Self::track_hover))
            .on_mouse_exit(cx.listener(Self::clear_hover))
            .when(selecting, |input| {
                let entity = cx.entity();
                input.child(
                    canvas(
                        |_bounds, _window, _cx| {},
                        move |_bounds, (), window, _cx| {
                            let move_entity = entity.clone();
                            window.on_mouse_event(
                                move |event: &MouseMoveEvent, phase, window, cx| {
                                    if phase != DispatchPhase::Bubble {
                                        return;
                                    }
                                    move_entity.update(cx, |input, cx| {
                                        input.drag_select(event.position, window, cx)
                                    });
                                },
                            );
                            let up_entity = entity.clone();
                            window.on_mouse_event(
                                move |_event: &MouseUpEvent, phase, _window, cx| {
                                    if phase != DispatchPhase::Bubble {
                                        return;
                                    }
                                    up_entity.update(cx, |input, cx| input.stop_selecting(cx));
                                },
                            );
                        },
                    )
                    .absolute()
                    .size_0(),
                )
            })
            .map(|input| {
                if multiline {
                    input.child(MultilineElement { input: cx.entity() })
                } else {
                    input.child(TextElement { input: cx.entity() })
                }
            })
    }
}

impl Focusable for InputState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

pub fn truncate_utf16(text: &str, max_units: usize) -> &str {
    let mut units = 0;
    for (index, character) in text.char_indices() {
        units += character.len_utf16();
        if units > max_units {
            return &text[..index];
        }
    }
    text
}

pub fn number_key_allowed(value: &str, cursor: usize, typed: &str) -> bool {
    match typed {
        "-" => cursor == 0 && !value.contains('-'),
        "." => !value.contains('.'),
        _ => !typed.is_empty() && typed.chars().all(|character| character.is_ascii_digit()),
    }
}

pub fn number_paste_allowed(pasted: &str) -> bool {
    let unsigned = pasted.strip_prefix('-').unwrap_or(pasted);
    let mut parts = unsigned.splitn(2, '.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next().unwrap_or_default();
    let shape_matches = whole.chars().all(|character| character.is_ascii_digit())
        && fraction.chars().all(|character| character.is_ascii_digit());
    shape_matches && !(whole.is_empty() && fraction.is_empty())
}

pub fn word_range_at(text: &str, offset: usize) -> Range<usize> {
    let offset = offset.min(text.len());
    let mut last = 0..0;
    for (start, segment) in text.split_word_bound_indices() {
        let end = start + segment.len();
        last = start..end;
        if offset < end {
            return start..end;
        }
    }
    last
}

#[cfg(test)]
mod word_tests {
    use super::*;

    #[test]
    fn word_moves_match_native_windows_inputs() {
        let text = "hello big  world";
        assert_eq!(previous_word_start(text, text.len()), 11);
        assert_eq!(previous_word_start(text, 11), 6);
        assert_eq!(previous_word_start(text, 3), 0);
        assert_eq!(next_word_start(text, 0), 6);
        assert_eq!(next_word_start(text, 6), 11);
        assert_eq!(next_word_start(text, 11), text.len());
    }

    #[test]
    fn triple_click_selects_the_paragraph() {
        let text = "one\ntwo three\nfour";
        assert_eq!(paragraph_range_at(text, 6), 4..13);
        assert_eq!(paragraph_range_at(text, 0), 0..3);
        assert_eq!(paragraph_range_at(text, text.len()), 14..18);
    }

    #[test]
    fn double_click_selects_the_word_under_the_cursor() {
        let text = "hello brave world";
        assert_eq!(word_range_at(text, 7), 6..11);
        assert_eq!(word_range_at(text, 5), 5..6);
        assert_eq!(word_range_at(text, text.len()), 12..17);
        assert_eq!(word_range_at("", 0), 0..0);
    }

    #[test]
    fn max_length_truncates_like_the_native_attribute() {
        assert_eq!(truncate_utf16("hello", 3), "hel");
        assert_eq!(truncate_utf16("h\u{1F600}x", 2), "h");
        assert_eq!(truncate_utf16("abc", 10), "abc");
        assert_eq!(truncate_utf16("abc", 0), "");
    }

    #[test]
    fn runs_are_sliced_to_the_text_between_atoms() {
        let run = |len: usize| TextRun {
            len,
            font: gpui::font("Rubik"),
            letter_spacing: Default::default(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = [run(4), run(6)];
        let lengths: Vec<usize> = slice_runs(&runs, &(2..7))
            .iter()
            .map(|sliced| sliced.len)
            .collect();
        assert_eq!(lengths, vec![2, 3]);
        assert!(slice_runs(&runs, &(10..10)).is_empty());
    }
}
