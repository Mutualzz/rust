use std::sync::Arc;

use gpui::{
    AnyElement, App, DispatchPhase, Entity, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, RenderImage, Window, canvas, div, img, prelude::*, px,
};
use mutualzz_client::avatar::{SketchSvgOptions, render_sketch_rgba, sketch_svg};

use crate::components::avatar::live_stroke::{paint_live_stroke, split_live_stroke};
use crate::components::avatar::use_avatar_draw::{AvatarDrawState, RenderedSketch};

fn release_render(slot: &mut Option<RenderedSketch>, window: &mut Window) {
    if let Some(previous) = slot.take() {
        let _ = window.drop_image(previous.image);
    }
}

fn cached_render(
    slot: &mut Option<RenderedSketch>,
    svg: String,
    pixel_size: u32,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    if let Some(rendered) = slot.as_ref()
        && rendered.svg == svg
        && rendered.pixel_size == pixel_size
    {
        return Some(rendered.image.clone());
    }
    let mut pixels = render_sketch_rgba(&svg, pixel_size).ok()?;
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(pixel_size, pixel_size, pixels)?;
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
    release_render(slot, window);
    *slot = Some(RenderedSketch {
        svg,
        pixel_size,
        image: image.clone(),
    });
    Some(image)
}

pub fn avatar_draw_canvas(
    state: &Entity<AvatarDrawState>,
    canvas_size: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let pixel_size = (canvas_size * window.scale_factor()).round().max(1.0) as u32;
    let saving = state.read(cx).saving;
    let (image, live_stroke) = state.update(cx, |state, _cx| {
        let paths = state.sketch.current_paths();
        let (committed_count, live_stroke) =
            split_live_stroke(paths, state.sketch.is_drawing(), &state.background_color);
        let committed = &paths[..committed_count];
        let options = SketchSvgOptions {
            width: f64::from(canvas_size),
            height: f64::from(canvas_size),
            canvas_color: &state.background_color,
            underlay_canvas_color: false,
            clip_circle: true,
            blurred: saving,
        };
        let committed_svg = sketch_svg(committed, options);
        let image = cached_render(
            &mut state.committed_render,
            committed_svg,
            pixel_size,
            window,
        );
        (image, live_stroke)
    });
    let bounds_cell = state.read(cx).canvas_bounds.clone();
    let drawing = state.read(cx).sketch.is_drawing();
    let capture_state = state.clone();
    let down_state = state.clone();
    div()
        .id("avatar-draw-canvas")
        .relative()
        .flex()
        .flex_none()
        .size(px(canvas_size))
        .children(image.map(|image| img(image).size_full()))
        .child(
            canvas(
                |_bounds, _window, _cx| {},
                move |bounds, (), window, _cx| {
                    bounds_cell.set(Some(bounds));
                    if let Some(stroke) = live_stroke.as_ref() {
                        paint_live_stroke(stroke, bounds, window);
                    }
                    if !drawing {
                        return;
                    }
                    let move_state = capture_state.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        move_state.update(cx, |state, cx| {
                            state.pointer_move(event.position);
                            cx.notify();
                        });
                    });
                    let up_state = capture_state.clone();
                    window.on_mouse_event(move |_event: &MouseUpEvent, phase, _window, cx| {
                        if phase != DispatchPhase::Bubble {
                            return;
                        }
                        up_state.update(cx, |state, cx| {
                            state.pointer_up();
                            cx.notify();
                        });
                    });
                },
            )
            .absolute()
            .size_full(),
        )
        .when(!saving, |canvas| {
            canvas.on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, _window, cx| {
                    down_state.update(cx, |state, cx| {
                        if state.pointer_down(event.position) {
                            cx.notify();
                        }
                    });
                },
            )
        })
        .into_any_element()
}
