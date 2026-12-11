use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use mutualzz_ui::PaperProps;
use mutualzz_ui_core::{OverlaySurfaceRole, SurfaceRole, theme_spacing};

use super::SupportAction;
use super::support_header::{SupportHeaderProps, support_header};
use crate::components::paper::{self, paper};

const PADDING_TOP: f32 = 1.0;
pub const SUPPORT_LAYOUT_PADDING: f32 = 4.0;
const RADIUS: f32 = 12.0;

pub struct SupportLayoutProps {
    pub title: SharedString,
    pub max_width: f32,
    pub on_back: Option<SupportAction>,
    pub on_exit: SupportAction,
}

pub fn support_layout(props: SupportLayoutProps, content: AnyElement, cx: &App) -> AnyElement {
    let header = support_header(
        SupportHeaderProps {
            title: props.title,
            on_back: props.on_back,
            on_exit: props.on_exit,
        },
        cx,
    );
    div()
        .flex()
        .flex_col()
        .items_center()
        .size_full()
        .min_h_0()
        .pt(theme_spacing(PADDING_TOP))
        .px(theme_spacing(SUPPORT_LAYOUT_PADDING))
        .pb(theme_spacing(SUPPORT_LAYOUT_PADDING))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .w_full()
                .max_w(px(props.max_width))
                .min_h_0()
                .child(header)
                .child(
                    paper(
                        PaperProps {
                            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                            elevation: paper::embossed(5, 1),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .flex_col()
                    .flex_1()
                    .w_full()
                    .min_w_0()
                    .min_h_0()
                    .rounded(px(RADIUS))
                    .overflow_hidden()
                    .child(content),
                ),
        )
        .into_any_element()
}
