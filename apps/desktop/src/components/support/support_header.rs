use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{
    Breakpoint, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};

const ICON_SIZE: f32 = 22.0;
const BUTTON_ICON_SIZE: f32 = 16.0;
const XS_GUTTER: f32 = 12.0;

pub type SupportHeaderAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct SupportHeaderBack {
    pub label: SharedString,
    pub on_back: SupportHeaderAction,
}

pub struct SupportHeaderProps {
    pub title: SharedString,
    pub icon: Option<IconName>,
    pub back: Option<SupportHeaderBack>,
    pub on_exit: Option<SupportHeaderAction>,
}

pub fn support_header(props: SupportHeaderProps, window: &mut Window, cx: &App) -> AnyElement {
    let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
    let compact = breakpoint == Breakpoint::Xs;
    let small_soft = || ButtonProps {
        variant: Variant::Soft,
        size: SizeValue::Size(Size::Sm),
        ..crate::components::button::default_props()
    };
    let back = props.back.map(|back| {
        let on_back = back.on_back.clone();
        div().flex_none().child(
            Button::new("support-header-back", back.label, small_soft())
                .start_decorator(Icon::new(IconName::ArrowLeft).size(px(BUTTON_ICON_SIZE)))
                .on_click(move |_event, window, cx| on_back(window, cx)),
        )
    });
    let icon = props.icon.map(|icon| {
        Icon::new(icon)
            .weight(Weight::Fill)
            .size(px(ICON_SIZE))
            .color(cx.theme().typography.colors.primary)
    });
    let exit = props.on_exit.map(|on_exit| {
        div().flex_none().child(
            Button::new("support-header-exit", t("common:close"), small_soft())
                .start_decorator(Icon::new(IconName::X).size(px(BUTTON_ICON_SIZE)))
                .on_click(move |_event, window, cx| on_exit(window, cx)),
        )
    });
    paper(
        PaperProps {
            elevation: paper::embossed(3, 0),
            ..paper::default_props()
        },
        cx,
    )
    .border_t_0()
    .border_l_0()
    .border_r_0()
    .px(if compact {
        px(XS_GUTTER)
    } else {
        theme_spacing(3.0)
    })
    .py(if compact {
        px(XS_GUTTER)
    } else {
        theme_spacing(2.0)
    })
    .flex_row()
    .items_center()
    .justify_between()
    .gap(theme_spacing(1.25))
    .w_full()
    .flex_none()
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.25))
            .min_w_0()
            .children(back)
            .children(icon)
            .child(
                div()
                    .typography(if compact {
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
    .children(exit)
    .into_any_element()
}
