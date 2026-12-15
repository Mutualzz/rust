use resvg::tiny_skia::{
    Color, FillRule, FilterQuality, Mask, Paint, Path, PathBuilder, Pattern, Pixmap, SpreadMode,
    Stroke, StrokeDash, Transform,
};

const KAPPA: f32 = 0.552_284_8;
const EDGE_PADDING: f32 = 2.0;
const DASH_RATIO: f32 = 3.0;
const SHADOW_EXTENT_DEVIATIONS: f32 = 3.0;
const BOX_BLUR_PASSES: usize = 3;
const MIN_BLUR_DEVIATION: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotatedBorder {
    pub width: f32,
    pub rgba: [u8; 4],
    pub dashed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotatedShadow {
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub rgba: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotatedBlockInput {
    pub box_width: f32,
    pub box_height: f32,
    pub cover: bool,
    pub crop: super::image::ProfileImageCrop,
    pub background: Option<[u8; 4]>,
    pub radius: f32,
    pub border: Option<RotatedBorder>,
    pub shadow: Option<RotatedShadow>,
    pub degrees: f32,
}

#[derive(Debug)]
pub struct RotatedBlock {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub fn rotated_bounds(width: f32, height: f32, degrees: f32) -> (f32, f32) {
    let radians = degrees.to_radians();
    let (sine, cosine) = (radians.sin().abs(), radians.cos().abs());
    (
        width * cosine + height * sine,
        width * sine + height * cosine,
    )
}

fn rounded_rect(left: f32, top: f32, width: f32, height: f32, radius: f32) -> Option<Path> {
    let radius = radius.min(width / 2.0).min(height / 2.0).max(0.0);
    let right = left + width;
    let bottom = top + height;
    let handle = radius * KAPPA;
    let mut builder = PathBuilder::new();
    builder.move_to(left + radius, top);
    builder.line_to(right - radius, top);
    builder.cubic_to(
        right - radius + handle,
        top,
        right,
        top + radius - handle,
        right,
        top + radius,
    );
    builder.line_to(right, bottom - radius);
    builder.cubic_to(
        right,
        bottom - radius + handle,
        right - radius + handle,
        bottom,
        right - radius,
        bottom,
    );
    builder.line_to(left + radius, bottom);
    builder.cubic_to(
        left + radius - handle,
        bottom,
        left,
        bottom - radius + handle,
        left,
        bottom - radius,
    );
    builder.line_to(left, top + radius);
    builder.cubic_to(
        left,
        top + radius - handle,
        left + radius - handle,
        top,
        left + radius,
        top,
    );
    builder.close();
    builder.finish()
}

fn premultiplied_pixmap(bgra: &[u8], width: u32, height: u32) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(width, height)?;
    for (target, source) in pixmap
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(bgra.as_chunks::<4>().0)
    {
        let alpha = u16::from(source[3]);
        let premultiply = |channel: u8| ((u16::from(channel) * alpha + 127) / 255) as u8;
        *target = [
            premultiply(source[2]),
            premultiply(source[1]),
            premultiply(source[0]),
            source[3],
        ];
    }
    Some(pixmap)
}

fn color(rgba: [u8; 4]) -> Color {
    Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3])
}

fn shadow_deviation(shadow: &RotatedShadow) -> f32 {
    shadow.blur.max(0.0) / 2.0
}

fn shadow_extent(shadow: &RotatedShadow) -> f32 {
    shadow.spread.max(0.0)
        + shadow.offset_y.abs()
        + shadow_deviation(shadow) * SHADOW_EXTENT_DEVIATIONS
}

fn box_sizes_for_gaussian(deviation: f32) -> [usize; BOX_BLUR_PASSES] {
    let passes = BOX_BLUR_PASSES as f32;
    let variance = deviation * deviation;
    let ideal_width = (12.0 * variance / passes + 1.0).sqrt();
    let mut lower = ideal_width.floor().max(1.0) as i32;
    if lower % 2 == 0 {
        lower -= 1;
    }
    let upper = lower + 2;
    let lower_float = lower as f32;
    let lower_count = ((12.0 * variance
        - passes * lower_float * lower_float
        - 4.0 * passes * lower_float
        - 3.0 * passes)
        / (-4.0 * lower_float - 4.0))
        .round() as usize;
    std::array::from_fn(|index| {
        if index < lower_count {
            lower as usize
        } else {
            upper as usize
        }
    })
}

fn box_blur_lines(
    values: &mut Vec<f32>,
    scratch: &mut Vec<f32>,
    width: usize,
    height: usize,
    radius: usize,
    horizontal: bool,
) {
    let (lines, length, step_along, step_across) = if horizontal {
        (height, width, 1, width)
    } else {
        (width, height, width, 1)
    };
    let divisor = (2 * radius + 1) as f32;
    for line in 0..lines {
        let base = line * step_across;
        let at = |index: usize| base + index * step_along;
        let mut sum: f32 = (0..=radius.min(length - 1))
            .map(|index| values[at(index)])
            .sum();
        for index in 0..length {
            scratch[at(index)] = sum / divisor;
            let entering = index + radius + 1;
            if entering < length {
                sum += values[at(entering)];
            }
            if index >= radius {
                sum -= values[at(index - radius)];
            }
        }
    }
    std::mem::swap(values, scratch);
}

fn gaussian_blur(values: &mut Vec<f32>, width: usize, height: usize, deviation: f32) {
    if deviation < MIN_BLUR_DEVIATION || width == 0 || height == 0 {
        return;
    }
    let mut scratch = vec![0.0; values.len()];
    for box_size in box_sizes_for_gaussian(deviation) {
        let radius = (box_size - 1) / 2;
        box_blur_lines(values, &mut scratch, width, height, radius, true);
        box_blur_lines(values, &mut scratch, width, height, radius, false);
    }
}

pub struct RotatedBlockRenderer {
    input: RotatedBlockInput,
    width: u32,
    height: u32,
    transform: Transform,
    shape: Path,
    shadow_layer: Option<Pixmap>,
}

impl RotatedBlockRenderer {
    pub fn new(input: RotatedBlockInput) -> Option<Self> {
        if input.box_width <= 0.0 || input.box_height <= 0.0 {
            return None;
        }
        let extent = input.shadow.as_ref().map_or(0.0, shadow_extent);
        let (rotated_width, rotated_height) = rotated_bounds(
            input.box_width + extent * 2.0,
            input.box_height + extent * 2.0,
            input.degrees,
        );
        let width = (rotated_width + EDGE_PADDING * 2.0).ceil() as u32;
        let height = (rotated_height + EDGE_PADDING * 2.0).ceil() as u32;
        let transform = Transform::from_translate(width as f32 / 2.0, height as f32 / 2.0)
            .pre_rotate(input.degrees)
            .pre_translate(-input.box_width / 2.0, -input.box_height / 2.0);
        let shape = rounded_rect(0.0, 0.0, input.box_width, input.box_height, input.radius)?;
        let mut renderer = Self {
            input,
            width,
            height,
            transform,
            shape,
            shadow_layer: None,
        };
        renderer.shadow_layer = input
            .shadow
            .and_then(|shadow| renderer.render_shadow(&shadow));
        Some(renderer)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn render_shadow(&self, shadow: &RotatedShadow) -> Option<Pixmap> {
        let spread = shadow.spread;
        let shadow_width = self.input.box_width + spread * 2.0;
        let shadow_height = self.input.box_height + spread * 2.0;
        if shadow_width <= 0.0 || shadow_height <= 0.0 || shadow.rgba[3] == 0 {
            return None;
        }
        let shadow_shape = rounded_rect(
            -spread,
            -spread + shadow.offset_y,
            shadow_width,
            shadow_height,
            (self.input.radius + spread).max(0.0),
        )?;
        let mut shadow_mask = Mask::new(self.width, self.height)?;
        shadow_mask.fill_path(&shadow_shape, FillRule::Winding, true, self.transform);
        let mut coverage: Vec<f32> = shadow_mask
            .data()
            .iter()
            .map(|value| f32::from(*value) / 255.0)
            .collect();
        gaussian_blur(
            &mut coverage,
            self.width as usize,
            self.height as usize,
            shadow_deviation(shadow),
        );
        let mut box_mask = Mask::new(self.width, self.height)?;
        box_mask.fill_path(&self.shape, FillRule::Winding, true, self.transform);
        let mut layer = Pixmap::new(self.width, self.height)?;
        let color_alpha = f32::from(shadow.rgba[3]) / 255.0;
        for ((pixel, shadow_coverage), box_coverage) in layer
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(coverage)
            .zip(box_mask.data())
        {
            let outside = 1.0 - f32::from(*box_coverage) / 255.0;
            let alpha = (shadow_coverage * outside * color_alpha).clamp(0.0, 1.0);
            let channel = |value: u8| (f32::from(value) * alpha).round() as u8;
            *pixel = [
                channel(shadow.rgba[0]),
                channel(shadow.rgba[1]),
                channel(shadow.rgba[2]),
                (alpha * 255.0).round() as u8,
            ];
        }
        Some(layer)
    }

    pub fn render(&self, image_bgra: Option<(&[u8], u32, u32)>) -> Option<RotatedBlock> {
        let RotatedBlockInput {
            box_width,
            box_height,
            cover,
            crop,
            background,
            radius,
            border,
            ..
        } = self.input;
        let (width, height, transform) = (self.width, self.height, self.transform);
        let mut canvas = match &self.shadow_layer {
            Some(layer) => layer.clone(),
            None => Pixmap::new(width, height)?,
        };
        if let Some(background) = background {
            let mut paint = Paint::default();
            paint.set_color(color(background));
            paint.anti_alias = true;
            canvas.fill_path(&self.shape, &paint, FillRule::Winding, transform, None);
        }
        if let Some((bgra, image_width, image_height)) = image_bgra {
            let image = premultiplied_pixmap(bgra, image_width, image_height)?;
            let media = super::image::profile_image_media_rect(
                (box_width, box_height),
                (image_width as f32, image_height as f32),
                cover,
                crop,
            );
            let fit = media.width / image_width as f32;
            let (drawn_width, drawn_height) = (media.width, media.height);
            let (offset_x, offset_y) = (media.left, media.top);
            let image_area = rounded_rect(offset_x, offset_y, drawn_width, drawn_height, 0.0)?;
            let mut clip = Mask::new(width, height)?;
            clip.fill_path(&self.shape, FillRule::Winding, true, transform);
            let paint = Paint {
                shader: Pattern::new(
                    image.as_ref(),
                    SpreadMode::Pad,
                    FilterQuality::Bilinear,
                    1.0,
                    Transform::from_scale(fit, fit).post_translate(offset_x, offset_y),
                ),
                anti_alias: true,
                ..Paint::default()
            };
            canvas.fill_path(
                &image_area,
                &paint,
                FillRule::Winding,
                transform,
                Some(&clip),
            );
        }
        if let Some(border) = border.filter(|border| border.width > 0.0) {
            let inset = border.width / 2.0;
            let outline = rounded_rect(
                inset,
                inset,
                box_width - border.width,
                box_height - border.width,
                (radius - inset).max(0.0),
            )?;
            let mut paint = Paint::default();
            paint.set_color(color(border.rgba));
            paint.anti_alias = true;
            let stroke = Stroke {
                width: border.width,
                dash: border
                    .dashed
                    .then(|| {
                        StrokeDash::new(
                            vec![border.width * DASH_RATIO, border.width * DASH_RATIO],
                            0.0,
                        )
                    })
                    .flatten(),
                ..Stroke::default()
            };
            canvas.stroke_path(&outline, &paint, &stroke, transform, None);
        }
        let bgra = canvas
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let straight = pixel.demultiply();
                [
                    straight.blue(),
                    straight.green(),
                    straight.red(),
                    straight.alpha(),
                ]
            })
            .collect();
        Some(RotatedBlock {
            width,
            height,
            bgra,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red_image() -> Vec<u8> {
        [0u8, 0, 255, 255].repeat(4 * 4)
    }

    fn input(shadow: Option<RotatedShadow>, degrees: f32) -> RotatedBlockInput {
        RotatedBlockInput {
            box_width: 20.0,
            box_height: 20.0,
            cover: true,
            crop: crate::profile::image::ProfileImageCrop::default(),
            background: None,
            radius: 0.0,
            border: None,
            shadow,
            degrees,
        }
    }

    fn pixel(block: &RotatedBlock, x: u32, y: u32) -> [u8; 4] {
        let index = ((y * block.width + x) * 4) as usize;
        [
            block.bgra[index],
            block.bgra[index + 1],
            block.bgra[index + 2],
            block.bgra[index + 3],
        ]
    }

    #[test]
    fn a_quarter_turn_swaps_the_bounds() {
        let (width, height) = rotated_bounds(40.0, 10.0, 90.0);
        assert!((width - 10.0).abs() < 0.01 && (height - 40.0).abs() < 0.01);
    }

    #[test]
    fn rotated_images_fill_the_centre_and_leave_corners_clear() {
        let image = red_image();
        let block = RotatedBlockRenderer::new(input(None, 45.0))
            .unwrap()
            .render(Some((&image, 4, 4)))
            .unwrap();
        assert!(block.width > 28);
        let center = block.width / 2;
        assert_eq!(pixel(&block, center, center), [0, 0, 255, 255]);
        assert_eq!(pixel(&block, 0, 0)[3], 0);
    }

    #[test]
    fn shadows_grow_the_canvas_and_fall_below_the_box() {
        let shadow = RotatedShadow {
            offset_y: 6.0,
            blur: 8.0,
            spread: 0.0,
            rgba: [0, 0, 0, 255],
        };
        let renderer = RotatedBlockRenderer::new(input(Some(shadow), 0.0)).unwrap();
        let plain = RotatedBlockRenderer::new(input(None, 0.0)).unwrap();
        assert!(renderer.size().0 > plain.size().0 + 20);
        let image = red_image();
        let block = renderer.render(Some((&image, 4, 4))).unwrap();
        let center = block.width / 2;
        assert_eq!(pixel(&block, center, center), [0, 0, 255, 255]);
        let below = pixel(&block, center, center + 13);
        let above = pixel(&block, center, center - 13);
        assert!(below[3] > above[3] + 40, "{below:?} {above:?}");
        assert_eq!(pixel(&block, 0, 0)[3], 0);
    }

    #[test]
    fn three_box_passes_approximate_the_gaussian_variance() {
        for deviation in [1.0f32, 4.0, 10.0] {
            let variance: f32 = box_sizes_for_gaussian(deviation)
                .iter()
                .map(|size| ((size * size - 1) as f32) / 12.0)
                .sum();
            assert!(
                (variance.sqrt() - deviation).abs() < 0.5,
                "{deviation} {variance}"
            );
        }
    }
}
