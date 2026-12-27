use std::io::Cursor;

use anyhow::Result;
use image::{ImageFormat, RgbaImage, imageops};
use serde::Serialize;

use crate::jxl::load_image;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CropPosition {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AreaSize {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MediaSize {
    pub width: f64,
    pub height: f64,
    pub natural_width: f64,
    pub natural_height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct CroppedAreaPixels {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn limit_area(max: f64, value: f64) -> f64 {
    value.max(0.0).min(max)
}

pub fn media_size(container: AreaSize, natural_width: f64, natural_height: f64) -> MediaSize {
    let scaled_down = natural_width > container.width || natural_height > container.height;
    let (width, height) = if scaled_down {
        let container_aspect = container.width / container.height;
        let media_aspect = natural_width / natural_height;
        if container_aspect > media_aspect {
            (container.height * media_aspect, container.height)
        } else {
            (container.width, container.width / media_aspect)
        }
    } else {
        (natural_width, natural_height)
    };
    MediaSize {
        width,
        height,
        natural_width,
        natural_height,
    }
}

pub fn rotate_size(width: f64, height: f64, rotation: f64) -> AreaSize {
    let radians = rotation.to_radians();
    AreaSize {
        width: (radians.cos() * width).abs() + (radians.sin() * height).abs(),
        height: (radians.sin() * width).abs() + (radians.cos() * height).abs(),
    }
}

pub fn crop_size(media: &MediaSize, container: AreaSize, aspect: f64, rotation: f64) -> AreaSize {
    let rotated = rotate_size(media.width, media.height, rotation);
    let fitting_width = rotated.width.min(container.width);
    let fitting_height = rotated.height.min(container.height);
    if fitting_width > fitting_height * aspect {
        AreaSize {
            width: fitting_height * aspect,
            height: fitting_height,
        }
    } else {
        AreaSize {
            width: fitting_width,
            height: fitting_width / aspect,
        }
    }
}

fn restrict_coordinate(position: f64, media: f64, crop: f64, zoom: f64) -> f64 {
    let max_position = (media * zoom / 2.0 - crop / 2.0).abs();
    position.clamp(-max_position, max_position)
}

pub fn restrict_position(
    position: CropPosition,
    media: &MediaSize,
    crop: AreaSize,
    zoom: f64,
    rotation: f64,
) -> CropPosition {
    let rotated = rotate_size(media.width, media.height, rotation);
    CropPosition {
        x: restrict_coordinate(position.x, rotated.width, crop.width, zoom),
        y: restrict_coordinate(position.y, rotated.height, crop.height, zoom),
    }
}

pub struct ZoomRequest {
    pub crop: CropPosition,
    pub zoom: f64,
    pub new_zoom: f64,
    pub point: CropPosition,
    pub container: AreaSize,
    pub min_zoom: f64,
    pub max_zoom: f64,
}

pub fn zoom_at_point(
    request: ZoomRequest,
    media: &MediaSize,
    crop: AreaSize,
    rotation: f64,
) -> (CropPosition, f64) {
    let new_zoom = request.new_zoom.clamp(request.min_zoom, request.max_zoom);
    let zoom_point = CropPosition {
        x: request.container.width / 2.0 - request.point.x,
        y: request.container.height / 2.0 - request.point.y,
    };
    let zoom_target = CropPosition {
        x: (zoom_point.x + request.crop.x) / request.zoom,
        y: (zoom_point.y + request.crop.y) / request.zoom,
    };
    let requested = CropPosition {
        x: zoom_target.x * new_zoom - zoom_point.x,
        y: zoom_target.y * new_zoom - zoom_point.y,
    };
    (
        restrict_position(requested, media, crop, new_zoom, rotation),
        new_zoom,
    )
}

pub fn cropped_area_pixels(
    position: CropPosition,
    media: &MediaSize,
    crop: AreaSize,
    aspect: f64,
    zoom: f64,
    rotation: f64,
) -> CroppedAreaPixels {
    let position = restrict_position(position, media, crop, zoom, rotation);
    let bounding = rotate_size(media.width, media.height, rotation);
    let natural = rotate_size(media.natural_width, media.natural_height, rotation);
    let percent_x = limit_area(
        100.0,
        ((bounding.width - crop.width / zoom) / 2.0 - position.x / zoom) / bounding.width * 100.0,
    );
    let percent_y = limit_area(
        100.0,
        ((bounding.height - crop.height / zoom) / 2.0 - position.y / zoom) / bounding.height
            * 100.0,
    );
    let percent_width = limit_area(100.0, crop.width / bounding.width * 100.0 / zoom);
    let percent_height = limit_area(100.0, crop.height / bounding.height * 100.0 / zoom);
    let width_pixels = js_round(limit_area(
        natural.width,
        percent_width * natural.width / 100.0,
    ));
    let height_pixels = js_round(limit_area(
        natural.height,
        percent_height * natural.height / 100.0,
    ));
    let wider_than_high = natural.width >= natural.height * aspect;
    let (width, height) = if wider_than_high {
        (js_round(height_pixels * aspect), height_pixels)
    } else {
        (width_pixels, js_round(width_pixels / aspect))
    };
    CroppedAreaPixels {
        x: js_round(limit_area(
            natural.width - width,
            percent_x * natural.width / 100.0,
        )) as i64,
        y: js_round(limit_area(
            natural.height - height,
            percent_y * natural.height / 100.0,
        )) as i64,
        width: width as i64,
        height: height as i64,
    }
}

pub fn rotate_image_bytes(bytes: &[u8], rotation: i32) -> Option<Vec<u8>> {
    let decoded = load_image(bytes).ok()?;
    let rotated = match rotation.rem_euclid(360) {
        90 => decoded.rotate90(),
        180 => decoded.rotate180(),
        270 => decoded.rotate270(),
        _ => decoded,
    };
    let mut encoded = Cursor::new(Vec::new());
    rotated.write_to(&mut encoded, ImageFormat::Png).ok()?;
    Some(encoded.into_inner())
}

pub fn crop_avatar_image(bytes: &[u8], area: &CroppedAreaPixels, rotation: i32) -> Result<Vec<u8>> {
    let source = load_image(bytes)?.to_rgba8();
    let width = u32::try_from(area.width.max(1))?;
    let height = u32::try_from(area.height.max(1))?;
    let mut canvas = RgbaImage::new(width, height);
    for (x, y, pixel) in canvas.enumerate_pixels_mut() {
        let source_x = area.x + i64::from(x);
        let source_y = area.y + i64::from(y);
        if let (Ok(source_x), Ok(source_y)) = (u32::try_from(source_x), u32::try_from(source_y))
            && source_x < source.width()
            && source_y < source.height()
        {
            *pixel = *source.get_pixel(source_x, source_y);
        }
    }
    let rotated = match rotation.rem_euclid(360) {
        90 => imageops::rotate90(&canvas),
        180 => imageops::rotate180(&canvas),
        270 => imageops::rotate270(&canvas),
        _ => canvas,
    };
    let mut encoded = Cursor::new(Vec::new());
    rotated.write_to(&mut encoded, ImageFormat::Png)?;
    Ok(encoded.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTAINER: AreaSize = AreaSize {
        width: 256.0,
        height: 256.0,
    };

    #[test]
    fn wide_image_is_contained_and_cropped_to_its_height() {
        let media = media_size(CONTAINER, 1024.0, 512.0);
        assert_eq!((media.width, media.height), (256.0, 128.0));
        let crop = crop_size(&media, CONTAINER, 1.0, 0.0);
        assert_eq!((crop.width, crop.height), (128.0, 128.0));
        let area = cropped_area_pixels(CropPosition::default(), &media, crop, 1.0, 1.0, 0.0);
        assert_eq!(
            area,
            CroppedAreaPixels {
                x: 256,
                y: 0,
                width: 512,
                height: 512,
            }
        );
    }

    #[test]
    fn small_images_keep_their_natural_size() {
        let media = media_size(CONTAINER, 100.0, 80.0);
        assert_eq!((media.width, media.height), (100.0, 80.0));
    }

    #[test]
    fn dragging_is_restricted_to_the_media_edges() {
        let media = media_size(CONTAINER, 1024.0, 512.0);
        let crop = crop_size(&media, CONTAINER, 1.0, 0.0);
        let restricted =
            restrict_position(CropPosition { x: 500.0, y: 40.0 }, &media, crop, 1.0, 0.0);
        assert_eq!(restricted, CropPosition { x: 64.0, y: 0.0 });
        let area = cropped_area_pixels(restricted, &media, crop, 1.0, 1.0, 0.0);
        assert_eq!(area.x, 0);
    }

    #[test]
    fn zooming_at_the_centre_keeps_the_crop_centred() {
        let media = media_size(CONTAINER, 512.0, 512.0);
        let crop = crop_size(&media, CONTAINER, 1.0, 0.0);
        let (position, zoom) = zoom_at_point(
            ZoomRequest {
                crop: CropPosition::default(),
                zoom: 1.0,
                new_zoom: 2.0,
                point: CropPosition { x: 128.0, y: 128.0 },
                container: CONTAINER,
                min_zoom: 1.0,
                max_zoom: 3.0,
            },
            &media,
            crop,
            0.0,
        );
        assert_eq!((position, zoom), (CropPosition::default(), 2.0));
        let area = cropped_area_pixels(position, &media, crop, 1.0, zoom, 0.0);
        assert_eq!(
            area,
            CroppedAreaPixels {
                x: 128,
                y: 128,
                width: 256,
                height: 256,
            }
        );
    }

    #[test]
    fn crop_image_copies_the_region_and_rotates_it() {
        let mut source = RgbaImage::new(4, 4);
        source.put_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
        let mut encoded = Cursor::new(Vec::new());
        source.write_to(&mut encoded, ImageFormat::Png).unwrap();
        let area = CroppedAreaPixels {
            x: 1,
            y: 1,
            width: 2,
            height: 2,
        };
        let cropped = crop_avatar_image(encoded.get_ref(), &area, 90).unwrap();
        let decoded = image::load_from_memory(&cropped).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (2, 2));
        assert_eq!(decoded.get_pixel(1, 0), &image::Rgba([255, 0, 0, 255]));
    }
}
