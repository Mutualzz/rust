use gpui::{
    Context, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px,
};

const ROW_HEIGHT: f32 = 20.0;
const FIRST: &str = "First line";
const SECOND: &str = "Second words here";
const LOCKED: &str = "Not selectable";

struct Rows {
    covered: bool,
}

impl Render for Rows {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .text_size(px(16.0))
            .line_height(px(ROW_HEIGHT))
            .child(div().h(px(ROW_HEIGHT)).child(FIRST))
            .child(div().h(px(ROW_HEIGHT)).child(SECOND))
            .child(div().h(px(ROW_HEIGHT)).user_select_none().child(LOCKED))
            .when(self.covered, |rows| {
                rows.child(
                    div()
                        .id("overlay")
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(ROW_HEIGHT))
                        .occlude(),
                )
            })
    }
}

fn row(index: usize) -> Pixels {
    px(ROW_HEIGHT * index as f32 + ROW_HEIGHT / 2.0)
}

fn open(covered: bool, cx: &mut TestAppContext) -> &mut VisualTestContext {
    let (_view, window) = cx.add_window_view(|_window, _cx| Rows { covered });
    window.run_until_parked();
    window
}

fn drag(window: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    window.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    window.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
    window.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    window.run_until_parked();
}

fn selected(window: &mut VisualTestContext) -> Option<String> {
    window.update(|window, _cx| window.selected_text())
}

#[gpui::test]
fn dragging_across_rows_selects_both_texts(cx: &mut TestAppContext) {
    let window = open(false, cx);
    drag(window, point(px(0.5), row(0)), point(px(780.0), row(1)));
    assert_eq!(selected(window), Some(format!("{FIRST}\n{SECOND}")));
}

#[gpui::test]
fn dragging_into_user_select_none_text_skips_it(cx: &mut TestAppContext) {
    let window = open(false, cx);
    drag(window, point(px(0.5), row(1)), point(px(780.0), row(2)));
    assert_eq!(selected(window), Some(SECOND.to_string()));
    drag(window, point(px(5.0), row(2)), point(px(780.0), row(1)));
    assert_eq!(selected(window), None);
}

#[gpui::test]
fn clicking_elsewhere_clears_the_selection(cx: &mut TestAppContext) {
    let window = open(false, cx);
    drag(window, point(px(0.5), row(0)), point(px(780.0), row(0)));
    assert_eq!(selected(window), Some(FIRST.to_string()));
    window.simulate_click(point(px(5.0), row(4)), Modifiers::none());
    window.run_until_parked();
    assert_eq!(selected(window), None);
}

#[gpui::test]
fn double_click_selects_a_word(cx: &mut TestAppContext) {
    let window = open(false, cx);
    let position = point(px(3.0), row(1));
    window.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    window.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Modifiers::none(),
        click_count: 2,
    });
    window.run_until_parked();
    assert_eq!(selected(window), Some("Second".to_string()));
}

#[gpui::test]
fn occluded_text_does_not_start_a_selection(cx: &mut TestAppContext) {
    let window = open(true, cx);
    drag(window, point(px(0.5), row(0)), point(px(780.0), row(1)));
    assert_eq!(selected(window), None);
}

const SCROLL_ROWS: usize = 30;
const VIEWPORT_ROWS: f32 = 5.0;

struct ScrollingRows {
    scroll_handle: gpui::ScrollHandle,
}

impl Render for ScrollingRows {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .text_size(px(16.0))
            .line_height(px(ROW_HEIGHT))
            .child(
                div()
                    .id("scroller")
                    .h(px(ROW_HEIGHT * VIEWPORT_ROWS))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .children((0..SCROLL_ROWS).map(|index| {
                        div()
                            .flex_none()
                            .h(px(ROW_HEIGHT))
                            .child(format!("Row {index}"))
                    })),
            )
    }
}

#[gpui::test]
fn dragging_below_a_scroller_scrolls_it_and_extends_the_selection(cx: &mut TestAppContext) {
    let scroll_handle = gpui::ScrollHandle::new();
    let (_view, window) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_window, _cx| ScrollingRows { scroll_handle }
    });
    window.run_until_parked();
    let below = point(px(40.0), px(ROW_HEIGHT * VIEWPORT_ROWS + 60.0));
    window.simulate_mouse_down(point(px(0.5), row(0)), MouseButton::Left, Modifiers::none());
    window.simulate_mouse_move(below, Some(MouseButton::Left), Modifiers::none());
    for _ in 0..20 {
        window
            .executor()
            .advance_clock(std::time::Duration::from_millis(16));
        window.run_until_parked();
    }
    window.simulate_mouse_up(below, MouseButton::Left, Modifiers::none());
    window.run_until_parked();
    assert!(
        f32::from(scroll_handle.offset().y) < -ROW_HEIGHT * 5.0,
        "scrolled to {:?}",
        scroll_handle.offset()
    );
    let text = selected(window).expect("a selection");
    assert!(text.starts_with("Row 0\nRow 1\n"), "{text}");
    assert!(text.lines().count() > VIEWPORT_ROWS as usize + 2, "{text}");
}

#[gpui::test]
fn deactivating_the_window_stops_the_autoscroll(cx: &mut TestAppContext) {
    let scroll_handle = gpui::ScrollHandle::new();
    let (_view, window) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_window, _cx| ScrollingRows { scroll_handle }
    });
    window.update(|window, _cx| window.activate_window());
    window.run_until_parked();
    assert!(window.update(|window, _cx| window.is_window_active()));
    let below = point(px(40.0), px(ROW_HEIGHT * VIEWPORT_ROWS + 60.0));
    window.simulate_mouse_down(point(px(0.5), row(0)), MouseButton::Left, Modifiers::none());
    window.simulate_mouse_move(below, Some(MouseButton::Left), Modifiers::none());
    window
        .executor()
        .advance_clock(std::time::Duration::from_millis(48));
    window.run_until_parked();
    window.deactivate_window();
    assert!(!window.update(|window, _cx| window.is_window_active()));
    window.simulate_mouse_move(below, Some(MouseButton::Left), Modifiers::none());
    let offset_when_deactivated = scroll_handle.offset().y;
    assert!(f32::from(offset_when_deactivated) < 0.0);
    for _ in 0..10 {
        window
            .executor()
            .advance_clock(std::time::Duration::from_millis(16));
        window.run_until_parked();
    }
    assert_eq!(scroll_handle.offset().y, offset_when_deactivated);
}
