pub fn is_profile_image_cdn_hash(source: &str) -> bool {
    !source.is_empty()
        && source
            .chars()
            .all(|character| character.is_ascii_hexdigit() || character == '_')
}

pub fn is_profile_image_external_url(source: &str) -> bool {
    let lowered = source.to_ascii_lowercase();
    lowered.starts_with("http://") || lowered.starts_with("https://")
}

pub fn is_profile_image_video_url(url: &str) -> bool {
    let lowered = url.to_ascii_lowercase();
    lowered.ends_with(".mp4") || lowered.contains(".mp4?")
}

pub fn resolve_gif_image_block_src(url: &str, preview: &str) -> String {
    let url = url.trim();
    let preview = preview.trim();
    if is_profile_image_video_url(url) {
        return url.to_owned();
    }
    if !preview.is_empty() {
        let lowered = url.to_ascii_lowercase();
        let has_media_extension = [".gif", ".mp4", ".webp"]
            .iter()
            .any(|extension| lowered.contains(extension));
        if url.contains("klipy.com/gifs/") && !has_media_extension {
            return preview.to_owned();
        }
        if !is_profile_image_video_url(preview) {
            return preview.to_owned();
        }
    }
    url.to_owned()
}

pub fn resolve_profile_image_block_url(
    source: &str,
    construct_cdn_url: impl Fn(&str, bool) -> String,
) -> Option<String> {
    if source.is_empty() {
        return None;
    }
    if is_profile_image_external_url(source) {
        return Some(source.to_owned());
    }
    if is_profile_image_cdn_hash(source) {
        return Some(construct_cdn_url(source, source.starts_with("a_")));
    }
    Some(construct_cdn_url(source, false))
}

pub struct BlurredBackdrop {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub fn blurred_backdrop(bytes: &[u8], target_width: u32, sigma: f32) -> Option<BlurredBackdrop> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let target_width = target_width.max(1);
    let target_height = ((decoded.height() as f32 / decoded.width().max(1) as f32)
        * target_width as f32)
        .round()
        .max(1.0) as u32;
    let small = decoded
        .resize_exact(
            target_width,
            target_height,
            image::imageops::FilterType::Triangle,
        )
        .to_rgba8();
    let blurred = image::imageops::blur(&small, sigma);
    let (width, height) = blurred.dimensions();
    let mut bgra = blurred.into_raw();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(BlurredBackdrop {
        width,
        height,
        bgra,
    })
}

pub const PROFILE_IMAGE_DEFAULT_FOCUS: f32 = 50.0;
pub const PROFILE_IMAGE_MAX_ZOOM: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileImageCrop {
    pub focus_x: f32,
    pub focus_y: f32,
    pub zoom: f32,
}

impl Default for ProfileImageCrop {
    fn default() -> Self {
        Self {
            focus_x: PROFILE_IMAGE_DEFAULT_FOCUS,
            focus_y: PROFILE_IMAGE_DEFAULT_FOCUS,
            zoom: 1.0,
        }
    }
}

impl ProfileImageCrop {
    pub fn from_block(focus_x: Option<f64>, focus_y: Option<f64>, zoom: Option<f64>) -> Self {
        let percent = |value: Option<f64>| {
            value
                .filter(|value| value.is_finite())
                .map_or(PROFILE_IMAGE_DEFAULT_FOCUS, |value| {
                    (value as f32).clamp(0.0, 100.0)
                })
        };
        Self {
            focus_x: percent(focus_x),
            focus_y: percent(focus_y),
            zoom: zoom.filter(|value| value.is_finite()).map_or(1.0, |value| {
                (value as f32).clamp(1.0, PROFILE_IMAGE_MAX_ZOOM)
            }),
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

pub fn is_profile_image_croppable(object_fit: Option<&str>) -> bool {
    object_fit.unwrap_or("cover") == "cover"
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileImageRect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

pub fn profile_image_media_rect(
    box_size: (f32, f32),
    image_size: (f32, f32),
    cover: bool,
    crop: ProfileImageCrop,
) -> ProfileImageRect {
    let (box_width, box_height) = box_size;
    let (image_width, image_height) = image_size;
    if image_width <= 0.0 || image_height <= 0.0 {
        return ProfileImageRect {
            left: 0.0,
            top: 0.0,
            width: box_width,
            height: box_height,
        };
    }
    let horizontal = box_width / image_width;
    let vertical = box_height / image_height;
    let fit = if cover {
        horizontal.max(vertical)
    } else {
        horizontal.min(vertical)
    };
    let drawn_width = image_width * fit;
    let drawn_height = image_height * fit;
    let crop = if cover {
        crop
    } else {
        ProfileImageCrop::default()
    };
    let left = (box_width - drawn_width) * crop.focus_x / 100.0;
    let top = (box_height - drawn_height) * crop.focus_y / 100.0;
    let origin_x = box_width * crop.focus_x / 100.0;
    let origin_y = box_height * crop.focus_y / 100.0;
    ProfileImageRect {
        left: origin_x + (left - origin_x) * crop.zoom,
        top: origin_y + (top - origin_y) * crop.zoom,
        width: drawn_width * crop.zoom,
        height: drawn_height * crop.zoom,
    }
}

#[cfg(test)]
mod crop_tests {
    use super::{ProfileImageCrop, profile_image_media_rect};

    #[test]
    fn centers_by_default() {
        let rect = profile_image_media_rect(
            (100.0, 100.0),
            (200.0, 100.0),
            true,
            ProfileImageCrop::default(),
        );
        assert_eq!(
            (rect.left, rect.top, rect.width, rect.height),
            (-50.0, 0.0, 200.0, 100.0)
        );
    }

    #[test]
    fn moves_to_the_focus_point() {
        let crop = ProfileImageCrop::from_block(Some(0.0), None, None);
        let rect = profile_image_media_rect((100.0, 100.0), (200.0, 100.0), true, crop);
        assert_eq!(rect.left, 0.0);
        let crop = ProfileImageCrop::from_block(Some(100.0), None, None);
        let rect = profile_image_media_rect((100.0, 100.0), (200.0, 100.0), true, crop);
        assert_eq!(rect.left, -100.0);
    }

    #[test]
    fn zooms_around_the_focus_point() {
        let crop = ProfileImageCrop::from_block(None, None, Some(2.0));
        let rect = profile_image_media_rect((100.0, 100.0), (100.0, 100.0), true, crop);
        assert_eq!(
            (rect.left, rect.top, rect.width, rect.height),
            (-50.0, -50.0, 200.0, 200.0)
        );
    }

    #[test]
    fn ignores_the_crop_when_contained() {
        let crop = ProfileImageCrop::from_block(Some(0.0), Some(0.0), Some(3.0));
        let rect = profile_image_media_rect((100.0, 100.0), (200.0, 100.0), false, crop);
        assert_eq!(
            (rect.left, rect.top, rect.width, rect.height),
            (0.0, 25.0, 100.0, 50.0)
        );
    }

    #[test]
    fn clamps_block_values() {
        let crop = ProfileImageCrop::from_block(Some(150.0), Some(-5.0), Some(9.0));
        assert_eq!((crop.focus_x, crop.focus_y, crop.zoom), (100.0, 0.0, 4.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gif_sources_prefer_a_playable_preview() {
        assert_eq!(
            resolve_gif_image_block_src("https://klipy.com/gifs/cat", "https://p/cat.webp"),
            "https://p/cat.webp"
        );
        assert_eq!(
            resolve_gif_image_block_src("https://m/cat.mp4", "https://p/cat.webp"),
            "https://m/cat.mp4"
        );
        assert_eq!(
            resolve_gif_image_block_src("https://m/cat.gif", "https://p/cat.mp4"),
            "https://m/cat.gif"
        );
    }

    #[test]
    fn blurred_backdrop_keeps_the_aspect_ratio() {
        let mut encoded = Vec::new();
        image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 0, 0, 255]))
            .write_to(
                &mut std::io::Cursor::new(&mut encoded),
                image::ImageFormat::Png,
            )
            .unwrap();
        let backdrop = blurred_backdrop(&encoded, 16, 2.0).unwrap();
        assert_eq!((backdrop.width, backdrop.height), (16, 8));
        assert_eq!(&backdrop.bgra[..4], &[0, 0, 255, 255]);
    }

    #[test]
    fn sources_resolve_like_the_ui_core_helper() {
        let cdn = |hash: &str, animated: bool| format!("cdn/{hash}/{animated}");
        assert_eq!(
            resolve_profile_image_block_url("https://x.test/a.png", cdn).as_deref(),
            Some("https://x.test/a.png")
        );
        assert_eq!(
            resolve_profile_image_block_url("a_beef", cdn).as_deref(),
            Some("cdn/a_beef/true")
        );
        assert_eq!(
            resolve_profile_image_block_url("other-thing", cdn).as_deref(),
            Some("cdn/other-thing/false")
        );
        assert_eq!(resolve_profile_image_block_url("", cdn), None);
        assert!(is_profile_image_video_url("https://x.test/clip.MP4?x=1"));
        assert!(!is_profile_image_video_url("https://x.test/clip.mp4x"));
    }
}
