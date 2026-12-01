use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAsset, AVAssetImageGenerator, AVAssetReader, AVAssetReaderTrackOutput, AVAssetTrack,
    AVMediaTypeVideo, AVURLAsset,
};
use objc2_core_foundation::{CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo,
};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_core_video::{
    CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight,
    CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferUnlockBaseAddress, kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA,
    kCVReturnSuccess,
};
use objc2_foundation::{NSData, NSDictionary, NSNumber, NSString, NSURL};

use super::{LatestFrame, opaque_rows, publish, wait_until};
use mutualzz_voice::libwebrtc::video_frame::VideoRotation;
use mutualzz_voice::video::{BgraFrame, rotate};

const BITS_PER_COMPONENT: usize = 8;

struct DownloadedVideo {
    path: PathBuf,
}

impl DownloadedVideo {
    fn fetch(url: &str) -> Option<Self> {
        let remote = NSURL::URLWithString(&NSString::from_str(url))?;
        let contents = NSData::dataWithContentsOfURL(&remote)?;
        let extension = url::Url::parse(url)
            .ok()
            .and_then(|parsed| {
                Path::new(parsed.path())
                    .extension()
                    .map(|extension| extension.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| "mp4".to_owned());
        let path = std::env::temp_dir().join(format!(
            "mutualzz-video-{}.{extension}",
            uuid::Uuid::new_v4()
        ));
        let video = Self { path };
        contents
            .writeToFile_atomically(&video.foundation_path(), false)
            .then_some(video)
    }

    fn foundation_path(&self) -> Retained<NSString> {
        NSString::from_str(&self.path.to_string_lossy())
    }

    fn asset(&self) -> Retained<AVURLAsset> {
        let url = NSURL::fileURLWithPath(&self.foundation_path());
        unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) }
    }
}

impl Drop for DownloadedVideo {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

struct TrackReader {
    reader: Retained<AVAssetReader>,
    output: Retained<AVAssetReaderTrackOutput>,
}

impl TrackReader {
    fn open(asset: &AVAsset, track: &AVAssetTrack) -> Option<Self> {
        unsafe {
            let reader = AVAssetReader::assetReaderWithAsset_error(asset).ok()?;
            let pixel_format = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
            let pixel_format: &AnyObject = &pixel_format;
            let format_key: &NSString =
                &*std::ptr::from_ref(kCVPixelBufferPixelFormatTypeKey).cast::<NSString>();
            let settings = NSDictionary::from_slices(&[format_key], &[pixel_format]);
            let output = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                track,
                Some(&settings),
            );
            output.setAlwaysCopiesSampleData(false);
            if !reader.canAddOutput(&output) {
                return None;
            }
            reader.addOutput(&output);
            reader.startReading().then_some(Self { reader, output })
        }
    }
}

impl Drop for TrackReader {
    fn drop(&mut self) {
        unsafe { self.reader.cancelReading() };
    }
}

#[allow(deprecated)]
fn video_track(asset: &AVAsset) -> Option<Retained<AVAssetTrack>> {
    unsafe { asset.tracksWithMediaType(AVMediaTypeVideo?) }.firstObject()
}

fn track_rotation(transform: CGAffineTransform) -> VideoRotation {
    if transform.b.abs() > transform.a.abs() {
        if transform.b > 0.0 {
            VideoRotation::VideoRotation90
        } else {
            VideoRotation::VideoRotation270
        }
    } else if transform.a < 0.0 {
        VideoRotation::VideoRotation180
    } else {
        VideoRotation::VideoRotation0
    }
}

fn copy_frame(sample: &CMSampleBuffer, rotation: VideoRotation) -> Option<BgraFrame> {
    unsafe {
        let pixels = sample.image_buffer()?;
        if CVPixelBufferLockBaseAddress(&pixels, CVPixelBufferLockFlags::ReadOnly)
            != kCVReturnSuccess
        {
            return None;
        }
        let first_row = CVPixelBufferGetBaseAddress(&pixels)
            .cast::<u8>()
            .cast_const();
        let width = CVPixelBufferGetWidth(&pixels);
        let height = CVPixelBufferGetHeight(&pixels);
        let pitch = CVPixelBufferGetBytesPerRow(&pixels);
        let has_pixels = !first_row.is_null() && width > 0 && height > 0 && pitch >= width * 4;
        let frame = has_pixels.then(|| {
            let rows = (0..height).map(|row| first_row.add(row * pitch));
            opaque_rows(rows, width as u32, height as u32)
        });
        CVPixelBufferUnlockBaseAddress(&pixels, CVPixelBufferLockFlags::ReadOnly);
        frame.map(|frame| rotate(frame, rotation))
    }
}

fn image_frame(image: &CGImage) -> Option<BgraFrame> {
    let width = CGImage::width(Some(image));
    let height = CGImage::height(Some(image));
    if width == 0 || height == 0 {
        return None;
    }
    let pitch = width * 4;
    let mut pixels = vec![0u8; pitch * height];
    let color_space = CGColorSpace::new_device_rgb()?;
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width,
            height,
            BITS_PER_COMPONENT,
            pitch,
            Some(&color_space),
            CGImageAlphaInfo::NoneSkipFirst.0 | CGImageByteOrderInfo::Order32Little.0,
        )
    }?;
    let area = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(width as f64, height as f64),
    );
    CGContext::draw_image(Some(&context), area, Some(image));
    drop(context);
    let rows = pixels.chunks_exact(pitch).map(<[u8]>::as_ptr);
    Some(unsafe { opaque_rows(rows, width as u32, height as u32) })
}

#[allow(deprecated)]
pub fn first_frame(url: &str) -> Option<BgraFrame> {
    autoreleasepool(|_pool| unsafe {
        let remote = NSURL::URLWithString(&NSString::from_str(url))?;
        let asset = AVURLAsset::URLAssetWithURL_options(&remote, None);
        let generator = AVAssetImageGenerator::assetImageGeneratorWithAsset(&asset);
        generator.setAppliesPreferredTrackTransform(true);
        let image = generator
            .copyCGImageAtTime_actualTime_error(CMTime::new(0, 1), std::ptr::null_mut())
            .ok()?;
        image_frame(&image)
    })
}

pub fn play(url: &str, latest: &Mutex<LatestFrame>, stopped: &AtomicBool) {
    autoreleasepool(|_pool| {
        let Some(video) = DownloadedVideo::fetch(url) else {
            return;
        };
        let asset = video.asset();
        let Some(track) = video_track(&asset) else {
            return;
        };
        let rotation = track_rotation(unsafe { track.preferredTransform() });
        while !stopped.load(Ordering::Relaxed) {
            let finished_loop =
                autoreleasepool(|_pool| play_once(&asset, &track, rotation, latest, stopped));
            if !finished_loop {
                return;
            }
        }
    });
}

fn play_once(
    asset: &AVAsset,
    track: &AVAssetTrack,
    rotation: VideoRotation,
    latest: &Mutex<LatestFrame>,
    stopped: &AtomicBool,
) -> bool {
    let Some(reader) = TrackReader::open(asset, track) else {
        return false;
    };
    let loop_started = Instant::now();
    let mut decoded_any = false;
    loop {
        let keeps_going = autoreleasepool(|_pool| {
            let sample = unsafe { reader.output.copyNextSampleBuffer() }?;
            let Some(frame) = copy_frame(&sample, rotation) else {
                return Some(true);
            };
            let seconds = unsafe { sample.presentation_time_stamp().seconds() };
            let offset = Duration::try_from_secs_f64(seconds).unwrap_or_default();
            if !wait_until(loop_started + offset, stopped) {
                return Some(false);
            }
            publish(latest, frame);
            decoded_any = true;
            Some(true)
        });
        match keeps_going {
            Some(true) => {}
            Some(false) => return false,
            None => return decoded_any,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform(cosine: f64, sine: f64) -> CGAffineTransform {
        CGAffineTransform {
            a: cosine,
            b: sine,
            c: -sine,
            d: cosine,
            tx: 0.0,
            ty: 0.0,
        }
    }

    #[test]
    fn track_transforms_become_clockwise_turns() {
        assert_eq!(
            track_rotation(transform(1.0, 0.0)),
            VideoRotation::VideoRotation0
        );
        assert_eq!(
            track_rotation(transform(0.0, 1.0)),
            VideoRotation::VideoRotation90
        );
        assert_eq!(
            track_rotation(transform(-1.0, 0.0)),
            VideoRotation::VideoRotation180
        );
        assert_eq!(
            track_rotation(transform(0.0, -1.0)),
            VideoRotation::VideoRotation270
        );
    }
}
