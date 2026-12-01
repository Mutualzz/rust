use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mutualzz_voice::video::BgraFrame;

#[cfg(target_os = "macos")]
mod av_foundation;
#[cfg(not(any(windows, target_os = "macos")))]
mod gstreamer_playback;
#[cfg(windows)]
mod media_foundation;

#[cfg(target_os = "macos")]
use av_foundation as backend;
#[cfg(not(any(windows, target_os = "macos")))]
use gstreamer_playback as backend;
#[cfg(windows)]
use media_foundation as backend;

const WAIT_SLICE: Duration = Duration::from_millis(20);

#[derive(Default)]
struct LatestFrame {
    generation: u64,
    frame: Option<BgraFrame>,
}

pub struct LoopingVideo {
    latest: Arc<Mutex<LatestFrame>>,
    stopped: Arc<AtomicBool>,
}

impl LoopingVideo {
    pub fn start(url: String) -> Self {
        let latest = Arc::new(Mutex::new(LatestFrame::default()));
        let stopped = Arc::new(AtomicBool::new(false));
        let thread_latest = latest.clone();
        let thread_stopped = stopped.clone();
        let _ = std::thread::Builder::new()
            .name("looping-video".into())
            .spawn(move || backend::play(&url, &thread_latest, &thread_stopped));
        Self { latest, stopped }
    }

    pub fn take_newer(&self, seen_generation: u64) -> Option<(u64, BgraFrame)> {
        let mut latest = self.latest.lock().ok()?;
        if latest.generation == seen_generation {
            return None;
        }
        let generation = latest.generation;
        latest.frame.take().map(|frame| (generation, frame))
    }
}

pub fn first_frame(url: &str) -> Option<BgraFrame> {
    backend::first_frame(url)
}

impl Drop for LoopingVideo {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VisibleArea {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

#[cfg_attr(not(windows), allow(dead_code))]
fn visible_area(aperture: Option<VisibleArea>, coded_width: u32, coded_height: u32) -> VisibleArea {
    aperture
        .filter(|area| {
            area.width > 0
                && area.height > 0
                && area.left.saturating_add(area.width) <= coded_width
                && area.top.saturating_add(area.height) <= coded_height
        })
        .unwrap_or(VisibleArea {
            left: 0,
            top: 0,
            width: coded_width,
            height: coded_height,
        })
}

fn publish(latest: &Mutex<LatestFrame>, frame: BgraFrame) {
    if let Ok(mut latest) = latest.lock() {
        latest.generation += 1;
        latest.frame = Some(frame);
    }
}

unsafe fn opaque_rows(
    source_rows: impl Iterator<Item = *const u8>,
    width: u32,
    height: u32,
) -> BgraFrame {
    let row_bytes = width as usize * 4;
    let mut data = vec![0u8; row_bytes * height as usize];
    for (target, source) in data.chunks_exact_mut(row_bytes).zip(source_rows) {
        unsafe { std::ptr::copy_nonoverlapping(source, target.as_mut_ptr(), row_bytes) };
        for pixel in target.as_chunks_mut::<4>().0 {
            pixel[3] = u8::MAX;
        }
    }
    BgraFrame {
        width,
        height,
        data,
    }
}

#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn wait_until(due: Instant, stopped: &AtomicBool) -> bool {
    loop {
        if stopped.load(Ordering::Relaxed) {
            return false;
        }
        let now = Instant::now();
        if now >= due {
            return true;
        }
        std::thread::sleep((due - now).min(WAIT_SLICE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_rows_become_opaque_bgra() {
        let first: [u8; 8] = [1, 2, 3, 0, 4, 5, 6, 9];
        let second: [u8; 8] = [7, 8, 9, 0, 10, 11, 12, 0];
        let frame = unsafe { opaque_rows([first.as_ptr(), second.as_ptr()].into_iter(), 2, 2) };
        assert_eq!(
            frame.data,
            vec![1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255]
        );
    }

    #[test]
    fn padded_frames_are_cropped_to_the_visible_area() {
        let aperture = VisibleArea {
            left: 0,
            top: 0,
            width: 1920,
            height: 1080,
        };
        assert_eq!(visible_area(Some(aperture), 1920, 1088), aperture);
        let whole = VisibleArea {
            left: 0,
            top: 0,
            width: 1280,
            height: 720,
        };
        assert_eq!(visible_area(None, 1280, 720), whole);
        assert_eq!(visible_area(Some(aperture), 1280, 720), whole);
    }

    #[test]
    fn only_newer_frames_are_taken() {
        let latest = Mutex::new(LatestFrame::default());
        publish(
            &latest,
            BgraFrame {
                width: 1,
                height: 1,
                data: vec![0, 0, 0, 255],
            },
        );
        let video = LoopingVideo {
            latest: Arc::new(latest),
            stopped: Arc::new(AtomicBool::new(false)),
        };
        assert_eq!(
            video.take_newer(0).map(|(generation, _)| generation),
            Some(1)
        );
        assert!(video.take_newer(1).is_none());
    }
}
