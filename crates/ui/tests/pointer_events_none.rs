use std::cell::Cell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, Window, div, point, prelude::*, px};
use mutualzz_ui::pointer_events_none;

struct Row {
    inert: bool,
    row_clicks: Rc<Cell<usize>>,
    link_clicks: Rc<Cell<usize>>,
}

impl Render for Row {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let row_clicks = self.row_clicks.clone();
        let link_clicks = self.link_clicks.clone();
        let link = div()
            .id("link")
            .size_full()
            .on_click(move |_event, _window, cx| {
                cx.stop_propagation();
                link_clicks.set(link_clicks.get() + 1);
            });
        div()
            .id("row")
            .w(px(200.0))
            .h(px(40.0))
            .on_click(move |_event, _window, _cx| row_clicks.set(row_clicks.get() + 1))
            .child(if self.inert {
                pointer_events_none(link).into_any_element()
            } else {
                link.into_any_element()
            })
    }
}

fn clicks(cx: &mut TestAppContext, inert: bool) -> (usize, usize) {
    cx.update(mutualzz_ui::init);
    let row_clicks = Rc::new(Cell::new(0));
    let link_clicks = Rc::new(Cell::new(0));
    let row = Row {
        inert,
        row_clicks: row_clicks.clone(),
        link_clicks: link_clicks.clone(),
    };
    let (_view, cx) = cx.add_window_view(|_window, _cx| row);
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(100.0), px(20.0)), Modifiers::default());
    cx.run_until_parked();
    (row_clicks.get(), link_clicks.get())
}

#[gpui::test]
fn a_link_takes_the_click_by_default(cx: &mut TestAppContext) {
    assert_eq!(clicks(cx, false), (0, 1));
}

#[gpui::test]
fn a_link_without_pointer_events_leaves_the_click_to_the_row(cx: &mut TestAppContext) {
    assert_eq!(clicks(cx, true), (1, 0));
}
