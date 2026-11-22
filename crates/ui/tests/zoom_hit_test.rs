use std::cell::Cell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, Window, div, point, prelude::*, px};

const BOX_LEFT: f32 = 100.0;
const BOX_SIZE: f32 = 50.0;
const ZOOM: f32 = 2.0;

struct ClickTarget {
    clicks: Rc<Cell<usize>>,
}

impl Render for ClickTarget {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        div().size_full().child(
            div()
                .id("target")
                .absolute()
                .left(px(BOX_LEFT))
                .top(px(BOX_LEFT))
                .size(px(BOX_SIZE))
                .on_click(move |_event, _window, _cx| clicks.set(clicks.get() + 1)),
        )
    }
}

#[gpui::test]
fn clicks_under_zoom_land_where_the_box_is_drawn(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let view_clicks = clicks.clone();
    let (_view, cx) = cx.add_window_view(|_window, _cx| ClickTarget {
        clicks: view_clicks,
    });
    cx.update(|window, _cx| window.set_zoom(ZOOM));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let unzoomed_inside = point(px(BOX_LEFT + BOX_SIZE / 2.0), px(BOX_LEFT + BOX_SIZE / 2.0));
    cx.simulate_click(unzoomed_inside, Modifiers::default());
    assert_eq!(
        clicks.get(),
        0,
        "the unzoomed position is outside the drawn box"
    );

    let drawn_inside = point(
        px((BOX_LEFT + BOX_SIZE / 2.0) * ZOOM),
        px((BOX_LEFT + BOX_SIZE / 2.0) * ZOOM),
    );
    cx.simulate_click(drawn_inside, Modifiers::default());
    assert_eq!(clicks.get(), 1, "a click on the zoomed box reaches it");
}
