use gpui::{AnyElement, App, Hsla, div, prelude::*, px};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::dynamic_elevation;

const HOLLOW_RING_ELEVATION: i8 = 10;

fn round_px(value: f32) -> f32 {
    value.round().max(1.0)
}

fn round_even(value: f32) -> f32 {
    ((value / 2.0).round() * 2.0).max(2.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatusBadgeLayout {
    pub badge_diameter: f32,
    pub ring_thickness: f32,
    pub center_x: f32,
    pub center_y: f32,
}

pub fn status_badge_layout(avatar_size: f32) -> StatusBadgeLayout {
    let badge_diameter = round_even(avatar_size * 0.35).max(12.0);
    let ring_thickness = round_px(badge_diameter * 0.2).max(2.0);
    let x_nudge = round_px(badge_diameter * 0.65);
    let y_nudge = round_px(badge_diameter * 0.45);
    StatusBadgeLayout {
        badge_diameter,
        ring_thickness,
        center_x: avatar_size - x_nudge,
        center_y: avatar_size - y_nudge,
    }
}

pub fn is_status_badge_visible(status: &str) -> bool {
    matches!(status, "online" | "idle" | "dnd")
}

fn circle(center_x: f32, center_y: f32, width: f32, height: f32, color: Hsla) -> AnyElement {
    div()
        .absolute()
        .left(px(center_x - width / 2.0))
        .top(px(center_y - height / 2.0))
        .w(px(width))
        .h(px(height))
        .rounded_full()
        .bg(color)
        .into_any_element()
}

pub fn status_badge_cutout(
    status: &str,
    avatar_size: f32,
    cut_color: Hsla,
    show_offline: bool,
    cx: &App,
) -> Vec<AnyElement> {
    let hollow = show_offline && status == "offline";
    if !hollow && !is_status_badge_visible(status) {
        return Vec::new();
    }
    let colors = cx.theme().colors;
    let fill_color = match status {
        "online" => colors.success,
        "idle" => colors.warning,
        _ => colors.danger,
    };
    let layout = status_badge_layout(avatar_size);
    let diameter = layout.badge_diameter;
    let inner_diameter = (diameter - layout.ring_thickness * 2.0).max(1.0);
    let center_x = layout.center_x;
    let center_y = layout.center_y;

    if hollow {
        let ring_thickness = round_px(inner_diameter * 0.18).max(2.0);
        let hole_diameter = inner_diameter - ring_thickness * 2.0;
        return vec![
            circle(center_x, center_y, diameter, diameter, cut_color),
            circle(
                center_x,
                center_y,
                inner_diameter,
                inner_diameter,
                dynamic_elevation(cut_color, HOLLOW_RING_ELEVATION),
            ),
            circle(center_x, center_y, hole_diameter, hole_diameter, cut_color),
        ];
    }
    let mut layers = vec![
        circle(center_x, center_y, diameter, diameter, cut_color),
        circle(
            center_x,
            center_y,
            inner_diameter,
            inner_diameter,
            fill_color,
        ),
    ];
    match status {
        "idle" => {
            let cutout_diameter = round_px(inner_diameter * 0.78);
            let cutout_offset = round_px(inner_diameter * 0.18);
            layers.push(circle(
                center_x - cutout_offset,
                center_y - cutout_offset,
                cutout_diameter,
                cutout_diameter,
                cut_color,
            ));
        }
        "dnd" => {
            let bar_width = round_even(inner_diameter * 0.76);
            let bar_height = round_even(inner_diameter * 0.28);
            layers.push(circle(center_x, center_y, bar_width, bar_height, cut_color));
        }
        _ => {}
    }
    layers
}

pub fn status_picker_badge(status: &str, size: f32, background: Hsla, cx: &App) -> AnyElement {
    let colors = cx.theme().colors;
    let center = size / 2.0;
    let diameter = round_even(size * 0.5);
    let mut layers = Vec::new();
    if matches!(status, "invisible" | "offline") {
        let ring_thickness = round_px(diameter * 0.18).max(2.0);
        let hole = diameter - ring_thickness * 2.0;
        layers.push(circle(
            center,
            center,
            diameter,
            diameter,
            dynamic_elevation(background, HOLLOW_RING_ELEVATION),
        ));
        layers.push(circle(center, center, hole, hole, background));
    } else {
        let fill_color = match status {
            "online" => colors.success,
            "idle" => colors.warning,
            _ => colors.danger,
        };
        layers.push(circle(center, center, diameter, diameter, fill_color));
        match status {
            "idle" => {
                let cutout = round_px(diameter * 0.78);
                let offset = round_px(diameter * 0.18);
                layers.push(circle(
                    center - offset,
                    center - offset,
                    cutout,
                    cutout,
                    background,
                ));
            }
            "dnd" => {
                let bar_width = round_even(diameter * 0.76);
                let bar_height = round_even(diameter * 0.28);
                layers.push(circle(center, center, bar_width, bar_height, background));
            }
            _ => {}
        }
    }
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .children(layers)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forty_eight_pixel_avatar_matches_electron_metrics() {
        let layout = status_badge_layout(48.0);
        assert_eq!(layout.badge_diameter, 16.0);
        assert_eq!(layout.ring_thickness, 3.0);
        assert_eq!(layout.center_x, 38.0);
        assert_eq!(layout.center_y, 41.0);
    }

    #[test]
    fn only_active_statuses_show_a_badge() {
        assert!(is_status_badge_visible("dnd"));
        assert!(!is_status_badge_visible("offline"));
        assert!(!is_status_badge_visible("invisible"));
    }
}
