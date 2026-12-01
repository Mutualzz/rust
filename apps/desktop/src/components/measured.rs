use gpui::{AnyElement, App, Div, ElementId, Pixels, Size, Window, canvas, div, prelude::*};

pub fn measured(
    id: impl Into<ElementId>,
    window: &mut Window,
    cx: &mut App,
    build: impl FnOnce(Size<Pixels>, &mut Window, &mut App) -> AnyElement,
) -> Div {
    let measured_size =
        window.use_keyed_state(id.into(), cx, |_window, _cx| Option::<Size<Pixels>>::None);
    let current_size = *measured_size.read(cx);
    let content = current_size.map(|size| build(size, window, cx));
    div()
        .relative()
        .flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .child(
            canvas(
                move |bounds, window, cx| {
                    if current_size == Some(bounds.size) {
                        return;
                    }
                    window.defer(cx, move |_window, cx| {
                        measured_size.update(cx, |size, cx| {
                            *size = Some(bounds.size);
                            cx.notify();
                        });
                    });
                },
                |_bounds, _state, _window, _cx| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .children(content)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{Context, TestAppContext, px};

    use super::*;

    const PADDING: f32 = 10.0;

    struct MeasuredView {
        height: f32,
        sizes: Rc<RefCell<Vec<(f32, f32)>>>,
    }

    impl Render for MeasuredView {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let sizes = self.sizes.clone();
            let content = measured("content", window, cx, move |size, _window, _cx| {
                sizes
                    .borrow_mut()
                    .push((f32::from(size.width), f32::from(size.height)));
                div().size_full().into_any_element()
            });
            div()
                .flex()
                .flex_col()
                .w(px(300.0))
                .h(px(self.height))
                .p(px(PADDING))
                .child(content)
                .child(div().flex_none().h(px(30.0)))
        }
    }

    #[gpui::test]
    fn the_content_gets_the_size_left_for_it(cx: &mut TestAppContext) {
        let sizes = Rc::new(RefCell::new(Vec::new()));
        let view_sizes = sizes.clone();
        let (view, cx) = cx.add_window_view(|_window, _cx| MeasuredView {
            height: 200.0,
            sizes: view_sizes,
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            for _ in 0..3 {
                cx.run_until_parked();
                cx.update(|window, cx| window.draw(cx).clear(cx));
            }
        };
        settle(cx);
        assert_eq!(sizes.borrow().last(), Some(&(280.0, 150.0)));
        view.update(cx, |view, cx| {
            view.height = 400.0;
            cx.notify();
        });
        settle(cx);
        assert_eq!(sizes.borrow().last(), Some(&(280.0, 350.0)));
    }
}
