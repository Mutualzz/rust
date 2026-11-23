mod helpers;
mod types;

use gpui::{App, div, prelude::*};

pub use helpers::{PaperStyles, resolve_paper_styles};
pub use mutualzz_ui_core::PaperVariant;
pub use types::PaperProps;

use crate::surface::{Surface, SurfaceLayers, surface};
use crate::use_theme::ActiveTheme;

pub fn paper(props: PaperProps, cx: &App) -> Surface {
    let styles = resolve_paper_styles(cx.theme(), &props);
    let element = div()
        .flex()
        .when_some(styles.border_color, |element, border_color| {
            element.border_1().border_color(border_color)
        })
        .when_some(styles.text_color, |element, text_color| {
            element.text_color(text_color)
        });
    surface(
        element,
        SurfaceLayers {
            shadow: styles.shadow,
            background: styles.background,
            gradient: styles.gradient,
            window_fixed: styles.window_fixed,
            overlay: styles.overlay,
            inset_shadows: styles.inset_shadows,
        },
    )
}
