use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, ElementId, Hsla, SharedString, Window, div, point, prelude::*, px,
};
use mutualzz_ui_core::{Hsva, TypographyLevel, theme_spacing, with_alpha};

use crate::tooltip::{Tooltip, TooltipProps};
use crate::typography::StyledTypography;
use crate::use_theme::ActiveTheme;

const SWATCH_SIZE: f32 = 20.0;
const LABEL_WIDTH: f32 = 52.0;
const SELECTED_GAP: f32 = 2.0;
const SELECTED_RING: f32 = 2.0;

fn ring(color: Hsla, spread: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(spread),
        inset: false,
    }
}

pub type PickHandler = Rc<dyn Fn(Hsva, &mut Window, &mut App)>;

pub fn color_swatch_row(
    id: ElementId,
    label: SharedString,
    colors: Vec<String>,
    selected_hex: &str,
    on_pick: PickHandler,
    cx: &App,
) -> Option<AnyElement> {
    if colors.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let border = with_alpha(theme.colors.neutral, 35);
    let primary = theme.colors.primary;
    let background = theme.colors.background.solid();
    let swatches = colors.into_iter().enumerate().filter_map(|(index, hex)| {
        let hsva = Hsva::from_hex(&hex)?;
        let selected = hex.eq_ignore_ascii_case(selected_hex);
        let pick = on_pick.clone();
        Some(
            Tooltip::new(
                ElementId::from((id.clone(), SharedString::from(format!("tip-{index}")))),
                TooltipProps::new(hex.to_uppercase()),
            )
            .child(
                div()
                    .id(ElementId::from((
                        id.clone(),
                        SharedString::from(format!("swatch-{index}")),
                    )))
                    .size(px(SWATCH_SIZE))
                    .rounded_full()
                    .bg(hsva.to_hsla())
                    .border_1()
                    .border_color(border)
                    .cursor_pointer()
                    .when(selected, |swatch| {
                        swatch.shadow(vec![
                            ring(primary, SELECTED_GAP + SELECTED_RING),
                            ring(background, SELECTED_GAP),
                        ])
                    })
                    .hover(|style| style.scale(1.12))
                    .on_click(move |_event, window, cx| pick(hsva, window, cx)),
            ),
        )
    });
    Some(
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(theme_spacing(1.0))
            .child(
                div()
                    .w(px(LABEL_WIDTH))
                    .h(px(SWATCH_SIZE))
                    .flex_none()
                    .flex()
                    .items_center()
                    .typography(TypographyLevel::LabelSm)
                    .text_color(theme.typography.colors.muted)
                    .child(label),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(0.75))
                    .children(swatches),
            )
            .into_any_element(),
    )
}
