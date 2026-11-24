mod crop;
mod sketch;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AvatarEditorMethod {
    Upload,
    Draw,
    Avatars,
    Previous,
}

impl AvatarEditorMethod {
    pub const ALL: [Self; 4] = [Self::Upload, Self::Draw, Self::Avatars, Self::Previous];

    pub fn as_query(self) -> &'static str {
        match self {
            Self::Upload => "upload",
            Self::Draw => "draw",
            Self::Avatars => "avatars",
            Self::Previous => "previous",
        }
    }

    pub fn from_query(value: Option<&str>) -> Self {
        match value {
            Some("draw") => Self::Draw,
            Some("avatars") => Self::Avatars,
            Some("previous") => Self::Previous,
            _ => Self::Upload,
        }
    }
}

pub use crop::{
    AreaSize, CropPosition, CroppedAreaPixels, MediaSize, ZoomRequest, crop_avatar_image,
    crop_size, cropped_area_pixels, media_size, restrict_position, rotate_image_bytes, rotate_size,
    zoom_at_point,
};
pub use sketch::{
    BezierSegment, CanvasPath, ERASER_STROKE_COLOR, SketchPoint, SketchState, SketchSvgOptions,
    StrokeStyle, bezier_segment, export_sketch_png, export_sketch_svg, path_data,
    render_sketch_rgba, sketch_svg,
};
