use gpui::{AnyElement, App, Window, div, prelude::*, px};
use mutualzz_ui::PaperProps;
use mutualzz_ui_core::{Responsive, breakpoint_for_width, theme_spacing};

use crate::components::paper::{self, embossed, paper};

pub const DEFAULT_WIDTH: f32 = 640.0;
const PAGE_PADDING: f32 = 4.0;
const CARD_RADIUS: f32 = 16.0;
const SIGNED_OUT_ELEVATION: i8 = 3;
const CARD_PADDING: Responsive<f32> = Responsive {
    xs: 4.0,
    sm: Some(8.0),
    md: None,
    lg: None,
    xl: None,
};
const HEADER_PADDING_TOP: Responsive<f32> = Responsive {
    xs: 4.0,
    sm: Some(6.0),
    md: None,
    lg: None,
    xl: None,
};

pub struct OnboardingFrameProps {
    pub header: Option<AnyElement>,
    pub footer: Option<AnyElement>,
    pub width: f32,
    pub scrollable: bool,
    pub signed_in: bool,
}

pub fn content_width(width: f32, window: &Window) -> f32 {
    let viewport_width = f32::from(window.viewport_size().width);
    let breakpoint = breakpoint_for_width(viewport_width);
    let page_padding = f32::from(theme_spacing(PAGE_PADDING)) * 2.0;
    let card_padding = f32::from(theme_spacing(CARD_PADDING.resolve(breakpoint))) * 2.0;
    (viewport_width - page_padding).min(width) - card_padding
}

pub fn onboarding_frame(
    props: OnboardingFrameProps,
    content: AnyElement,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let padding = theme_spacing(CARD_PADDING.resolve(breakpoint));
    let body = div()
        .id("onboarding-body")
        .flex()
        .flex_col()
        .min_h_0()
        .flex_shrink(1.0)
        .p(padding)
        .when(props.scrollable, |body| body.overflow_y_scroll())
        .child(content);
    let card = if props.signed_in {
        paper(
            PaperProps {
                elevation: embossed(5, 3),
                ..paper::default_props()
            },
            cx,
        )
    } else {
        mutualzz_ui::paper(
            PaperProps {
                elevation: SIGNED_OUT_ELEVATION,
                ..PaperProps::default()
            },
            cx,
        )
    };
    div()
        .flex()
        .flex_col()
        .size_full()
        .min_h_0()
        .items_center()
        .justify_center()
        .gap(theme_spacing(4.0))
        .p(theme_spacing(PAGE_PADDING))
        .child(
            card.flex_col()
                .w_full()
                .max_w(px(props.width))
                .min_h_0()
                .flex_shrink(1.0)
                .rounded(px(CARD_RADIUS))
                .overflow_hidden()
                .children(props.header.map(|header| {
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .px(padding)
                        .pt(theme_spacing(HEADER_PADDING_TOP.resolve(breakpoint)))
                        .child(header)
                }))
                .child(body),
        )
        .children(
            props
                .footer
                .map(|footer| div().flex().flex_none().child(footer)),
        )
        .into_any_element()
}
