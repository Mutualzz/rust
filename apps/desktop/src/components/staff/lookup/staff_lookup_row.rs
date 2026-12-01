use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, CursorStyle, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::paper;
use crate::components::staff::shadowless_paper;

const ROW_RADIUS: f32 = 10.0;
const ROW_TRANSITION: Duration = Duration::from_millis(150);

pub type LookupRowClick = Rc<dyn Fn(&mut Window, &mut App)>;
pub type LookupRowHover = Rc<dyn Fn(SharedString, bool, &mut App)>;

pub struct StaffLookupRowProps {
    pub id: SharedString,
    pub leading: AnyElement,
    pub primary: String,
    pub primary_decorator: Option<AnyElement>,
    pub secondary: String,
    pub hovered: bool,
    pub on_hover: LookupRowHover,
    pub on_click: LookupRowClick,
}

pub fn set_hovered_row(current: &mut Option<SharedString>, id: SharedString, hovering: bool) {
    if hovering {
        *current = Some(id);
    } else if current.as_ref() == Some(&id) {
        *current = None;
    }
}

pub fn staff_lookup_row(props: StaffLookupRowProps, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let hover_id = props.id.clone();
    let on_hover = props.on_hover;
    let on_click = props.on_click;
    let key_click = on_click.clone();
    shadowless_paper(
        PaperProps {
            variant: PaperVariant::Elevation,
            elevation: if props.hovered {
                paper::embossed(3, 1)
            } else {
                0
            },
            ..PaperProps::default()
        },
        cx,
    )
    .id(props.id)
    .relative()
    .role(gpui::accesskit::Role::Button)
    .aria_label(props.primary.clone())
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        ROW_TRANSITION,
        gpui::css_ease,
    )
    .p(theme_spacing(1.5))
    .rounded(px(ROW_RADIUS))
    .cursor(CursorStyle::PointingHand)
    .on_hover(move |hovering, _window, cx| on_hover(hover_id.clone(), *hovering, cx))
    .on_click(move |_event, window, cx| on_click(window, cx))
    .child(
        mutualzz_ui::KeyTarget::new("lookup-row-key")
            .radius(px(ROW_RADIUS))
            .on_click(move |_event, window, cx| key_click(window, cx)),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .min_w_0()
            .gap(theme_spacing(1.5))
            .child(props.leading)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.1))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .min_w_0()
                            .gap(theme_spacing(0.75))
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyMd)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .min_w_0()
                                    .child(props.primary),
                            )
                            .children(props.primary_decorator),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(props.secondary),
                    ),
            ),
    )
    .into_any_element()
}
