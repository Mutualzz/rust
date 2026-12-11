mod helpers;

pub use helpers::{
    is_time_range_disabled, next_enabled_index, to_hours_24, twelve_hour_options,
    twenty_four_hour_options, with_time,
};

use std::rc::Rc;

use chrono::{Local, NaiveDateTime, Timelike};
use gpui::{
    App, ElementId, Entity, FocusHandle, KeyDownEvent, MouseButton, ScrollHandle, SharedString,
    Window, accesskit::Role, div, point, prelude::*, px,
};
use mutualzz_ui_core::{Color, ColorValue, theme_spacing};

use crate::calendar::{
    CalendarChangeHandler, HourCycle, PickerCellState, PickerColors, calendar_locale,
    locale_hour_cycle, move_focus_on_tab, picker_cell, picker_colors,
};
use crate::typography::StyledNumerals;
use crate::ui_labels::{ui_labels, ui_locale};

const PICKER_HEIGHT: f32 = 264.0;
const OPTION_HEIGHT: f32 = 32.0;
const OPTION_GAP: f32 = 0.5;
const COLUMN_WIDTH: f32 = 44.0;
const COLUMN_GAP: f32 = 1.0;
const OPTION_FONT_SIZE: f32 = 13.0;

#[derive(IntoElement)]
pub struct TimePicker {
    id: ElementId,
    value: Option<NaiveDateTime>,
    min: Option<NaiveDateTime>,
    max: Option<NaiveDateTime>,
    locale: Option<SharedString>,
    hour_cycle: Option<HourCycle>,
    color: ColorValue,
    auto_focus: bool,
    on_change: Option<CalendarChangeHandler>,
}

impl TimePicker {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            min: None,
            max: None,
            locale: None,
            hour_cycle: None,
            color: ColorValue::Theme(Color::Primary),
            auto_focus: false,
            on_change: None,
        }
    }

    pub fn value(mut self, value: Option<NaiveDateTime>) -> Self {
        self.value = value;
        self
    }

    pub fn min(mut self, min: Option<NaiveDateTime>) -> Self {
        self.min = min;
        self
    }

    pub fn max(mut self, max: Option<NaiveDateTime>) -> Self {
        self.max = max;
        self
    }

    pub fn locale(mut self, locale: Option<SharedString>) -> Self {
        self.locale = locale;
        self
    }

    pub fn hour_cycle(mut self, hour_cycle: Option<HourCycle>) -> Self {
        self.hour_cycle = hour_cycle;
        self
    }

    pub fn color(mut self, color: ColorValue) -> Self {
        self.color = color;
        self
    }

    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(NaiveDateTime, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

struct TimeColumnState {
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
    focused_index: Option<usize>,
}

struct TimePickerState {
    columns: Vec<TimeColumnState>,
    auto_focused: bool,
    centered: bool,
    keyboard_focus: bool,
}

struct TimeOption {
    label: SharedString,
    selected: bool,
    disabled: bool,
    result: NaiveDateTime,
}

fn pad_time_number(value: u32) -> SharedString {
    format!("{value:02}").into()
}

fn centered_offset(index: usize) -> f32 {
    let option_top = index as f32 * (OPTION_HEIGHT + f32::from(theme_spacing(OPTION_GAP)));
    (option_top - (PICKER_HEIGHT - OPTION_HEIGHT) / 2.0).max(0.0)
}

struct TimeColumn {
    index: usize,
    label: SharedString,
    options: Vec<TimeOption>,
}

impl RenderOnce for TimePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, cx| TimePickerState {
            columns: (0..3)
                .map(|_| TimeColumnState {
                    focus_handle: cx.focus_handle().tab_stop(true),
                    scroll: ScrollHandle::new(),
                    focused_index: None,
                })
                .collect(),
            auto_focused: false,
            centered: false,
            keyboard_focus: false,
        });

        let locale_tag = self.locale.clone().or_else(|| ui_locale(cx));
        let locale = calendar_locale(locale_tag.as_deref());
        let twelve_hour = self.hour_cycle.unwrap_or(locale_hour_cycle(locale)) == HourCycle::H12;
        let labels = ui_labels(cx);
        let colors = picker_colors(self.color, cx);

        let base_date = self
            .value
            .map(|value| value.date())
            .unwrap_or_else(|| Local::now().date_naive());
        let selected_hours = self.value.map(|value| value.hour());
        let selected_minutes = self.value.map(|value| value.minute());
        let is_pm = selected_hours.unwrap_or(0) >= 12;
        let range_disabled = |start: NaiveDateTime, end: NaiveDateTime| {
            is_time_range_disabled(start, end, self.min, self.max)
        };

        let hour_options: Vec<u32> = if twelve_hour {
            twelve_hour_options().to_vec()
        } else {
            twenty_four_hour_options().to_vec()
        };
        let hours = hour_options
            .into_iter()
            .map(|hour_option| {
                let hours = to_hours_24(hour_option, twelve_hour, is_pm);
                TimeOption {
                    label: pad_time_number(hour_option),
                    selected: selected_hours == Some(hours),
                    disabled: range_disabled(
                        with_time(base_date, hours, 0),
                        with_time(base_date, hours, 59),
                    ),
                    result: with_time(base_date, hours, selected_minutes.unwrap_or(0)),
                }
            })
            .collect();
        let minutes = (0..60)
            .map(|minutes| {
                let option_time = with_time(base_date, selected_hours.unwrap_or(0), minutes);
                TimeOption {
                    label: pad_time_number(minutes),
                    selected: selected_minutes == Some(minutes),
                    disabled: range_disabled(option_time, option_time),
                    result: option_time,
                }
            })
            .collect();
        let mut columns = vec![
            TimeColumn {
                index: 0,
                label: labels.hours.clone(),
                options: hours,
            },
            TimeColumn {
                index: 1,
                label: labels.minutes.clone(),
                options: minutes,
            },
        ];
        if twelve_hour {
            let periods = [false, true]
                .into_iter()
                .map(|option_is_pm| {
                    let start_hours = if option_is_pm { 12 } else { 0 };
                    TimeOption {
                        label: locale.day_periods[usize::from(option_is_pm)].into(),
                        selected: self.value.is_some() && option_is_pm == is_pm,
                        disabled: range_disabled(
                            with_time(base_date, start_hours, 0),
                            with_time(base_date, start_hours + 11, 59),
                        ),
                        result: with_time(
                            base_date,
                            selected_hours.unwrap_or(0) % 12 + start_hours,
                            selected_minutes.unwrap_or(0),
                        ),
                    }
                })
                .collect();
            columns.push(TimeColumn {
                index: 2,
                label: labels.day_period.clone(),
                options: periods,
            });
        }

        if !state.read(cx).centered {
            for column in &columns {
                if let Some(selected) = column.options.iter().position(|option| option.selected) {
                    state.read(cx).columns[column.index]
                        .scroll
                        .set_offset(point(px(0.0), px(-centered_offset(selected))));
                }
            }
            state.update(cx, |state, _cx| state.centered = true);
        }
        if self.auto_focus && !state.read(cx).auto_focused {
            let hours_focus = state.read(cx).columns[0].focus_handle.clone();
            window.focus(&hours_focus, cx);
            state.update(cx, |state, _cx| state.auto_focused = true);
        }

        let on_change = self.on_change.clone();
        div()
            .id(self.id)
            .flex()
            .flex_row()
            .gap(theme_spacing(COLUMN_GAP))
            .h(px(PICKER_HEIGHT))
            .text_color(colors.text)
            .user_select_none()
            .children(
                columns.into_iter().map(|column| {
                    render_column(column, &state, on_change.clone(), colors, window, cx)
                }),
            )
    }
}

fn render_column(
    column: TimeColumn,
    state: &Entity<TimePickerState>,
    on_change: Option<CalendarChangeHandler>,
    colors: PickerColors,
    window: &Window,
    cx: &App,
) -> gpui::AnyElement {
    let column_index = column.index;
    let (focus_handle, scroll, focused_index, keyboard_focus) = {
        let state = state.read(cx);
        let column_state = &state.columns[column_index];
        (
            column_state.focus_handle.clone(),
            column_state.scroll.clone(),
            column_state.focused_index,
            state.keyboard_focus,
        )
    };
    let selected_index = column.options.iter().position(|option| option.selected);
    let tabbable_index = focused_index.or(selected_index).unwrap_or(0);
    let show_focus_ring = keyboard_focus && focus_handle.is_focused(window);
    let disabled: Vec<bool> = column
        .options
        .iter()
        .map(|option| option.disabled)
        .collect();
    let results: Vec<NaiveDateTime> = column.options.iter().map(|option| option.result).collect();

    let key_state = state.clone();
    let key_scroll = scroll.clone();
    let key_on_change = on_change.clone();
    let mouse_state = state.clone();
    let mouse_focus = focus_handle.clone();
    div()
        .id(ElementId::Name(
            format!("time-column-{column_index}").into(),
        ))
        .role(Role::ListBox)
        .aria_label(column.label)
        .track_focus(&focus_handle)
        .w(px(COLUMN_WIDTH))
        .h_full()
        .flex()
        .flex_col()
        .gap(theme_spacing(OPTION_GAP))
        .overflow_y_scroll()
        .track_scroll(&scroll)
        .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
            window.focus(&mouse_focus, cx);
            mouse_state.update(cx, |state, cx| {
                state.keyboard_focus = false;
                cx.notify();
            });
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if move_focus_on_tab(event, window, cx) {
                return;
            }
            let key = event.keystroke.key.as_str();
            if key == "enter" || key == "space" {
                cx.stop_propagation();
                if !disabled[tabbable_index]
                    && let Some(on_change) = &key_on_change
                {
                    on_change(results[tabbable_index], window, cx);
                }
                return;
            }
            let Some(next) = next_enabled_index(&disabled, tabbable_index, key) else {
                return;
            };
            cx.stop_propagation();
            let Some(next) = next else {
                return;
            };
            key_state.update(cx, |state, cx| {
                state.keyboard_focus = true;
                state.columns[column_index].focused_index = Some(next);
                cx.notify();
            });
            key_scroll.scroll_to_item(next);
            if let Some(on_change) = &key_on_change {
                on_change(results[next], window, cx);
            }
        })
        .children(
            column
                .options
                .into_iter()
                .enumerate()
                .map(|(option_index, option)| {
                    let click_on_change = on_change.clone();
                    let click_state = state.clone();
                    let result = option.result;
                    let option_disabled = option.disabled;
                    let cell = div()
                        .id(ElementId::Name(
                            format!("time-option-{column_index}-{option_index}").into(),
                        ))
                        .role(Role::ListBoxOption)
                        .aria_label(option.label.clone())
                        .aria_selected(option.selected)
                        .flex_none()
                        .h(px(OPTION_HEIGHT))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(OPTION_FONT_SIZE))
                        .tabular_numbers()
                        .on_click(move |_event, window, cx| {
                            if option_disabled {
                                return;
                            }
                            click_state.update(cx, |state, _cx| {
                                state.columns[column_index].focused_index = Some(option_index);
                            });
                            if let Some(on_change) = &click_on_change {
                                on_change(result, window, cx);
                            }
                        })
                        .child(option.label);
                    picker_cell(
                        cell,
                        PickerCellState {
                            selected: option.selected,
                            disabled: option.disabled,
                            today: false,
                            focus_ring: show_focus_ring && option_index == tabbable_index,
                        },
                        colors,
                    )
                    .into_any_element()
                }),
        )
        .into_any_element()
}
