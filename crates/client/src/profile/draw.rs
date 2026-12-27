use anyhow::{Context, Result};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use serde::Deserialize;

use crate::avatar::{CanvasPath, SketchPoint};

pub const DEFAULT_DRAW_CANVAS_SIZE: f64 = 380.0;
pub const PROFILE_DRAW_MOBILE_CANVAS_SIZE: f64 = 320.0;

#[derive(Debug, Clone, Deserialize)]
struct ProfileDrawStroke {
    #[serde(default)]
    d: String,
    #[serde(default)]
    color: String,
    #[serde(default)]
    width: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileDrawStrokeState {
    strokes: Vec<ProfileDrawStroke>,
    #[serde(default)]
    canvas_size: Option<f64>,
}

fn round_to_hundredths(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn parse_stroke_points(path_data: &str) -> Vec<SketchPoint> {
    let Ok(number_pattern) = regex::Regex::new(r"-?\d+(?:\.\d+)?") else {
        return Vec::new();
    };
    let numbers: Vec<f64> = number_pattern
        .find_iter(path_data)
        .filter_map(|found| found.as_str().parse().ok())
        .collect();
    numbers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[x, y]| SketchPoint { x: *x, y: *y })
        .collect()
}

fn strokes_to_sketch_paths(state: ProfileDrawStrokeState, target_size: f64) -> Vec<CanvasPath> {
    let source_size = state.canvas_size.unwrap_or(PROFILE_DRAW_MOBILE_CANVAS_SIZE);
    let scale = target_size / source_size;
    state
        .strokes
        .into_iter()
        .map(|stroke| CanvasPath {
            paths: parse_stroke_points(&stroke.d)
                .into_iter()
                .map(|point| SketchPoint {
                    x: round_to_hundredths(point.x * scale),
                    y: round_to_hundredths(point.y * scale),
                })
                .collect(),
            stroke_width: round_to_hundredths(stroke.width * scale),
            stroke_color: stroke.color,
            draw_mode: true,
            start_timestamp: None,
            end_timestamp: None,
        })
        .filter(|path| !path.paths.is_empty())
        .collect()
}

pub fn parse_profile_draw_paths(paths: &str, target_size: f64) -> Option<Vec<CanvasPath>> {
    if let Ok(state) = serde_json::from_str::<ProfileDrawStrokeState>(paths) {
        return Some(strokes_to_sketch_paths(state, target_size));
    }
    serde_json::from_str::<Vec<CanvasPath>>(paths).ok()
}

pub fn process_exported_svg(svg: &str) -> String {
    let dimension = |name: &str| {
        regex::Regex::new(&format!(r#"<svg[^>]+\s+{name}="(\d+(?:\.\d+)?)""#))
            .ok()
            .and_then(|pattern| pattern.captures(svg))
            .and_then(|captures| captures.get(1))
            .map(|value| value.as_str().to_owned())
    };
    let default_size = DEFAULT_DRAW_CANVAS_SIZE.to_string();
    let width = dimension("width").unwrap_or_else(|| default_size.clone());
    let height = dimension("height").unwrap_or(default_size);
    let Ok(tag) = regex::Regex::new(r"<svg([^>]*)>") else {
        return svg.to_owned();
    };
    let strip = |attributes: &str, name: &str| {
        regex::Regex::new(&format!(r#"\s+{name}="[^"]*""#))
            .map(|pattern| pattern.replace(attributes, "").into_owned())
            .unwrap_or_else(|_| attributes.to_owned())
    };
    tag.replace(svg, |captures: &regex::Captures| {
        let attributes = strip(&captures[1], "width");
        let attributes = strip(&attributes, "height");
        let attributes = strip(&attributes, "viewBox");
        format!(r#"<svg{attributes} viewBox="0 0 {width} {height}">"#)
    })
    .into_owned()
}

pub fn render_svg_contain_bgra(svg: &str, width: u32, height: u32) -> Result<Vec<u8>> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())?;
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).context("invalid drawing size")?;
    let tree_size = tree.size();
    let scale = (width as f32 / tree_size.width()).min(height as f32 / tree_size.height());
    let offset_x = (width as f32 - tree_size.width() * scale) / 2.0;
    let offset_y = (height as f32 - tree_size.height() * scale) / 2.0;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale).post_translate(offset_x, offset_y),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.blue(), color.green(), color.red(), color.alpha()]
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_strokes_scale_to_the_desktop_canvas() {
        let paths = parse_profile_draw_paths(
            r##"{"strokes":[{"d":"M 10 20 L 30.5 40","color":"#ff0000","width":4}],"canvasSize":200}"##,
            400.0,
        )
        .unwrap();
        assert_eq!(paths.len(), 1);
        assert_eq!(
            paths[0].paths,
            vec![
                SketchPoint { x: 20.0, y: 40.0 },
                SketchPoint { x: 61.0, y: 80.0 }
            ]
        );
        assert_eq!(paths[0].stroke_width, 8.0);
        assert_eq!(paths[0].stroke_color, "#ff0000");
        assert!(paths[0].draw_mode);
    }

    #[test]
    fn desktop_sketch_paths_load_unchanged() {
        let paths = parse_profile_draw_paths(
            r##"[{"paths":[{"x":1,"y":2}],"strokeWidth":3,"strokeColor":"#fff","drawMode":true}]"##,
            380.0,
        )
        .unwrap();
        assert_eq!(paths[0].paths, vec![SketchPoint { x: 1.0, y: 2.0 }]);
    }

    #[test]
    fn exported_svgs_get_a_scalable_view_box() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="552" height="552" viewBox="0 0 10 10"><path/></svg>"#;
        assert_eq!(
            process_exported_svg(svg),
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 552 552"><path/></svg>"#
        );
    }

    #[test]
    fn drawings_are_letterboxed_like_object_fit_contain() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#ff0000"/></svg>"##;
        let pixels = render_svg_contain_bgra(svg, 20, 10).unwrap();
        let pixel = |x: usize, y: usize| &pixels[(y * 20 + x) * 4..(y * 20 + x) * 4 + 4];
        assert_eq!(pixel(10, 5), &[0, 0, 255, 255]);
        assert_eq!(pixel(1, 5)[3], 0);
    }
}
