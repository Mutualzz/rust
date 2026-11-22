use mutualzz_ui_core::profile_canvas::{CanvasRect, PixelRect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideAxis {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapGuide {
    pub axis: GuideAxis,
    pub position: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapResult {
    pub rect: PixelRect,
    pub guides: Vec<SnapGuide>,
}

#[derive(Debug, Clone, Copy)]
struct AxisSnap {
    offset: f64,
    position: f64,
}

fn vertical_lines(rect: &PixelRect) -> [f64; 3] {
    [
        rect.left,
        rect.left + rect.width / 2.0,
        rect.left + rect.width,
    ]
}

fn horizontal_lines(rect: &PixelRect) -> [f64; 3] {
    [
        rect.top,
        rect.top + rect.height / 2.0,
        rect.top + rect.height,
    ]
}

fn closest_snap(anchors: &[f64], targets: &[f64], threshold: f64) -> Option<AxisSnap> {
    let mut closest: Option<AxisSnap> = None;
    for anchor in anchors {
        for target in targets {
            let offset = target - anchor;
            if offset.abs() > threshold {
                continue;
            }
            if closest.is_none_or(|current| offset.abs() < current.offset.abs()) {
                closest = Some(AxisSnap {
                    offset,
                    position: *target,
                });
            }
        }
    }
    closest
}

fn target_rects(canvas: CanvasRect, other_rects: &[PixelRect]) -> Vec<PixelRect> {
    let mut rects = vec![PixelRect {
        left: 0.0,
        top: 0.0,
        width: canvas.width,
        height: canvas.height,
    }];
    rects.extend_from_slice(other_rects);
    rects
}

pub fn snap_rect_to_guides(
    rect: PixelRect,
    other_rects: &[PixelRect],
    canvas: CanvasRect,
    threshold: f64,
) -> SnapResult {
    let targets = target_rects(canvas, other_rects);
    let vertical_targets: Vec<f64> = targets.iter().flat_map(vertical_lines).collect();
    let horizontal_targets: Vec<f64> = targets.iter().flat_map(horizontal_lines).collect();
    let vertical = closest_snap(&vertical_lines(&rect), &vertical_targets, threshold);
    let horizontal = closest_snap(&horizontal_lines(&rect), &horizontal_targets, threshold);
    let mut guides = Vec::new();
    if let Some(snap) = vertical {
        guides.push(SnapGuide {
            axis: GuideAxis::Vertical,
            position: snap.position,
        });
    }
    if let Some(snap) = horizontal {
        guides.push(SnapGuide {
            axis: GuideAxis::Horizontal,
            position: snap.position,
        });
    }
    SnapResult {
        rect: PixelRect {
            left: rect.left + vertical.map_or(0.0, |snap| snap.offset),
            top: rect.top + horizontal.map_or(0.0, |snap| snap.offset),
            ..rect
        },
        guides,
    }
}

pub fn snap_resize_to_guides(
    rect: PixelRect,
    handle: &str,
    other_rects: &[PixelRect],
    canvas: CanvasRect,
    threshold: f64,
) -> SnapResult {
    let targets = target_rects(canvas, other_rects);
    let vertical_targets: Vec<f64> = targets.iter().flat_map(vertical_lines).collect();
    let horizontal_targets: Vec<f64> = targets.iter().flat_map(horizontal_lines).collect();
    let mut guides = Vec::new();
    let PixelRect {
        mut left,
        mut top,
        mut width,
        mut height,
    } = rect;
    if handle.contains('w') {
        if let Some(snap) = closest_snap(&[left], &vertical_targets, threshold) {
            left += snap.offset;
            width -= snap.offset;
            guides.push(SnapGuide {
                axis: GuideAxis::Vertical,
                position: snap.position,
            });
        }
    } else if handle.contains('e')
        && let Some(snap) = closest_snap(&[left + width], &vertical_targets, threshold)
    {
        width += snap.offset;
        guides.push(SnapGuide {
            axis: GuideAxis::Vertical,
            position: snap.position,
        });
    }
    if handle.contains('n') {
        if let Some(snap) = closest_snap(&[top], &horizontal_targets, threshold) {
            top += snap.offset;
            height -= snap.offset;
            guides.push(SnapGuide {
                axis: GuideAxis::Horizontal,
                position: snap.position,
            });
        }
    } else if handle.contains('s')
        && let Some(snap) = closest_snap(&[top + height], &horizontal_targets, threshold)
    {
        height += snap.offset;
        guides.push(SnapGuide {
            axis: GuideAxis::Horizontal,
            position: snap.position,
        });
    }
    SnapResult {
        rect: PixelRect {
            left,
            top,
            width,
            height,
        },
        guides,
    }
}

pub fn bounding_rect(rects: &[PixelRect]) -> PixelRect {
    let left = rects
        .iter()
        .map(|rect| rect.left)
        .fold(f64::INFINITY, f64::min);
    let top = rects
        .iter()
        .map(|rect| rect.top)
        .fold(f64::INFINITY, f64::min);
    let right = rects
        .iter()
        .map(|rect| rect.left + rect.width)
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = rects
        .iter()
        .map(|rect| rect.top + rect.height)
        .fold(f64::NEG_INFINITY, f64::max);
    PixelRect {
        left,
        top,
        width: right - left,
        height: bottom - top,
    }
}

pub fn clamp_rect_position(rect: PixelRect, canvas: CanvasRect) -> PixelRect {
    PixelRect {
        left: rect.left.max(0.0).min((canvas.width - rect.width).max(0.0)),
        top: rect
            .top
            .max(0.0)
            .min((canvas.height - rect.height).max(0.0)),
        ..rect
    }
}

pub fn rects_intersect(first: &PixelRect, second: &PixelRect) -> bool {
    first.left < second.left + second.width
        && first.left + first.width > second.left
        && first.top < second.top + second.height
        && first.top + first.height > second.top
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: f64, top: f64, width: f64, height: f64) -> PixelRect {
        PixelRect {
            left,
            top,
            width,
            height,
        }
    }

    const CANVAS: CanvasRect = CanvasRect {
        width: 1600.0,
        height: 900.0,
    };

    #[test]
    fn moving_snaps_to_the_closest_edge_or_centre() {
        let other = rect(400.0, 100.0, 200.0, 100.0);
        let snapped = snap_rect_to_guides(rect(603.0, 300.0, 100.0, 50.0), &[other], CANVAS, 6.0);
        assert_eq!(snapped.rect.left, 600.0);
        assert_eq!(snapped.guides.len(), 1);
        assert_eq!(snapped.guides[0].axis, GuideAxis::Vertical);
        let centred = snap_rect_to_guides(rect(747.0, 300.0, 100.0, 50.0), &[], CANVAS, 6.0);
        assert_eq!(centred.rect.left, 750.0);
    }

    #[test]
    fn resizing_snaps_only_the_dragged_edges() {
        let other = rect(500.0, 0.0, 100.0, 100.0);
        let snapped =
            snap_resize_to_guides(rect(100.0, 100.0, 396.0, 100.0), "e", &[other], CANVAS, 6.0);
        assert_eq!(snapped.rect.width, 400.0);
        assert_eq!(snapped.rect.left, 100.0);
    }

    #[test]
    fn helpers_match_electron() {
        let bounds = bounding_rect(&[rect(10.0, 20.0, 10.0, 10.0), rect(40.0, 5.0, 10.0, 10.0)]);
        assert_eq!(bounds, rect(10.0, 5.0, 40.0, 25.0));
        let clamped = clamp_rect_position(rect(-5.0, 880.0, 100.0, 50.0), CANVAS);
        assert_eq!((clamped.left, clamped.top), (0.0, 850.0));
        assert!(rects_intersect(
            &rect(0.0, 0.0, 10.0, 10.0),
            &rect(5.0, 5.0, 10.0, 10.0)
        ));
        assert!(!rects_intersect(
            &rect(0.0, 0.0, 10.0, 10.0),
            &rect(10.0, 0.0, 10.0, 10.0)
        ));
    }
}
