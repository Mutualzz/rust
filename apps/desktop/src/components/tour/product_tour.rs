use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, FontWeight, Global, KeyDownEvent, Pixels, SharedString,
    Window, anchored, canvas, deferred, div, hsla, point, prelude::*, px,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::paper::{self, paper};

const TOUR_PRIORITY: usize = 50;
const CARD_WIDTH: f32 = 300.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 5;
const SPOTLIGHT_RADIUS: f32 = 12.0;
const SPOTLIGHT_SPREAD: f32 = 9999.0;
const SPOTLIGHT_DIM_ALPHA: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TourPlacement {
    Right,
    Bottom,
    Top,
    Inside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TourStop {
    pub target: &'static str,
    pub placement: TourPlacement,
}

#[derive(Default)]
pub struct TourTargets {
    bounds: HashMap<&'static str, Bounds<Pixels>>,
    seen: HashSet<&'static str>,
    present: HashSet<&'static str>,
}

impl Global for TourTargets {}

pub fn is_on_screen(target: &str, cx: &App) -> bool {
    target_bounds(target, cx).is_some()
}

pub fn target_bounds(target: &str, cx: &App) -> Option<Bounds<Pixels>> {
    let targets = cx.try_global::<TourTargets>()?;
    if !targets.present.contains(target) {
        return None;
    }
    targets
        .bounds
        .get(target)
        .copied()
        .filter(|bounds| bounds.size.width > px(0.0) && bounds.size.height > px(0.0))
}

pub fn tour_target(target: &'static str) -> AnyElement {
    canvas(
        move |bounds, window, cx| {
            let targets = cx.default_global::<TourTargets>();
            targets.seen.insert(target);
            if targets.bounds.get(target) != Some(&bounds) {
                targets.bounds.insert(target, bounds);
                window.defer(cx, |window, _cx| window.refresh());
            }
        },
        |_bounds, (), _window, _cx| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

pub fn tour_targets_sweep() -> AnyElement {
    deferred(
        canvas(
            |_bounds, window, cx| {
                let targets = cx.default_global::<TourTargets>();
                let seen = std::mem::take(&mut targets.seen);
                if seen != targets.present {
                    targets.present = seen;
                    window.defer(cx, |window, _cx| window.refresh());
                }
            },
            |_bounds, (), _window, _cx| {},
        )
        .absolute()
        .size_0(),
    )
    .into_any_element()
}

pub type TourAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ProductTourProps {
    pub stop: TourStop,
    pub stops_key: &'static str,
    pub rect: Bounds<Pixels>,
    pub index: usize,
    pub total: usize,
    pub on_close: TourAction,
    pub on_back: TourAction,
    pub on_next: TourAction,
}

struct CardPosition {
    top: Option<Pixels>,
    bottom: Option<Pixels>,
    left: Option<Pixels>,
    right: Option<Pixels>,
}

fn card_position(
    placement: TourPlacement,
    rect: Bounds<Pixels>,
    gap: Pixels,
    viewport: gpui::Size<Pixels>,
) -> CardPosition {
    match placement {
        TourPlacement::Inside => CardPosition {
            top: Some(rect.top() + gap),
            bottom: None,
            left: Some(rect.left() + gap),
            right: None,
        },
        TourPlacement::Bottom => CardPosition {
            top: Some(rect.bottom() + gap),
            bottom: None,
            left: None,
            right: Some(viewport.width - rect.right()),
        },
        TourPlacement::Top => CardPosition {
            top: None,
            bottom: Some(viewport.height - rect.top() + gap),
            left: Some(rect.left()),
            right: None,
        },
        TourPlacement::Right => {
            let lower_half = rect.top() > viewport.height / 2.0;
            CardPosition {
                top: (!lower_half).then_some(rect.top()),
                bottom: lower_half.then_some(viewport.height - rect.bottom()),
                left: Some(rect.right() + gap),
                right: None,
            }
        }
    }
}

pub fn product_tour(props: ProductTourProps, window: &Window, cx: &App) -> AnyElement {
    let ProductTourProps {
        stop,
        stops_key,
        rect,
        index,
        total,
        on_close,
        on_back,
        on_next,
    } = props;
    let viewport = window.viewport_size();
    let spotlight_inset = theme_spacing(1.0);
    let spread = px(SPOTLIGHT_SPREAD);
    let position = card_position(stop.placement, rect, theme_spacing(2.0), viewport);
    let is_last = index + 1 == total;
    let muted = cx.theme().typography.colors.muted;
    let escape_close = on_close.clone();
    let skip_close = on_close.clone();
    let done_close = on_close;

    let buttons = div()
        .flex()
        .flex_row()
        .gap(theme_spacing(1.0))
        .when(!is_last, |row| {
            row.child(
                Button::new(
                    "product-tour-skip",
                    t("settings:tour.skip"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Plain,
                        color: Color::Neutral.into(),
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| skip_close(window, cx)),
            )
        })
        .when(index > 0, |row| {
            row.child(
                Button::new(
                    "product-tour-back",
                    t("settings:tour.back"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Soft,
                        color: Color::Neutral.into(),
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(move |_event, window, cx| on_back(window, cx)),
            )
        })
        .child(
            Button::new(
                SharedString::from(format!("product-tour-next-{index}")),
                if is_last {
                    t("settings:tour.done")
                } else {
                    t("settings:tour.next")
                },
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    ..crate::components::button::default_props()
                },
            )
            .on_click(move |_event, window, cx| {
                if is_last {
                    done_close(window, cx);
                } else {
                    on_next(window, cx);
                }
            }),
        );

    let card = paper(
        PaperProps {
            elevation: CARD_ELEVATION,
            ..paper::default_props()
        },
        cx,
    )
    .absolute()
    .when_some(position.top, |card, top| card.top(top))
    .when_some(position.bottom, |card, bottom| card.bottom(bottom))
    .when_some(position.left, |card, left| card.left(left))
    .when_some(position.right, |card, right| card.right(right))
    .w(px(CARD_WIDTH))
    .flex_col()
    .rounded(px(CARD_RADIUS))
    .p(theme_spacing(2.5))
    .child(
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .typography(TypographyLevel::TitleMd)
                    .font_weight(FontWeight::BOLD)
                    .child(t(&format!("settings:{stops_key}.{}.title", stop.target))),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t(&format!("settings:{stops_key}.{}.body", stop.target))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(t_args(
                                "settings:tour.progress",
                                &[
                                    ("current", &(index + 1).to_string()),
                                    ("total", &total.to_string()),
                                ],
                            )),
                    )
                    .child(buttons),
            ),
    );

    deferred(
        anchored().position(point(px(0.0), px(0.0))).child(
            div()
                .id("product-tour")
                .occlude()
                .user_select_none()
                .relative()
                .w(viewport.width)
                .h(viewport.height)
                .child(mutualzz_ui::occluder())
                .child(
                    div()
                        .absolute()
                        .top(rect.top() - spotlight_inset - spread)
                        .left(rect.left() - spotlight_inset - spread)
                        .w(rect.size.width + (spotlight_inset + spread) * 2.0)
                        .h(rect.size.height + (spotlight_inset + spread) * 2.0)
                        .border(spread)
                        .border_color(hsla(0.0, 0.0, 0.0, SPOTLIGHT_DIM_ALPHA))
                        .rounded(spread + px(SPOTLIGHT_RADIUS)),
                )
                .child(card)
                .child(
                    canvas(
                        |_bounds, _window, _cx| {},
                        move |_bounds, (), window, _cx| {
                            let close = escape_close.clone();
                            window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
                                if phase == DispatchPhase::Capture
                                    && event.keystroke.key == "escape"
                                {
                                    close(window, cx);
                                }
                            });
                        },
                    )
                    .absolute()
                    .size_0(),
                ),
        ),
    )
    .with_priority(TOUR_PRIORITY)
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point as gpui_point, size};

    fn rect(left: f32, top: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(gpui_point(px(left), px(top)), size(px(width), px(height)))
    }

    #[test]
    fn right_placement_flips_to_the_bottom_edge_in_the_lower_half() {
        let viewport = size(px(1000.0), px(800.0));
        let upper = card_position(
            TourPlacement::Right,
            rect(10.0, 100.0, 40.0, 40.0),
            px(16.0),
            viewport,
        );
        assert_eq!(upper.top, Some(px(100.0)));
        assert_eq!(upper.left, Some(px(66.0)));
        let lower = card_position(
            TourPlacement::Right,
            rect(10.0, 600.0, 40.0, 40.0),
            px(16.0),
            viewport,
        );
        assert_eq!(lower.top, None);
        assert_eq!(lower.bottom, Some(px(160.0)));
    }

    #[test]
    fn bottom_and_top_placements_anchor_to_the_target_edges() {
        let viewport = size(px(1000.0), px(800.0));
        let bottom = card_position(
            TourPlacement::Bottom,
            rect(900.0, 10.0, 40.0, 30.0),
            px(16.0),
            viewport,
        );
        assert_eq!(bottom.top, Some(px(56.0)));
        assert_eq!(bottom.right, Some(px(60.0)));
        let top = card_position(
            TourPlacement::Top,
            rect(20.0, 700.0, 40.0, 40.0),
            px(16.0),
            viewport,
        );
        assert_eq!(top.bottom, Some(px(116.0)));
        assert_eq!(top.left, Some(px(20.0)));
    }
}
