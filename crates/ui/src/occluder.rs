use gpui::{App, Bounds, Global, Pixels, canvas, prelude::*};

#[derive(Default)]
struct OverlayOccluders {
    before_previous: Vec<Bounds<Pixels>>,
    previous: Vec<Bounds<Pixels>>,
    current: Vec<Bounds<Pixels>>,
}

impl Global for OverlayOccluders {}

pub fn occluder() -> impl IntoElement {
    canvas(
        |_bounds, _window, _cx| {},
        |bounds, _state, window, cx| {
            let occluders = cx.default_global::<OverlayOccluders>();
            if !occluders.previous.contains(&bounds) {
                window.request_animation_frame();
            }
            occluders.current.push(bounds);
        },
    )
    .absolute()
    .inset_0()
}

pub fn begin_occluder_frame(cx: &mut App) -> bool {
    let occluders = cx.default_global::<OverlayOccluders>();
    occluders.before_previous = std::mem::take(&mut occluders.previous);
    occluders.previous = std::mem::take(&mut occluders.current);
    occluders.before_previous != occluders.previous
}

pub fn occluder_bounds(cx: &App) -> Vec<Bounds<Pixels>> {
    cx.try_global::<OverlayOccluders>()
        .map(|occluders| {
            occluders
                .previous
                .iter()
                .chain(occluders.current.iter())
                .copied()
                .collect()
        })
        .unwrap_or_default()
}
