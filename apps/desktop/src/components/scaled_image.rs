use std::io::Cursor;
use std::sync::Arc;

use anyhow::{Context as _, Result, bail};
use futures_util::AsyncReadExt;
use gpui::http_client::{AsyncBody, HttpClient};
use gpui::{
    App, Asset, ElementId, ImageCacheError, ImageSource, Img, InteractiveElement, RenderImage,
    SharedString, Stateful, img,
};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::{AnimationDecoder, Frame, ImageFormat, Rgba, RgbaImage};
use mutualzz_client::jxl::{decode_frames, is_jxl};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct ScaledImageSource {
    pub url: SharedString,
    pub shortest_side: u32,
}

pub enum ScaledImageLoader {}

impl Asset for ScaledImageLoader {
    type Source = ScaledImageSource;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let client = cx.http_client();
        async move {
            let bytes = fetch(client.as_ref(), &source.url).await?;
            let frames = decode_scaled(&bytes, source.shortest_side)?;
            Ok(Arc::new(RenderImage::new(frames)))
        }
    }
}

async fn fetch(client: &dyn HttpClient, url: &str) -> Result<Vec<u8>> {
    let mut response = client
        .get(url, AsyncBody::empty(), true)
        .await
        .with_context(|| format!("loading image from {url}"))?;
    let mut body = Vec::new();
    response.body_mut().read_to_end(&mut body).await?;
    if !response.status().is_success() {
        bail!("loading image from {url} failed with {}", response.status());
    }
    Ok(body)
}

fn decode_known_format(bytes: &[u8]) -> Result<Vec<Frame>> {
    Ok(match image::guess_format(bytes)? {
        ImageFormat::Gif => GifDecoder::new(Cursor::new(bytes))?
            .into_frames()
            .collect_frames()?,
        ImageFormat::WebP => {
            let mut decoder = WebPDecoder::new(Cursor::new(bytes))?;
            if decoder.has_animation() {
                decoder.set_background_color(Rgba([0, 0, 0, 0]))?;
                decoder.into_frames().collect_frames()?
            } else {
                vec![Frame::new(image::load_from_memory(bytes)?.into_rgba8())]
            }
        }
        format => vec![Frame::new(
            image::load_from_memory_with_format(bytes, format)?.into_rgba8(),
        )],
    })
}

pub fn decode_scaled(bytes: &[u8], shortest_side: u32) -> Result<Vec<Frame>> {
    let frames = if is_jxl(bytes) {
        decode_frames(bytes)?
    } else {
        decode_known_format(bytes)?
    };
    if frames.is_empty() {
        bail!("image has no frames");
    }
    Ok(frames
        .into_iter()
        .map(|frame| {
            let delay = frame.delay();
            let mut buffer = scale_to_shortest_side(frame.into_buffer(), shortest_side);
            for pixel in buffer.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            Frame::from_parts(buffer, 0, 0, delay)
        })
        .collect())
}

fn scale_to_shortest_side(buffer: RgbaImage, shortest_side: u32) -> RgbaImage {
    let (width, height) = buffer.dimensions();
    let current_shortest = width.min(height);
    if shortest_side == 0 || current_shortest <= shortest_side {
        return buffer;
    }
    let factor = shortest_side as f32 / current_shortest as f32;
    let scaled_width = ((width as f32 * factor).round() as u32).max(1);
    let scaled_height = ((height as f32 * factor).round() as u32).max(1);
    image::imageops::resize(&buffer, scaled_width, scaled_height, FilterType::Triangle)
}

pub fn scaled_img(
    id: impl Into<ElementId>,
    url: impl Into<SharedString>,
    shortest_side: f32,
) -> Stateful<Img> {
    let url = url.into();
    img(ImageSource::Custom(Arc::new(move |window, cx| {
        let source = ScaledImageSource {
            url: url.clone(),
            shortest_side: (shortest_side * window.scale_factor()).ceil() as u32,
        };
        window.use_asset::<ScaledImageLoader>(&source, cx)
    })))
    .id(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded_png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        RgbaImage::from_pixel(width, height, Rgba([10, 20, 30, 255]))
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .expect("encode");
        bytes
    }

    #[test]
    fn frames_shrink_to_the_shortest_side_and_become_bgra() {
        let frames = decode_scaled(&encoded_png(640, 320), 160).expect("decode");
        let buffer = frames[0].buffer();
        assert_eq!(buffer.dimensions(), (320, 160));
        assert_eq!(buffer.get_pixel(0, 0).0, [30, 20, 10, 255]);
    }

    #[test]
    fn small_images_keep_their_size() {
        let frames = decode_scaled(&encoded_png(100, 80), 160).expect("decode");
        assert_eq!(frames[0].buffer().dimensions(), (100, 80));
    }
}
