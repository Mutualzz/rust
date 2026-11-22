use std::sync::atomic::{AtomicU8, Ordering};

use gpui::{Pixels, px};

const SPACING_UNIT_REM: f32 = 0.25;
const ROOT_FONT_SIZE_PX: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiDensityScale {
    Compact,
    #[default]
    Default,
    Spacious,
}

static CURRENT_DENSITY: AtomicU8 = AtomicU8::new(1);

impl UiDensityScale {
    pub fn from_setting(value: &str) -> Self {
        match value {
            "compact" => Self::Compact,
            "spacious" => Self::Spacious,
            _ => Self::Default,
        }
    }

    pub const fn setting_value(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Default => "default",
            Self::Spacious => "spacious",
        }
    }

    pub fn current() -> Self {
        match CURRENT_DENSITY.load(Ordering::Relaxed) {
            0 => Self::Compact,
            2 => Self::Spacious,
            _ => Self::Default,
        }
    }

    pub const fn spacing_scale(self) -> f32 {
        match self {
            Self::Compact => 0.88,
            Self::Default => 1.0,
            Self::Spacious => 1.12,
        }
    }

    pub const fn radius_scale(self) -> f32 {
        match self {
            Self::Compact => 0.92,
            Self::Default => 1.0,
            Self::Spacious => 1.08,
        }
    }
}

pub fn apply_ui_density(density: UiDensityScale) {
    let encoded = match density {
        UiDensityScale::Compact => 0,
        UiDensityScale::Default => 1,
        UiDensityScale::Spacious => 2,
    };
    CURRENT_DENSITY.store(encoded, Ordering::Relaxed);
}

pub fn theme_spacing(factor: f32) -> Pixels {
    px(SPACING_UNIT_REM * factor * ROOT_FONT_SIZE_PX * UiDensityScale::current().spacing_scale())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_spacing_unit_is_a_quarter_rem() {
        assert_eq!(theme_spacing(1.0), px(4.0));
        assert_eq!(theme_spacing(2.5), px(10.0));
    }
}
