mod helpers;

pub use helpers::{format_display_value, parse_display_value};

use std::rc::Rc;

use chrono::{Local, NaiveDate, NaiveDateTime};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    SharedString, Subscription, Window, div, prelude::*,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui_core::{Color, ColorValue, Size, SizeValue, Variant, theme_spacing};

use crate::button::{Button, ButtonColor, ButtonProps};
use crate::calendar::{
    Calendar, CalendarLocale, DateTimeType, HourCycle, calendar_locale, clamp_date_time,
    format_date_time_value, locale_hour_cycle,
};
use crate::divider::{DividerOrientation, DividerProps, divider};
use crate::icon_button::{IconButton, IconButtonProps};
use crate::input_base::InputState;
use crate::popover::{Popover, PopoverAlign, PopoverPlacement, PopoverProps};
use crate::time_picker::TimePicker;
use crate::ui_labels::{ui_labels, ui_locale};

const POPOVER_ELEVATION: i8 = 5;
const POPOVER_PADDING: f32 = 2.0;

pub enum DateTimeInputEvent {
    Changed,
}

pub type DateTimeChangeHandler = Rc<dyn Fn(Option<NaiveDateTime>, &mut App)>;

pub struct DateTimeInputState {
    id: SharedString,
    date_type: DateTimeType,
    text: Entity<InputState>,
    text_focus: FocusHandle,
    value: Option<NaiveDateTime>,
    min: Option<NaiveDateTime>,
    max: Option<NaiveDateTime>,
    locale: Option<SharedString>,
    hour_cycle: Option<HourCycle>,
    week_starts_on: Option<u8>,
    picker_open: bool,
    on_change: Option<DateTimeChangeHandler>,
    text_stale: bool,
    synced_format: Option<(&'static str, HourCycle)>,
    blur_subscription: Option<Subscription>,
}

impl EventEmitter<DateTimeInputEvent> for DateTimeInputState {}

impl Focusable for DateTimeInputState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.text_focus.clone()
    }
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

impl DateTimeInputState {
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let text = cx.new(InputState::new);
        let text_focus = text.focus_handle(cx);
        Self {
            id: id.into(),
            date_type: DateTimeType::DateTimeLocal,
            text,
            text_focus,
            value: None,
            min: None,
            max: None,
            locale: None,
            hour_cycle: None,
            week_starts_on: None,
            picker_open: false,
            on_change: None,
            text_stale: true,
            synced_format: None,
            blur_subscription: None,
        }
    }

    pub fn with_type(mut self, date_type: DateTimeType) -> Self {
        self.date_type = date_type;
        self
    }

    pub fn with_date_only(self) -> Self {
        self.with_type(DateTimeType::Date)
    }

    pub fn with_time_only(self) -> Self {
        self.with_type(DateTimeType::Time)
    }

    pub fn with_min(mut self, min: Option<NaiveDateTime>) -> Self {
        self.min = min;
        self
    }

    pub fn with_max(mut self, max: Option<NaiveDateTime>) -> Self {
        self.max = max;
        self
    }

    pub fn with_locale(mut self, locale: Option<SharedString>) -> Self {
        self.locale = locale;
        self
    }

    pub fn with_hour_cycle(mut self, hour_cycle: Option<HourCycle>) -> Self {
        self.hour_cycle = hour_cycle;
        self
    }

    pub fn with_week_starts_on(mut self, week_starts_on: Option<u8>) -> Self {
        self.week_starts_on = week_starts_on;
        self
    }

    pub fn with_placeholder(self, placeholder: impl Into<SharedString>, cx: &mut App) -> Self {
        let placeholder = placeholder.into();
        self.text
            .update(cx, |text, cx| text.set_placeholder(Some(placeholder), cx));
        self
    }

    pub fn set_min(&mut self, min: Option<NaiveDateTime>, cx: &mut Context<Self>) {
        if self.min != min {
            self.min = min;
            cx.notify();
        }
    }

    pub fn set_max(&mut self, max: Option<NaiveDateTime>, cx: &mut Context<Self>) {
        if self.max != max {
            self.max = max;
            cx.notify();
        }
    }

    pub fn set_on_change(&mut self, on_change: Option<DateTimeChangeHandler>) {
        self.on_change = on_change;
    }

    pub fn date_type(&self) -> DateTimeType {
        self.date_type
    }

    pub fn value(&self) -> Option<NaiveDateTime> {
        self.value
    }

    pub fn date(&self) -> Option<NaiveDate> {
        self.value.map(|value| value.date())
    }

    pub fn is_empty(&self) -> bool {
        self.value.is_none()
    }

    pub fn is_editing(&self, window: &Window) -> bool {
        self.picker_open || self.text_focus.is_focused(window)
    }

    pub fn is_picker_open(&self) -> bool {
        self.picker_open
    }

    pub fn set_value(&mut self, value: Option<NaiveDateTime>, cx: &mut Context<Self>) {
        if self.value != value {
            self.value = value;
            self.text_stale = true;
            cx.notify();
        }
    }

    fn resolved_locale(&self, cx: &App) -> &'static CalendarLocale {
        let tag = self.locale.clone().or_else(|| ui_locale(cx));
        calendar_locale(tag.as_deref())
    }

    fn resolved_hour_cycle(&self, locale: &CalendarLocale) -> HourCycle {
        self.hour_cycle.unwrap_or(locale_hour_cycle(locale))
    }

    fn commit_date(&mut self, date: Option<NaiveDateTime>, cx: &mut Context<Self>) {
        let next = date.map(|date| clamp_date_time(date, self.min, self.max));
        let changed = format_date_time_value(next, self.date_type)
            != format_date_time_value(self.value, self.date_type);
        self.value = next;
        self.text_stale = true;
        if changed {
            cx.emit(DateTimeInputEvent::Changed);
            if let Some(on_change) = self.on_change.clone() {
                on_change(self.value, cx);
            }
        }
        cx.notify();
    }

    fn commit_typed_text(&mut self, cx: &mut Context<Self>) {
        let typed = self.text.read(cx).text().to_owned();
        if typed.trim().is_empty() {
            self.commit_date(None, cx);
            return;
        }
        let locale = self.resolved_locale(cx);
        let hour_cycle = self.resolved_hour_cycle(locale);
        match parse_display_value(&typed, locale, self.date_type, hour_cycle, today()) {
            Some(date) => self.commit_date(Some(date), cx),
            None => {
                self.text_stale = true;
                cx.notify();
            }
        }
    }

    fn set_picker_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.picker_open != open {
            self.picker_open = open;
            cx.notify();
        }
    }

    fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_picker_open(false, cx);
        window.focus(&self.text_focus.clone(), cx);
    }

    fn on_text_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.key == "enter" {
            self.commit_typed_text(cx);
        } else if keystroke.key == "down" && keystroke.modifiers.alt {
            cx.stop_propagation();
            self.commit_typed_text(cx);
            self.set_picker_open(true, cx);
        }
    }

    pub fn picker_decorator(state: &Entity<Self>, disabled: bool, cx: &mut App) -> AnyElement {
        let labels = ui_labels(cx);
        let (id, date_type, value, min, max, hour_cycle, locale, week_starts_on, open) = {
            let this = state.read(cx);
            let locale = this.resolved_locale(cx);
            (
                this.id.clone(),
                this.date_type,
                this.value,
                this.min,
                this.max,
                this.resolved_hour_cycle(locale),
                this.locale.clone().or_else(|| ui_locale(cx)),
                this.week_starts_on,
                this.picker_open,
            )
        };
        let show_calendar = date_type != DateTimeType::Time;
        let show_time = date_type != DateTimeType::Date;

        let open_state = state.clone();
        let calendar_state = state.clone();
        let time_state = state.clone();
        let done_state = state.clone();

        let trigger = IconButton::new(
            SharedString::from(format!("{id}-picker-button")),
            Icon::new(if show_calendar {
                IconName::CalendarBlank
            } else {
                IconName::Clock
            })
            .weight(Weight::Bold),
            IconButtonProps {
                variant: Variant::Plain,
                color: ButtonColor::from(Color::Neutral),
                size: SizeValue::Size(Size::Sm),
                disabled,
                ..IconButtonProps::default()
            },
        )
        .aria_label(if show_calendar {
            labels.choose_date.clone()
        } else {
            labels.choose_time.clone()
        });

        let pickers = div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
            .when(show_calendar, |row| {
                row.child(
                    Calendar::new(SharedString::from(format!("{id}-calendar")))
                        .value(value)
                        .min(min)
                        .max(max)
                        .locale(locale.clone())
                        .week_starts_on(week_starts_on)
                        .auto_focus(true)
                        .on_change(move |date, window, cx| {
                            calendar_state.update(cx, |state, cx| {
                                state.commit_date(Some(date), cx);
                                if state.date_type == DateTimeType::Date {
                                    state.close_picker(window, cx);
                                }
                            });
                        }),
                )
            })
            .when(show_calendar && show_time, |row| {
                row.child(divider(
                    DividerProps {
                        orientation: DividerOrientation::Vertical,
                        ..DividerProps::default()
                    },
                    cx,
                ))
            })
            .when(show_time, |row| {
                row.child(
                    TimePicker::new(SharedString::from(format!("{id}-time")))
                        .value(value)
                        .min(min)
                        .max(max)
                        .locale(locale.clone())
                        .hour_cycle(Some(hour_cycle))
                        .auto_focus(!show_calendar)
                        .on_change(move |date, _window, cx| {
                            time_state.update(cx, |state, cx| state.commit_date(Some(date), cx));
                        }),
                )
            });

        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.0))
            .child(pickers)
            .when(show_time, |column| {
                column.child(
                    div().flex().flex_row().justify_end().child(
                        Button::new(
                            SharedString::from(format!("{id}-done")),
                            labels.done.clone(),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| {
                            done_state.update(cx, |state, cx| state.close_picker(window, cx));
                        }),
                    ),
                )
            });

        Popover::new(
            SharedString::from(format!("{id}-popover")),
            PopoverProps {
                color: ColorValue::Theme(Color::Neutral),
                elevation: POPOVER_ELEVATION,
                placement: Some(PopoverPlacement::Bottom),
                align: PopoverAlign::End,
                padding: theme_spacing(POPOVER_PADDING),
                ..PopoverProps::default()
            },
        )
        .trigger(trigger)
        .open(open)
        .on_open_change(move |next, _window, cx| {
            if disabled {
                return;
            }
            open_state.update(cx, |state, cx| state.set_picker_open(next, cx));
        })
        .child(content)
        .into_any_element()
    }
}

impl Render for DateTimeInputState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.blur_subscription.is_none() {
            let focus = self.text_focus.clone();
            self.blur_subscription = Some(cx.on_blur(&focus, window, |state, _window, cx| {
                state.commit_typed_text(cx);
            }));
        }
        let locale = self.resolved_locale(cx);
        let hour_cycle = self.resolved_hour_cycle(locale);
        if self.synced_format != Some((locale.tag, hour_cycle)) {
            self.synced_format = Some((locale.tag, hour_cycle));
            self.text_stale = true;
        }
        if self.text_stale {
            self.text_stale = false;
            let display = format_display_value(self.value, locale, self.date_type, hour_cycle);
            if self.text.read(cx).text() != display {
                self.text
                    .update(cx, |text, cx| text.set_content(display, window, cx));
            }
        }
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .on_key_down(cx.listener(Self::on_text_key))
            .child(self.text.clone())
    }
}
