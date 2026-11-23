use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{
    Breakpoint, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};

const ICON_SIZE: f32 = 22.0;
const BACK_ICON_SIZE: f32 = 16.0;
const XS_GUTTER: f32 = 8.0;

pub type StaffBackHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct StaffPanelHeaderProps {
    pub title: SharedString,
    pub icon: IconName,
    pub back_label: SharedString,
    pub on_back: StaffBackHandler,
    pub trailing: Option<AnyElement>,
}

pub fn staff_corner_radius(breakpoint: Breakpoint) -> gpui::Pixels {
    match breakpoint {
        Breakpoint::Xs => px(12.0),
        Breakpoint::Sm => px(20.0),
        _ => px(24.0),
    }
}

pub fn staff_gutter_x(breakpoint: Breakpoint) -> gpui::Pixels {
    if breakpoint == Breakpoint::Xs {
        px(XS_GUTTER)
    } else {
        theme_spacing(3.0)
    }
}

pub fn staff_gutter_y(breakpoint: Breakpoint, sm_spacing: f32) -> gpui::Pixels {
    if breakpoint == Breakpoint::Xs {
        px(XS_GUTTER)
    } else {
        theme_spacing(sm_spacing)
    }
}

pub fn staff_panel_header(
    props: StaffPanelHeaderProps,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let primary = cx.theme().typography.colors.primary;
    let on_back = props.on_back.clone();
    paper(
        PaperProps {
            elevation: paper::embossed(3, 0),
            ..paper::default_props()
        },
        cx,
    )
    .border_t_0()
    .border_l_0()
    .rounded_tr(staff_corner_radius(breakpoint))
    .px(staff_gutter_x(breakpoint))
    .py(staff_gutter_y(breakpoint, 4.0))
    .flex_row()
    .items_center()
    .justify_between()
    .gap(theme_spacing(1.25))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.25))
            .min_w_0()
            .child(
                div().flex_none().child(
                    Button::new(
                        "staff-panel-back",
                        props.back_label,
                        ButtonProps {
                            variant: Variant::Soft,
                            size: SizeValue::Size(Size::Sm),
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::ArrowLeft).size(px(BACK_ICON_SIZE)))
                    .on_click(move |_event, window, cx| on_back(window, cx)),
                ),
            )
            .child(
                Icon::new(props.icon)
                    .weight(Weight::Fill)
                    .size(px(ICON_SIZE))
                    .color(primary),
            )
            .child(
                div()
                    .typography(if breakpoint == Breakpoint::Xs {
                        TypographyLevel::H6
                    } else {
                        TypographyLevel::H5
                    })
                    .font_family(MONOSPACE_FONT)
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(props.title),
            ),
    )
    .children(props.trailing)
    .into_any_element()
}
