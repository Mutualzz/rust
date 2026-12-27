#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CanvasRect {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PixelRect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BlockRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub const PROFILE_CANVAS_REF_WIDTH: f64 = 1600.0;
pub const PROFILE_BLOCK_ROTATION_MAX: f64 = 180.0;
pub const PROFILE_CANVAS_MAX_UNITS: f64 = 100.0;
pub const PROFILE_COUNTDOWN_DEFAULT_DAYS: i64 = 7;
pub const PROFILE_FOLD_UNITS: f64 = 56.25;
pub const PROFILE_PAGE_BOTTOM_MARGIN: f64 = 2.0;
pub const MIN_BLOCK_PERCENT: f64 = 4.0;
pub const PROFILE_GRID_STEP: f64 = 4.0;

pub fn canvas_unit(canvas: CanvasRect) -> f64 {
    canvas.width
}

pub fn is_profile_block_only_me(hidden: Option<bool>, visibility: Option<&str>) -> bool {
    hidden == Some(true) || visibility == Some("nobody")
}

pub fn is_profile_block_not_shown_on_desktop(
    hidden: Option<bool>,
    visibility: Option<&str>,
    hidden_on_desktop: Option<bool>,
) -> bool {
    is_profile_block_only_me(hidden, visibility) || hidden_on_desktop == Some(true)
}

pub fn is_profile_block_friends_only(visibility: Option<&str>) -> bool {
    visibility == Some("friends")
}

pub fn supports_profile_block_rotation(kind: ProfileBlockKind) -> bool {
    matches!(kind, ProfileBlockKind::Image | ProfileBlockKind::Sticker)
}

pub fn profile_block_rotation(kind: ProfileBlockKind, rotation: Option<f64>) -> f64 {
    if supports_profile_block_rotation(kind) {
        rotation.unwrap_or(0.0)
    } else {
        0.0
    }
}

pub fn rotated_bounds(rect: PixelRect, degrees: f64) -> PixelRect {
    if degrees == 0.0 {
        return rect;
    }
    let radians = degrees.to_radians();
    let cos = radians.cos().abs();
    let sin = radians.sin().abs();
    let width = rect.width * cos + rect.height * sin;
    let height = rect.width * sin + rect.height * cos;
    let center_x = rect.left + rect.width / 2.0;
    let center_y = rect.top + rect.height / 2.0;
    PixelRect {
        left: center_x - width / 2.0,
        top: center_y - height / 2.0,
        width,
        height,
    }
}

pub fn profile_content_bottom(blocks: impl IntoIterator<Item = BlockRect>) -> f64 {
    blocks.into_iter().fold(0.0, |bottom, block| {
        f64::max(bottom, block.y + block.height)
    })
}

pub fn profile_page_height(blocks: impl IntoIterator<Item = BlockRect>) -> f64 {
    PROFILE_CANVAS_MAX_UNITS
        .min(PROFILE_FOLD_UNITS.max(profile_content_bottom(blocks) + PROFILE_PAGE_BOTTOM_MARGIN))
}

pub fn percent_to_pixels(block: BlockRect, canvas: CanvasRect) -> PixelRect {
    let unit = canvas_unit(canvas);
    PixelRect {
        left: block.x / 100.0 * unit,
        top: block.y / 100.0 * unit,
        width: block.width / 100.0 * unit,
        height: block.height / 100.0 * unit,
    }
}

pub fn align_rect_to_pixels(rect: PixelRect, pixel_scale: f64) -> PixelRect {
    if pixel_scale <= 0.0 || !pixel_scale.is_finite() {
        return rect;
    }
    let align = |value: f64| (value * pixel_scale + 0.5).floor() / pixel_scale;
    let left = align(rect.left);
    let top = align(rect.top);
    PixelRect {
        left,
        top,
        width: align(rect.left + rect.width) - left,
        height: align(rect.top + rect.height) - top,
    }
}

pub fn next_z_index(z_indexes: impl IntoIterator<Item = f64>) -> f64 {
    z_indexes.into_iter().fold(0.0, f64::max) + 1.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileBlockKind {
    Header,
    Text,
    Image,
    Music,
    Links,
    Activity,
    Roles,
    Connections,
    Mutual,
    Divider,
    Quote,
    Draw,
    Sticker,
    Countdown,
    Gallery,
    NowPlaying,
    Embed,
}

impl ProfileBlockKind {
    pub fn from_type_name(name: &str) -> Option<Self> {
        Some(match name {
            "header" => Self::Header,
            "text" => Self::Text,
            "image" => Self::Image,
            "music" => Self::Music,
            "links" => Self::Links,
            "activity" => Self::Activity,
            "roles" => Self::Roles,
            "connections" => Self::Connections,
            "mutual" => Self::Mutual,
            "divider" => Self::Divider,
            "quote" => Self::Quote,
            "draw" => Self::Draw,
            "sticker" => Self::Sticker,
            "countdown" => Self::Countdown,
            "gallery" => Self::Gallery,
            "nowPlaying" => Self::NowPlaying,
            "embed" => Self::Embed,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileBlockSizeLimits {
    pub min_width: f64,
    pub max_width: f64,
    pub min_height: f64,
    pub max_height: f64,
    pub recommended_width: f64,
    pub recommended_height: f64,
}

const fn limits(
    min_width: f64,
    max_width: f64,
    min_height: f64,
    max_height: f64,
    recommended_width: f64,
    recommended_height: f64,
) -> ProfileBlockSizeLimits {
    ProfileBlockSizeLimits {
        min_width,
        max_width,
        min_height,
        max_height,
        recommended_width,
        recommended_height,
    }
}

pub fn profile_block_size_limits(kind: ProfileBlockKind) -> ProfileBlockSizeLimits {
    match kind {
        ProfileBlockKind::Header => limits(25.0, 100.0, 8.0, 45.0, 48.0, 18.0),
        ProfileBlockKind::Text => limits(10.0, 100.0, 4.0, 55.0, 24.0, 10.0),
        ProfileBlockKind::Image => limits(8.0, 80.0, 8.0, 80.0, 18.0, 18.0),
        ProfileBlockKind::Music => limits(14.0, 60.0, 8.0, 36.0, 26.0, 10.0),
        ProfileBlockKind::Embed => limits(16.0, 100.0, 8.0, 70.0, 36.0, 22.0),
        ProfileBlockKind::NowPlaying => limits(18.0, 60.0, 8.0, 30.0, 30.0, 12.0),
        ProfileBlockKind::Gallery => limits(14.0, 100.0, 10.0, 70.0, 36.0, 24.0),
        ProfileBlockKind::Countdown => limits(14.0, 60.0, 6.0, 24.0, 24.0, 10.0),
        ProfileBlockKind::Links => limits(10.0, 72.0, 6.0, 40.0, 22.0, 12.0),
        ProfileBlockKind::Activity => limits(12.0, 64.0, 4.0, 22.0, 22.0, 8.0),
        ProfileBlockKind::Roles => limits(10.0, 72.0, 6.0, 30.0, 22.0, 10.0),
        ProfileBlockKind::Connections => limits(12.0, 72.0, 6.0, 28.0, 24.0, 10.0),
        ProfileBlockKind::Mutual => limits(10.0, 72.0, 6.0, 30.0, 22.0, 10.0),
        ProfileBlockKind::Divider => limits(10.0, 100.0, 1.0, 8.0, 36.0, 2.0),
        ProfileBlockKind::Quote => limits(12.0, 80.0, 6.0, 40.0, 24.0, 12.0),
        ProfileBlockKind::Draw => limits(10.0, 80.0, 10.0, 80.0, 28.0, 28.0),
        ProfileBlockKind::Sticker => limits(6.0, 36.0, 6.0, 36.0, 12.0, 12.0),
    }
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    max.min(min.max(value))
}

fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

pub fn round_percent(value: f64) -> f64 {
    js_round(value.clamp(0.0, 100.0) * 100.0) / 100.0
}

pub fn snap_percent(value: f64, step: f64) -> f64 {
    round_percent(js_round(value / step) * step)
}

pub fn snap_rect_to_grid(rect: BlockRect, step: f64) -> BlockRect {
    BlockRect {
        x: snap_percent(rect.x, step),
        y: snap_percent(rect.y, step),
        width: snap_percent(rect.width, step),
        height: snap_percent(rect.height, step),
    }
}

pub fn clamp_block(kind: ProfileBlockKind, rect: BlockRect) -> BlockRect {
    let limits = profile_block_size_limits(kind);
    let width = round_percent(clamp(rect.width, limits.min_width, limits.max_width));
    let height = round_percent(clamp(rect.height, limits.min_height, limits.max_height));
    let max_x = (100.0 - width).max(0.0);
    let max_y = (100.0 - height).max(0.0);
    let x = round_percent(clamp(rect.x, 0.0, max_x));
    let y = round_percent(clamp(rect.y, 0.0, max_y));
    BlockRect {
        x,
        y,
        width: round_percent(width.min(100.0 - x)),
        height: round_percent(height.min(100.0 - y)),
    }
}

pub fn snap_block_to_grid(kind: ProfileBlockKind, rect: BlockRect, step: f64) -> BlockRect {
    clamp_block(kind, snap_rect_to_grid(rect, step))
}

pub fn align_block_horizontally(kind: ProfileBlockKind, rect: BlockRect) -> BlockRect {
    clamp_block(
        kind,
        BlockRect {
            x: round_percent((100.0 - rect.width) / 2.0),
            ..rect
        },
    )
}

fn canvas_height_units(canvas: Option<CanvasRect>) -> f64 {
    match canvas {
        Some(canvas) if canvas.width > 0.0 => canvas.height / canvas.width * 100.0,
        _ => 100.0,
    }
}

pub fn align_block_vertically(
    kind: ProfileBlockKind,
    rect: BlockRect,
    canvas: Option<CanvasRect>,
) -> BlockRect {
    clamp_block(
        kind,
        BlockRect {
            y: round_percent((canvas_height_units(canvas) - rect.height) / 2.0),
            ..rect
        },
    )
}

pub fn apply_recommended_block_size(kind: ProfileBlockKind, rect: BlockRect) -> BlockRect {
    let limits = profile_block_size_limits(kind);
    clamp_block(
        kind,
        BlockRect {
            width: limits.recommended_width,
            height: limits.recommended_height,
            ..rect
        },
    )
}

pub fn pixels_to_percent(
    rect: PixelRect,
    canvas: CanvasRect,
    kind: Option<ProfileBlockKind>,
) -> BlockRect {
    let unit = canvas_unit(canvas);
    let limits = kind.map(profile_block_size_limits);
    let min_width = limits.map_or(MIN_BLOCK_PERCENT, |limits| limits.min_width);
    let max_width = limits.map_or(100.0, |limits| limits.max_width);
    let min_height = limits.map_or(MIN_BLOCK_PERCENT, |limits| limits.min_height);
    let max_height = limits.map_or(100.0, |limits| limits.max_height);
    if unit <= 0.0 || canvas.height <= 0.0 {
        return BlockRect {
            x: 0.0,
            y: 0.0,
            width: min_width,
            height: min_height,
        };
    }
    BlockRect {
        x: round_percent(clamp(rect.left / unit * 100.0, 0.0, 100.0)),
        y: round_percent(clamp(rect.top / unit * 100.0, 0.0, 100.0)),
        width: round_percent(clamp(rect.width / unit * 100.0, min_width, max_width)),
        height: round_percent(clamp(rect.height / unit * 100.0, min_height, max_height)),
    }
}

pub fn clamp_pixel_rect(
    rect: PixelRect,
    canvas: CanvasRect,
    kind: Option<ProfileBlockKind>,
) -> PixelRect {
    let unit = canvas_unit(canvas);
    if unit <= 0.0 || canvas.height <= 0.0 {
        return rect;
    }
    let limits = kind.map(profile_block_size_limits);
    let min_width = limits.map_or(MIN_BLOCK_PERCENT, |limits| limits.min_width) / 100.0 * unit;
    let min_height = limits.map_or(MIN_BLOCK_PERCENT, |limits| limits.min_height) / 100.0 * unit;
    let max_width = limits.map_or(100.0, |limits| limits.max_width) / 100.0 * unit;
    let max_height = limits.map_or(100.0, |limits| limits.max_height) / 100.0 * unit;
    let PixelRect {
        mut left,
        mut top,
        mut width,
        mut height,
    } = rect;
    width = clamp(width, min_width, max_width);
    height = clamp(height, min_height, max_height);
    if left < 0.0 {
        width += left;
        left = 0.0;
    }
    if top < 0.0 {
        height += top;
        top = 0.0;
    }
    if left + width > canvas.width {
        width = canvas.width - left;
    }
    if top + height > canvas.height {
        height = canvas.height - top;
    }
    width = clamp(width, min_width, max_width.min(canvas.width - left));
    height = clamp(height, min_height, max_height.min(canvas.height - top));
    if left + width > canvas.width {
        left = (canvas.width - width).max(0.0);
    }
    if top + height > canvas.height {
        top = (canvas.height - height).max(0.0);
    }
    width = clamp(width, min_width, max_width.min(canvas.width - left));
    height = clamp(height, min_height, max_height.min(canvas.height - top));
    PixelRect {
        left,
        top,
        width,
        height,
    }
}

pub fn default_block_rect(
    kind: ProfileBlockKind,
    canvas: CanvasRect,
    point: Option<(f64, f64)>,
) -> BlockRect {
    let limits = profile_block_size_limits(kind);
    let width = limits.recommended_width;
    let height = limits.recommended_height;
    let height_units = if canvas.width > 0.0 {
        canvas.height / canvas.width * 100.0
    } else {
        100.0
    };
    let x = match point {
        Some((point_x, _point_y)) => clamp(
            point_x / canvas.width.max(1.0) * 100.0 - width / 2.0,
            0.0,
            100.0 - width,
        ),
        None => 50.0 - width / 2.0,
    };
    let y = match point {
        Some((_point_x, point_y)) => clamp(
            point_y / canvas_unit(canvas).max(1.0) * 100.0 - height / 2.0,
            0.0,
            height_units - height,
        ),
        None if kind == ProfileBlockKind::Header => 2.0,
        None => clamp(
            height_units / 2.0 - height / 2.0,
            0.0,
            height_units - height,
        ),
    };
    clamp_block(
        kind,
        BlockRect {
            x: round_percent(x),
            y: round_percent(y),
            width: round_percent(width),
            height: round_percent(height),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligned_touching_rects_share_an_edge() {
        let first = PixelRect {
            left: 10.4,
            top: 0.2,
            width: 100.3,
            height: 50.0,
        };
        let second = PixelRect {
            left: 110.7,
            ..first
        };
        for pixel_scale in [0.88, 1.0, 1.5] {
            let first = align_rect_to_pixels(first, pixel_scale);
            let second = align_rect_to_pixels(second, pixel_scale);
            assert!((first.left + first.width - second.left).abs() < 1e-9);
            let device_left = second.left * pixel_scale;
            assert!((device_left - device_left.round()).abs() < 1e-9);
        }
    }

    #[test]
    fn page_height_stays_between_the_fold_and_the_maximum() {
        let block = |y: f64, height: f64| BlockRect {
            x: 0.0,
            y,
            width: 10.0,
            height,
        };
        assert_eq!(profile_page_height([block(0.0, 10.0)]), PROFILE_FOLD_UNITS);
        assert_eq!(profile_page_height([block(60.0, 10.0)]), 72.0);
        assert_eq!(profile_page_height([block(95.0, 10.0)]), 100.0);
    }

    #[test]
    fn clamp_block_applies_size_limits_and_keeps_it_on_the_canvas() {
        let clamped = clamp_block(
            ProfileBlockKind::Sticker,
            BlockRect {
                x: 98.0,
                y: -5.0,
                width: 50.0,
                height: 2.0,
            },
        );
        assert_eq!(
            clamped,
            BlockRect {
                x: 64.0,
                y: 0.0,
                width: 36.0,
                height: 6.0
            }
        );
    }

    #[test]
    fn snapping_rounds_to_the_grid_like_javascript() {
        assert_eq!(snap_percent(5.9, PROFILE_GRID_STEP), 4.0);
        assert_eq!(snap_percent(6.0, PROFILE_GRID_STEP), 8.0);
        assert_eq!(round_percent(12.345), 12.35);
    }

    #[test]
    fn pixels_convert_against_the_canvas_width() {
        let canvas = CanvasRect {
            width: 1600.0,
            height: 900.0,
        };
        let pixels = percent_to_pixels(
            BlockRect {
                x: 10.0,
                y: 5.0,
                width: 25.0,
                height: 10.0,
            },
            canvas,
        );
        assert_eq!(pixels.left, 160.0);
        assert_eq!(pixels.top, 80.0);
        let back = pixels_to_percent(pixels, canvas, Some(ProfileBlockKind::Text));
        assert_eq!(back.width, 25.0);
    }

    #[test]
    fn default_header_sits_near_the_top() {
        let rect = default_block_rect(
            ProfileBlockKind::Header,
            CanvasRect {
                width: 1600.0,
                height: 900.0,
            },
            None,
        );
        assert_eq!(
            (rect.x, rect.y, rect.width, rect.height),
            (26.0, 2.0, 48.0, 18.0)
        );
    }

    #[test]
    fn rotation_only_applies_to_images_and_stickers() {
        assert_eq!(
            profile_block_rotation(ProfileBlockKind::Text, Some(45.0)),
            0.0
        );
        assert_eq!(
            profile_block_rotation(ProfileBlockKind::Image, Some(45.0)),
            45.0
        );
        let bounds = rotated_bounds(
            PixelRect {
                left: 0.0,
                top: 0.0,
                width: 10.0,
                height: 10.0,
            },
            90.0,
        );
        assert!((bounds.width - 10.0).abs() < 1e-9);
    }
}
