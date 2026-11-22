use std::f32::consts::{PI, TAU};
use std::sync::{Arc, LazyLock};
use std::time::Instant;

use gpui::{AnyElement, App, Image, ImageFormat, Window, div, img, prelude::*, px};

use crate::components::logo::icon_theme;

const ICON_HOLD: f32 = 1.5;
const ICON_MOVE: f32 = 0.55;
const ORBIT_RATIO: f32 = 0.698;
const ICON_RATIO: f32 = 0.26;
const CENTER_RATIO: f32 = 0.251;
pub const LOADING_SIZE: f32 = 108.0;

fn image(bytes: &'static [u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

static ORBIT_ICONS: LazyLock<[Arc<Image>; 5]> = LazyLock::new(|| {
    [
        image(include_bytes!("../../assets/brand-logo/cathedral.png")),
        image(include_bytes!("../../assets/brand-logo/scene_hair.png")),
        image(include_bytes!("../../assets/brand-logo/guitar.png")),
        image(include_bytes!("../../assets/brand-logo/microphone.png")),
        image(include_bytes!("../../assets/brand-logo/emo_hair.png")),
    ]
});
static ANARCHY: LazyLock<Arc<Image>> =
    LazyLock::new(|| image(include_bytes!("../../assets/brand-logo/anarchy.png")));
static PENTAGRAM: LazyLock<Arc<Image>> = LazyLock::new(|| {
    image(include_bytes!(
        "../../assets/brand-logo/pentagram_overlay.png"
    ))
});

#[derive(Debug, Clone, Copy)]
struct BrandLoaderClock(Instant);

pub fn brand_loader(id: &'static str, size: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let clock = window.use_keyed_state(id, cx, |_window, _cx| BrandLoaderClock(Instant::now()));
    let elapsed = clock.read(cx).0.elapsed().as_secs_f32();
    window.request_animation_frame();
    let radius = size * 0.5;
    let count = ORBIT_ICONS.len();
    let cycle = ICON_HOLD + ICON_MOVE;
    let steps = (elapsed / cycle).floor() as usize;
    let local = elapsed % cycle;
    let spin = if local < ICON_HOLD {
        0.0
    } else {
        let progress = ((local - ICON_HOLD) / ICON_MOVE).clamp(0.0, 1.0);
        progress * progress * (3.0 - 2.0 * progress)
    };
    let slot_step = TAU / count as f32;
    let base_angle = -PI / 2.0;
    let orbit_radius = radius * ORBIT_RATIO;
    let icon_size = radius * ICON_RATIO;
    let center_size = radius * CENTER_RATIO;
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .bg(icon_theme(cx).colors.primary)
        .children(ORBIT_ICONS.iter().enumerate().map(|(index, icon)| {
            let slot = (index + steps) % count;
            let angle = base_angle + (slot as f32 + spin) * slot_step;
            let left = radius + orbit_radius * angle.cos() - icon_size / 2.0;
            let top = radius + orbit_radius * angle.sin() - icon_size / 2.0;
            img(icon.clone())
                .absolute()
                .left(px(left))
                .top(px(top))
                .size(px(icon_size))
        }))
        .child(
            img(ANARCHY.clone())
                .absolute()
                .left(px(radius - center_size / 2.0))
                .top(px(radius - center_size / 2.0))
                .size(px(center_size)),
        )
        .child(img(PENTAGRAM.clone()).absolute().inset_0().size(px(size)))
        .into_any_element()
}

pub fn loading(window: &mut Window, cx: &mut App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .size_full()
        .child(brand_loader(
            "loading-brand-loader",
            LOADING_SIZE,
            window,
            cx,
        ))
        .into_any_element()
}
