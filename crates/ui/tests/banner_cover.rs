use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    Bounds, Div, ImageSource, ObjectFit, Pixels, RenderImage, TestAppContext, div, img, point,
    prelude::*, px, size,
};
use image::{Frame, ImageBuffer, Rgba};
use smallvec::SmallVec;

const BOX_WIDTH: f32 = 220.0;
const BOX_HEIGHT: f32 = 84.0;

fn wide_image() -> Arc<RenderImage> {
    let frame = Frame::new(ImageBuffer::from_pixel(512, 205, Rgba([0, 0, 0, 0])));
    Arc::new(RenderImage::new(SmallVec::from_elem(frame, 1)))
}

fn filled_image_bounds(
    cx: &mut TestAppContext,
    container: impl Fn() -> Div + 'static,
) -> Option<Bounds<Pixels>> {
    let window = cx.add_empty_window();
    let image = wide_image();
    let captured: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let container = Rc::new(container);
    for _ in 0..2 {
        let image = image.clone();
        let captured = captured.clone();
        let container = container.clone();
        window.draw(
            point(px(0.), px(0.)),
            size(px(400.), px(400.)),
            move |_, _| {
                div()
                    .w(px(BOX_WIDTH))
                    .child(
                        container()
                            .h(px(BOX_HEIGHT))
                            .overflow_hidden()
                            .on_children_prepainted(move |bounds, _, _| {
                                captured.set(bounds.first().copied());
                            })
                            .child(
                                img(ImageSource::Render(image))
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .into_any_element()
            },
        );
    }
    captured.get()
}

#[gpui::test]
fn image_in_a_flex_box_fills_it_exactly(cx: &mut TestAppContext) {
    let bounds = filled_image_bounds(cx, || div().flex()).expect("image was laid out");
    assert_eq!(bounds.size, size(px(BOX_WIDTH), px(BOX_HEIGHT)));
}

#[gpui::test]
fn image_in_a_block_box_takes_its_aspect_height(cx: &mut TestAppContext) {
    let bounds = filled_image_bounds(cx, div).expect("image was laid out");
    assert_ne!(bounds.size.height, px(BOX_HEIGHT));
}
