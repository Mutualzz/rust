use gpui::{Bounds, Pixels, point};

use super::EmbedCutout;

fn overlaps(first: &Bounds<Pixels>, second: &Bounds<Pixels>) -> bool {
    first.left() < second.right()
        && second.left() < first.right()
        && first.top() < second.bottom()
        && second.top() < first.bottom()
}

fn subtract(bounds: Bounds<Pixels>, hole: &Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    let top = bounds.top().max(hole.top());
    let bottom = bounds.bottom().min(hole.bottom());
    [
        (
            point(bounds.left(), bounds.top()),
            point(bounds.right(), hole.top()),
        ),
        (
            point(bounds.left(), hole.bottom()),
            point(bounds.right(), bounds.bottom()),
        ),
        (point(bounds.left(), top), point(hole.left(), bottom)),
        (point(hole.right(), top), point(bounds.right(), bottom)),
    ]
    .into_iter()
    .filter(|(start, end)| end.x > start.x && end.y > start.y)
    .map(|(start, end)| Bounds::from_corners(start, end))
    .collect()
}

pub fn disjoint_cutouts(cutouts: &[EmbedCutout]) -> Vec<EmbedCutout> {
    let mut largest_first = cutouts.to_vec();
    largest_first.sort_by(|first, second| {
        let area = |cutout: &EmbedCutout| {
            f32::from(cutout.bounds.size.width) * f32::from(cutout.bounds.size.height)
        };
        area(second).total_cmp(&area(first))
    });
    let mut disjoint: Vec<EmbedCutout> = Vec::new();
    for cutout in largest_first {
        let mut pieces = vec![cutout];
        for kept in &disjoint {
            pieces = pieces
                .into_iter()
                .flat_map(|piece| {
                    if !overlaps(&piece.bounds, &kept.bounds) {
                        return vec![piece];
                    }
                    subtract(piece.bounds, &kept.bounds)
                        .into_iter()
                        .map(|bounds| EmbedCutout {
                            bounds,
                            radius: 0.0,
                        })
                        .collect()
                })
                .collect();
        }
        disjoint.extend(pieces);
    }
    disjoint
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{px, size};

    fn cutout(left: f32, top: f32, width: f32, height: f32) -> EmbedCutout {
        EmbedCutout {
            bounds: Bounds::new(point(px(left), px(top)), size(px(width), px(height))),
            radius: 4.0,
        }
    }

    fn covered(cutouts: &[EmbedCutout], left: f32, top: f32) -> usize {
        let position = point(px(left), px(top));
        cutouts
            .iter()
            .filter(|cutout| cutout.bounds.contains(&position))
            .count()
    }

    #[test]
    fn separate_cutouts_stay_as_they_are() {
        let cutouts = [cutout(0.0, 0.0, 10.0, 10.0), cutout(20.0, 0.0, 5.0, 5.0)];
        assert_eq!(disjoint_cutouts(&cutouts), cutouts);
    }

    #[test]
    fn repeated_cutouts_are_kept_once() {
        let repeated = cutout(0.0, 0.0, 10.0, 10.0);
        assert_eq!(disjoint_cutouts(&[repeated, repeated]), [repeated]);
    }

    #[test]
    fn overlapping_cutouts_cover_the_same_area_exactly_once() {
        let cutouts = [
            cutout(0.0, 0.0, 10.0, 10.0),
            cutout(5.0, 5.0, 10.0, 10.0),
            cutout(-4.0, 3.0, 30.0, 3.0),
            cutout(2.0, 2.0, 2.0, 2.0),
        ];
        let disjoint = disjoint_cutouts(&cutouts);
        for column in -10..40 {
            for row in -10..40 {
                let (left, top) = (column as f32 + 0.5, row as f32 + 0.5);
                let expected = usize::from(covered(&cutouts, left, top) > 0);
                assert_eq!(covered(&disjoint, left, top), expected, "{left} {top}");
            }
        }
    }
}
