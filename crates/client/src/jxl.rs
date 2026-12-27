use std::io::{ErrorKind, Read};
use std::path::Path;

use anyhow::{Context as _, Result, anyhow, bail};
use image::{Delay, DynamicImage, Frame, RgbaImage};
use jxl_oxide::{
    AllocTracker, EnumColourEncoding, InitializeResult, JxlImage, JxlImageBuilder, Moxcms, Render,
    RenderingIntent,
};

pub const JXL_CONTENT_TYPE: &str = "image/jxl";
const EXTENSION: &str = "jxl";
const CODESTREAM_SIGNATURE: [u8; 2] = [0xff, 0x0a];
const CONTAINER_SIGNATURE: [u8; 12] = [
    0x00, 0x00, 0x00, 0x0c, 0x4a, 0x58, 0x4c, 0x20, 0x0d, 0x0a, 0x87, 0x0a,
];
const MAX_PIXELS: u64 = 30_000_000;
const MAX_MEMORY_BYTES: usize = 2 * 1024 * 1024 * 1024;
const MAX_FRAME_DELAY_MS: u64 = 60_000;
const HEADER_CHUNK_BYTES: usize = 4096;

pub fn is_jxl(bytes: &[u8]) -> bool {
    bytes.starts_with(&CODESTREAM_SIGNATURE) || bytes.starts_with(&CONTAINER_SIGNATURE)
}

pub fn is_jxl_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION))
}

fn builder() -> JxlImageBuilder {
    JxlImage::builder().alloc_tracker(AllocTracker::with_limit(MAX_MEMORY_BYTES))
}

fn jxl_error(error: impl std::fmt::Display) -> anyhow::Error {
    anyhow!("{error}")
}

fn read_header(mut reader: impl Read) -> Result<JxlImage> {
    let mut unread = builder().build_uninit();
    let mut buffer = vec![0; HEADER_CHUNK_BYTES];
    let mut filled = 0;
    loop {
        let count = match reader.read(&mut buffer[filled..]) {
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            result => result?,
        };
        if count == 0 {
            bail!("the JXL header is incomplete");
        }
        filled += count;
        let consumed = unread.feed_bytes(&buffer[..filled]).map_err(jxl_error)?;
        buffer.copy_within(consumed..filled, 0);
        filled -= consumed;
        match unread.try_init().map_err(jxl_error)? {
            InitializeResult::NeedMoreData(image) => unread = image,
            InitializeResult::Initialized(image) => return Ok(image),
        }
    }
}

pub fn is_animated(bytes: &[u8]) -> bool {
    is_jxl(bytes)
        && read_header(bytes).is_ok_and(|image| image.image_header().metadata.animation.is_some())
}

pub fn dimensions(path: &Path) -> Option<(u32, u32)> {
    dimensions_of(std::fs::File::open(path).ok()?)
}

pub fn dimensions_of(reader: impl Read) -> Option<(u32, u32)> {
    let image = read_header(reader).ok()?;
    Some((image.width(), image.height()))
}

fn open(bytes: &[u8]) -> Result<JxlImage> {
    let mut image = builder().read(bytes).map_err(jxl_error)?;
    let frame_count = image.num_loaded_keyframes();
    if frame_count == 0 {
        bail!("the JXL file is truncated");
    }
    let pixels = u64::from(image.width()) * u64::from(image.height()) * frame_count as u64;
    if pixels > MAX_PIXELS {
        bail!("the JXL image is too large");
    }
    image.set_cms(Moxcms);
    image.request_color_encoding(EnumColourEncoding::srgb(RenderingIntent::Relative));
    Ok(image)
}

fn render_to_rgba(render: &Render) -> Result<RgbaImage> {
    let mut stream = render.stream();
    let (width, height) = (stream.width(), stream.height());
    let channels = stream.channels() as usize;
    let mut samples = vec![0_u8; width as usize * height as usize * channels];
    stream.write_to_buffer(&mut samples);
    let pixels = match channels {
        1 => samples
            .iter()
            .flat_map(|gray| [*gray, *gray, *gray, u8::MAX])
            .collect(),
        2 => samples
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|[gray, alpha]| [*gray, *gray, *gray, *alpha])
            .collect(),
        3 => samples
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|[red, green, blue]| [*red, *green, *blue, u8::MAX])
            .collect(),
        4 => samples,
        _ => bail!("unsupported JXL channel count {channels}"),
    };
    RgbaImage::from_raw(width, height, pixels).context("the JXL frame has a wrong size")
}

fn render_frame(image: &JxlImage, index: usize) -> Result<(RgbaImage, u32)> {
    let render = image.render_frame(index).map_err(jxl_error)?;
    Ok((render_to_rgba(&render)?, render.duration()))
}

pub fn decode_frames(bytes: &[u8]) -> Result<Vec<Frame>> {
    let image = open(bytes)?;
    let (ticks_numerator, ticks_denominator) = image
        .image_header()
        .metadata
        .animation
        .as_ref()
        .map_or((1, 1), |animation| {
            (
                u64::from(animation.tps_numerator.max(1)),
                u64::from(animation.tps_denominator),
            )
        });
    (0..image.num_loaded_keyframes())
        .map(|index| {
            let (buffer, ticks) = render_frame(&image, index)?;
            let milliseconds = u64::from(ticks)
                .saturating_mul(1000)
                .saturating_mul(ticks_denominator)
                .saturating_add(ticks_numerator / 2)
                / ticks_numerator;
            let delay = milliseconds.min(MAX_FRAME_DELAY_MS) as u32;
            Ok(Frame::from_parts(
                buffer,
                0,
                0,
                Delay::from_numer_denom_ms(delay, 1),
            ))
        })
        .collect()
}

pub fn load_image(bytes: &[u8]) -> Result<DynamicImage> {
    if !is_jxl(bytes) {
        return Ok(image::load_from_memory(bytes)?);
    }
    let (buffer, _ticks) = render_frame(&open(bytes)?, 0)?;
    Ok(DynamicImage::ImageRgba8(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALPHA: &[u8] = include_bytes!("../tests/fixtures/jxl/alpha.jxl");
    const ANIMATED: &[u8] = include_bytes!("../tests/fixtures/jxl/animated.jxl");
    const ANIMATED_CONTAINER: &[u8] =
        include_bytes!("../tests/fixtures/jxl/animated-container.jxl");
    const ANIMATED_1000_TICKS: &[u8] =
        include_bytes!("../tests/fixtures/jxl/animated-1000-ticks.jxl");
    const OVERSIZED: &[u8] = include_bytes!("../tests/fixtures/jxl/oversized.jxl");
    const ROTATED: &[u8] = include_bytes!("../tests/fixtures/jxl/rotated.jxl");

    fn delays(frames: &[Frame]) -> Vec<u32> {
        frames
            .iter()
            .map(|frame| {
                let (numerator, denominator) = frame.delay().numer_denom_ms();
                numerator / denominator
            })
            .collect()
    }

    #[test]
    fn recognizes_jxl_by_its_bytes_and_paths_by_extension() {
        assert!(is_jxl(ALPHA));
        assert!(is_jxl(ANIMATED_CONTAINER));
        assert!(!is_jxl(&[0xff, 0xd8, 0xff, 0xe0]));
        assert!(is_jxl_path(Path::new("photo.JXL")));
        assert!(!is_jxl_path(Path::new("photo.png")));
    }

    #[test]
    fn only_animations_are_animated() {
        assert!(is_animated(ANIMATED));
        assert!(is_animated(ANIMATED_CONTAINER));
        assert!(!is_animated(ALPHA));
        assert!(!is_animated(b"GIF89a"));
        assert!(!is_animated(&ANIMATED[..2]));
    }

    #[test]
    fn stills_keep_their_transparency_and_rotation() {
        let still = load_image(ALPHA).unwrap().to_rgba8();
        assert_eq!(still.dimensions(), (64, 48));
        assert_eq!(still.get_pixel(30, 20)[3], 128);
        let rotated = load_image(ROTATED).unwrap();
        assert_eq!((rotated.width(), rotated.height()), (20, 60));
    }

    #[test]
    fn animations_keep_their_frames_and_delays() {
        for bytes in [ANIMATED, ANIMATED_CONTAINER] {
            let frames = decode_frames(bytes).unwrap();
            assert_eq!(delays(&frames), [100, 200, 300]);
            let colors: Vec<[u8; 4]> = frames
                .iter()
                .map(|frame| frame.buffer().get_pixel(5, 5).0)
                .collect();
            assert_eq!(
                colors,
                [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]]
            );
        }
        assert_eq!(
            delays(&decode_frames(ANIMATED_1000_TICKS).unwrap()),
            [33, 33, 33]
        );
    }

    #[test]
    fn oversized_and_broken_files_are_refused() {
        assert!(load_image(OVERSIZED).is_err());
        assert!(load_image(&ANIMATED[..20]).is_err());
        assert!(load_image(&CODESTREAM_SIGNATURE).is_err());
    }

    #[test]
    fn dimensions_come_from_the_header() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/jxl");
        assert_eq!(dimensions(&folder.join("alpha.jxl")), Some((64, 48)));
        assert_eq!(dimensions(&folder.join("rotated.jxl")), Some((20, 60)));
        assert_eq!(dimensions(&folder.join("missing.jxl")), None);
    }
}
