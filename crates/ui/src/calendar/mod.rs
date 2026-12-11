mod helpers;
mod locale_data;
mod locale_data_types;
mod types;

pub use helpers::*;
pub use locale_data_types::{CalendarLocale, PatternPart};
pub use types::{CalendarView, DateTimeType, HourCycle};

use std::rc::Rc;
use std::time::Duration as StdDuration;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime};
use gpui::{
    AnyElement, App, BoxShadow, ElementId, Entity, FocusHandle, FontWeight, Hsla, KeyDownEvent,
    MouseButton, SharedString, Stateful, TransitionProperty, Window, accesskit::Role, div, point,
    prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui_core::{
    Color, ColorValue, Size, SizeValue, TypographyLevel, Variant, contrast_color, resolve_color,
    theme_spacing, with_alpha,
};

use crate::button::{Button, ButtonColor, ButtonProps};
use crate::icon_button::{IconButton, IconButtonProps};
use crate::typography::StyledTypography;
use crate::ui_labels::{ui_labels, ui_locale};
use crate::use_theme::ActiveTheme;

const DAYS_PER_WEEK: i64 = 7;
const PERIOD_COLUMNS: i32 = 4;
const PERIOD_ROWS: i32 = 3;
const ROOT_GAP: f32 = 2.0;
const BORDER_SPACING: f32 = 0.5;
const DAY_CELL_SIZE: f32 = 32.0;
const WEEKDAY_HEIGHT: f32 = 24.0;
const WEEKDAY_FONT_SIZE: f32 = 12.0;
const PERIOD_CELL_WIDTH: f32 = 56.0;
const PERIOD_CELL_HEIGHT: f32 = 64.0;
const CELL_RADIUS: f32 = 8.0;
const CELL_FONT_SIZE: f32 = 13.0;
const CARET_SIZE: f32 = 12.0;
const HOVER_ALPHA: u8 = 14;
const DISABLED_OPACITY: f32 = 0.35;
const TODAY_RING_WIDTH: f32 = 1.0;
const FOCUS_RING_WIDTH: f32 = 2.0;
const CELL_TRANSITION: StdDuration = StdDuration::from_millis(150);

pub type CalendarChangeHandler = Rc<dyn Fn(NaiveDateTime, &mut Window, &mut App)>;

#[derive(Clone, Copy)]
pub(crate) struct PickerColors {
    pub accent: Hsla,
    pub accent_contrast: Hsla,
    pub accent_hover: Hsla,
    pub muted: Hsla,
    pub text: Hsla,
}

pub(crate) fn picker_colors(color: ColorValue, cx: &App) -> PickerColors {
    let theme = cx.theme();
    let accent = resolve_color(color, theme);
    PickerColors {
        accent,
        accent_contrast: contrast_color(theme, accent),
        accent_hover: with_alpha(accent, HOVER_ALPHA),
        muted: theme.typography.colors.muted,
        text: theme.typography.colors.primary,
    }
}

pub(crate) fn move_focus_on_tab(event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
    if event.keystroke.key != "tab" {
        return false;
    }
    cx.stop_propagation();
    if event.keystroke.modifiers.shift {
        crate::focus_target::focus_previous(window, cx);
    } else {
        crate::focus_target::focus_next(window, cx);
    }
    true
}

pub(crate) struct PickerCellState {
    pub selected: bool,
    pub disabled: bool,
    pub today: bool,
    pub focus_ring: bool,
}

pub(crate) fn picker_cell(
    cell: Stateful<gpui::Div>,
    state: PickerCellState,
    colors: PickerColors,
) -> Stateful<gpui::Div> {
    let ring = if state.focus_ring {
        Some((FOCUS_RING_WIDTH, false))
    } else if state.today {
        Some((TODAY_RING_WIDTH, true))
    } else {
        None
    };
    cell.rounded(px(CELL_RADIUS))
        .transition_properties(
            &[TransitionProperty::Background],
            CELL_TRANSITION,
            gpui::css_ease,
        )
        .when_some(ring, |cell, (width, inset)| {
            cell.shadow(vec![BoxShadow {
                color: colors.accent,
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(width),
                inset,
            }])
        })
        .when(state.selected, |cell| {
            cell.bg(colors.accent)
                .text_color(colors.accent_contrast)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .map(|cell| {
            if state.disabled {
                cell.opacity(DISABLED_OPACITY)
                    .cursor(gpui::CursorStyle::OperationNotAllowed)
            } else if state.selected {
                cell.cursor_pointer()
            } else {
                cell.cursor_pointer()
                    .hover(move |style| style.bg(colors.accent_hover))
            }
        })
}

#[derive(IntoElement)]
pub struct Calendar {
    id: ElementId,
    value: Option<NaiveDateTime>,
    default_month: Option<NaiveDate>,
    min: Option<NaiveDateTime>,
    max: Option<NaiveDateTime>,
    locale: Option<SharedString>,
    week_starts_on: Option<u8>,
    color: ColorValue,
    auto_focus: bool,
    on_change: Option<CalendarChangeHandler>,
}

impl Calendar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            default_month: None,
            min: None,
            max: None,
            locale: None,
            week_starts_on: None,
            color: ColorValue::Theme(Color::Primary),
            auto_focus: false,
            on_change: None,
        }
    }

    pub fn value(mut self, value: Option<NaiveDateTime>) -> Self {
        self.value = value;
        self
    }

    pub fn default_month(mut self, month: NaiveDate) -> Self {
        self.default_month = Some(month);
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

    pub fn week_starts_on(mut self, week_starts_on: Option<u8>) -> Self {
        self.week_starts_on = week_starts_on;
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

struct CalendarState {
    view: CalendarView,
    focused_date: Option<NaiveDateTime>,
    visible_month: NaiveDate,
    value_month_key: Option<i32>,
    focus_handle: FocusHandle,
    auto_focused: bool,
    keyboard_focus: bool,
}

fn month_key(value: NaiveDateTime) -> i32 {
    value.year() * 12 + value.month0() as i32
}

fn start_of_day(date: NaiveDate) -> NaiveDateTime {
    date.and_time(NaiveTime::MIN)
}

#[derive(Clone)]
struct CalendarActions {
    state: Entity<CalendarState>,
    value: Option<NaiveDateTime>,
    min: Option<NaiveDateTime>,
    max: Option<NaiveDateTime>,
    on_change: Option<CalendarChangeHandler>,
}

impl CalendarActions {
    fn select_day(&self, day: NaiveDate, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.focused_date = Some(start_of_day(day));
            cx.notify();
        });
        if is_day_disabled(day, self.min, self.max) {
            return;
        }
        let time = self
            .value
            .map(|value| value.time())
            .unwrap_or(NaiveTime::MIN);
        let selected = clamp_date_time(day.and_time(time), self.min, self.max);
        if let Some(on_change) = &self.on_change {
            on_change(selected, window, cx);
        }
    }

    fn is_period_disabled(&self, view: CalendarView, period: NaiveDate) -> bool {
        let period_view = if view == CalendarView::Month {
            CalendarView::Day
        } else {
            CalendarView::Month
        };
        let (start, end) = view_range(period_view, period);
        is_range_disabled(start, end, self.min, self.max)
    }

    fn select_period(&self, view: CalendarView, period: NaiveDate, cx: &mut App) {
        if self.is_period_disabled(view, period) {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.visible_month = first_of_month(period);
            state.view = if view == CalendarView::Month {
                CalendarView::Day
            } else {
                CalendarView::Month
            };
            state.focused_date = None;
            cx.notify();
        });
    }

    fn show_view(&self, view: CalendarView, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.view = view;
            state.focused_date = None;
            cx.notify();
        });
    }

    fn move_focus(&self, next: NaiveDateTime, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.keyboard_focus = true;
            state.focused_date = Some(next);
            if !is_in_view_range(next.date(), state.view, state.visible_month) {
                state.visible_month = first_of_month(next.date());
            }
            cx.notify();
        });
    }
}

fn next_day_focus(
    key: &str,
    shift: bool,
    tabbable: NaiveDateTime,
    week_starts_on: u8,
) -> Option<NaiveDateTime> {
    let days_from_week_start = (tabbable.weekday().num_days_from_sunday() as i64
        - week_starts_on as i64)
        .rem_euclid(DAYS_PER_WEEK);
    Some(match key {
        "left" => add_days(tabbable, -1),
        "right" => add_days(tabbable, 1),
        "up" => add_days(tabbable, -DAYS_PER_WEEK),
        "down" => add_days(tabbable, DAYS_PER_WEEK),
        "home" => add_days(tabbable, -days_from_week_start),
        "end" => add_days(tabbable, DAYS_PER_WEEK - 1 - days_from_week_start),
        "pageup" => add_months(tabbable, if shift { -12 } else { -1 }),
        "pagedown" => add_months(tabbable, if shift { 12 } else { 1 }),
        _ => return None,
    })
}

fn next_period_focus(
    key: &str,
    view: CalendarView,
    tabbable: NaiveDateTime,
    page_start: NaiveDate,
) -> Option<NaiveDateTime> {
    let months_per_cell = if view == CalendarView::Month { 1 } else { 12 };
    let index_in_page = if view == CalendarView::Month {
        tabbable.month0() as i32
    } else {
        tabbable.year() - page_start.year()
    };
    let last_index = PERIOD_COLUMNS * PERIOD_ROWS - 1;
    let move_by_cells = |cells: i32| add_months(tabbable, cells * months_per_cell);
    let page_step = view_step_in_months(view);
    Some(match key {
        "left" => move_by_cells(-1),
        "right" => move_by_cells(1),
        "up" => move_by_cells(-PERIOD_COLUMNS),
        "down" => move_by_cells(PERIOD_COLUMNS),
        "home" => move_by_cells(-index_in_page),
        "end" => move_by_cells(last_index - index_in_page),
        "pageup" => add_months(tabbable, -page_step),
        "pagedown" => add_months(tabbable, page_step),
        _ => return None,
    })
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let today = Local::now().naive_local();
        let initial_month = first_of_month(
            self.value
                .map(|value| value.date())
                .or(self.default_month)
                .unwrap_or(today.date()),
        );
        let value_month_key = self.value.map(month_key);
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, cx| CalendarState {
            view: CalendarView::Day,
            focused_date: None,
            visible_month: initial_month,
            value_month_key,
            focus_handle: cx.focus_handle().tab_stop(true),
            auto_focused: false,
            keyboard_focus: false,
        });
        if state.read(cx).value_month_key != value_month_key {
            let value = self.value;
            state.update(cx, |state, _cx| {
                state.value_month_key = value_month_key;
                if let Some(value) = value {
                    state.visible_month = first_of_month(value.date());
                }
            });
        }
        let focus_handle = state.read(cx).focus_handle.clone();
        if self.auto_focus && !state.read(cx).auto_focused {
            window.focus(&focus_handle, cx);
            state.update(cx, |state, _cx| state.auto_focused = true);
        }

        let locale_tag = self.locale.clone().or_else(|| ui_locale(cx));
        let locale = calendar_locale(locale_tag.as_deref());
        let week_starts_on = self.week_starts_on.unwrap_or(locale.week_start);
        let labels = ui_labels(cx);
        let colors = picker_colors(self.color, cx);

        let (view, visible_month, focused_date, keyboard_focus) = {
            let state = state.read(cx);
            (
                state.view,
                state.visible_month,
                state.focused_date,
                state.keyboard_focus,
            )
        };
        let show_focus_ring = keyboard_focus && focus_handle.is_focused(window);
        let visible_anchor = start_of_day(visible_month);
        let (page_start, page_end) = view_range(view, visible_month);
        let tabbable = [focused_date, self.value, Some(today)]
            .into_iter()
            .flatten()
            .find(|candidate| is_in_view_range(candidate.date(), view, visible_month))
            .unwrap_or(start_of_day(page_start));

        let step = view_step_in_months(view);
        let previous_anchor = add_months(visible_anchor, -step).date();
        let next_anchor = add_months(visible_anchor, step).date();
        let can_go_previous = !is_day_disabled(view_range(view, previous_anchor).1, self.min, None);
        let can_go_next = !is_day_disabled(view_range(view, next_anchor).0, None, self.max);

        let title: SharedString = match view {
            CalendarView::Day => format_month_year(visible_anchor, locale).into(),
            CalendarView::Month => format_year(visible_anchor, locale).into(),
            CalendarView::Year => format!("{} – {}", page_start.year(), page_end.year()).into(),
        };
        let (previous_label, next_label) = match view {
            CalendarView::Day => (labels.previous_month.clone(), labels.next_month.clone()),
            CalendarView::Month => (labels.previous_year.clone(), labels.next_year.clone()),
            CalendarView::Year => (labels.previous_years.clone(), labels.next_years.clone()),
        };

        let actions = CalendarActions {
            state: state.clone(),
            value: self.value,
            min: self.min,
            max: self.max,
            on_change: self.on_change.clone(),
        };

        let navigation_props = IconButtonProps {
            variant: Variant::Plain,
            color: ButtonColor::from(Color::Neutral),
            size: SizeValue::Size(Size::Sm),
            ..IconButtonProps::default()
        };
        let navigation_button =
            |suffix: &'static str, icon: IconName, label: SharedString, enabled: bool, target| {
                let state = state.clone();
                IconButton::new(
                    suffix,
                    Icon::new(icon).weight(Weight::Bold),
                    IconButtonProps {
                        disabled: !enabled,
                        ..navigation_props
                    },
                )
                .aria_label(label)
                .on_click(move |_event, _window, cx| {
                    state.update(cx, |state, cx| {
                        state.visible_month = target;
                        cx.notify();
                    });
                })
            };

        let title_element: AnyElement = if view == CalendarView::Year {
            div()
                .typography(TypographyLevel::BodySm)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.clone())
                .into_any_element()
        } else {
            let title_actions = actions.clone();
            let next_view = if view == CalendarView::Day {
                CalendarView::Month
            } else {
                CalendarView::Year
            };
            Button::new(
                "calendar-title",
                title.clone(),
                ButtonProps {
                    variant: Variant::Plain,
                    color: ButtonColor::from(Color::Neutral),
                    size: SizeValue::Size(Size::Sm),
                    ..ButtonProps::default()
                },
            )
            .end_decorator(
                Icon::new(IconName::CaretDown)
                    .weight(Weight::Bold)
                    .size(px(CARET_SIZE)),
            )
            .on_click(move |_event, _window, cx| title_actions.show_view(next_view, cx))
            .into_any_element()
        };

        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme_spacing(ROOT_GAP))
            .child(navigation_button(
                "calendar-previous",
                IconName::CaretLeft,
                previous_label,
                can_go_previous,
                previous_anchor,
            ))
            .child(title_element)
            .child(navigation_button(
                "calendar-next",
                IconName::CaretRight,
                next_label,
                can_go_next,
                next_anchor,
            ));

        let key_actions = actions.clone();
        let grid_focus = focus_handle.clone();
        let grid_state = state.clone();
        let grid = div()
            .id("calendar-grid")
            .role(Role::Grid)
            .aria_label(title)
            .track_focus(&focus_handle)
            .flex()
            .flex_col()
            .gap(theme_spacing(BORDER_SPACING))
            .p(theme_spacing(BORDER_SPACING))
            .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                window.focus(&grid_focus, cx);
                grid_state.update(cx, |state, cx| {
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
                    if view == CalendarView::Day {
                        key_actions.select_day(tabbable.date(), window, cx);
                    } else {
                        key_actions.select_period(view, tabbable.date(), cx);
                    }
                    return;
                }
                let next = if view == CalendarView::Day {
                    next_day_focus(
                        key,
                        event.keystroke.modifiers.shift,
                        tabbable,
                        week_starts_on,
                    )
                } else {
                    next_period_focus(key, view, tabbable, page_start)
                };
                if let Some(next) = next {
                    cx.stop_propagation();
                    key_actions.move_focus(next, cx);
                }
            })
            .map(|grid| {
                if view == CalendarView::Day {
                    grid.children(self.render_day_rows(
                        &actions,
                        DayGridContext {
                            visible_month,
                            tabbable,
                            today,
                            week_starts_on,
                            show_focus_ring,
                        },
                        locale,
                        colors,
                    ))
                } else {
                    grid.children(self.render_period_rows(
                        &actions,
                        view,
                        page_start,
                        tabbable,
                        today,
                        show_focus_ring,
                        locale,
                        colors,
                    ))
                }
            });

        let escape_actions = actions.clone();
        let escape_focus = focus_handle.clone();
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(theme_spacing(ROOT_GAP))
            .text_color(colors.text)
            .user_select_none()
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" || view == CalendarView::Day {
                    return;
                }
                cx.stop_propagation();
                let previous_view = if view == CalendarView::Year {
                    CalendarView::Month
                } else {
                    CalendarView::Day
                };
                escape_actions.show_view(previous_view, cx);
                window.focus(&escape_focus, cx);
            })
            .child(header)
            .child(grid)
    }
}

struct DayGridContext {
    visible_month: NaiveDate,
    tabbable: NaiveDateTime,
    today: NaiveDateTime,
    week_starts_on: u8,
    show_focus_ring: bool,
}

impl Calendar {
    fn render_day_rows(
        &self,
        actions: &CalendarActions,
        context: DayGridContext,
        locale: &'static CalendarLocale,
        colors: PickerColors,
    ) -> Vec<AnyElement> {
        let weekday_row = div()
            .id("calendar-weekdays")
            .role(Role::Row)
            .flex()
            .flex_row()
            .gap(theme_spacing(BORDER_SPACING))
            .children(
                weekday_labels(locale, context.week_starts_on)
                    .into_iter()
                    .enumerate()
                    .map(|(index, label)| {
                        div()
                            .id(ElementId::Name(format!("calendar-weekday-{index}").into()))
                            .role(Role::ColumnHeader)
                            .aria_label(label.long)
                            .w(px(DAY_CELL_SIZE))
                            .h(px(WEEKDAY_HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(WEEKDAY_FONT_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.muted)
                            .child(label.narrow)
                    }),
            )
            .into_any_element();

        let weeks = month_grid(
            context.visible_month.year(),
            context.visible_month.month(),
            context.week_starts_on,
        );
        let visible_anchor = start_of_day(context.visible_month);
        let week_rows = weeks.into_iter().enumerate().map(|(week_index, week)| {
            div()
                .id(ElementId::Name(
                    format!("calendar-week-{week_index}").into(),
                ))
                .role(Role::Row)
                .flex()
                .flex_row()
                .gap(theme_spacing(BORDER_SPACING))
                .children(week.into_iter().map(|day| {
                    let day_time = start_of_day(day);
                    let selected = self.value.is_some_and(|value| value.date() == day);
                    let tabbable = context.tabbable.date() == day;
                    let outside = !is_same_month(day_time, visible_anchor);
                    let click_actions = actions.clone();
                    let cell = div()
                        .id(ElementId::Name(format!("calendar-day-{day}").into()))
                        .role(Role::GridCell)
                        .aria_label(format_full_date(day_time, locale))
                        .aria_selected(selected)
                        .w(px(DAY_CELL_SIZE))
                        .h(px(DAY_CELL_SIZE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(CELL_FONT_SIZE))
                        .when(outside, |cell| cell.text_color(colors.muted))
                        .on_click(move |_event, window, cx| {
                            click_actions.select_day(day, window, cx)
                        })
                        .child(day.day().to_string());
                    picker_cell(
                        cell,
                        PickerCellState {
                            selected,
                            disabled: is_day_disabled(day, self.min, self.max),
                            today: is_same_day(day_time, context.today),
                            focus_ring: tabbable && context.show_focus_ring,
                        },
                        colors,
                    )
                }))
                .into_any_element()
        });

        std::iter::once(weekday_row).chain(week_rows).collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_period_rows(
        &self,
        actions: &CalendarActions,
        view: CalendarView,
        page_start: NaiveDate,
        tabbable: NaiveDateTime,
        today: NaiveDateTime,
        show_focus_ring: bool,
        locale: &'static CalendarLocale,
        colors: PickerColors,
    ) -> Vec<AnyElement> {
        let first_year = page_start.year();
        let is_same_period = |first: NaiveDateTime, second: NaiveDateTime| {
            if view == CalendarView::Month {
                is_same_month(first, second)
            } else {
                is_same_year(first, second)
            }
        };
        (0..PERIOD_ROWS)
            .map(|row| {
                div()
                    .id(ElementId::Name(format!("calendar-period-row-{row}").into()))
                    .role(Role::Row)
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(BORDER_SPACING))
                    .children((0..PERIOD_COLUMNS).map(|column| {
                        let index = row * PERIOD_COLUMNS + column;
                        let period = if view == CalendarView::Month {
                            NaiveDate::from_ymd_opt(first_year, index as u32 + 1, 1)
                        } else {
                            NaiveDate::from_ymd_opt(first_year + index, tabbable.month(), 1)
                        }
                        .unwrap_or(page_start);
                        let period_time = start_of_day(period);
                        let (visible_label, aria_label): (SharedString, SharedString) =
                            if view == CalendarView::Month {
                                (
                                    locale.month_short[period.month0() as usize].into(),
                                    format_month_year(period_time, locale).into(),
                                )
                            } else {
                                let year: SharedString = period.year().to_string().into();
                                (year.clone(), year)
                            };
                        let click_actions = actions.clone();
                        let cell = div()
                            .id(ElementId::Name(format!("calendar-period-{period}").into()))
                            .role(Role::GridCell)
                            .aria_label(aria_label)
                            .aria_selected(
                                self.value
                                    .is_some_and(|value| is_same_period(period_time, value)),
                            )
                            .w(px(PERIOD_CELL_WIDTH))
                            .h(px(PERIOD_CELL_HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(CELL_FONT_SIZE))
                            .on_click(move |_event, _window, cx| {
                                click_actions.state.update(cx, |state, _cx| {
                                    state.focused_date = Some(period_time);
                                });
                                click_actions.select_period(view, period, cx);
                            })
                            .child(visible_label);
                        picker_cell(
                            cell,
                            PickerCellState {
                                selected: self
                                    .value
                                    .is_some_and(|value| is_same_period(period_time, value)),
                                disabled: actions.is_period_disabled(view, period),
                                today: is_same_period(period_time, today),
                                focus_ring: show_focus_ring
                                    && is_same_period(period_time, tabbable),
                            },
                            colors,
                        )
                    }))
                    .into_any_element()
            })
            .collect()
    }
}
