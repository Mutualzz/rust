use gpui::{App, ElementId, ObjectFit, Pixels, Size, Window, div, img, prelude::*, px};

use crate::components::profile::blocks::image_pixel_size;

#[derive(IntoElement)]
pub struct FocusedCover {
    pub id: ElementId,
    pub url: String,
    pub focus_y: f32,
}

impl RenderOnce for FocusedCover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let box_state = window.use_keyed_state(self.id, cx, |_window, _cx| None::<Size<Pixels>>);
        let measured_box = *box_state.read(cx);
        let image_size = image_pixel_size(&self.url, window, cx);
        let focus_y = self.focus_y.clamp(0.0, 1.0);
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .on_children_prepainted(move |bounds, _window, cx| {
                if let Some(bounds) = bounds.first() {
                    let size = bounds.size;
                    box_state.update(cx, |box_size, _cx| *box_size = Some(size));
                }
            })
            .child(div().absolute().inset_0())
            .child(match (measured_box, image_size) {
                (Some(box_size), Some((image_width, image_height))) => {
                    let box_width = f32::from(box_size.width);
                    let box_height = f32::from(box_size.height);
                    let cover = (box_width / image_width).max(box_height / image_height);
                    let width = image_width * cover;
                    let height = image_height * cover;
                    img(self.url)
                        .absolute()
                        .left(px((box_width - width) / 2.0))
                        .top(px((box_height - height) * focus_y))
                        .w(px(width))
                        .h(px(height))
                        .object_fit(ObjectFit::Fill)
                        .into_any_element()
                }
                _ => img(self.url)
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
            })
    }
}
