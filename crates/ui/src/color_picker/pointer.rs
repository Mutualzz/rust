use gpui::{BoxShadow, Div, Hsla, div, hsla, point, prelude::*, px};

pub const POINTER_SIZE: f32 = 18.0;
const POINTER_BORDER: f32 = 2.0;

pub fn pointer(color: Hsla) -> Div {
    div()
        .absolute()
        .size(px(POINTER_SIZE))
        .ml(px(-POINTER_SIZE / 2.0))
        .mt(px(-POINTER_SIZE / 2.0))
        .rounded_full()
        .bg(color)
        .border(px(POINTER_BORDER))
        .border_color(hsla(0.0, 0.0, 1.0, 1.0))
        .shadow(vec![
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.3),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(1.0),
                inset: false,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.25),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(4.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ])
}
