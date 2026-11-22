use resvg::tiny_skia::{
    Color, FillRule, FilterQuality, Mask, Paint, Path, PathBuilder, Pattern, Pixmap, SpreadMode,
    Stroke, StrokeDash, Transform,
};

const KAPPA: f32 = 0.552_284_8;
const EDGE_PADDING: f32 = 2.0;
const DASH_RATIO: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotatedBorder {
    pub width: f32,
    pub rgba: [u8; 4],
    pub dashed: bool,
}

pub struct RotatedBlockInput<'a> {
    pub image_bgra: Option<(&'a [u8], u32, u32)>,
    pub box_width: f32,
    pub box_height: f32,
    pub cover: bool,
    pub background: Option<[u8; 4]>,
    pub radius: f32,
    pub border: Option<RotatedBorder>,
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

pub fn render_rotated_block(input: RotatedBlockInput) -> Option<RotatedBlock> {
    let RotatedBlockInput {
        image_bgra,
        box_width,
        box_height,
        cover,
        background,
        radius,
        border,
        degrees,
    } = input;
    if box_width <= 0.0 || box_height <= 0.0 {
        return None;
    }
    let (rotated_width, rotated_height) = rotated_bounds(box_width, box_height, degrees);
    let width = (rotated_width + EDGE_PADDING * 2.0).ceil() as u32;
    let height = (rotated_height + EDGE_PADDING * 2.0).ceil() as u32;
    let mut canvas = Pixmap::new(width, height)?;
    let transform = Transform::from_translate(width as f32 / 2.0, height as f32 / 2.0)
        .pre_rotate(degrees)
        .pre_translate(-box_width / 2.0, -box_height / 2.0);
    let shape = rounded_rect(0.0, 0.0, box_width, box_height, radius)?;
    if let Some(background) = background {
        let mut paint = Paint::default();
        paint.set_color(color(background));
        paint.anti_alias = true;
        canvas.fill_path(&shape, &paint, FillRule::Winding, transform, None);
    }
    if let Some((bgra, image_width, image_height)) = image_bgra {
        let image = premultiplied_pixmap(bgra, image_width, image_height)?;
        let horizontal = box_width / image_width as f32;
        let vertical = box_height / image_height as f32;
        let fit = if cover {
            horizontal.max(vertical)
        } else {
            horizontal.min(vertical)
        };
        let drawn_width = image_width as f32 * fit;
        let drawn_height = image_height as f32 * fit;
        let offset_x = (box_width - drawn_width) / 2.0;
        let offset_y = (box_height - drawn_height) / 2.0;
        let image_area = rounded_rect(offset_x, offset_y, drawn_width, drawn_height, 0.0)?;
        let mut clip = Mask::new(width, height)?;
        clip.fill_path(&shape, FillRule::Winding, true, transform);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn red_image() -> Vec<u8> {
        [0u8, 0, 255, 255].repeat(4 * 4)
    }

    #[test]
    fn a_quarter_turn_swaps_the_bounds() {
        let (width, height) = rotated_bounds(40.0, 10.0, 90.0);
        assert!((width - 10.0).abs() < 0.01 && (height - 40.0).abs() < 0.01);
    }

    #[test]
    fn rotated_images_fill_the_centre_and_leave_corners_clear() {
        let image = red_image();
        let block = render_rotated_block(RotatedBlockInput {
            image_bgra: Some((&image, 4, 4)),
            box_width: 20.0,
            box_height: 20.0,
            cover: true,
            background: None,
            radius: 0.0,
            border: None,
            degrees: 45.0,
        })
        .unwrap();
        assert!(block.width > 28);
        let pixel = |x: u32, y: u32| {
            let index = ((y * block.width + x) * 4) as usize;
            &block.bgra[index..index + 4]
        };
        let center = block.width / 2;
        assert_eq!(pixel(center, center), &[0, 0, 255, 255]);
        assert_eq!(pixel(0, 0)[3], 0);
    }
}
