use gpui::{
    AnyElement, App, ElementId, FontWeight, ScrollHandle, SharedString, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, PaperProps, StyledTypography, icon_slot};
use mutualzz_ui_core::{
    SurfaceRole, TypographyLevel, WallpaperSurfaceRole, theme_spacing, with_alpha,
};

use crate::components::paper::{self, paper};

const HEADER_MAX_HEIGHT: f32 = 47.2;
const HEADER_ICON_SIZE: f32 = 16.0;
const HEADER_DIVIDER_ALPHA: u8 = 22;

pub fn space_page_shell(
    scroll_id: impl Into<ElementId>,
    icon: IconName,
    title: impl Into<SharedString>,
    scroll: Option<&ScrollHandle>,
    content: AnyElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let surface = theme.colors.surface.solid();
    let header = paper(
        PaperProps {
            elevation: paper::embossed(5, 0),
            ..paper::default_props()
        },
        cx,
    )
    .shadow_none()
    .border_l_0()
    .border_r_0()
    .border_t_0()
    .when(mutualzz_ui::has_wallpaper(), |header| {
        header
            .bg(gpui::transparent_black())
            .border_color(with_alpha(surface, HEADER_DIVIDER_ALPHA))
    })
    .flex_none()
    .flex_row()
    .items_center()
    .gap(theme_spacing(2.0))
    .p(theme_spacing(2.5))
    .h_full()
    .max_h(px(HEADER_MAX_HEIGHT))
    .child(icon_slot(
        HEADER_ICON_SIZE,
        Icon::new(icon).weight(Weight::Bold),
    ))
    .child(
        div()
            .typography(TypographyLevel::LabelSm)
            .font_weight(FontWeight::BOLD)
            .text_color(theme.typography.colors.secondary)
            .child(title.into()),
    );
    let body = paper(
        PaperProps {
            elevation: 0,
            surface_role: mutualzz_ui::has_wallpaper()
                .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Content)),
            ..paper::default_props()
        },
        cx,
    )
    .id(scroll_id.into())
    .flex_col()
    .flex_1()
    .min_h_0()
    .overflow_y_scroll()
    .when_some(scroll, |body, scroll| body.track_scroll(scroll))
    .border_l_0()
    .border_r_0()
    .border_b_0()
    .rounded(px(0.0))
    .child(content);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .overflow_hidden()
        .h_full()
        .min_w_0()
        .child(header)
        .child(body)
        .into_any_element()
}
