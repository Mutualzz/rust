mod helpers;

pub use helpers::{DateTimeFields, DateTimeSegment, Meridiem};

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime};
use gpui::{
    AnyElement, App, Bounds, Context, Div, ElementId, EventEmitter, FocusHandle, Focusable,
    FontWeight, Hsla, KeyDownEvent, MouseButton, Pixels, ScrollHandle, SharedString, Stateful,
    Window, WindowAppearance, anchored, canvas, deferred, div, point, prelude::*, px, rgb, rgba,
};
use gpui_phosphor::{Icon, IconName, Weight};

use helpers::{
    DATE_SEGMENTS, SEGMENTS, TIME_SEGMENTS, add_months, calendar_days, first_of_month,
    neighbour_segment_in, separator_after,
};

const FIELD_HIGHLIGHT: u32 = 0x0078d4;
const INDICATOR_SIZE: f32 = 16.0;
const INDICATOR_GAP: f32 = 6.0;
const PICKER_PRIORITY: usize = 3;
const PICKER_GAP: f32 = 2.0;
const PICKER_RADIUS: f32 = 2.0;
const PICKER_FONT_SIZE: f32 = 12.0;
const CALENDAR_PADDING: f32 = 10.0;
const HEADER_HEIGHT: f32 = 24.0;
const HEADER_MARGIN: f32 = 10.0;
const NAVIGATION_WIDTH: f32 = 28.0;
const NAVIGATION_GAP: f32 = 4.0;
const DISCLOSURE_SIZE: f32 = 8.0;
const WEEKDAY_HEADER_HEIGHT: f32 = 29.0;
const DAY_CELL_SIZE: f32 = 28.0;
const DAY_RADIUS: f32 = 2.0;
const FOOTER_MARGIN: f32 = 12.0;
const FOOTER_BUTTON_HEIGHT: f32 = 20.0;
const FOOTER_INSET: f32 = 10.0;
const FOOTER_BUTTON_PADDING: f32 = 4.0;
const TIME_TOP: f32 = 12.0;
const TIME_RIGHT: f32 = 3.0;
const TIME_HEIGHT: f32 = 254.0;
const TIME_COLUMN_WIDTH: f32 = 52.0;
const TIME_COLUMN_MARGIN: f32 = 2.0;
const TIME_CELL_HEIGHT: f32 = 36.0;
const TIME_CELL_BORDER: f32 = 2.0;
const TIME_FONT_SIZE: f32 = 14.0;
const YEAR_LIST_HEIGHT: f32 = 227.0;
const YEAR_LABEL_HEIGHT: f32 = 24.0;
const YEAR_LABEL_PADDING: f32 = 8.0;
const MONTH_BUTTON_HEIGHT: f32 = 32.0;
const YEAR_LIST_FIRST: i32 = 1900;
const YEAR_LIST_LAST: i32 = 2200;
const WEEKDAY_LABELS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
const SHORT_MONTH_LABELS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy)]
struct PickerColors {
    background: Hsla,
    border: Hsla,
    separator: Hsla,
    text: Hsla,
    muted_day: Hsla,
    today_border: Hsla,
    selected_background: Hsla,
    selected_text: Hsla,
    selected_border: Hsla,
    hover_background: Hsla,
    hover_text: Option<Hsla>,
    hover_border: Hsla,
    disabled_text: Hsla,
    action_text: Hsla,
    action_hover: Hsla,
    year_label: Hsla,
}

fn picker_colors(appearance: WindowAppearance) -> PickerColors {
    match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => PickerColors {
            background: rgb(0x3b3b3b).into(),
            border: rgb(0x858585).into(),
            separator: rgb(0xcecece).into(),
            text: rgb(0xffffff).into(),
            muted_day: rgb(0xffffff).into(),
            today_border: rgb(0x767676).into(),
            selected_background: rgb(0x99c8ff).into(),
            selected_text: rgb(0x3b3b3b).into(),
            selected_border: rgb(0xffffff).into(),
            hover_background: rgb(0xd1e6ff).into(),
            hover_text: Some(rgb(0x3b3b3b).into()),
            hover_border: rgb(0xffffff).into(),
            disabled_text: rgba(0xffffff4d).into(),
            action_text: rgb(0x99c8ff).into(),
            action_hover: rgb(0x545454).into(),
            year_label: rgb(0x3b3b3b).into(),
        },
        _ => PickerColors {
            background: rgb(0xffffff).into(),
            border: rgb(0xbfbfbf).into(),
            separator: rgb(0xcecece).into(),
            text: rgb(0x101010).into(),
            muted_day: rgb(0x767676).into(),
            today_border: rgb(0x767676).into(),
            selected_background: rgb(0x0075ff).into(),
            selected_text: rgb(0xffffff).into(),
            selected_border: rgb(0x0075ff).into(),
            hover_background: rgba(0x0075ff4d).into(),
            hover_text: None,
            hover_border: rgb(0x000000).into(),
            disabled_text: rgba(0x1010104d).into(),
            action_text: rgb(0x0078d4).into(),
            action_hover: rgba(0x0075ff4d).into(),
            year_label: rgb(0xefefef).into(),
        },
    }
}

pub enum DateTimeInputEvent {
    Changed,
}

pub type DateTimeChangeHandler = std::rc::Rc<dyn Fn(Option<NaiveDateTime>, &mut App)>;

struct PickerState {
    focus_handle: FocusHandle,
    view_month: NaiveDate,
    initial: DateTimeFields,
    year_list: Option<i32>,
    year_scroll: ScrollHandle,
    hour_scroll: ScrollHandle,
    minute_scroll: ScrollHandle,
}

pub struct DateTimeInputState {
    id: SharedString,
    focus_handle: FocusHandle,
    fields: DateTimeFields,
    typed: String,
    segment: Option<DateTimeSegment>,
    min: Option<NaiveDateTime>,
    picker: Option<PickerState>,
    field_bounds: Option<Bounds<Pixels>>,
    on_change: Option<DateTimeChangeHandler>,
    date_only: bool,
    time_only: bool,
}

impl EventEmitter<DateTimeInputEvent> for DateTimeInputState {}

impl Focusable for DateTimeInputState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

impl DateTimeInputState {
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            id: id.into(),
            focus_handle: cx.focus_handle().tab_stop(true),
            fields: DateTimeFields::default(),
            typed: String::new(),
            segment: None,
            min: None,
            picker: None,
            field_bounds: None,
            on_change: None,
            date_only: false,
            time_only: false,
        }
    }

    pub fn with_date_only(mut self) -> Self {
        self.date_only = true;
        self
    }

    pub fn with_time_only(mut self) -> Self {
        self.time_only = true;
        self
    }

    fn segments(&self) -> &'static [DateTimeSegment] {
        if self.time_only {
            &TIME_SEGMENTS
        } else if self.date_only {
            &DATE_SEGMENTS
        } else {
            &SEGMENTS
        }
    }

    pub fn date(&self) -> Option<NaiveDate> {
        self.fields.date()
    }

    fn current_value(&self) -> Option<NaiveDateTime> {
        if self.time_only {
            self.fields
                .time()
                .map(|time| NaiveDate::default().and_time(time))
        } else if self.date_only {
            self.fields
                .date()
                .map(|date| date.and_time(chrono::NaiveTime::MIN))
        } else {
            self.fields.value()
        }
    }

    pub fn set_on_change(&mut self, on_change: Option<DateTimeChangeHandler>) {
        self.on_change = on_change;
    }

    pub fn is_editing(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window) || self.picker.is_some()
    }

    pub fn with_min(mut self, min: Option<NaiveDateTime>) -> Self {
        self.min = min;
        self
    }

    pub fn set_min(&mut self, min: Option<NaiveDateTime>, cx: &mut Context<Self>) {
        if self.min != min {
            self.min = min;
            cx.notify();
        }
    }

    pub fn value(&self) -> Option<NaiveDateTime> {
        self.current_value()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn set_value(&mut self, value: Option<NaiveDateTime>, cx: &mut Context<Self>) {
        let fields = value.map(DateTimeFields::from_value).unwrap_or_default();
        self.typed.clear();
        if self.fields != fields {
            self.fields = fields;
            cx.notify();
        }
    }

    fn update_fields(&mut self, cx: &mut Context<Self>, update: impl FnOnce(&mut DateTimeFields)) {
        let previous = self.fields;
        update(&mut self.fields);
        if self.fields != previous {
            cx.emit(DateTimeInputEvent::Changed);
            if let Some(on_change) = self.on_change.clone() {
                on_change(self.current_value(), cx);
            }
        }
        cx.notify();
    }

    fn focus_segment(&mut self, segment: DateTimeSegment, cx: &mut Context<Self>) {
        if self.segment != Some(segment) {
            self.typed.clear();
            self.segment = Some(segment);
            cx.notify();
        }
    }

    fn on_field_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let segment = self.segment.unwrap_or(DateTimeSegment::Month);
        match keystroke.key.as_str() {
            "down" if modifiers.alt => self.open_picker(window, cx),
            "left" => {
                if let Some(previous) = neighbour_segment_in(self.segments(), segment, false) {
                    self.focus_segment(previous, cx);
                }
            }
            "right" => {
                if let Some(next) = neighbour_segment_in(self.segments(), segment, true) {
                    self.focus_segment(next, cx);
                }
            }
            "up" | "down" => {
                let up = keystroke.key == "up";
                self.typed.clear();
                self.segment = Some(segment);
                self.update_fields(cx, |fields| fields.step(segment, up, now()));
            }
            "backspace" | "delete" => {
                self.typed.clear();
                self.segment = Some(segment);
                self.update_fields(cx, |fields| fields.clear_segment(segment));
            }
            "tab" => match neighbour_segment_in(self.segments(), segment, !modifiers.shift) {
                Some(next) => self.focus_segment(next, cx),
                None => {
                    self.segment = None;
                    self.typed.clear();
                    if modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                }
            },
            _ => {
                let Some(character) = keystroke
                    .key_char
                    .as_deref()
                    .and_then(|text| text.chars().next())
                else {
                    return;
                };
                if modifiers.control || modifiers.alt || modifiers.platform {
                    return;
                }
                let advance = if let Some(digit) = character.to_digit(10) {
                    let mut typed = std::mem::take(&mut self.typed);
                    let mut advance = false;
                    self.update_fields(cx, |fields| {
                        advance = fields.type_digit(segment, digit, &mut typed);
                    });
                    self.typed = typed;
                    advance
                } else if segment == DateTimeSegment::Meridiem {
                    let mut matched = false;
                    self.update_fields(cx, |fields| matched = fields.type_meridiem(character));
                    matched
                } else {
                    return;
                };
                self.segment = Some(segment);
                if advance && let Some(next) = neighbour_segment_in(self.segments(), segment, true)
                {
                    self.focus_segment(next, cx);
                }
            }
        }
        cx.stop_propagation();
    }

    fn open_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.is_some() {
            self.close_picker(window, cx);
            return;
        }
        let view_month = first_of_month(self.fields.date().unwrap_or_else(|| now().date()));
        let hour_scroll = ScrollHandle::new();
        let minute_scroll = ScrollHandle::new();
        if let Some(hour) = self.fields.hour {
            hour_scroll.scroll_to_item(hour.saturating_sub(1) as usize);
        }
        if let Some(minute) = self.fields.minute {
            minute_scroll.scroll_to_item(minute as usize);
        }
        let picker = PickerState {
            focus_handle: cx.focus_handle(),
            view_month,
            initial: self.fields,
            year_list: None,
            year_scroll: ScrollHandle::new(),
            hour_scroll,
            minute_scroll,
        };
        window.focus(&picker.focus_handle, cx);
        self.picker = Some(picker);
        cx.notify();
    }

    fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picker.take().is_some() {
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    fn select_date(&mut self, date: NaiveDate, cx: &mut Context<Self>) {
        if let Some(picker) = self.picker.as_mut() {
            picker.view_month = first_of_month(date);
        }
        self.update_fields(cx, |fields| fields.set_date(date));
        if self.date_only {
            self.picker = None;
            cx.notify();
        }
    }

    fn is_disabled_date(&self, date: NaiveDate) -> bool {
        self.min.is_some_and(|min| date < min.date())
    }

    fn on_picker_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.picker.as_mut() else {
            return;
        };
        if picker.year_list.is_some() {
            if event.keystroke.key == "escape" {
                picker.year_list = None;
                cx.notify();
                cx.stop_propagation();
            }
            return;
        }
        let selected = self.fields.date().unwrap_or_else(|| now().date());
        let next = match event.keystroke.key.as_str() {
            "escape" => {
                let initial = picker.initial;
                self.update_fields(cx, |fields| *fields = initial);
                self.close_picker(window, cx);
                cx.stop_propagation();
                return;
            }
            "enter" => {
                self.close_picker(window, cx);
                cx.stop_propagation();
                return;
            }
            _ if self.time_only => return,
            "left" => selected - chrono::Duration::days(1),
            "right" => selected + chrono::Duration::days(1),
            "up" => selected - chrono::Duration::days(7),
            "down" => selected + chrono::Duration::days(7),
            "pageup" => shift_month(selected, -1),
            "pagedown" => shift_month(selected, 1),
            "home" => first_of_month(selected),
            "end" => add_months(first_of_month(selected), 1) - chrono::Duration::days(1),
            _ => return,
        };
        if !self.is_disabled_date(next) {
            self.select_date(next, cx);
        }
        cx.stop_propagation();
    }

    fn render_segments(&self, focused: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let highlight: Hsla = rgb(FIELD_HIGHLIGHT).into();
        let white: Hsla = rgb(0xffffff).into();
        let segments = self.segments();
        let last_segment = segments.last().copied();
        segments
            .iter()
            .flat_map(|segment| {
                let segment = *segment;
                let is_active = focused && self.segment == Some(segment);
                let typed = is_active.then_some(self.typed.as_str());
                let text = self.fields.segment_text(segment, typed);
                let cell = div()
                    .id(SharedString::from(format!("{}-{segment:?}", self.id)))
                    .when(is_active, |cell| cell.bg(highlight).text_color(white))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |state, _event, window, cx| {
                            window.focus(&state.focus_handle, cx);
                            state.focus_segment(segment, cx);
                        }),
                    )
                    .child(text)
                    .into_any_element();
                let separator = if Some(segment) == last_segment {
                    ""
                } else {
                    separator_after(segment)
                };
                let separator = (!separator.is_empty()).then(|| {
                    div()
                        .whitespace_nowrap()
                        .child(separator)
                        .into_any_element()
                });
                std::iter::once(cell).chain(separator)
            })
            .collect()
    }

    fn render_picker(&self, colors: PickerColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let picker = self.picker.as_ref()?;
        let field = self.field_bounds?;
        Some(
            deferred(
                anchored()
                    .attach(field, gpui::Anchor::BottomLeft)
                    .anchor(gpui::Anchor::TopLeft)
                    .offset(point(px(0.0), px(PICKER_GAP)))
                    .snap_to_window()
                    .child(
                        div()
                            .id(SharedString::from(format!("{}-picker", self.id)))
                            .track_focus(&picker.focus_handle)
                            .on_key_down(cx.listener(Self::on_picker_key))
                            .on_mouse_down_out(cx.listener(|state, _event, window, cx| {
                                state.close_picker(window, cx);
                            }))
                            .relative()
                            .flex()
                            .flex_row()
                            .bg(colors.background)
                            .border_1()
                            .border_color(colors.border)
                            .rounded(px(PICKER_RADIUS))
                            .text_size(px(PICKER_FONT_SIZE))
                            .text_color(colors.text)
                            .when(!self.time_only, |picker_box| {
                                picker_box.child(self.render_calendar(picker, colors, cx))
                            })
                            .when(!self.date_only, |picker_box| {
                                picker_box.child(self.render_time_columns(picker, colors, cx))
                            })
                            .child(crate::occluder()),
                    ),
            )
            .with_priority(PICKER_PRIORITY)
            .into_any_element(),
        )
    }

    fn picker_button(&self, suffix: &str, colors: PickerColors) -> Stateful<Div> {
        div()
            .id(SharedString::from(format!("{}-{suffix}", self.id)))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .border_1()
            .border_color(gpui::transparent_black())
            .rounded(px(DAY_RADIUS))
            .hover(move |style| {
                style
                    .bg(colors.hover_background)
                    .border_color(colors.hover_border)
            })
    }

    fn render_calendar(
        &self,
        picker: &PickerState,
        colors: PickerColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view_month = picker.view_month;
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(HEADER_HEIGHT))
            .mb(px(HEADER_MARGIN))
            .child(
                div().flex_1().flex().child(
                    div()
                        .id(SharedString::from(format!("{}-month-button", self.id)))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(NAVIGATION_GAP))
                        .h(px(HEADER_HEIGHT))
                        .cursor_pointer()
                        .font_weight(FontWeight::BOLD)
                        .child(view_month.format("%B %Y").to_string())
                        .child(
                            Icon::new(IconName::CaretDown)
                                .weight(Weight::Fill)
                                .size(px(DISCLOSURE_SIZE)),
                        )
                        .on_click(cx.listener(move |state, _event, _window, cx| {
                            let Some(picker) = state.picker.as_mut() else {
                                return;
                            };
                            if picker.year_list.is_some() {
                                picker.year_list = None;
                            } else {
                                let year = picker.view_month.year();
                                picker.year_list = Some(year);
                                picker
                                    .year_scroll
                                    .scroll_to_item((year - YEAR_LIST_FIRST).max(0) as usize);
                            }
                            cx.notify();
                        })),
                ),
            )
            .children(
                [
                    ("previous-month", IconName::ArrowUp, -1),
                    ("next-month", IconName::ArrowDown, 1),
                ]
                .map(|(suffix, icon, delta)| {
                    self.picker_button(suffix, colors)
                        .w(px(NAVIGATION_WIDTH))
                        .h(px(HEADER_HEIGHT))
                        .ml(px(NAVIGATION_GAP))
                        .child(Icon::new(icon).size(px(PICKER_FONT_SIZE)))
                        .on_click(cx.listener(move |state, _event, _window, cx| {
                            if let Some(picker) = state.picker.as_mut() {
                                picker.view_month = add_months(picker.view_month, delta);
                                cx.notify();
                            }
                        }))
                }),
            );
        let body = match picker.year_list {
            Some(expanded) => self.render_year_list(picker, expanded, colors, cx),
            None => self.render_day_grid(view_month, colors, cx),
        };
        let footer = div()
            .flex()
            .flex_row()
            .justify_between()
            .px(px(FOOTER_INSET))
            .mt(px(FOOTER_MARGIN))
            .children(
                [("clear", "Clear"), ("today", "Today")].map(|(suffix, label)| {
                    div()
                        .id(SharedString::from(format!("{}-{suffix}", self.id)))
                        .h(px(FOOTER_BUTTON_HEIGHT))
                        .px(px(FOOTER_BUTTON_PADDING))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .rounded(px(DAY_RADIUS))
                        .text_color(colors.action_text)
                        .hover(move |style| style.bg(colors.action_hover))
                        .child(label)
                        .on_click(cx.listener(move |state, _event, window, cx| {
                            if suffix == "clear" {
                                state.update_fields(cx, |fields| {
                                    *fields = DateTimeFields::default()
                                });
                                state.close_picker(window, cx);
                            } else {
                                state.select_date(now().date(), cx);
                            }
                        }))
                }),
            );
        div()
            .flex()
            .flex_col()
            .p(px(CALENDAR_PADDING))
            .pb(px(FOOTER_MARGIN))
            .border_r_1()
            .border_color(colors.separator)
            .child(header)
            .child(body)
            .child(footer)
            .into_any_element()
    }

    fn render_day_grid(
        &self,
        view_month: NaiveDate,
        colors: PickerColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let today = now().date();
        let selected = self.fields.date();
        let weekdays = div()
            .flex()
            .flex_row()
            .h(px(WEEKDAY_HEADER_HEIGHT))
            .children(WEEKDAY_LABELS.map(|label| {
                div()
                    .w(px(DAY_CELL_SIZE))
                    .h(px(DAY_CELL_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(label)
            }));
        let days = calendar_days(view_month);
        let rows = days.chunks(7).map(|week| {
            div().flex().flex_row().children(week.iter().map(|date| {
                let date = *date;
                let is_selected = selected == Some(date);
                let is_disabled = self.is_disabled_date(date);
                let in_month = date.month() == view_month.month();
                let text = if is_disabled {
                    colors.disabled_text
                } else if is_selected {
                    colors.selected_text
                } else if in_month {
                    colors.text
                } else {
                    colors.muted_day
                };
                div()
                    .id(SharedString::from(format!("{}-day-{date}", self.id)))
                    .w(px(DAY_CELL_SIZE))
                    .h(px(DAY_CELL_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .rounded(px(DAY_RADIUS))
                    .text_color(text)
                    .map(|cell| {
                        if is_selected {
                            cell.bg(colors.selected_background)
                                .border_color(colors.selected_border)
                                .font_weight(FontWeight::BOLD)
                        } else if date == today {
                            cell.border_color(colors.today_border)
                        } else {
                            cell.border_color(gpui::transparent_black())
                        }
                    })
                    .when(!is_disabled, |cell| {
                        cell.cursor_pointer()
                            .when(!is_selected, |cell| {
                                cell.hover(move |style| {
                                    let style = style
                                        .bg(colors.hover_background)
                                        .border_color(colors.hover_border);
                                    match colors.hover_text {
                                        Some(color) => style.text_color(color),
                                        None => style,
                                    }
                                })
                            })
                            .on_click(cx.listener(move |state, _event, _window, cx| {
                                state.select_date(date, cx);
                            }))
                    })
                    .child(date.day().to_string())
            }))
        });
        div()
            .flex()
            .flex_col()
            .child(weekdays)
            .children(rows)
            .into_any_element()
    }

    fn render_year_list(
        &self,
        picker: &PickerState,
        expanded: i32,
        colors: PickerColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view_month = picker.view_month;
        let today = now().date();
        let min_month = self.min.map(|min| first_of_month(min.date()));
        div()
            .id(SharedString::from(format!("{}-year-list", self.id)))
            .w(px(DAY_CELL_SIZE * 7.0))
            .h(px(YEAR_LIST_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&picker.year_scroll)
            .children((YEAR_LIST_FIRST..=YEAR_LIST_LAST).map(|year| {
                let label = div()
                    .id(SharedString::from(format!("{}-year-{year}", self.id)))
                    .h(px(YEAR_LABEL_HEIGHT))
                    .flex()
                    .items_center()
                    .pl(px(YEAR_LABEL_PADDING))
                    .border_b_1()
                    .border_color(colors.separator)
                    .mb(px(1.0))
                    .bg(colors.year_label)
                    .cursor_pointer()
                    .child(year.to_string())
                    .on_click(cx.listener(move |state, _event, _window, cx| {
                        if let Some(picker) = state.picker.as_mut() {
                            picker.year_list = Some(year);
                            cx.notify();
                        }
                    }));
                let months = (year == expanded).then(|| {
                    div().flex().flex_col().children((0..3).map(|row| {
                        div().flex().flex_row().children((0..4).map(|column| {
                            let month_index = row * 4 + column;
                            let month = NaiveDate::from_ymd_opt(year, month_index + 1, 1)
                                .unwrap_or(view_month);
                            let is_selected = month == view_month;
                            let is_disabled = min_month.is_some_and(|min| month < min);
                            let is_current = month == first_of_month(today);
                            div()
                                .id(SharedString::from(format!(
                                    "{}-month-{year}-{month_index}",
                                    self.id
                                )))
                                .flex_1()
                                .h(px(MONTH_BUTTON_HEIGHT))
                                .flex()
                                .items_center()
                                .justify_center()
                                .border_1()
                                .rounded(px(DAY_RADIUS))
                                .map(|cell| {
                                    if is_selected {
                                        cell.bg(colors.selected_background)
                                            .text_color(colors.selected_text)
                                            .border_color(colors.selected_border)
                                    } else if is_current {
                                        cell.border_color(colors.today_border)
                                    } else {
                                        cell.border_color(gpui::transparent_black())
                                    }
                                })
                                .when(is_disabled, |cell| cell.text_color(colors.disabled_text))
                                .when(!is_disabled, |cell| {
                                    cell.cursor_pointer()
                                        .hover(move |style| style.bg(colors.hover_background))
                                        .on_click(cx.listener(move |state, _event, _window, cx| {
                                            if let Some(picker) = state.picker.as_mut() {
                                                picker.view_month = month;
                                                picker.year_list = None;
                                                cx.notify();
                                            }
                                        }))
                                })
                                .child(SHORT_MONTH_LABELS[month_index as usize])
                        }))
                    }))
                });
                div().flex().flex_col().child(label).children(months)
            }))
            .into_any_element()
    }

    fn time_column(
        &self,
        suffix: &str,
        scroll: &ScrollHandle,
        cells: Vec<(String, bool, TimeCell)>,
        colors: PickerColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(SharedString::from(format!("{}-{suffix}", self.id)))
            .w(px(TIME_COLUMN_WIDTH))
            .h_full()
            .m(px(TIME_COLUMN_MARGIN))
            .overflow_y_scroll()
            .track_scroll(scroll)
            .children(
                cells
                    .into_iter()
                    .enumerate()
                    .map(|(index, (label, is_selected, cell))| {
                        div()
                            .id(ElementId::Name(
                                format!("{}-{suffix}-{index}", self.id).into(),
                            ))
                            .w(px(TIME_COLUMN_WIDTH))
                            .h(px(TIME_CELL_HEIGHT))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .border(px(TIME_CELL_BORDER))
                            .border_color(gpui::transparent_black())
                            .rounded(px(DAY_RADIUS))
                            .text_size(px(TIME_FONT_SIZE))
                            .cursor_pointer()
                            .map(|element| {
                                if is_selected {
                                    element
                                        .bg(colors.selected_background)
                                        .text_color(colors.selected_text)
                                        .font_weight(FontWeight::BOLD)
                                } else {
                                    element.hover(move |style| {
                                        let style = style.bg(colors.hover_background);
                                        match colors.hover_text {
                                            Some(color) => style.text_color(color),
                                            None => style,
                                        }
                                    })
                                }
                            })
                            .on_click(cx.listener(move |state, _event, _window, cx| {
                                state.update_fields(cx, |fields| cell.apply(fields));
                            }))
                            .child(label)
                    }),
            )
            .into_any_element()
    }

    fn render_time_columns(
        &self,
        picker: &PickerState,
        colors: PickerColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hours = (1..=12)
            .map(|hour| {
                (
                    format!("{hour:02}"),
                    self.fields.hour == Some(hour),
                    TimeCell::Hour(hour),
                )
            })
            .collect();
        let minutes = (0..60)
            .map(|minute| {
                (
                    format!("{minute:02}"),
                    self.fields.minute == Some(minute),
                    TimeCell::Minute(minute),
                )
            })
            .collect();
        let meridiems = [Meridiem::Am, Meridiem::Pm]
            .map(|meridiem| {
                (
                    meridiem.label().to_owned(),
                    self.fields.meridiem == Some(meridiem),
                    TimeCell::Meridiem(meridiem),
                )
            })
            .into_iter()
            .collect();
        div()
            .pt(px(TIME_TOP))
            .pr(px(TIME_RIGHT))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .h(px(TIME_HEIGHT))
                    .child(self.time_column("hours", &picker.hour_scroll, hours, colors, cx))
                    .child(self.time_column("minutes", &picker.minute_scroll, minutes, colors, cx))
                    .child(self.time_column(
                        "meridiem",
                        &ScrollHandle::new(),
                        meridiems,
                        colors,
                        cx,
                    )),
            )
            .into_any_element()
    }
}

#[derive(Clone, Copy)]
enum TimeCell {
    Hour(u32),
    Minute(u32),
    Meridiem(Meridiem),
}

impl TimeCell {
    fn apply(self, fields: &mut DateTimeFields) {
        match self {
            Self::Hour(hour) => fields.hour = Some(hour),
            Self::Minute(minute) => fields.minute = Some(minute),
            Self::Meridiem(meridiem) => fields.meridiem = Some(meridiem),
        }
    }
}

fn shift_month(date: NaiveDate, delta: i32) -> NaiveDate {
    let month = add_months(first_of_month(date), delta);
    let last_day = add_months(month, 1) - chrono::Duration::days(1);
    month
        .with_day(date.day().min(last_day.day()))
        .unwrap_or(month)
}

impl Render for DateTimeInputState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        if !focused && self.picker.is_none() && self.segment.is_some() {
            self.segment = None;
            self.typed.clear();
        }
        let colors = picker_colors(window.appearance());
        let segments = self.render_segments(focused, cx);
        let picker = self.render_picker(colors, cx);
        let entity = cx.entity();
        div()
            .id(self.id.clone())
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_field_key))
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .child(
                canvas(
                    move |bounds, _window, cx| {
                        entity.update(cx, |state, _cx| state.field_bounds = Some(bounds));
                    },
                    |_bounds, _state, _window, _cx| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .items_center()
                    .whitespace_nowrap()
                    .children(segments),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{}-indicator", self.id)))
                    .flex_none()
                    .ml(px(INDICATOR_GAP))
                    .cursor_pointer()
                    .child(
                        Icon::new(if self.time_only {
                            IconName::Clock
                        } else {
                            IconName::CalendarBlank
                        })
                        .size(px(INDICATOR_SIZE)),
                    )
                    .on_click(cx.listener(|state, _event, window, cx| {
                        state.open_picker(window, cx);
                    })),
            )
            .children(picker)
    }
}
