use std::f64::consts::PI;
use std::fmt::Write;
use std::io::Cursor;

use anyhow::{Context, Result};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use serde::{Deserialize, Deserializer, Serialize};

pub const ERASER_STROKE_COLOR: &str = "#000000";
const CONTROL_POINT_SMOOTHING: f64 = 0.2;
const CANVAS_ID: &str = "react-sketch-canvas";
const INTERNAL_ID: &str = "react-sketch-canvas__sketch";
const PENDING_BLUR_RADIUS: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SketchPoint {
    pub x: f64,
    pub y: f64,
}

fn nullable_number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(deserializer)?.unwrap_or(f64::NAN))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasPath {
    pub paths: Vec<SketchPoint>,
    #[serde(deserialize_with = "nullable_number")]
    pub stroke_width: f64,
    pub stroke_color: String,
    pub draw_mode: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_timestamp: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_timestamp: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeStyle<'a> {
    pub stroke_color: &'a str,
    pub stroke_width: f64,
    pub eraser_width: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SketchState {
    draw_mode: bool,
    is_drawing: bool,
    history: Vec<Vec<CanvasPath>>,
    history_position: usize,
    history_synced: bool,
    current_paths: Vec<CanvasPath>,
}

impl Default for SketchState {
    fn default() -> Self {
        Self {
            draw_mode: true,
            is_drawing: false,
            history: vec![Vec::new()],
            history_position: 0,
            history_synced: false,
            current_paths: Vec::new(),
        }
    }
}

impl SketchState {
    pub fn current_paths(&self) -> &[CanvasPath] {
        &self.current_paths
    }

    pub fn is_drawing(&self) -> bool {
        self.is_drawing
    }

    fn sync_history(&mut self) {
        if self.history_synced {
            return;
        }
        self.history
            .truncate(self.history_position.min(self.history.len()));
        self.history.push(self.current_paths.clone());
        self.history_synced = true;
    }

    pub fn undo(&mut self) {
        if self.history_position == 0 {
            return;
        }
        self.sync_history();
        self.history_position -= 1;
        self.current_paths = self.history[self.history_position].clone();
    }

    pub fn redo(&mut self) {
        if self.history_position + 1 >= self.history.len() {
            return;
        }
        self.sync_history();
        self.history_position += 1;
        self.current_paths = self.history[self.history_position].clone();
    }

    pub fn clear(&mut self) {
        self.sync_history();
        self.current_paths = Vec::new();
        self.history
            .truncate((self.history_position + 1).min(self.history.len()));
        self.history.push(Vec::new());
        self.history_position += 1;
    }

    pub fn reset_canvas(&mut self) {
        *self = Self {
            history: Vec::new(),
            ..Self::default()
        };
    }

    pub fn load_paths(&mut self, paths: Vec<CanvasPath>) {
        self.sync_history();
        self.current_paths.extend(paths);
        let next_position = self.history_position + 1;
        self.history.truncate(next_position.min(self.history.len()));
        self.history.push(self.current_paths.clone());
        self.history_position = next_position;
    }

    pub fn set_erase_mode(&mut self, erase: bool) {
        self.draw_mode = !erase;
    }

    pub fn pointer_down(&mut self, point: SketchPoint, style: StrokeStyle, now: u64) {
        self.sync_history();
        let draw_mode = self.draw_mode;
        self.current_paths.push(CanvasPath {
            paths: vec![point],
            stroke_width: if draw_mode {
                style.stroke_width
            } else {
                style.eraser_width
            },
            stroke_color: if draw_mode {
                style.stroke_color.to_owned()
            } else {
                ERASER_STROKE_COLOR.to_owned()
            },
            draw_mode,
            start_timestamp: Some(now),
            end_timestamp: Some(0),
        });
        self.is_drawing = true;
        self.history_position += 1;
        self.history_synced = false;
    }

    pub fn pointer_move(&mut self, point: SketchPoint) {
        if !self.is_drawing {
            return;
        }
        let Some(last) = self.current_paths.last_mut() else {
            return;
        };
        if last.paths.last() != Some(&point) {
            last.paths.push(point);
        }
    }

    pub fn pointer_up(&mut self, now: u64) -> bool {
        if !self.is_drawing {
            return false;
        }
        self.is_drawing = false;
        match self.current_paths.last_mut() {
            Some(last) => {
                last.end_timestamp = Some(now);
                true
            }
            None => false,
        }
    }

    pub fn sketching_time(&self) -> u64 {
        self.current_paths
            .iter()
            .map(|path| {
                path.end_timestamp
                    .unwrap_or_default()
                    .wrapping_sub(path.start_timestamp.unwrap_or_default())
            })
            .fold(0u64, u64::wrapping_add)
    }
}

fn line_between(start: SketchPoint, end: SketchPoint) -> (f64, f64) {
    let delta_x = end.x - start.x;
    let delta_y = end.y - start.y;
    (
        (delta_x.powi(2) + delta_y.powi(2)).sqrt(),
        delta_y.atan2(delta_x),
    )
}

fn control_point(
    current: SketchPoint,
    previous: Option<SketchPoint>,
    next: Option<SketchPoint>,
    reverse: bool,
) -> (f64, f64) {
    let (length, angle) = line_between(previous.unwrap_or(current), next.unwrap_or(current));
    let angle = angle + if reverse { PI } else { 0.0 };
    let length = length * CONTROL_POINT_SMOOTHING;
    (
        current.x + angle.cos() * length,
        current.y + angle.sin() * length,
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BezierSegment {
    pub control_start: (f64, f64),
    pub control_end: (f64, f64),
    pub end: (f64, f64),
}

pub fn bezier_segment(point: SketchPoint, index: usize, points: &[SketchPoint]) -> BezierSegment {
    let control_start = match index {
        0 => control_point(point, None, None, false),
        1 => control_point(points[0], None, Some(point), false),
        _ => control_point(
            points[index - 1],
            Some(points[index - 2]),
            Some(point),
            false,
        ),
    };
    let control_end = control_point(
        point,
        index.checked_sub(1).map(|previous| points[previous]),
        points.get(index + 1).copied(),
        true,
    );
    BezierSegment {
        control_start,
        control_end,
        end: (point.x, point.y),
    }
}

fn bezier_command(point: SketchPoint, index: usize, points: &[SketchPoint]) -> String {
    let segment = bezier_segment(point, index, points);
    let (start_x, start_y) = segment.control_start;
    let (end_x, end_y) = segment.control_end;
    format!(
        "C {start_x},{start_y} {end_x},{end_y} {}, {}",
        point.x, point.y
    )
}

pub fn path_data(points: &[SketchPoint]) -> String {
    let mut data = String::new();
    for (index, point) in points.iter().enumerate() {
        if index == 0 {
            data = format!("M {},{}", point.x, point.y);
        } else {
            data.push(' ');
            data.push_str(&bezier_command(*point, index, points));
        }
    }
    data
}

fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

fn stroke_element(output: &mut String, id: &str, path: &CanvasPath, color: &str) {
    let color = escape_attribute(color);
    if let [point] = path.paths.as_slice() {
        let radius = path.stroke_width / 2.0;
        let _ = write!(
            output,
            r#"<circle id="{id}" cx="{}" cy="{}" r="{radius}" stroke="{color}" fill="{color}"></circle>"#,
            point.x, point.y
        );
        return;
    }
    let _ = write!(
        output,
        r#"<path id="{id}" d="{}" fill="none" stroke-linecap="round" stroke="{color}" stroke-width="{}"></path>"#,
        path_data(&path.paths),
        path.stroke_width
    );
}

fn stroke_groups(paths: &[CanvasPath]) -> Vec<Vec<&CanvasPath>> {
    let mut groups: Vec<Vec<&CanvasPath>> = vec![Vec::new()];
    for path in paths {
        if path.draw_mode {
            if let Some(group) = groups.last_mut() {
                group.push(path);
            }
        } else {
            groups.push(Vec::new());
        }
    }
    while groups.len() > 1 && groups.last().is_some_and(Vec::is_empty) {
        groups.pop();
    }
    groups
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SketchSvgOptions<'a> {
    pub width: f64,
    pub height: f64,
    pub canvas_color: &'a str,
    pub underlay_canvas_color: bool,
    pub clip_circle: bool,
    pub blurred: bool,
}

pub fn sketch_svg(paths: &[CanvasPath], options: SketchSvgOptions) -> String {
    let SketchSvgOptions {
        width,
        height,
        canvas_color,
        underlay_canvas_color,
        clip_circle,
        blurred,
    } = options;
    let canvas_color = escape_attribute(canvas_color);
    let eraser_paths: Vec<&CanvasPath> = paths.iter().filter(|path| !path.draw_mode).collect();
    let mut output = String::new();
    let _ = write!(
        output,
        r#"<svg version="1.1" baseProfile="full" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" aria-hidden="true" style="width: 100%; height: 100%; border-radius: 50%;" id="{CANVAS_ID}" viewBox="0 0 {width} {height}" width="{width}" height="{height}"><defs><g id="{INTERNAL_ID}__eraser-stroke-group"><rect id="{INTERNAL_ID}__mask-background" x="0" y="0" width="100%" height="100%" fill="white"></rect>"#
    );
    for (index, eraser) in eraser_paths.iter().enumerate() {
        stroke_element(
            &mut output,
            &format!("{INTERNAL_ID}__eraser-{index}"),
            eraser,
            ERASER_STROKE_COLOR,
        );
    }
    output.push_str("</g>");
    for index in 0..eraser_paths.len() {
        let _ = write!(
            output,
            r##"<mask id="{INTERNAL_ID}__eraser-mask-{index}" maskUnits="userSpaceOnUse"><use href="#{INTERNAL_ID}__mask-background" xlink:href="#{INTERNAL_ID}__mask-background"></use>"##
        );
        for eraser_index in index..eraser_paths.len() {
            let _ = write!(
                output,
                r##"<use href="#{INTERNAL_ID}__eraser-{eraser_index}" xlink:href="#{INTERNAL_ID}__eraser-{eraser_index}"></use>"##
            );
        }
        output.push_str("</mask>");
    }
    if clip_circle {
        let _ = write!(
            output,
            r#"<clipPath id="{INTERNAL_ID}__circle"><ellipse cx="{}" cy="{}" rx="{}" ry="{}"></ellipse></clipPath>"#,
            width / 2.0,
            height / 2.0,
            width / 2.0,
            height / 2.0
        );
    }
    if blurred {
        let _ = write!(
            output,
            r#"<filter id="{INTERNAL_ID}__pending" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur stdDeviation="{PENDING_BLUR_RADIUS}"></feGaussianBlur></filter>"#
        );
    }
    output.push_str("</defs>");
    if blurred {
        let _ = write!(output, r#"<g filter="url(#{INTERNAL_ID}__pending)">"#);
    }
    if clip_circle {
        let _ = write!(output, r#"<g clip-path="url(#{INTERNAL_ID}__circle)">"#);
    }
    if underlay_canvas_color {
        let _ = write!(
            output,
            r#"<rect x="0" y="0" width="100%" height="100%" fill="{canvas_color}"></rect>"#
        );
    }
    let _ = write!(
        output,
        r#"<g id="{INTERNAL_ID}__canvas-background-group"><rect id="{INTERNAL_ID}__canvas-background" x="0" y="0" width="100%" height="100%" fill="{canvas_color}"></rect></g>"#
    );
    for (group_index, group) in stroke_groups(paths).iter().enumerate() {
        let _ = write!(
            output,
            r#"<g id="{INTERNAL_ID}__stroke-group-{group_index}""#
        );
        if group_index < eraser_paths.len() {
            let _ = write!(
                output,
                r#" mask="url(#{INTERNAL_ID}__eraser-mask-{group_index})""#
            );
        }
        output.push('>');
        for (path_index, path) in group.iter().enumerate() {
            stroke_element(
                &mut output,
                &format!("{INTERNAL_ID}__stroke-group-{group_index}__paths__{path_index}"),
                path,
                &path.stroke_color,
            );
        }
        output.push_str("</g>");
    }
    if clip_circle {
        output.push_str("</g>");
    }
    if blurred {
        output.push_str("</g>");
    }
    output.push_str("</svg>");
    output
}

pub fn export_sketch_svg(paths: &[CanvasPath], size: f64, canvas_color: &str) -> String {
    sketch_svg(
        paths,
        SketchSvgOptions {
            width: size,
            height: size,
            canvas_color,
            underlay_canvas_color: false,
            clip_circle: false,
            blurred: false,
        },
    )
}

fn rasterize(svg: &str, pixel_size: u32) -> Result<Pixmap> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())?;
    let mut pixmap = Pixmap::new(pixel_size, pixel_size).context("invalid sketch size")?;
    let tree_size = tree.size();
    resvg::render(
        &tree,
        Transform::from_scale(
            pixel_size as f32 / tree_size.width(),
            pixel_size as f32 / tree_size.height(),
        ),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

fn straight_rgba(pixmap: &Pixmap) -> Vec<u8> {
    pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect()
}

pub fn render_sketch_rgba(svg: &str, pixel_size: u32) -> Result<Vec<u8>> {
    Ok(straight_rgba(&rasterize(svg, pixel_size)?))
}

pub fn export_sketch_png(
    paths: &[CanvasPath],
    size: f64,
    canvas_color: &str,
    scale_factor: f64,
) -> Result<Vec<u8>> {
    let svg = sketch_svg(
        paths,
        SketchSvgOptions {
            width: size,
            height: size,
            canvas_color,
            underlay_canvas_color: true,
            clip_circle: false,
            blurred: false,
        },
    );
    let pixel_size = (size * scale_factor + 0.5).floor().max(1.0) as u32;
    let pixmap = rasterize(&svg, pixel_size)?;
    let image = image::RgbaImage::from_raw(pixel_size, pixel_size, straight_rgba(&pixmap))
        .context("invalid sketch buffer")?;
    let mut bytes = Vec::new();
    image.write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: StrokeStyle = StrokeStyle {
        stroke_color: "#ff0000",
        stroke_width: 6.0,
        eraser_width: 6.0,
    };

    fn point(x: f64, y: f64) -> SketchPoint {
        SketchPoint { x, y }
    }

    fn stroke(state: &mut SketchState, points: &[SketchPoint], start: u64, end: u64) {
        state.pointer_down(points[0], STYLE, start);
        for next in &points[1..] {
            state.pointer_move(*next);
        }
        state.pointer_up(end);
    }

    #[test]
    fn reset_canvas_drops_paths_history_and_erase_mode() {
        let mut state = SketchState::default();
        stroke(&mut state, &[point(1.0, 1.0)], 0, 5);
        state.set_erase_mode(true);
        state.reset_canvas();
        assert!(state.current_paths().is_empty());
        state.undo();
        state.redo();
        assert!(state.current_paths().is_empty());
        stroke(&mut state, &[point(2.0, 2.0)], 10, 20);
        assert!(state.current_paths()[0].draw_mode);
    }

    #[test]
    fn undo_redo_follow_react_sketch_canvas_history() {
        let mut state = SketchState::default();
        stroke(&mut state, &[point(1.0, 1.0)], 0, 5);
        stroke(&mut state, &[point(2.0, 2.0)], 10, 20);
        assert_eq!(state.current_paths().len(), 2);
        state.undo();
        assert_eq!(state.current_paths().len(), 1);
        state.undo();
        assert_eq!(state.current_paths().len(), 0);
        state.undo();
        assert_eq!(state.current_paths().len(), 0);
        state.redo();
        state.redo();
        assert_eq!(state.current_paths().len(), 2);
        state.redo();
        assert_eq!(state.current_paths().len(), 2);
        state.clear();
        assert!(state.current_paths().is_empty());
        state.undo();
        assert_eq!(state.current_paths().len(), 2);
    }

    #[test]
    fn drawing_after_undo_drops_redo_branch() {
        let mut state = SketchState::default();
        stroke(&mut state, &[point(1.0, 1.0)], 0, 5);
        stroke(&mut state, &[point(2.0, 2.0)], 10, 20);
        state.undo();
        stroke(&mut state, &[point(3.0, 3.0)], 30, 40);
        state.redo();
        let xs: Vec<f64> = state
            .current_paths()
            .iter()
            .map(|path| path.paths[0].x)
            .collect();
        assert_eq!(xs, vec![1.0, 3.0]);
    }

    #[test]
    fn load_paths_appends_to_the_canvas() {
        let mut state = SketchState::default();
        stroke(&mut state, &[point(1.0, 1.0)], 0, 5);
        let loaded = state.current_paths().to_vec();
        state.clear();
        state.load_paths(loaded);
        assert_eq!(state.current_paths().len(), 1);
        state.undo();
        assert!(state.current_paths().is_empty());
    }

    #[test]
    fn moves_skip_repeated_points_and_time_sums_strokes() {
        let mut state = SketchState::default();
        stroke(
            &mut state,
            &[point(0.0, 0.0), point(0.0, 0.0), point(4.0, 3.0)],
            100,
            150,
        );
        stroke(&mut state, &[point(9.0, 9.0)], 200, 200);
        assert_eq!(state.current_paths()[0].paths.len(), 2);
        assert_eq!(state.sketching_time(), 50);
    }

    #[test]
    fn eraser_strokes_use_eraser_width_and_black() {
        let mut state = SketchState::default();
        state.set_erase_mode(true);
        state.pointer_down(
            point(1.0, 1.0),
            StrokeStyle {
                eraser_width: 12.0,
                ..STYLE
            },
            0,
        );
        let eraser = &state.current_paths()[0];
        assert!(!eraser.draw_mode);
        assert_eq!(eraser.stroke_width, 12.0);
        assert_eq!(eraser.stroke_color, ERASER_STROKE_COLOR);
    }

    #[test]
    fn path_data_matches_the_bezier_command() {
        let data = path_data(&[point(0.0, 0.0), point(10.0, 0.0)]);
        assert!(data.starts_with("M 0,0 C 2,0 8,"));
        assert!(data.ends_with(" 10, 0"));
    }

    #[test]
    fn earlier_groups_are_masked_by_later_erasers() {
        let mut state = SketchState::default();
        stroke(&mut state, &[point(1.0, 1.0), point(5.0, 5.0)], 0, 1);
        state.set_erase_mode(true);
        stroke(&mut state, &[point(2.0, 2.0)], 2, 3);
        state.set_erase_mode(false);
        stroke(&mut state, &[point(3.0, 3.0)], 4, 5);
        let svg = export_sketch_svg(state.current_paths(), 100.0, "#ffffff");
        assert!(svg.contains(
            r#"__stroke-group-0" mask="url(#react-sketch-canvas__sketch__eraser-mask-0)""#
        ));
        assert!(svg.contains(r#"__stroke-group-1">"#));
        assert!(usvg::Tree::from_str(&svg, &usvg::Options::default()).is_ok());
    }

    #[test]
    fn eraser_reveals_the_canvas_color_in_the_png() {
        let mut state = SketchState::default();
        stroke(&mut state, &[point(10.0, 10.0), point(90.0, 90.0)], 0, 1);
        let before = render_sketch_rgba(
            &export_sketch_svg(state.current_paths(), 100.0, "#ffffff"),
            100,
        )
        .unwrap();
        let center = (50 * 100 + 50) * 4;
        assert_eq!(&before[center..center + 3], &[255, 0, 0]);
        state.set_erase_mode(true);
        state.pointer_down(
            point(50.0, 50.0),
            StrokeStyle {
                eraser_width: 30.0,
                ..STYLE
            },
            2,
        );
        state.pointer_up(3);
        let after = render_sketch_rgba(
            &export_sketch_svg(state.current_paths(), 100.0, "#ffffff"),
            100,
        )
        .unwrap();
        assert_eq!(&after[center..center + 4], &[255, 255, 255, 255]);
        let png = export_sketch_png(state.current_paths(), 100.0, "#ffffff", 1.5).unwrap();
        let decoded = image::load_from_memory(&png).unwrap();
        assert_eq!(decoded.width(), 150);
    }

    #[test]
    fn null_stroke_width_loads_as_nan() {
        let path: CanvasPath = serde_json::from_str(
            r##"{"paths":[{"x":1,"y":2}],"strokeWidth":null,"strokeColor":"#000","drawMode":true}"##,
        )
        .unwrap();
        assert!(path.stroke_width.is_nan());
    }
}
