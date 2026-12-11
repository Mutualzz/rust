use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::f32::consts::TAU;
use std::hash::{Hash, Hasher};
use std::ops::Range;

use mutualzz_protocol::{
    COSMETIC_DECORATION_AVATAR_AREA, COSMETIC_FRAME_IMAGE_OUTSET, COSMETIC_FRAME_IMAGE_SCALE,
    COSMETIC_FRAME_IMAGE_SLICE, COSMETIC_FRAME_UNIT, CosmeticAnimation, CosmeticAnimationType,
    CosmeticFillLayer, CosmeticGlowLayer, CosmeticKind, CosmeticLayer, CosmeticOrbitLayer,
    CosmeticRingLayer, CosmeticRingStyle, CosmeticShimmerLayer, CosmeticSparklesLayer,
    CosmeticSpec, MIN_DECORATION_ART_AVATAR_SIZE,
};
use resvg::tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Mask, MaskType, Paint, Path, PathBuilder,
    Pattern, Pixmap, PixmapPaint, Point, Rect, Shader, SpreadMode, Transform,
};

use super::timing::{
    SeededRandom, cycle_progress, pulse_opacity, shift_position, shimmer_offset, sparkle_timing,
    twinkle,
};

pub type Rgba = [f32; 4];
pub type ColorResolver<'resolver> = &'resolver dyn Fn(&str) -> Option<Rgba>;

const DEFAULT_DASHES: u32 = 16;
const DASH_FILL: f32 = 0.6;
const DECORATION_SPARKLE_SCALE: f32 = 1.5;
const BOX_SPARKLE_WIDTH_SCALE: f32 = 0.5;
const FRAME_SPARKLE_SCALE: f32 = 1.5;
const FRAME_SPARKLE_MAX_GROWTH: f32 = 1.2;
const FRAME_SPARKLE_JITTER: f32 = 0.5;
const FRAME_GLOW_SPREAD: f32 = 0.4;
const FRAME_SHIMMER_MIN_BAND: f32 = 0.04;
const PROFILE_EFFECT_WASH_HEIGHT: f32 = 0.45;
const PROFILE_EFFECT_WASH_OPACITY: f32 = 0.6;
const SPARKLE_GLOW_DEVIATION: f32 = 2.0;
const SPARKLE_SHAPE: [(f32, f32); 8] = [
    (0.5, 0.0),
    (0.61, 0.39),
    (1.0, 0.5),
    (0.61, 0.61),
    (0.5, 1.0),
    (0.39, 0.61),
    (0.0, 0.5),
    (0.39, 0.39),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Corner {
    Circle,
    Pixels(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundedBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub corner: Corner,
}

impl RoundedBox {
    fn radius(&self) -> f32 {
        let limit = self.width.min(self.height) / 2.0;
        match self.corner {
            Corner::Circle => limit,
            Corner::Pixels(radius) => radius.clamp(0.0, limit.max(0.0)),
        }
    }

    fn expand(&self, amount: f32, grow_radius: bool) -> Self {
        let corner = match self.corner {
            Corner::Circle => Corner::Circle,
            Corner::Pixels(radius) if grow_radius => Corner::Pixels((radius + amount).max(0.0)),
            Corner::Pixels(radius) => Corner::Pixels(radius),
        };
        Self {
            x: self.x - amount,
            y: self.y - amount,
            width: (self.width + amount * 2.0).max(0.0),
            height: (self.height + amount * 2.0).max(0.0),
            corner,
        }
    }

    fn inset(&self, amount: f32) -> Self {
        let corner = match self.corner {
            Corner::Circle => Corner::Circle,
            Corner::Pixels(radius) => Corner::Pixels((radius - amount).max(0.0)),
        };
        Self {
            x: self.x + amount,
            y: self.y + amount,
            width: (self.width - amount * 2.0).max(0.0),
            height: (self.height - amount * 2.0).max(0.0),
            corner,
        }
    }

    fn center(&self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    fn signed_distance(&self, point_x: f32, point_y: f32) -> f32 {
        let radius = self.radius();
        let (center_x, center_y) = self.center();
        let half_x = self.width / 2.0 - radius;
        let half_y = self.height / 2.0 - radius;
        let distance_x = (point_x - center_x).abs() - half_x;
        let distance_y = (point_y - center_y).abs() - half_y;
        let outside = distance_x.max(0.0).hypot(distance_y.max(0.0));
        let inside = distance_x.max(distance_y).min(0.0);
        outside + inside - radius
    }

    fn push_to(&self, builder: &mut PathBuilder) {
        let radius = self.radius();
        let (left, top) = (self.x, self.y);
        let (right, bottom) = (self.x + self.width, self.y + self.height);
        let handle = radius * 0.552_284_8;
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
    }

    fn perimeter_point(&self, fraction: f32) -> (f32, f32) {
        let radius = self.radius();
        let straight_x = (self.width - radius * 2.0).max(0.0);
        let straight_y = (self.height - radius * 2.0).max(0.0);
        let arc = radius * TAU / 4.0;
        let total = (straight_x + straight_y) * 2.0 + arc * 4.0;
        if total <= 0.0 {
            return self.center();
        }
        let mut distance = fraction.rem_euclid(1.0) * total;
        let (left, top) = (self.x, self.y);
        let (right, bottom) = (self.x + self.width, self.y + self.height);
        let corner = |center_x: f32, center_y: f32, start: f32, along: f32| {
            let angle = start + (along / arc.max(f32::EPSILON)) * (TAU / 4.0);
            (
                center_x + radius * angle.cos(),
                center_y + radius * angle.sin(),
            )
        };
        let lengths = [
            straight_x, arc, straight_y, arc, straight_x, arc, straight_y, arc,
        ];
        for (segment, length) in lengths.iter().enumerate() {
            if distance <= *length {
                return match segment {
                    0 => (left + radius + distance, top),
                    1 => corner(right - radius, top + radius, -TAU / 4.0, distance),
                    2 => (right, top + radius + distance),
                    3 => corner(right - radius, bottom - radius, 0.0, distance),
                    4 => (right - radius - distance, bottom),
                    5 => corner(left + radius, bottom - radius, TAU / 4.0, distance),
                    6 => (left, bottom - radius - distance),
                    _ => corner(left + radius, top + radius, TAU / 2.0, distance),
                };
            }
            distance -= *length;
        }
        (left + radius, top)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTime {
    pub time_ms: f64,
    pub animate: bool,
}

pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    pub animating: bool,
}

pub struct SourceImage<'source> {
    pub width: u32,
    pub height: u32,
    pub bgra: &'source [u8],
}

pub struct FrameImage<'source> {
    pub asset_id: &'source str,
    pub source: SourceImage<'source>,
    pub source_key: u64,
}

#[derive(Default)]
pub struct RasterCache {
    glows: HashMap<u64, Pixmap>,
    wash_masks: HashMap<u64, Mask>,
    slices: HashMap<u64, Vec<Option<Pixmap>>>,
}

impl RasterCache {
    pub fn clear(&mut self) {
        self.glows.clear();
        self.wash_masks.clear();
        self.slices.clear();
    }
}

fn signature(parts: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    hasher.finish()
}

fn float_bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

fn to_color(color: Rgba, opacity: f32) -> Color {
    Color::from_rgba(
        color[0].clamp(0.0, 1.0),
        color[1].clamp(0.0, 1.0),
        color[2].clamp(0.0, 1.0),
        (color[3] * opacity).clamp(0.0, 1.0),
    )
    .unwrap_or(Color::TRANSPARENT)
}

fn resolve(colors: ColorResolver, value: &str) -> Rgba {
    colors(value).unwrap_or([0.0, 0.0, 0.0, 0.0])
}

fn mix_premultiplied(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    let premultiply = |color: Rgba| {
        [
            color[0] * color[3],
            color[1] * color[3],
            color[2] * color[3],
            color[3],
        ]
    };
    let from = premultiply(from);
    let to = premultiply(to);
    let mixed: Vec<f32> = (0..4)
        .map(|channel| from[channel] + (to[channel] - from[channel]) * amount)
        .collect();
    let alpha = mixed[3];
    if alpha <= 0.0 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    [mixed[0] / alpha, mixed[1] / alpha, mixed[2] / alpha, alpha]
}

fn blend_pixel(data: &mut [u8], index: usize, color: Rgba, coverage: f32) {
    let alpha = (color[3] * coverage).clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return;
    }
    let offset = index * 4;
    let keep = 1.0 - alpha;
    for channel in 0..3 {
        let source = color[channel].clamp(0.0, 1.0) * alpha * 255.0;
        let destination = f32::from(data[offset + channel]);
        data[offset + channel] = (source + destination * keep).round().min(255.0) as u8;
    }
    let destination_alpha = f32::from(data[offset + 3]);
    data[offset + 3] = (alpha * 255.0 + destination_alpha * keep)
        .round()
        .min(255.0) as u8;
}

fn erfc(value: f32) -> f32 {
    let sign = value.signum();
    let magnitude = value.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * magnitude);
    let polynomial = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152_1 + t * 1.061_405_4))));
    let result = polynomial * (-magnitude * magnitude).exp();
    if sign < 0.0 { 2.0 - result } else { result }
}

fn shadow_coverage(distance: f32, deviation: f32) -> f32 {
    if deviation <= 0.01 {
        return (0.5 - distance).clamp(0.0, 1.0);
    }
    0.5 * erfc(distance / (deviation * std::f32::consts::SQRT_2))
}

fn animation_opacity(animation: Option<&CosmeticAnimation>, frame: FrameTime) -> f32 {
    match animation {
        Some(animation) if frame.animate && animation.kind == CosmeticAnimationType::Pulse => {
            pulse_opacity(cycle_progress(
                frame.time_ms,
                f64::from(animation.duration_ms),
                0.0,
            ))
        }
        _ => 1.0,
    }
}

fn layer_animates(layer: &CosmeticLayer) -> bool {
    match layer {
        CosmeticLayer::Ring(ring) => ring.animation.is_some_and(|animation| {
            animation.kind == CosmeticAnimationType::Pulse
                || (animation.kind == CosmeticAnimationType::Rotate && ring.stops.len() > 1)
        }),
        CosmeticLayer::Glow(glow) => glow.animation.is_some(),
        CosmeticLayer::Fill(fill) => fill.animation.is_some_and(|animation| {
            animation.kind == CosmeticAnimationType::Pulse || fill.stops.len() > 1
        }),
        CosmeticLayer::Sparkles(sparkles) => sparkles
            .animation
            .is_some_and(|animation| animation.kind == CosmeticAnimationType::Twinkle),
        CosmeticLayer::Orbit(orbit) => orbit.animation.is_some(),
        CosmeticLayer::Shimmer(_) => true,
        CosmeticLayer::Image(_) | CosmeticLayer::Unknown => false,
    }
}

fn conic_color(stops: &[Rgba], style: Option<CosmeticRingStyle>, fraction: f32) -> Rgba {
    match stops {
        [] => [0.0, 0.0, 0.0, 0.0],
        [only] => *only,
        _ if style == Some(CosmeticRingStyle::Bands) => {
            let band = ((fraction * stops.len() as f32) as usize).min(stops.len() - 1);
            stops[band]
        }
        _ => {
            let position = fraction * stops.len() as f32;
            let index = (position as usize).min(stops.len() - 1);
            let next = stops[(index + 1) % stops.len()];
            mix_premultiplied(stops[index], next, position - index as f32)
        }
    }
}

fn mask_for(path: &Path, fill_rule: FillRule, width: u32, height: u32) -> Option<Mask> {
    let mut mask = Mask::new(width, height)?;
    mask.fill_path(path, fill_rule, true, Transform::identity());
    Some(mask)
}

fn band_path(outer: &RoundedBox, inner: &RoundedBox) -> Option<Path> {
    let mut builder = PathBuilder::new();
    outer.push_to(&mut builder);
    if inner.width > 0.0 && inner.height > 0.0 {
        inner.push_to(&mut builder);
    }
    builder.finish()
}

struct RingDraw<'layer> {
    layer: &'layer CosmeticRingLayer,
    outer: RoundedBox,
    thickness: f32,
}

fn draw_ring(pixmap: &mut Pixmap, ring: RingDraw, frame: FrameTime, colors: ColorResolver) {
    let RingDraw {
        layer,
        outer,
        thickness,
    } = ring;
    let inner = outer.inset(thickness);
    let Some(path) = band_path(&outer, &inner) else {
        return;
    };
    let (width, height) = (pixmap.width(), pixmap.height());
    let Some(mask) = mask_for(&path, FillRule::EvenOdd, width, height) else {
        return;
    };
    let stops: Vec<Rgba> = layer
        .stops
        .iter()
        .map(|stop| resolve(colors, stop))
        .collect();
    let opacity = animation_opacity(layer.animation.as_ref(), frame);
    let rotation = match layer.animation {
        Some(animation)
            if frame.animate
                && animation.kind == CosmeticAnimationType::Rotate
                && stops.len() > 1 =>
        {
            cycle_progress(frame.time_ms, f64::from(animation.duration_ms), 0.0)
        }
        _ => 0.0,
    };
    let dash_segment = (layer.style == Some(CosmeticRingStyle::Dashed))
        .then(|| 1.0 / layer.dashes.unwrap_or(DEFAULT_DASHES).max(1) as f32);
    let (center_x, center_y) = outer.center();
    let inner_radius = inner.radius();
    let skip_top = inner.y + inner_radius + 1.0;
    let skip_bottom = inner.y + inner.height - inner_radius - 1.0;
    let skip_left = inner.x + 1.0;
    let skip_right = inner.x + inner.width - 1.0;
    let first_row = outer.y.floor().max(0.0) as u32;
    let last_row = ((outer.y + outer.height).ceil() as u32).min(height);
    let first_column = outer.x.floor().max(0.0) as u32;
    let last_column = ((outer.x + outer.width).ceil() as u32).min(width);
    let mask_data = mask.data();
    let data = pixmap.data_mut();
    for row in first_row..last_row {
        let pixel_y = row as f32 + 0.5;
        let skips = pixel_y > skip_top && pixel_y < skip_bottom && skip_right > skip_left;
        for column in first_column..last_column {
            let pixel_x = column as f32 + 0.5;
            if skips && pixel_x > skip_left && pixel_x < skip_right {
                continue;
            }
            let index = (row * width + column) as usize;
            let coverage = f32::from(mask_data[index]) / 255.0;
            if coverage <= 0.0 {
                continue;
            }
            let angle = (pixel_x - center_x)
                .atan2(-(pixel_y - center_y))
                .rem_euclid(TAU)
                / TAU;
            if let Some(segment) = dash_segment
                && angle.rem_euclid(segment) >= segment * DASH_FILL
            {
                continue;
            }
            let color = conic_color(&stops, layer.style, (angle - rotation).rem_euclid(1.0));
            blend_pixel(data, index, color, coverage * opacity);
        }
    }
}

fn glow_pixmap(
    width: u32,
    height: u32,
    shape: RoundedBox,
    blur: f32,
    spread: f32,
    color: Rgba,
) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(width, height)?;
    let deviation = blur / 2.0;
    let shadow = shape.expand(spread, true);
    let reach = spread + deviation * 3.0 + 1.0;
    let first_row = (shape.y - reach).floor().max(0.0) as u32;
    let last_row = ((shape.y + shape.height + reach).ceil() as u32).min(height);
    let first_column = (shape.x - reach).floor().max(0.0) as u32;
    let last_column = ((shape.x + shape.width + reach).ceil() as u32).min(width);
    let data = pixmap.data_mut();
    for row in first_row..last_row {
        for column in first_column..last_column {
            let pixel_x = column as f32 + 0.5;
            let pixel_y = row as f32 + 0.5;
            let outside_box = (shape.signed_distance(pixel_x, pixel_y) + 0.5).clamp(0.0, 1.0);
            if outside_box <= 0.0 {
                continue;
            }
            let coverage =
                shadow_coverage(shadow.signed_distance(pixel_x, pixel_y), deviation) * outside_box;
            blend_pixel(data, (row * width + column) as usize, color, coverage);
        }
    }
    Some(pixmap)
}

struct GlowDraw<'layer> {
    layer: &'layer CosmeticGlowLayer,
    shape: RoundedBox,
    blur: f32,
    spread: f32,
}

fn draw_glow(
    pixmap: &mut Pixmap,
    glow: GlowDraw,
    frame: FrameTime,
    colors: ColorResolver,
    cache: &mut RasterCache,
) {
    let GlowDraw {
        layer,
        shape,
        blur,
        spread,
    } = glow;
    let color = resolve(colors, &layer.color);
    let radius = shape.radius();
    let key = signature((
        "glow",
        pixmap.width(),
        pixmap.height(),
        float_bits(&[
            shape.x,
            shape.y,
            shape.width,
            shape.height,
            radius,
            blur,
            spread,
        ]),
        float_bits(&color),
        matches!(shape.corner, Corner::Circle),
    ));
    if !cache.glows.contains_key(&key)
        && let Some(rendered) =
            glow_pixmap(pixmap.width(), pixmap.height(), shape, blur, spread, color)
    {
        cache.glows.insert(key, rendered);
    }
    let Some(glow_image) = cache.glows.get(&key) else {
        return;
    };
    let opacity = animation_opacity(layer.animation.as_ref(), frame);
    pixmap.draw_pixmap(
        0,
        0,
        glow_image.as_ref(),
        &PixmapPaint {
            opacity,
            ..PixmapPaint::default()
        },
        Transform::identity(),
        None,
    );
}

fn draw_soft_circle(
    pixmap: &mut Pixmap,
    center: (f32, f32),
    radius: f32,
    deviation: f32,
    color: Rgba,
    opacity: f32,
) {
    let (width, height) = (pixmap.width(), pixmap.height());
    let reach = radius + deviation * 3.0 + 1.0;
    let first_row = (center.1 - reach).floor().max(0.0) as u32;
    let last_row = ((center.1 + reach).ceil().max(0.0) as u32).min(height);
    let first_column = (center.0 - reach).floor().max(0.0) as u32;
    let last_column = ((center.0 + reach).ceil().max(0.0) as u32).min(width);
    let data = pixmap.data_mut();
    for row in first_row..last_row {
        for column in first_column..last_column {
            let distance =
                (column as f32 + 0.5 - center.0).hypot(row as f32 + 0.5 - center.1) - radius;
            let coverage = shadow_coverage(distance, deviation);
            if coverage > 0.002 {
                blend_pixel(
                    data,
                    (row * width + column) as usize,
                    color,
                    coverage * opacity,
                );
            }
        }
    }
}

fn draw_dot(pixmap: &mut Pixmap, center: (f32, f32), dot_size: f32, color: Rgba, opacity: f32) {
    draw_soft_circle(
        pixmap,
        center,
        dot_size / 2.0,
        dot_size / 2.0,
        color,
        opacity,
    );
    draw_soft_circle(pixmap, center, dot_size / 2.0, 0.0, color, opacity);
}

struct SparklePlacement {
    x: f32,
    y: f32,
    width: f32,
    duration_ms: f64,
    delay_ms: f64,
}

fn draw_sparkle(
    pixmap: &mut Pixmap,
    placement: &SparklePlacement,
    color: Rgba,
    twinkles: bool,
    frame: FrameTime,
    clip: Option<&Mask>,
    scale: f32,
) {
    let (opacity, sparkle_scale, rotation) = if twinkles && frame.animate {
        let progress = cycle_progress(frame.time_ms, placement.duration_ms, placement.delay_ms);
        let frame = twinkle(progress);
        (frame.opacity, frame.scale, frame.rotation_degrees)
    } else {
        (1.0, 1.0, 0.0)
    };
    if opacity <= 0.01 || placement.width <= 0.0 {
        return;
    }
    let mut builder = PathBuilder::new();
    for (index, (fraction_x, fraction_y)) in SPARKLE_SHAPE.iter().enumerate() {
        let point_x = (fraction_x - 0.5) * placement.width;
        let point_y = (fraction_y - 0.5) * placement.width;
        if index == 0 {
            builder.move_to(point_x, point_y);
        } else {
            builder.line_to(point_x, point_y);
        }
    }
    builder.close();
    let Some(path) = builder.finish() else {
        return;
    };
    let transform = Transform::from_translate(placement.x, placement.y)
        .pre_rotate(rotation)
        .pre_scale(sparkle_scale, sparkle_scale);
    draw_drop_shadow(
        pixmap,
        &path,
        ShadowPlacement {
            center_x: placement.x,
            center_y: placement.y,
            extent: placement.width * sparkle_scale,
            rotation,
            scale: sparkle_scale,
        },
        to_color(color, opacity),
        SPARKLE_GLOW_DEVIATION * scale,
        clip,
    );
    let mut paint = Paint::default();
    paint.set_color(to_color(color, opacity));
    paint.anti_alias = true;
    pixmap.fill_path(&path, &paint, FillRule::Winding, transform, clip);
}

struct ShadowPlacement {
    center_x: f32,
    center_y: f32,
    extent: f32,
    rotation: f32,
    scale: f32,
}

fn gaussian_kernel(deviation: f32) -> Vec<f32> {
    let radius = (deviation * 3.0).ceil().max(1.0) as i32;
    let weights: Vec<f32> = (-radius..=radius)
        .map(|offset| (-(offset * offset) as f32 / (2.0 * deviation * deviation)).exp())
        .collect();
    let total: f32 = weights.iter().sum();
    weights.iter().map(|weight| weight / total).collect()
}

fn blur_alpha(alpha: &mut [f32], width: usize, height: usize, deviation: f32) {
    let kernel = gaussian_kernel(deviation);
    let radius = (kernel.len() / 2) as isize;
    let mut scratch = vec![0.0; alpha.len()];
    for row in 0..height {
        for column in 0..width {
            let mut sum = 0.0;
            for (tap, weight) in kernel.iter().enumerate() {
                let source = column as isize + tap as isize - radius;
                if source >= 0 && (source as usize) < width {
                    sum += alpha[row * width + source as usize] * weight;
                }
            }
            scratch[row * width + column] = sum;
        }
    }
    for row in 0..height {
        for column in 0..width {
            let mut sum = 0.0;
            for (tap, weight) in kernel.iter().enumerate() {
                let source = row as isize + tap as isize - radius;
                if source >= 0 && (source as usize) < height {
                    sum += scratch[source as usize * width + column] * weight;
                }
            }
            alpha[row * width + column] = sum;
        }
    }
}

fn draw_drop_shadow(
    pixmap: &mut Pixmap,
    path: &Path,
    placement: ShadowPlacement,
    color: Color,
    deviation: f32,
    clip: Option<&Mask>,
) {
    if deviation <= 0.0 || color.alpha() <= 0.0 {
        return;
    }
    let padding = (deviation * 3.0).ceil() + 1.0;
    let half = placement.extent / 2.0 + padding;
    let left = (placement.center_x - half).floor();
    let top = (placement.center_y - half).floor();
    let side = (half * 2.0).ceil() as u32 + 1;
    let Some(mut shape) = Pixmap::new(side, side) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(Color::WHITE);
    paint.anti_alias = true;
    shape.fill_path(
        path,
        &paint,
        FillRule::Winding,
        Transform::from_translate(placement.center_x - left, placement.center_y - top)
            .pre_rotate(placement.rotation)
            .pre_scale(placement.scale, placement.scale),
        None,
    );
    let size = side as usize;
    let mut alpha: Vec<f32> = shape
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| f32::from(pixel[3]) / 255.0)
        .collect();
    blur_alpha(&mut alpha, size, size, deviation);
    let premultiplied = color.premultiply();
    let channels = [
        premultiplied.red(),
        premultiplied.green(),
        premultiplied.blue(),
        premultiplied.alpha(),
    ];
    for (pixel, coverage) in shape
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(alpha)
    {
        for (channel, value) in pixel.iter_mut().zip(channels) {
            *channel = (value * coverage * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    pixmap.draw_pixmap(
        left as i32,
        top as i32,
        shape.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        clip,
    );
}

fn css_gradient_points(
    angle_degrees: f32,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
) -> (Point, Point) {
    let radians = angle_degrees.to_radians();
    let (direction_x, direction_y) = (radians.sin(), -radians.cos());
    let length = (width * radians.sin()).abs() + (height * radians.cos()).abs();
    let (center_x, center_y) = (left + width / 2.0, top + height / 2.0);
    (
        Point::from_xy(
            center_x - direction_x * length / 2.0,
            center_y - direction_y * length / 2.0,
        ),
        Point::from_xy(
            center_x + direction_x * length / 2.0,
            center_y + direction_y * length / 2.0,
        ),
    )
}

fn gradient_stops(stops: &[Rgba], opacity: f32, repeat_first: bool) -> Vec<GradientStop> {
    let mut colors: Vec<Rgba> = stops.to_vec();
    if repeat_first && let Some(first) = stops.first() {
        colors.push(*first);
    }
    let last_index = colors.len().saturating_sub(1).max(1) as f32;
    colors
        .iter()
        .enumerate()
        .map(|(index, color)| {
            GradientStop::new(index as f32 / last_index, to_color(*color, opacity))
        })
        .collect()
}

fn draw_fill(
    pixmap: &mut Pixmap,
    layer: &CosmeticFillLayer,
    area: Rect,
    frame: FrameTime,
    colors: ColorResolver,
    clip: Option<&Mask>,
) {
    let stops: Vec<Rgba> = layer
        .stops
        .iter()
        .map(|stop| resolve(colors, stop))
        .collect();
    let opacity = animation_opacity(layer.animation.as_ref(), frame);
    let angle = layer.angle.unwrap_or(90.0);
    let (left, top, width, height) = (area.x(), area.y(), area.width(), area.height());
    let animation = layer.animation.filter(|_| frame.animate && stops.len() > 1);
    let shader = match (stops.as_slice(), animation.map(|animation| animation.kind)) {
        ([], _) => return,
        ([only], _) => Shader::SolidColor(to_color(*only, opacity)),
        (_, Some(CosmeticAnimationType::Flow)) => {
            let duration = animation.map_or(1.0, |animation| f64::from(animation.duration_ms));
            let progress = cycle_progress(frame.time_ms, duration, 0.0);
            let inner_width = width * 3.0;
            let tile = inner_width * 0.333_334;
            let inner_left = left - width;
            let start_x = inner_left + progress * 0.5 * (inner_width - tile);
            let center = (left + width / 2.0, top + height / 2.0);
            let Some(shader) = LinearGradient::new(
                Point::from_xy(start_x, center.1),
                Point::from_xy(start_x + tile, center.1),
                gradient_stops(&stops, opacity, true),
                SpreadMode::Repeat,
                Transform::from_rotate_at(angle - 90.0, center.0, center.1),
            ) else {
                return;
            };
            shader
        }
        (_, Some(CosmeticAnimationType::Shift)) => {
            let duration = animation.map_or(1.0, |animation| f64::from(animation.duration_ms));
            let position = shift_position(cycle_progress(frame.time_ms, duration, 0.0));
            let (start, end) = css_gradient_points(
                angle,
                left - position * 2.0 * width,
                top - height,
                width * 3.0,
                height * 3.0,
            );
            let Some(shader) = LinearGradient::new(
                start,
                end,
                gradient_stops(&stops, opacity, false),
                SpreadMode::Pad,
                Transform::identity(),
            ) else {
                return;
            };
            shader
        }
        _ => {
            let (start, end) = css_gradient_points(angle, left, top, width, height);
            let Some(shader) = LinearGradient::new(
                start,
                end,
                gradient_stops(&stops, opacity, false),
                SpreadMode::Pad,
                Transform::identity(),
            ) else {
                return;
            };
            shader
        }
    };
    let paint = Paint {
        shader,
        anti_alias: false,
        ..Paint::default()
    };
    pixmap.fill_rect(area, &paint, Transform::identity(), clip);
}

fn draw_shimmer(
    pixmap: &mut Pixmap,
    layer: &CosmeticShimmerLayer,
    area: Rect,
    frame: FrameTime,
    colors: ColorResolver,
    clip: Option<&Mask>,
) {
    if !frame.animate {
        return;
    }
    let color = resolve(colors, &layer.color);
    let offset = shimmer_offset(cycle_progress(
        frame.time_ms,
        f64::from(layer.duration_ms),
        0.0,
    ));
    let band_width = layer.width * area.width();
    let band_height = area.height() * 3.0;
    let center_x = area.x() + area.width() / 2.0 + offset * area.width();
    let center_y = area.y() + area.height() / 2.0;
    let Some(band) = Rect::from_xywh(
        center_x - band_width / 2.0,
        center_y - band_height / 2.0,
        band_width,
        band_height,
    ) else {
        return;
    };
    let transform = Transform::from_rotate_at(layer.angle.unwrap_or(20.0), center_x, center_y);
    let Some(shader) = LinearGradient::new(
        Point::from_xy(band.left(), center_y),
        Point::from_xy(band.right(), center_y),
        vec![
            GradientStop::new(0.0, to_color(color, 0.0)),
            GradientStop::new(0.5, to_color(color, 0.7)),
            GradientStop::new(1.0, to_color(color, 0.0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) else {
        return;
    };
    let paint = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    let area_mask;
    let clip = match clip {
        Some(clip) => clip,
        None => {
            let Some(path) = PathBuilder::from_rect(area).into() else {
                return;
            };
            let Some(mask) = mask_for(&path, FillRule::Winding, pixmap.width(), pixmap.height())
            else {
                return;
            };
            area_mask = mask;
            &area_mask
        }
    };
    pixmap.fill_rect(band, &paint, transform, Some(clip));
}

fn finish(pixmap: Pixmap, animating: bool) -> RasterImage {
    let (width, height) = (pixmap.width(), pixmap.height());
    let mut bgra = pixmap.take();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha == 0 {
            continue;
        }
        let unpremultiply = |channel: u8| {
            ((u32::from(channel) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8
        };
        let (red, green, blue) = (
            unpremultiply(pixel[0]),
            unpremultiply(pixel[1]),
            unpremultiply(pixel[2]),
        );
        pixel[0] = blue;
        pixel[1] = green;
        pixel[2] = red;
    }
    RasterImage {
        width,
        height,
        bgra,
        animating,
    }
}

pub fn shows_decoration_art(size: f32) -> bool {
    size >= MIN_DECORATION_ART_AVATAR_SIZE
}

fn decoration_image_scale() -> f32 {
    CosmeticKind::Decoration.image_size().width as f32 / COSMETIC_DECORATION_AVATAR_AREA
}

fn decoration_orbit_dot(layer: &CosmeticOrbitLayer, size: f32) -> f32 {
    (layer.size * size).max(2.0)
}

pub fn decoration_padding(spec: &CosmeticSpec, size: f32) -> f32 {
    spec.layers
        .iter()
        .map(|layer| match layer {
            CosmeticLayer::Ring(ring) => ring.offset.unwrap_or(0.0) * size,
            CosmeticLayer::Image(_) | CosmeticLayer::Sparkles(_) if shows_decoration_art(size) => {
                (decoration_image_scale() - 1.0) / 2.0 * size
            }
            CosmeticLayer::Orbit(orbit) => {
                orbit.offset.unwrap_or(0.0) * size + decoration_orbit_dot(orbit, size) / 2.0
            }
            _ => 0.0,
        })
        .fold(0.0, f32::max)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationPass {
    Glow,
    Rings,
}

pub struct DecorationRaster<'spec> {
    pub spec: &'spec CosmeticSpec,
    pub layers: Range<usize>,
    pub size: f32,
    pub corner: Corner,
    pub scale: f32,
    pub pass: DecorationPass,
}

pub fn decoration_glow_padding(spec: &CosmeticSpec, size: f32) -> f32 {
    spec.layers
        .iter()
        .filter_map(|layer| match layer {
            CosmeticLayer::Glow(glow) => Some(glow.blur * size * 1.4 * 1.5),
            _ => None,
        })
        .fold(0.0, f32::max)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayerSegment {
    Drawn(Range<usize>),
    Image(usize),
}

pub fn layer_segments(spec: &CosmeticSpec) -> Vec<LayerSegment> {
    let mut segments = Vec::new();
    let mut start = 0;
    for (index, layer) in spec.layers.iter().enumerate() {
        if matches!(layer, CosmeticLayer::Image(_)) {
            if start < index {
                segments.push(LayerSegment::Drawn(start..index));
            }
            segments.push(LayerSegment::Image(index));
            start = index + 1;
        }
    }
    if start < spec.layers.len() {
        segments.push(LayerSegment::Drawn(start..spec.layers.len()));
    }
    segments
}

fn layer_slice(spec: &CosmeticSpec, layers: Range<usize>) -> &[CosmeticLayer] {
    let end = layers.end.min(spec.layers.len());
    spec.layers
        .get(layers.start.min(end)..end)
        .unwrap_or_default()
}

pub fn decoration_has_pass(spec: &CosmeticSpec, pass: DecorationPass) -> bool {
    spec.layers.iter().any(|layer| match pass {
        DecorationPass::Glow => matches!(layer, CosmeticLayer::Glow(_)),
        DecorationPass::Rings => matches!(
            layer,
            CosmeticLayer::Ring(_) | CosmeticLayer::Sparkles(_) | CosmeticLayer::Orbit(_)
        ),
    })
}

pub fn render_decoration(
    raster: DecorationRaster,
    frame: FrameTime,
    colors: ColorResolver,
    cache: &mut RasterCache,
) -> Option<RasterImage> {
    let DecorationRaster {
        spec,
        layers,
        size,
        corner,
        scale,
        pass,
    } = raster;
    let padding = match pass {
        DecorationPass::Glow => decoration_glow_padding(spec, size),
        DecorationPass::Rings => decoration_padding(spec, size),
    };
    let device_size = size * scale;
    let device_padding = padding * scale;
    let canvas = (device_size + device_padding * 2.0).ceil().max(1.0) as u32;
    let mut pixmap = Pixmap::new(canvas, canvas)?;
    let corner = match corner {
        Corner::Circle => Corner::Circle,
        Corner::Pixels(radius) => Corner::Pixels(radius * scale),
    };
    let avatar = RoundedBox {
        x: device_padding,
        y: device_padding,
        width: device_size,
        height: device_size,
        corner,
    };
    let mut animating = false;
    for layer in layer_slice(spec, layers) {
        let draws = match (pass, layer) {
            (DecorationPass::Glow, CosmeticLayer::Glow(glow)) => {
                let blur = glow.blur * device_size;
                draw_glow(
                    &mut pixmap,
                    GlowDraw {
                        layer: glow,
                        shape: avatar,
                        blur,
                        spread: blur * 0.4,
                    },
                    frame,
                    colors,
                    cache,
                );
                true
            }
            (DecorationPass::Rings, CosmeticLayer::Ring(ring)) => {
                let outer = avatar.expand(ring.offset.unwrap_or(0.0) * device_size, false);
                draw_ring(
                    &mut pixmap,
                    RingDraw {
                        layer: ring,
                        outer,
                        thickness: (ring.thickness * device_size).max(scale),
                    },
                    frame,
                    colors,
                );
                true
            }
            (DecorationPass::Rings, CosmeticLayer::Sparkles(sparkles))
                if shows_decoration_art(size) =>
            {
                draw_decoration_sparkles(&mut pixmap, sparkles, avatar, frame, colors, scale);
                true
            }
            (DecorationPass::Rings, CosmeticLayer::Orbit(orbit)) => {
                draw_decoration_orbit(&mut pixmap, orbit, avatar, frame, colors);
                true
            }
            _ => false,
        };
        animating |= draws && frame.animate && layer_animates(layer);
    }
    Some(finish(pixmap, animating))
}

fn draw_decoration_sparkles(
    pixmap: &mut Pixmap,
    layer: &CosmeticSparklesLayer,
    avatar: RoundedBox,
    frame: FrameTime,
    colors: ColorResolver,
    scale: f32,
) {
    let size = avatar.width;
    let (center_x, center_y) = avatar.center();
    let color = resolve(colors, &layer.color);
    let twinkles = layer
        .animation
        .is_some_and(|animation| animation.kind == CosmeticAnimationType::Twinkle);
    let mut random = SeededRandom::new(layer.seed.unwrap_or(1));
    for _ in 0..layer.count {
        let angle = random.next_value() * TAU;
        let distance = (0.53 + random.next_value() * 0.07) * size;
        let sparkle_scale = 0.6 + random.next_value() * 0.6;
        let timing = sparkle_timing(
            layer.animation.map(|animation| animation.duration_ms),
            &mut random,
        );
        draw_sparkle(
            pixmap,
            &SparklePlacement {
                x: center_x + angle.cos() * distance,
                y: center_y + angle.sin() * distance,
                width: layer.size * size * DECORATION_SPARKLE_SCALE * sparkle_scale,
                duration_ms: timing.duration_ms,
                delay_ms: timing.delay_ms,
            },
            color,
            twinkles,
            frame,
            None,
            scale,
        );
    }
}

fn draw_decoration_orbit(
    pixmap: &mut Pixmap,
    layer: &CosmeticOrbitLayer,
    avatar: RoundedBox,
    frame: FrameTime,
    colors: ColorResolver,
) {
    let size = avatar.width;
    let (center_x, center_y) = avatar.center();
    let orbit_radius = (0.5 + layer.offset.unwrap_or(0.0)) * size;
    let dot_size = decoration_orbit_dot(layer, size);
    let color = resolve(colors, &layer.color);
    let rotation = match layer.animation {
        Some(animation) if frame.animate && animation.kind == CosmeticAnimationType::Rotate => {
            cycle_progress(frame.time_ms, f64::from(animation.duration_ms), 0.0) * TAU
        }
        _ => 0.0,
    };
    let opacity = animation_opacity(layer.animation.as_ref(), frame);
    for index in 0..layer.count {
        let angle = index as f32 / layer.count as f32 * TAU + rotation;
        draw_dot(
            pixmap,
            (
                center_x + angle.cos() * orbit_radius,
                center_y + angle.sin() * orbit_radius,
            ),
            dot_size,
            color,
            opacity,
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    Nameplate,
    ProfileEffect,
}

pub struct BoxRaster<'spec> {
    pub spec: &'spec CosmeticSpec,
    pub layers: Range<usize>,
    pub kind: BoxKind,
    pub radius: f32,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

pub fn render_box(
    raster: BoxRaster,
    frame: FrameTime,
    colors: ColorResolver,
    cache: &mut RasterCache,
) -> Option<RasterImage> {
    let BoxRaster {
        spec,
        layers,
        kind,
        radius,
        width,
        height,
        scale,
    } = raster;
    let device_width = (width * scale).ceil().max(1.0);
    let device_height = (height * scale).ceil().max(1.0);
    let mut pixmap = Pixmap::new(device_width as u32, device_height as u32)?;
    let area = Rect::from_xywh(0.0, 0.0, device_width, device_height)?;
    let mut animating = false;
    for layer in layer_slice(spec, layers) {
        let draws = match layer {
            CosmeticLayer::Fill(fill) => {
                match kind {
                    BoxKind::Nameplate => draw_fill(&mut pixmap, fill, area, frame, colors, None),
                    BoxKind::ProfileEffect => {
                        draw_profile_effect_wash(&mut pixmap, fill, area, frame, colors, cache)
                    }
                }
                true
            }
            CosmeticLayer::Sparkles(sparkles) => {
                draw_box_sparkles(&mut pixmap, sparkles, area, frame, colors, scale);
                true
            }
            CosmeticLayer::Shimmer(shimmer) => {
                draw_shimmer(&mut pixmap, shimmer, area, frame, colors, None);
                true
            }
            _ => false,
        };
        animating |= draws && frame.animate && layer_animates(layer);
    }
    clip_to_rounded_box(&mut pixmap, radius * scale);
    Some(finish(pixmap, animating))
}

fn clip_to_rounded_box(pixmap: &mut Pixmap, radius: f32) {
    if radius <= 0.0 {
        return;
    }
    let shape = RoundedBox {
        x: 0.0,
        y: 0.0,
        width: pixmap.width() as f32,
        height: pixmap.height() as f32,
        corner: Corner::Pixels(radius),
    };
    let mut builder = PathBuilder::new();
    shape.push_to(&mut builder);
    if let Some(path) = builder.finish()
        && let Some(mask) = mask_for(&path, FillRule::Winding, pixmap.width(), pixmap.height())
    {
        pixmap.apply_mask(&mask);
    }
}

pub fn render_nameplate_fade(
    width: f32,
    height: f32,
    scale: f32,
    radius: f32,
    dark: bool,
) -> Option<RasterImage> {
    let device_width = (width * scale).ceil().max(1.0);
    let device_height = (height * scale).ceil().max(1.0);
    let mut pixmap = Pixmap::new(device_width as u32, device_height as u32)?;
    let area = Rect::from_xywh(0.0, 0.0, device_width, device_height)?;
    let (shade, alphas) = if dark {
        (0, [0.55, 0.25, 0.0])
    } else {
        (255, [0.65, 0.3, 0.0])
    };
    let stop = |position: f32, alpha: f32| {
        GradientStop::new(
            position,
            Color::from_rgba8(shade, shade, shade, (alpha * 255.0) as u8),
        )
    };
    let shader = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(device_width, 0.0),
        vec![
            stop(0.0, alphas[0]),
            stop(0.55, alphas[1]),
            stop(1.0, alphas[2]),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    pixmap.fill_rect(
        area,
        &Paint {
            shader,
            ..Paint::default()
        },
        Transform::identity(),
        None,
    );
    clip_to_rounded_box(&mut pixmap, radius * scale);
    Some(finish(pixmap, false))
}

fn draw_profile_effect_wash(
    pixmap: &mut Pixmap,
    layer: &CosmeticFillLayer,
    area: Rect,
    frame: FrameTime,
    colors: ColorResolver,
    cache: &mut RasterCache,
) {
    let wash_height = (area.height() * PROFILE_EFFECT_WASH_HEIGHT).ceil().max(1.0);
    let wash_width = area.width();
    let Some(mut wash) = Pixmap::new(wash_width as u32, wash_height as u32) else {
        return;
    };
    let Some(wash_area) = Rect::from_xywh(0.0, 0.0, wash_width, wash_height) else {
        return;
    };
    draw_fill(&mut wash, layer, wash_area, frame, colors, None);
    let key = signature(("wash", wash.width(), wash.height()));
    if !cache.wash_masks.contains_key(&key)
        && let Some(mut fade) = Pixmap::new(wash.width(), wash.height())
        && let Some(shader) = LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(0.0, wash_height),
            vec![
                GradientStop::new(0.0, Color::BLACK),
                GradientStop::new(1.0, Color::TRANSPARENT),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
    {
        fade.fill_rect(
            wash_area,
            &Paint {
                shader,
                ..Paint::default()
            },
            Transform::identity(),
            None,
        );
        cache
            .wash_masks
            .insert(key, Mask::from_pixmap(fade.as_ref(), MaskType::Alpha));
    }
    if let Some(mask) = cache.wash_masks.get(&key) {
        wash.apply_mask(mask);
    }
    pixmap.draw_pixmap(
        0,
        0,
        wash.as_ref(),
        &PixmapPaint {
            opacity: PROFILE_EFFECT_WASH_OPACITY,
            ..PixmapPaint::default()
        },
        Transform::identity(),
        None,
    );
}

fn draw_box_sparkles(
    pixmap: &mut Pixmap,
    layer: &CosmeticSparklesLayer,
    area: Rect,
    frame: FrameTime,
    colors: ColorResolver,
    scale: f32,
) {
    let color = resolve(colors, &layer.color);
    let twinkles = layer
        .animation
        .is_some_and(|animation| animation.kind == CosmeticAnimationType::Twinkle);
    let mut random = SeededRandom::new(layer.seed.unwrap_or(1));
    for _ in 0..layer.count {
        let x = area.x() + (0.03 + random.next_value() * 0.94) * area.width();
        let y = area.y() + (0.1 + random.next_value() * 0.8) * area.height();
        let sparkle_scale = 0.6 + random.next_value() * 0.6;
        let timing = sparkle_timing(
            layer.animation.map(|animation| animation.duration_ms),
            &mut random,
        );
        draw_sparkle(
            pixmap,
            &SparklePlacement {
                x,
                y,
                width: layer.size * BOX_SPARKLE_WIDTH_SCALE * sparkle_scale * area.width(),
                duration_ms: timing.duration_ms,
                delay_ms: timing.delay_ms,
            },
            color,
            twinkles,
            frame,
            None,
            scale,
        );
    }
}

fn outward_offset(offset: Option<f32>, unit: f32) -> f32 {
    offset.unwrap_or(0.0).max(0.0) * unit
}

fn frame_ring_thickness(layer: &CosmeticRingLayer, unit: f32) -> f32 {
    (layer.thickness * unit).max(1.0)
}

fn frame_orbit_dot(layer: &CosmeticOrbitLayer, unit: f32) -> f32 {
    (layer.size * unit).max(2.0)
}

fn frame_orbit_outset(layer: &CosmeticOrbitLayer, unit: f32) -> f32 {
    outward_offset(layer.offset, unit) + frame_orbit_dot(layer, unit) / 2.0
}

fn frame_image_outset(unit: f32) -> f32 {
    COSMETIC_FRAME_IMAGE_OUTSET * COSMETIC_FRAME_IMAGE_SCALE * (unit / COSMETIC_FRAME_UNIT)
}

fn frame_layer_reach(layer: &CosmeticLayer, unit: f32) -> f32 {
    match layer {
        CosmeticLayer::Ring(ring) => {
            outward_offset(ring.offset, unit) + frame_ring_thickness(ring, unit)
        }
        CosmeticLayer::Glow(glow) => glow.blur * unit * (1.0 + FRAME_GLOW_SPREAD),
        CosmeticLayer::Orbit(orbit) => {
            frame_orbit_outset(orbit, unit) + frame_orbit_dot(orbit, unit) / 2.0
        }
        CosmeticLayer::Sparkles(sparkles) => {
            sparkles.size * unit * FRAME_SPARKLE_SCALE * FRAME_SPARKLE_MAX_GROWTH
                + sparkles.size * unit * FRAME_SPARKLE_JITTER
        }
        CosmeticLayer::Image(_) => frame_image_outset(unit),
        _ => 0.0,
    }
}

pub fn frame_reach(spec: &CosmeticSpec, unit: f32) -> f32 {
    spec.layers
        .iter()
        .map(|layer| frame_layer_reach(layer, unit))
        .fold(0.0, f32::max)
        .ceil()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramePass {
    Glow,
    Front,
}

pub struct FrameRaster<'spec> {
    pub spec: &'spec CosmeticSpec,
    pub card_width: f32,
    pub card_height: f32,
    pub unit: f32,
    pub scale: f32,
    pub pass: FramePass,
}

pub fn render_frame(
    raster: FrameRaster,
    frame: FrameTime,
    colors: ColorResolver,
    images: &[FrameImage<'_>],
    cache: &mut RasterCache,
) -> Option<RasterImage> {
    let FrameRaster {
        spec,
        card_width,
        card_height,
        unit,
        scale,
        pass,
    } = raster;
    let reach = frame_reach(spec, unit);
    let device_unit = unit * scale;
    let device_reach = reach * scale;
    let canvas_width = ((card_width + reach * 2.0) * scale).ceil().max(1.0) as u32;
    let canvas_height = ((card_height + reach * 2.0) * scale).ceil().max(1.0) as u32;
    let mut pixmap = Pixmap::new(canvas_width, canvas_height)?;
    let card_radius = spec.frame_card_radius() * (unit / COSMETIC_FRAME_UNIT) * scale;
    let card = RoundedBox {
        x: device_reach,
        y: device_reach,
        width: card_width * scale,
        height: card_height * scale,
        corner: Corner::Pixels(card_radius),
    };
    let shimmer_band = spec
        .layers
        .iter()
        .filter(|layer| !matches!(layer, CosmeticLayer::Shimmer(_) | CosmeticLayer::Glow(_)))
        .map(|layer| frame_layer_reach(layer, device_unit))
        .fold(FRAME_SHIMMER_MIN_BAND * device_unit, f32::max);
    let mut animating = false;
    for layer in &spec.layers {
        let draws = match (pass, layer) {
            (FramePass::Glow, CosmeticLayer::Glow(glow)) => {
                let blur = glow.blur * device_unit;
                draw_glow(
                    &mut pixmap,
                    GlowDraw {
                        layer: glow,
                        shape: card,
                        blur,
                        spread: blur * FRAME_GLOW_SPREAD,
                    },
                    frame,
                    colors,
                    cache,
                );
                true
            }
            (FramePass::Front, CosmeticLayer::Ring(ring)) => {
                let thickness = frame_ring_thickness(ring, device_unit);
                let outset = outward_offset(ring.offset, device_unit) + thickness;
                draw_ring(
                    &mut pixmap,
                    RingDraw {
                        layer: ring,
                        outer: card.expand(outset, true),
                        thickness,
                    },
                    frame,
                    colors,
                );
                true
            }
            (FramePass::Front, CosmeticLayer::Orbit(orbit)) => {
                draw_frame_orbit(&mut pixmap, orbit, card, device_unit, frame, colors);
                true
            }
            (FramePass::Front, CosmeticLayer::Sparkles(sparkles)) => {
                draw_frame_sparkles(
                    &mut pixmap,
                    sparkles,
                    card,
                    device_unit,
                    frame,
                    colors,
                    scale,
                );
                true
            }
            (FramePass::Front, CosmeticLayer::Shimmer(shimmer)) => {
                let outer = card.expand(shimmer_band, true);
                if let Some(path) = band_path(&outer, &card)
                    && let Some(mask) =
                        mask_for(&path, FillRule::EvenOdd, canvas_width, canvas_height)
                    && let Some(area) = Rect::from_xywh(outer.x, outer.y, outer.width, outer.height)
                {
                    draw_shimmer(&mut pixmap, shimmer, area, frame, colors, Some(&mask));
                }
                true
            }
            (FramePass::Front, CosmeticLayer::Image(image)) => {
                if let Some(FrameImage {
                    source, source_key, ..
                }) = images
                    .iter()
                    .find(|frame_image| frame_image.asset_id == image.asset_id)
                {
                    let outset = frame_image_outset(device_unit);
                    let border = COSMETIC_FRAME_IMAGE_SLICE
                        * COSMETIC_FRAME_IMAGE_SCALE
                        * (device_unit / COSMETIC_FRAME_UNIT);
                    draw_nine_slice(
                        &mut pixmap,
                        source,
                        *source_key,
                        card.expand(outset, false),
                        border,
                        cache,
                    );
                }
                false
            }
            _ => false,
        };
        animating |= draws && frame.animate && layer_animates(layer);
    }
    Some(finish(pixmap, animating))
}

fn draw_frame_orbit(
    pixmap: &mut Pixmap,
    layer: &CosmeticOrbitLayer,
    card: RoundedBox,
    unit: f32,
    frame: FrameTime,
    colors: ColorResolver,
) {
    let path_box = card.expand(frame_orbit_outset(layer, unit), true);
    let dot_size = frame_orbit_dot(layer, unit);
    let color = resolve(colors, &layer.color);
    let travel = match layer.animation {
        Some(animation) if frame.animate && animation.kind == CosmeticAnimationType::Rotate => {
            cycle_progress(frame.time_ms, f64::from(animation.duration_ms), 0.0)
        }
        _ => 0.0,
    };
    let opacity = animation_opacity(layer.animation.as_ref(), frame);
    for index in 0..layer.count {
        let fraction = index as f32 / layer.count as f32 + travel;
        draw_dot(
            pixmap,
            path_box.perimeter_point(fraction),
            dot_size,
            color,
            opacity,
        );
    }
}

fn draw_frame_sparkles(
    pixmap: &mut Pixmap,
    layer: &CosmeticSparklesLayer,
    card: RoundedBox,
    unit: f32,
    frame: FrameTime,
    colors: ColorResolver,
    scale: f32,
) {
    let color = resolve(colors, &layer.color);
    let twinkles = layer
        .animation
        .is_some_and(|animation| animation.kind == CosmeticAnimationType::Twinkle);
    let jitter = layer.size * unit * FRAME_SPARKLE_JITTER;
    let mut random = SeededRandom::new(layer.seed.unwrap_or(1));
    for _ in 0..layer.count {
        let side = (random.next_value() * 4.0) as u32;
        let along = random.next_value();
        let sparkle_scale = 0.6 + random.next_value() * 0.6;
        let width = layer.size * unit * FRAME_SPARKLE_SCALE * sparkle_scale;
        let shift = width / 2.0 + random.next_value() * jitter;
        let timing = sparkle_timing(
            layer.animation.map(|animation| animation.duration_ms),
            &mut random,
        );
        let (x, y) = match side {
            0 => (card.x + along * card.width, card.y - shift),
            1 => (card.x + card.width + shift, card.y + along * card.height),
            2 => (card.x + along * card.width, card.y + card.height + shift),
            _ => (card.x - shift, card.y + along * card.height),
        };
        draw_sparkle(
            pixmap,
            &SparklePlacement {
                x,
                y,
                width,
                duration_ms: timing.duration_ms,
                delay_ms: timing.delay_ms,
            },
            color,
            twinkles,
            frame,
            None,
            scale,
        );
    }
}

fn source_pixmap(
    source: &SourceImage,
    left: u32,
    top: u32,
    width: u32,
    height: u32,
) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(width.max(1), height.max(1))?;
    let data = pixmap.data_mut();
    for row in 0..height {
        for column in 0..width {
            let source_index = (((top + row) * source.width + left + column) * 4) as usize;
            let Some(pixel) = source.bgra.get(source_index..source_index + 4) else {
                continue;
            };
            let alpha = u32::from(pixel[3]);
            let premultiply = |channel: u8| ((u32::from(channel) * alpha + 127) / 255) as u8;
            let target = ((row * width + column) * 4) as usize;
            data[target] = premultiply(pixel[2]);
            data[target + 1] = premultiply(pixel[1]);
            data[target + 2] = premultiply(pixel[0]);
            data[target + 3] = pixel[3];
        }
    }
    Some(pixmap)
}

fn draw_nine_slice(
    pixmap: &mut Pixmap,
    source: &SourceImage,
    source_key: u64,
    destination: RoundedBox,
    border: f32,
    cache: &mut RasterCache,
) {
    let slice = (COSMETIC_FRAME_IMAGE_SLICE as u32)
        .min(source.width / 2)
        .min(source.height / 2);
    if slice == 0 || border <= 0.0 {
        return;
    }
    let middle_width = source.width - slice * 2;
    let middle_height = source.height - slice * 2;
    let regions = [
        (0, 0, slice, slice),
        (slice, 0, middle_width, slice),
        (source.width - slice, 0, slice, slice),
        (0, slice, slice, middle_height),
        (source.width - slice, slice, slice, middle_height),
        (0, source.height - slice, slice, slice),
        (slice, source.height - slice, middle_width, slice),
        (source.width - slice, source.height - slice, slice, slice),
    ];
    let key = signature(("slices", source_key, source.width, source.height));
    let pieces = cache.slices.entry(key).or_insert_with(|| {
        regions
            .iter()
            .map(|(left, top, width, height)| source_pixmap(source, *left, *top, *width, *height))
            .collect()
    });
    let (left, top) = (destination.x, destination.y);
    let (right, bottom) = (left + destination.width, top + destination.height);
    let inner_width = (destination.width - border * 2.0).max(0.0);
    let inner_height = (destination.height - border * 2.0).max(0.0);
    let corner_scale = border / slice as f32;
    let round_scale = |length: f32, tile: f32| {
        if length <= 0.0 || tile <= 0.0 {
            return corner_scale;
        }
        let tiles = (length / (tile * corner_scale)).round().max(1.0);
        length / tiles / tile
    };
    let horizontal_scale = round_scale(inner_width, middle_width as f32);
    let vertical_scale = round_scale(inner_height, middle_height as f32);
    let placements = [
        (left, top, border, border, corner_scale, corner_scale),
        (
            left + border,
            top,
            inner_width,
            border,
            horizontal_scale,
            corner_scale,
        ),
        (
            right - border,
            top,
            border,
            border,
            corner_scale,
            corner_scale,
        ),
        (
            left,
            top + border,
            border,
            inner_height,
            corner_scale,
            vertical_scale,
        ),
        (
            right - border,
            top + border,
            border,
            inner_height,
            corner_scale,
            vertical_scale,
        ),
        (
            left,
            bottom - border,
            border,
            border,
            corner_scale,
            corner_scale,
        ),
        (
            left + border,
            bottom - border,
            inner_width,
            border,
            horizontal_scale,
            corner_scale,
        ),
        (
            right - border,
            bottom - border,
            border,
            border,
            corner_scale,
            corner_scale,
        ),
    ];
    for (piece, (x, y, width, height, scale_x, scale_y)) in pieces.iter().zip(placements) {
        let (Some(piece), Some(area)) = (piece, Rect::from_xywh(x, y, width, height)) else {
            continue;
        };
        let paint = Paint {
            shader: Pattern::new(
                piece.as_ref(),
                SpreadMode::Repeat,
                resvg::tiny_skia::FilterQuality::Bilinear,
                1.0,
                Transform::from_row(scale_x, 0.0, 0.0, scale_y, x, y),
            ),
            anti_alias: false,
            ..Paint::default()
        };
        pixmap.fill_rect(area, &paint, Transform::identity(), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(_value: &str) -> Option<Rgba> {
        Some([1.0, 1.0, 1.0, 1.0])
    }

    fn spec(json: &str) -> CosmeticSpec {
        serde_json::from_str(json).unwrap()
    }

    fn alpha_at(image: &RasterImage, x: u32, y: u32) -> u8 {
        image.bgra[((y * image.width + x) * 4 + 3) as usize]
    }

    const STILL: FrameTime = FrameTime {
        time_ms: 0.0,
        animate: false,
    };

    #[test]
    fn decoration_ring_draws_a_band_around_the_avatar() {
        let spec = spec(r##"{"layers":[{"type":"ring","stops":["#fff"],"thickness":0.1}]}"##);
        let image = render_decoration(
            DecorationRaster {
                spec: &spec,
                layers: 0..spec.layers.len(),
                size: 100.0,
                corner: Corner::Circle,
                scale: 1.0,
                pass: DecorationPass::Rings,
            },
            STILL,
            &white,
            &mut RasterCache::default(),
        )
        .unwrap();
        assert_eq!(image.width, 100);
        assert!(alpha_at(&image, 50, 4) > 200);
        assert_eq!(alpha_at(&image, 50, 50), 0);
        assert!(!image.animating);
    }

    #[test]
    fn frame_reach_and_canvas_cover_the_ring_outside_the_card() {
        let spec = spec(
            r##"{"layers":[{"type":"ring","stops":["#fff","#000"],"thickness":0.05,"offset":0.05,"animation":{"type":"rotate","durationMs":4000}}]}"##,
        );
        assert_eq!(frame_reach(&spec, 120.0), 12.0);
        let image = render_frame(
            FrameRaster {
                spec: &spec,
                card_width: 100.0,
                card_height: 60.0,
                unit: 120.0,
                scale: 1.0,
                pass: FramePass::Front,
            },
            FrameTime {
                time_ms: 1000.0,
                animate: true,
            },
            &white,
            &[],
            &mut RasterCache::default(),
        )
        .unwrap();
        assert_eq!((image.width, image.height), (124, 84));
        assert!(alpha_at(&image, 62, 2) > 200);
        assert_eq!(alpha_at(&image, 62, 20), 0);
        assert!(image.animating);
    }

    #[test]
    fn perimeter_walk_starts_on_the_top_edge_and_goes_clockwise() {
        let shape = RoundedBox {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
            corner: Corner::Pixels(0.0),
        };
        assert_eq!(shape.perimeter_point(0.0), (0.0, 0.0));
        let (x, y) = shape.perimeter_point(1.0 / 3.0);
        assert!(
            (x - 100.0).abs() < 1e-3 && (y - 0.0).abs() < 1e-3,
            "{x} {y}"
        );
    }

    #[test]
    fn drop_shadow_spreads_past_the_shape_like_css() {
        let mut pixmap = Pixmap::new(40, 40).unwrap();
        let path = PathBuilder::from_rect(Rect::from_xywh(-5.0, -5.0, 10.0, 10.0).unwrap());
        draw_drop_shadow(
            &mut pixmap,
            &path,
            ShadowPlacement {
                center_x: 20.0,
                center_y: 20.0,
                extent: 10.0,
                rotation: 0.0,
                scale: 1.0,
            },
            Color::WHITE,
            2.0,
            None,
        );
        let alpha = |x: u32, y: u32| pixmap.data()[((y * 40 + x) * 4 + 3) as usize];
        assert!(alpha(20, 20) > 200);
        assert!(alpha(27, 20) > 10);
        assert_eq!(alpha(36, 20), 0);
        assert!((gaussian_kernel(2.0).iter().sum::<f32>() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn image_layers_split_the_drawn_segments() {
        let spec = spec(
            r##"{"layers":[{"type":"ring","stops":["#fff"],"thickness":0.1},{"type":"image","assetId":"1"},{"type":"glow","color":"#fff","blur":0.1}]}"##,
        );
        assert_eq!(
            layer_segments(&spec),
            vec![
                LayerSegment::Drawn(0..1),
                LayerSegment::Image(1),
                LayerSegment::Drawn(2..3)
            ]
        );
    }

    #[test]
    fn nameplate_fill_covers_the_row() {
        let spec = spec(r##"{"layers":[{"type":"fill","stops":["#fff","#fff"]}]}"##);
        let image = render_box(
            BoxRaster {
                spec: &spec,
                layers: 0..spec.layers.len(),
                kind: BoxKind::Nameplate,
                radius: 0.0,
                width: 40.0,
                height: 10.0,
                scale: 2.0,
            },
            STILL,
            &white,
            &mut RasterCache::default(),
        )
        .unwrap();
        assert_eq!((image.width, image.height), (80, 20));
        assert_eq!(alpha_at(&image, 40, 10), 255);
    }
}
