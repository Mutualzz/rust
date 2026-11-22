use image::{Rgba, RgbaImage, imageops::FilterType};

use crate::components::logo::{ADAPTIVE_ICON, BASE_ICON};

pub fn is_base_theme(theme_id: &str) -> bool {
    theme_id == "baseDark" || theme_id == "baseLight"
}

fn blend_over(source: [f32; 4], destination: [f32; 4]) -> [f32; 4] {
    let alpha = source[3] + destination[3] * (1.0 - source[3]);
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let channel = |index: usize| {
        (source[index] * source[3] + destination[index] * destination[3] * (1.0 - source[3]))
            / alpha
    };
    [channel(0), channel(1), channel(2), alpha]
}

pub fn adaptive_icon(theme_id: &str, primary: gpui::Rgba) -> Option<RgbaImage> {
    let bytes = if is_base_theme(theme_id) {
        BASE_ICON
    } else {
        ADAPTIVE_ICON
    };
    let glyph = image::load_from_memory(bytes)
        .inspect_err(|error| eprintln!("failed to decode the app icon: {error}"))
        .ok()?
        .into_rgba8();
    let (width, height) = glyph.dimensions();
    let radius = width.min(height) as f32 / 2.0;
    let center_x = width as f32 / 2.0;
    let center_y = height as f32 / 2.0;
    let background = [primary.r, primary.g, primary.b, primary.a];
    let mut composed = RgbaImage::new(width, height);
    for (column, row, pixel) in composed.enumerate_pixels_mut() {
        let distance = ((column as f32 + 0.5 - center_x).powi(2)
            + (row as f32 + 0.5 - center_y).powi(2))
        .sqrt();
        let clip = (radius - distance + 0.5).clamp(0.0, 1.0);
        if clip <= 0.0 {
            continue;
        }
        let source = glyph
            .get_pixel(column, row)
            .0
            .map(|channel| f32::from(channel) / 255.0);
        let [red, green, blue, alpha] = blend_over(source, background);
        *pixel = Rgba([
            (red * 255.0).round() as u8,
            (green * 255.0).round() as u8,
            (blue * 255.0).round() as u8,
            (alpha * clip * 255.0).round() as u8,
        ]);
    }
    Some(composed)
}

pub fn resized(icon: &RgbaImage, size: u32) -> RgbaImage {
    image::imageops::resize(icon, size, size, FilterType::Lanczos3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_icon_is_a_primary_circle_with_transparent_corners() {
        let primary = gpui::Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let icon = adaptive_icon("baseDark", primary).expect("icon decodes");
        assert_eq!(icon.get_pixel(0, 0).0[3], 0);
        let (width, height) = icon.dimensions();
        let edge = icon.get_pixel(width / 2, 2).0;
        assert_eq!(edge[3], 255);
        assert!(edge[0] > 0);
        assert!(height > 0);
    }
}
