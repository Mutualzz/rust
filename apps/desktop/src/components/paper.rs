use std::sync::atomic::{AtomicBool, Ordering};

use gpui::App;
use mutualzz_ui::{PaperProps, PaperVariant, Surface};

static PREFER_EMBOSSED: AtomicBool = AtomicBool::new(false);

pub fn set_prefer_embossed(prefer_embossed: bool) {
    PREFER_EMBOSSED.store(prefer_embossed, Ordering::Relaxed);
}

pub fn prefer_embossed() -> bool {
    PREFER_EMBOSSED.load(Ordering::Relaxed)
}

pub fn embossed<Value>(embossed_value: Value, normal_value: Value) -> Value {
    if prefer_embossed() {
        embossed_value
    } else {
        normal_value
    }
}

pub fn default_props() -> PaperProps {
    PaperProps {
        variant: if prefer_embossed() {
            PaperVariant::Elevation
        } else {
            PaperVariant::Outlined
        },
        ..PaperProps::default()
    }
}

pub fn paper(props: PaperProps, cx: &App) -> Surface {
    mutualzz_ui::paper(
        PaperProps {
            elevation: if props.variant == PaperVariant::Soft {
                0
            } else {
                props.elevation
            },
            ..props
        },
        cx,
    )
}
