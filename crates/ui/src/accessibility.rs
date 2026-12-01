use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{BoxShadow, point, px};
use mutualzz_ui_core::{Theme, lighten};

const OUTLINE_WIDTH: f32 = 1.0;
const OUTLINE_LIGHTEN_RATIO: f32 = 0.2;

static HIGH_CONTRAST: AtomicBool = AtomicBool::new(false);

pub fn set_high_contrast(high_contrast: bool) {
    HIGH_CONTRAST.store(high_contrast, Ordering::Relaxed);
}

static REDUCED_MOTION: AtomicBool = AtomicBool::new(false);

pub fn set_reduced_motion(reduced_motion: bool) {
    REDUCED_MOTION.store(reduced_motion, Ordering::Relaxed);
}

static SYSTEM_REDUCED_MOTION: AtomicBool = AtomicBool::new(false);

pub fn set_system_reduced_motion(reduced_motion: bool) -> bool {
    SYSTEM_REDUCED_MOTION.swap(reduced_motion, Ordering::Relaxed) != reduced_motion
}

pub fn reduced_motion() -> bool {
    REDUCED_MOTION.load(Ordering::Relaxed) || SYSTEM_REDUCED_MOTION.load(Ordering::Relaxed)
}

pub fn high_contrast() -> bool {
    HIGH_CONTRAST.load(Ordering::Relaxed)
}

pub fn high_contrast_outline(theme: &Theme) -> Option<BoxShadow> {
    high_contrast().then(|| BoxShadow {
        color: lighten(theme.colors.neutral, OUTLINE_LIGHTEN_RATIO),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(OUTLINE_WIDTH),
        inset: false,
    })
}
