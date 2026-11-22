use gpui::{
    Bounds, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, Window,
    fill, point, px, size,
};
use mutualzz_client::avatar::{CanvasPath, bezier_segment};
use mutualzz_ui_core::parse_css_color;

pub struct LiveStroke {
    pub path: CanvasPath,
    pub color: Hsla,
}

fn opaque_color(css: &str) -> Option<Hsla> {
    parse_css_color(css).filter(|color| color.a >= 1.0)
}

pub fn split_live_stroke(
    paths: &[CanvasPath],
    drawing: bool,
    canvas_color: &str,
) -> (usize, Option<LiveStroke>) {
    let Some(last) = paths.last().filter(|_| drawing) else {
        return (paths.len(), None);
    };
    let color = if last.draw_mode {
        parse_css_color(&last.stroke_color)
    } else {
        opaque_color(canvas_color)
    };
    match color {
        Some(color) => (
            paths.len() - 1,
            Some(LiveStroke {
                path: last.clone(),
                color,
            }),
        ),
        None => (paths.len(), None),
    }
}

fn canvas_point(origin: Point<Pixels>, (x, y): (f64, f64)) -> Point<Pixels> {
    point(origin.x + px(x as f32), origin.y + px(y as f32))
}

pub fn paint_live_stroke(stroke: &LiveStroke, bounds: Bounds<Pixels>, window: &mut Window) {
    let points = &stroke.path.paths;
    let width = stroke.path.stroke_width as f32;
    let Some(first) = points.first() else {
        return;
    };
    if points.len() == 1 {
        let center = canvas_point(bounds.origin, (first.x, first.y));
        let radius = px(width / 2.0);
        window.paint_quad(
            fill(
                Bounds::new(
                    point(center.x - radius, center.y - radius),
                    size(radius * 2.0, radius * 2.0),
                ),
                stroke.color,
            )
            .corner_radii(radius),
        );
        return;
    }
    let mut builder = PathBuilder::stroke(px(width));
    builder.style = PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..StrokeOptions::default()
    });
    builder.move_to(canvas_point(bounds.origin, (first.x, first.y)));
    for (index, current) in points.iter().enumerate().skip(1) {
        let segment = bezier_segment(*current, index, points);
        builder.cubic_bezier_to(
            canvas_point(bounds.origin, segment.end),
            canvas_point(bounds.origin, segment.control_start),
            canvas_point(bounds.origin, segment.control_end),
        );
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, stroke.color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mutualzz_client::avatar::SketchPoint;

    fn path(draw_mode: bool) -> CanvasPath {
        CanvasPath {
            paths: vec![
                SketchPoint { x: 1.0, y: 1.0 },
                SketchPoint { x: 5.0, y: 5.0 },
            ],
            stroke_width: 4.0,
            stroke_color: "#ff0000".to_owned(),
            draw_mode,
            start_timestamp: None,
            end_timestamp: None,
        }
    }

    #[test]
    fn the_stroke_being_drawn_is_painted_live() {
        let paths = vec![path(true), path(true)];
        let (committed, live) = split_live_stroke(&paths, true, "#1a1a2e");
        assert_eq!(committed, 1);
        assert!(live.is_some());
        let (committed, live) = split_live_stroke(&paths, false, "#1a1a2e");
        assert_eq!(committed, 2);
        assert!(live.is_none());
    }

    #[test]
    fn a_live_eraser_paints_the_canvas_color_only_when_it_is_opaque() {
        let paths = vec![path(true), path(false)];
        let (committed, live) = split_live_stroke(&paths, true, "#1a1a2e");
        assert_eq!(committed, 1);
        let live = live.expect("live eraser");
        assert_eq!(Some(live.color), parse_css_color("#1a1a2e"));
        let (committed, live) = split_live_stroke(&paths, true, "#1a1a2e80");
        assert_eq!(committed, 2);
        assert!(live.is_none());
    }
}
