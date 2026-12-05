use gpui::{AnyElement, App, Entity, FontWeight, Window, div, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::{PaperProps, StyledTypography};
use mutualzz_ui_core::{OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing};

use crate::components::font_picker::font_library_browser::FontLibraryBrowser;
use crate::components::paper::{self, paper};

const MODAL_WIDTH: f32 = 520.0;
const MODAL_MAX_WIDTH_FRACTION: f32 = 0.9;
const MODAL_MAX_HEIGHT_FRACTION: f32 = 0.8;
const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;

pub fn browse_fonts_modal(
    browser: &Entity<FontLibraryBrowser>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let viewport = window.viewport_size();
    let width = MODAL_WIDTH.min(f32::from(viewport.width) * MODAL_MAX_WIDTH_FRACTION);
    let max_height = f32::from(viewport.height) * MODAL_MAX_HEIGHT_FRACTION;
    paper(
        PaperProps {
            elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .id("browse-fonts-modal")
    .flex_col()
    .p(theme_spacing(4.0))
    .rounded(px(MODAL_RADIUS))
    .w(px(width))
    .max_h(px(max_height))
    .overflow_y_scroll()
    .child(
        div()
            .typography(TypographyLevel::H5)
            .font_weight(FontWeight::BOLD)
            .mb(theme_spacing(2.0))
            .child(t("settings:fonts.browse")),
    )
    .child(browser.clone())
    .into_any_element()
}
