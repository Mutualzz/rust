use chrono::{NaiveDate, NaiveDateTime};
use gpui::{Context, Entity, Focusable, TestAppContext, Window, div, prelude::*, px};
use mutualzz_ui::{
    Calendar, DateTimeInputEvent, DateTimeInputState, HourCycle, Input, InputProps, TimePicker,
};

fn at(year: i32, month: u32, day: u32, hours: u32, minutes: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(year, month, day)
        .and_then(|date| date.and_hms_opt(hours, minutes, 0))
        .expect("valid date")
}

struct CalendarHost {
    value: Option<NaiveDateTime>,
    min: Option<NaiveDateTime>,
    picked: Vec<NaiveDateTime>,
}

impl Render for CalendarHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = cx.weak_entity();
        div().size_full().child(
            Calendar::new("test-calendar")
                .value(self.value)
                .min(self.min)
                .locale(Some("en".into()))
                .auto_focus(true)
                .on_change(move |date, _window, cx| {
                    let _ = host.update(cx, |host, cx| {
                        host.picked.push(date);
                        host.value = Some(date);
                        cx.notify();
                    });
                }),
        )
    }
}

fn open_calendar(
    value: NaiveDateTime,
    min: Option<NaiveDateTime>,
    cx: &mut TestAppContext,
) -> (Entity<CalendarHost>, &mut gpui::VisualTestContext) {
    cx.update(mutualzz_ui::init);
    let (host, window) = cx.add_window_view(|_window, _cx| CalendarHost {
        value: Some(value),
        min,
        picked: Vec::new(),
    });
    window.run_until_parked();
    (host, window)
}

#[gpui::test]
fn arrow_keys_move_the_focused_day_and_enter_picks_it(cx: &mut TestAppContext) {
    let (host, window) = open_calendar(at(2026, 11, 15, 9, 45), None, cx);
    window.simulate_keystrokes("right enter");
    window.run_until_parked();
    assert_eq!(
        host.read_with(window, |host, _cx| host.picked.clone()),
        vec![at(2026, 11, 16, 9, 45)]
    );
}

#[gpui::test]
fn page_down_moves_a_month_and_keeps_the_day(cx: &mut TestAppContext) {
    let (host, window) = open_calendar(at(2026, 11, 15, 0, 0), None, cx);
    window.simulate_keystrokes("pagedown enter");
    window.run_until_parked();
    assert_eq!(
        host.read_with(window, |host, _cx| host.picked.clone()),
        vec![at(2026, 12, 15, 0, 0)]
    );
}

#[gpui::test]
fn shift_page_up_moves_a_year(cx: &mut TestAppContext) {
    let (host, window) = open_calendar(at(2026, 11, 15, 0, 0), None, cx);
    window.simulate_keystrokes("shift-pageup space");
    window.run_until_parked();
    assert_eq!(
        host.read_with(window, |host, _cx| host.picked.clone()),
        vec![at(2025, 11, 15, 0, 0)]
    );
}

#[gpui::test]
fn moving_focus_does_not_pick(cx: &mut TestAppContext) {
    let (host, window) = open_calendar(at(2026, 11, 15, 0, 0), None, cx);
    window.simulate_keystrokes("right down pagedown");
    window.run_until_parked();
    assert!(host.read_with(window, |host, _cx| host.picked.is_empty()));
}

#[gpui::test]
fn disabled_days_can_be_focused_but_not_picked(cx: &mut TestAppContext) {
    let (host, window) = open_calendar(at(2026, 11, 15, 0, 0), Some(at(2026, 11, 15, 0, 0)), cx);
    window.simulate_keystrokes("left enter");
    window.run_until_parked();
    assert!(host.read_with(window, |host, _cx| host.picked.is_empty()));
}

struct TimeHost {
    value: Option<NaiveDateTime>,
    picked: Vec<NaiveDateTime>,
}

impl Render for TimeHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = cx.weak_entity();
        div().size_full().child(
            TimePicker::new("test-time")
                .value(self.value)
                .locale(Some("en".into()))
                .hour_cycle(Some(HourCycle::H23))
                .auto_focus(true)
                .on_change(move |date, _window, cx| {
                    let _ = host.update(cx, |host, cx| {
                        host.picked.push(date);
                        host.value = Some(date);
                        cx.notify();
                    });
                }),
        )
    }
}

#[gpui::test]
fn arrow_keys_select_hours_and_tab_reaches_minutes(cx: &mut TestAppContext) {
    cx.update(mutualzz_ui::init);
    let (host, window) = cx.add_window_view(|_window, _cx| TimeHost {
        value: Some(at(2026, 11, 27, 15, 30)),
        picked: Vec::new(),
    });
    window.run_until_parked();
    window.simulate_keystrokes("down");
    window.run_until_parked();
    window.simulate_keystrokes("tab home");
    window.run_until_parked();
    assert_eq!(
        host.read_with(window, |host, _cx| host.picked.clone()),
        vec![at(2026, 11, 27, 16, 30), at(2026, 11, 27, 16, 0)]
    );
}

struct InputHost {
    state: Entity<DateTimeInputState>,
    changes: usize,
}

impl Render for InputHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(400.0)).child(Input::date_time(
            "test-date-input",
            &self.state,
            InputProps::default(),
        ))
    }
}

fn open_input(
    build: impl FnOnce(DateTimeInputState) -> DateTimeInputState + 'static,
    cx: &mut TestAppContext,
) -> (Entity<InputHost>, &mut gpui::VisualTestContext) {
    cx.update(mutualzz_ui::init);
    let (host, window) = cx.add_window_view(|_window, cx| {
        let state = cx.new(|cx| {
            build(DateTimeInputState::new("test-date", cx).with_locale(Some("en".into())))
        });
        cx.subscribe(
            &state,
            |host: &mut InputHost, _state, _event: &DateTimeInputEvent, _cx| {
                host.changes += 1;
            },
        )
        .detach();
        InputHost { state, changes: 0 }
    });
    window.update(|window, cx| {
        let focus = host.read(cx).state.focus_handle(cx);
        window.focus(&focus, cx);
    });
    window.run_until_parked();
    (host, window)
}

fn input_value(
    host: &Entity<InputHost>,
    window: &mut gpui::VisualTestContext,
) -> Option<NaiveDateTime> {
    host.read_with(window, |host, cx| host.state.read(cx).value())
}

#[gpui::test]
fn typed_text_commits_on_enter(cx: &mut TestAppContext) {
    let (host, window) = open_input(|state| state.with_date_only(), cx);
    window.simulate_input("3/15/2026");
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert_eq!(input_value(&host, window), Some(at(2026, 3, 15, 0, 0)));
    assert_eq!(host.read_with(window, |host, _cx| host.changes), 1);
}

#[gpui::test]
fn invalid_text_does_not_change_the_value(cx: &mut TestAppContext) {
    let (host, window) = open_input(|state| state.with_date_only(), cx);
    window.simulate_input("2/31/2026");
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert_eq!(input_value(&host, window), None);
    assert_eq!(host.read_with(window, |host, _cx| host.changes), 0);
}

#[gpui::test]
fn typed_date_times_are_clamped_to_min(cx: &mut TestAppContext) {
    let min = at(2026, 11, 27, 14, 26);
    let (host, window) = open_input(move |state| state.with_min(Some(min)), cx);
    window.simulate_input("1/1/2020 10:00 am");
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert_eq!(input_value(&host, window), Some(min));
}

#[gpui::test]
fn alt_down_opens_the_calendar_and_enter_picks_the_focused_day(cx: &mut TestAppContext) {
    let (host, window) = open_input(|state| state.with_date_only(), cx);
    window.simulate_input("11/15/2026");
    window.simulate_keystrokes("alt-down");
    window.run_until_parked();
    assert_eq!(input_value(&host, window), Some(at(2026, 11, 15, 0, 0)));
    assert!(host.read_with(window, |host, cx| host.state.read(cx).is_picker_open()));

    window.simulate_keystrokes("right enter");
    window.run_until_parked();
    assert_eq!(input_value(&host, window), Some(at(2026, 11, 16, 0, 0)));
    assert!(!host.read_with(window, |host, cx| host.state.read(cx).is_picker_open()));
}
