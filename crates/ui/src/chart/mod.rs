mod helpers;
mod types;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, LineCap, LineJoin, MouseMoveEvent, PathBuilder,
    PathStyle, Pixels, Point, SharedString, StrokeOptions, Window, canvas, div, fill, point,
    prelude::*, px, size,
};
use mutualzz_ui_core::{Color, ColorLike, ColorValue, TypographyLevel, resolve_color};

pub use helpers::{default_format_value, label_tick_indexes, nice_ticks};
pub use types::{ChartFormatter, ChartLabelFormatter, ChartProps, ChartSeries, ChartType};

use crate::paper::{PaperProps, paper};
use crate::typography::StyledTypography;
use crate::use_theme::ActiveTheme;

const PADDING_TOP: f32 = 8.0;
const PADDING_BOTTOM: f32 = 24.0;
const AXIS_GAP: f32 = 8.0;
const AXIS_CHAR_WIDTH: f32 = 7.0;
const LINE_WIDTH: f32 = 2.0;
const MARKER_RADIUS: f32 = 4.0;
const MARKER_RING: f32 = 2.0;
const BAR_GAP: f32 = 2.0;
const BAR_RADIUS: f32 = 4.0;
const MAX_X_TICKS: usize = 6;
const TICK_COUNT: usize = 4;
const TOOLTIP_OFFSET: f32 = 12.0;
const TOOLTIP_WIDTH: f32 = 180.0;
const GRID_OPACITY: f32 = 0.25;
const HOVER_SLOT_OPACITY: f32 = 0.12;
const SWATCH_SIZE: f32 = 8.0;
const LABEL_BOX_HEIGHT: f32 = 16.0;
const X_LABEL_WIDTH: f32 = 80.0;

#[derive(Default)]
struct ChartState {
    hover_index: Option<usize>,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

#[derive(Clone, Copy)]
struct ChartGeometry {
    chart_type: ChartType,
    point_count: usize,
    plot_left: f32,
    plot_width: f32,
    plot_height: f32,
    top_tick: f64,
}

impl ChartGeometry {
    fn slot_width(&self) -> f32 {
        if self.point_count == 0 {
            0.0
        } else {
            self.plot_width / self.point_count as f32
        }
    }

    fn x_for(&self, index: usize) -> f32 {
        if self.chart_type == ChartType::Bar || self.point_count <= 1 {
            self.plot_left + self.slot_width() * index as f32 + self.slot_width() / 2.0
        } else {
            self.plot_left + self.plot_width * index as f32 / (self.point_count - 1) as f32
        }
    }

    fn y_for(&self, value: f64) -> f32 {
        let fraction = (value.max(0.0) / self.top_tick) as f32;
        PADDING_TOP + self.plot_height - fraction * self.plot_height
    }

    fn index_at(&self, relative_x: f32) -> Option<usize> {
        if self.point_count == 0 || self.plot_width <= 0.0 {
            return None;
        }
        let relative = relative_x - self.plot_left;
        let raw = if self.chart_type == ChartType::Bar || self.point_count <= 1 {
            (relative / self.slot_width()).floor()
        } else {
            (relative / self.plot_width * (self.point_count - 1) as f32).round()
        };
        Some(raw.clamp(0.0, (self.point_count - 1) as f32) as usize)
    }
}

#[derive(IntoElement)]
pub struct Chart {
    id: ElementId,
    props: ChartProps,
}

impl Chart {
    pub fn new(id: impl Into<ElementId>, props: ChartProps) -> Self {
        Self {
            id: id.into(),
            props,
        }
    }
}

fn top_rounded_bar(
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    origin: Point<Pixels>,
) -> Option<gpui::Path> {
    if height <= 0.0 || width <= 0.0 {
        return None;
    }
    let corner = BAR_RADIUS.min(width / 2.0).min(height);
    let at = |x: f32, y: f32| point(origin.x + px(x), origin.y + px(y));
    let bottom = top + height;
    let mut builder = PathBuilder::fill();
    builder.move_to(at(left, bottom));
    builder.line_to(at(left, top + corner));
    builder.curve_to(at(left + corner, top), at(left, top));
    builder.line_to(at(left + width - corner, top));
    builder.curve_to(at(left + width, top + corner), at(left + width, top));
    builder.line_to(at(left + width, bottom));
    builder.close();
    builder.build().ok()
}

fn swatch(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(SWATCH_SIZE))
        .rounded(px(2.0))
        .bg(color)
        .into_any_element()
}

impl RenderOnce for Chart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_window, _cx| ChartState::default());
        let hover_index = state.read(cx).hover_index;
        let bounds_cell = state.read(cx).bounds.clone();
        let theme = cx.theme();
        let colors: Vec<Hsla> = props
            .series
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                resolve_color(
                    entry.color.unwrap_or(ColorValue::Theme(if index == 0 {
                        Color::Primary
                    } else {
                        Color::Neutral
                    })),
                    theme,
                )
            })
            .collect();
        let muted = theme.typography.colors.muted;
        let ring_color = match theme.colors.surface {
            ColorLike::Solid(color) => color,
            ColorLike::LinearGradient(_) => theme.colors.common.white,
        };

        let format_value: ChartFormatter = props
            .format_value
            .clone()
            .unwrap_or_else(|| Rc::new(|value| default_format_value(value).into()));
        let format_label: ChartLabelFormatter = props
            .format_label
            .clone()
            .unwrap_or_else(|| Rc::new(|label: &str| SharedString::from(label.to_string())));
        let format_tick = props.format_tick.clone().unwrap_or(format_label.clone());

        let max_value = props
            .series
            .iter()
            .flat_map(|entry| entry.values.iter().copied())
            .filter(|value| value.is_finite())
            .fold(0.0_f64, f64::max);
        let ticks = nice_ticks(max_value, TICK_COUNT);
        let top_tick = ticks
            .last()
            .copied()
            .filter(|tick| *tick > 0.0)
            .unwrap_or(1.0);
        let tick_labels: Vec<SharedString> = ticks.iter().map(|tick| format_value(*tick)).collect();
        let longest = tick_labels
            .iter()
            .map(|label| label.chars().count())
            .max()
            .unwrap_or(1);
        let plot_left = longest as f32 * AXIS_CHAR_WIDTH + AXIS_GAP;
        let height = props.height;
        let plot_height = (height - PADDING_TOP - PADDING_BOTTOM).max(0.0);
        let point_count = props.labels.len();
        let chart_type = props.chart_type;
        let geometry_for = move |width: f32| ChartGeometry {
            chart_type,
            point_count,
            plot_left,
            plot_width: (width - plot_left).max(0.0),
            plot_height,
            top_tick,
        };

        let measured_width = bounds_cell
            .get()
            .map(|bounds| f32::from(bounds.size.width))
            .unwrap_or(0.0);
        let geometry = geometry_for(measured_width);

        let series = Rc::new(props.series.clone());
        let painter = {
            let series = series.clone();
            let colors = colors.clone();
            let ticks = ticks.clone();
            let bounds_cell = bounds_cell.clone();
            canvas(
                move |bounds, _window, _cx| bounds,
                move |bounds, _prepaint, window, _cx| {
                    let previous_width = bounds_cell.get().map(|stored| stored.size.width);
                    bounds_cell.set(Some(bounds));
                    if previous_width != Some(bounds.size.width) {
                        window.refresh();
                    }
                    let width = f32::from(bounds.size.width);
                    let geometry = geometry_for(width);
                    let origin = bounds.origin;
                    let at = |x: f32, y: f32| point(origin.x + px(x), origin.y + px(y));

                    for tick in &ticks {
                        let y = geometry.y_for(*tick);
                        window.paint_quad(fill(
                            Bounds::new(
                                at(geometry.plot_left, y),
                                size(px(width - geometry.plot_left), px(1.0)),
                            ),
                            muted.opacity(GRID_OPACITY),
                        ));
                    }

                    if let Some(index) = hover_index.filter(|index| *index < point_count) {
                        match chart_type {
                            ChartType::Line => {
                                let x = geometry.x_for(index);
                                window.paint_quad(fill(
                                    Bounds::new(
                                        at(x - 0.5, PADDING_TOP),
                                        size(px(1.0), px(geometry.plot_height)),
                                    ),
                                    muted,
                                ));
                            }
                            ChartType::Bar => {
                                let slot = geometry.slot_width();
                                window.paint_quad(fill(
                                    Bounds::new(
                                        at(geometry.plot_left + slot * index as f32, PADDING_TOP),
                                        size(px(slot), px(geometry.plot_height)),
                                    ),
                                    muted.opacity(HOVER_SLOT_OPACITY),
                                ));
                            }
                        }
                    }

                    let series_count = series.len();
                    let slot = geometry.slot_width();
                    let group_width = (slot - BAR_GAP * 2.0).max(0.0);
                    let bar_width = if series_count > 0 {
                        ((group_width - BAR_GAP * (series_count as f32 - 1.0))
                            / series_count as f32)
                            .max(1.0)
                    } else {
                        0.0
                    };

                    for (series_index, entry) in series.iter().enumerate() {
                        let color = colors[series_index];
                        match chart_type {
                            ChartType::Line => {
                                if entry.values.len() < 2 {
                                    continue;
                                }
                                let mut builder = PathBuilder::stroke(px(LINE_WIDTH)).with_style(
                                    PathStyle::Stroke(StrokeOptions {
                                        line_width: LINE_WIDTH,
                                        line_cap: LineCap::Round,
                                        line_join: LineJoin::Round,
                                        ..Default::default()
                                    }),
                                );
                                for (index, value) in entry.values.iter().enumerate() {
                                    let target = at(geometry.x_for(index), geometry.y_for(*value));
                                    if index == 0 {
                                        builder.move_to(target);
                                    } else {
                                        builder.line_to(target);
                                    }
                                }
                                if let Ok(path) = builder.build() {
                                    window.paint_path(path, color);
                                }
                            }
                            ChartType::Bar => {
                                for (index, value) in entry.values.iter().enumerate() {
                                    let top = geometry.y_for(*value);
                                    let left = geometry.plot_left
                                        + slot * index as f32
                                        + BAR_GAP
                                        + series_index as f32 * (bar_width + BAR_GAP);
                                    if let Some(path) = top_rounded_bar(
                                        left,
                                        top,
                                        bar_width,
                                        PADDING_TOP + geometry.plot_height - top,
                                        origin,
                                    ) {
                                        window.paint_path(path, color);
                                    }
                                }
                            }
                        }
                    }

                    if chart_type == ChartType::Line
                        && let Some(index) = hover_index.filter(|index| *index < point_count)
                    {
                        let x = geometry.x_for(index);
                        for (series_index, entry) in series.iter().enumerate() {
                            let y = geometry.y_for(entry.values.get(index).copied().unwrap_or(0.0));
                            let outer = MARKER_RADIUS + MARKER_RING / 2.0;
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        at(x - outer, y - outer),
                                        size(px(outer * 2.0), px(outer * 2.0)),
                                    ),
                                    colors[series_index],
                                )
                                .corner_radii(px(outer))
                                .border_widths(px(MARKER_RING))
                                .border_color(ring_color),
                            );
                        }
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };

        let y_labels: Vec<AnyElement> = ticks
            .iter()
            .zip(tick_labels.iter())
            .map(|(tick, label)| {
                div()
                    .absolute()
                    .left_0()
                    .top(px(geometry.y_for(*tick) - LABEL_BOX_HEIGHT / 2.0))
                    .w(px(plot_left - AXIS_GAP))
                    .h(px(LABEL_BOX_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_end()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .whitespace_nowrap()
                    .child(label.clone())
                    .into_any_element()
            })
            .collect();

        let x_labels: Vec<AnyElement> = if measured_width > 0.0 {
            label_tick_indexes(point_count, MAX_X_TICKS)
                .into_iter()
                .map(|index| {
                    let x = geometry.x_for(index);
                    let text = format_tick(&props.labels[index]);
                    let label = div()
                        .absolute()
                        .top(px(height - PADDING_BOTTOM + 4.0))
                        .h(px(LABEL_BOX_HEIGHT))
                        .flex()
                        .items_center()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .whitespace_nowrap();
                    let label = if chart_type == ChartType::Line && index == 0 {
                        label.left(px(x))
                    } else if chart_type == ChartType::Line && index + 1 == point_count {
                        label.right(px(measured_width - x))
                    } else {
                        label
                            .left(px(x - X_LABEL_WIDTH / 2.0))
                            .w(px(X_LABEL_WIDTH))
                            .justify_center()
                    };
                    label.child(text).into_any_element()
                })
                .collect()
        } else {
            Vec::new()
        };

        let tooltip = hover_index
            .filter(|index| *index < point_count && measured_width > 0.0)
            .map(|index| {
                let hover_x = geometry.x_for(index);
                let left = if hover_x + TOOLTIP_OFFSET + TOOLTIP_WIDTH > measured_width {
                    (hover_x - TOOLTIP_OFFSET - TOOLTIP_WIDTH).max(0.0)
                } else {
                    hover_x + TOOLTIP_OFFSET
                };
                paper(
                    PaperProps {
                        elevation: 3,
                        ..PaperProps::default()
                    },
                    cx,
                )
                .absolute()
                .top_0()
                .left(px(left))
                .w(px(TOOLTIP_WIDTH))
                .flex_col()
                .p(mutualzz_ui_core::theme_spacing(1.25))
                .gap(mutualzz_ui_core::theme_spacing(0.5))
                .rounded(px(8.0))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .text_color(muted)
                        .child(format_label(&props.labels[index])),
                )
                .children(series.iter().enumerate().map(|(series_index, entry)| {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(mutualzz_ui_core::theme_spacing(0.75))
                        .child(swatch(colors[series_index]))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .typography(TypographyLevel::BodySm)
                                .text_color(theme.typography.colors.secondary)
                                .child(entry.label.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(gpui::FontWeight::BOLD)
                                .child(format_value(
                                    entry.values.get(index).copied().unwrap_or(0.0),
                                )),
                        )
                }))
                .into_any_element()
            });

        let legend = (series.len() > 1).then(|| {
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(mutualzz_ui_core::theme_spacing(2.0))
                .children(series.iter().enumerate().map(|(index, entry)| {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(mutualzz_ui_core::theme_spacing(0.75))
                        .child(swatch(colors[index]))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(theme.typography.colors.secondary)
                                .child(entry.label.clone()),
                        )
                }))
        });

        let move_state = state.clone();
        let move_bounds = bounds_cell.clone();
        let hover_state = state.clone();

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(mutualzz_ui_core::theme_spacing(1.0))
            .children(legend)
            .child(
                div()
                    .id(self.id)
                    .role(gpui::accesskit::Role::Image)
                    .aria_label(props.aria_label.clone())
                    .relative()
                    .w_full()
                    .h(px(height))
                    .child(painter)
                    .children(y_labels)
                    .children(x_labels)
                    .children(tooltip)
                    .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                        let Some(bounds) = move_bounds.get() else {
                            return;
                        };
                        let next = if bounds.contains(&event.position) {
                            geometry_for(f32::from(bounds.size.width))
                                .index_at(f32::from(event.position.x - bounds.origin.x))
                        } else {
                            None
                        };
                        move_state.update(cx, |chart, cx| {
                            if chart.hover_index != next {
                                chart.hover_index = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_hover(move |hovered, _window, cx| {
                        if !hovered {
                            hover_state.update(cx, |chart, cx| {
                                if chart.hover_index.is_some() {
                                    chart.hover_index = None;
                                    cx.notify();
                                }
                            });
                        }
                    }),
            )
    }
}
