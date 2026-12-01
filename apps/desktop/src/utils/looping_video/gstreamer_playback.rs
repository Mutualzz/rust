use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use gstreamer::prelude::*;
use gstreamer::{ClockTime, Element, ElementFactory, MessageView, Pipeline, SeekFlags, State};
use gstreamer_app::AppSink;
use gstreamer_video::{VideoCapsBuilder, VideoFormat, VideoFrameRef, VideoInfo};

use super::{LatestFrame, opaque_rows, publish};
use mutualzz_voice::video::BgraFrame;

const PULL_TIMEOUT: ClockTime = ClockTime::from_mseconds(100);
const PREROLL_TIMEOUT: ClockTime = ClockTime::from_seconds(20);

struct VideoPipeline {
    pipeline: Pipeline,
    sink: AppSink,
}

impl VideoPipeline {
    fn open(url: &str) -> Option<Self> {
        gstreamer::init().ok()?;
        let source = ElementFactory::make("uridecodebin")
            .property("uri", url)
            .property(
                "caps",
                gstreamer::Caps::builder("video/x-raw")
                    .any_features()
                    .build(),
            )
            .property("expose-all-streams", false)
            .build()
            .ok()?;
        let convert = ElementFactory::make("videoconvert").build().ok()?;
        let orient = ElementFactory::make("videoflip")
            .property_from_str("video-direction", "auto")
            .build()
            .ok()?;
        let sink = AppSink::builder()
            .caps(&VideoCapsBuilder::new().format(VideoFormat::Bgrx).build())
            .max_buffers(1)
            .build();
        let pipeline = Pipeline::new();
        let video = Self { pipeline, sink };
        let sink_element = video.sink.upcast_ref::<Element>();
        video
            .pipeline
            .add_many([&source, &convert, &orient, sink_element])
            .ok()?;
        Element::link_many([&convert, &orient, sink_element]).ok()?;
        let convert_input = convert.static_pad("sink")?;
        source.connect_pad_added(move |_source, pad| {
            if !convert_input.is_linked() {
                let _ = pad.link(&convert_input);
            }
        });
        Some(video)
    }

    fn seek_to_start(&self) -> bool {
        self.pipeline
            .seek_simple(SeekFlags::FLUSH | SeekFlags::KEY_UNIT, ClockTime::ZERO)
            .is_ok()
    }

    fn restart(&self) -> bool {
        self.pipeline.set_state(State::Null).is_ok()
            && self.pipeline.set_state(State::Playing).is_ok()
    }

    fn failed(&self) -> bool {
        self.pipeline.bus().is_some_and(|bus| {
            bus.iter()
                .any(|message| matches!(message.view(), MessageView::Error(_)))
        })
    }
}

impl Drop for VideoPipeline {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(State::Null);
    }
}

fn copy_frame(sample: &gstreamer::Sample) -> Option<BgraFrame> {
    let info = VideoInfo::from_caps(sample.caps()?).ok()?;
    let frame = VideoFrameRef::from_buffer_ref_readable(sample.buffer()?, &info).ok()?;
    let width = frame.width();
    let height = frame.height();
    let pitch = usize::try_from(*frame.plane_stride().first()?).ok()?;
    let pixels = frame.plane_data(0).ok()?;
    let row_bytes = width as usize * 4;
    let holds_frame = width > 0
        && height > 0
        && pitch >= row_bytes
        && pixels.len() >= pitch * (height as usize - 1) + row_bytes;
    holds_frame.then(|| {
        let rows = pixels
            .chunks(pitch)
            .take(height as usize)
            .map(<[u8]>::as_ptr);
        unsafe { opaque_rows(rows, width, height) }
    })
}

pub fn first_frame(url: &str) -> Option<BgraFrame> {
    let video = VideoPipeline::open(url)?;
    video.pipeline.set_state(State::Paused).ok()?;
    let mut waited = ClockTime::ZERO;
    while waited < PREROLL_TIMEOUT {
        if let Some(sample) = video.sink.try_pull_preroll(PULL_TIMEOUT) {
            return copy_frame(&sample);
        }
        if video.sink.is_eos() || video.failed() {
            return None;
        }
        waited += PULL_TIMEOUT;
    }
    None
}

pub fn play(url: &str, latest: &Mutex<LatestFrame>, stopped: &AtomicBool) {
    let Some(video) = VideoPipeline::open(url) else {
        return;
    };
    if video.pipeline.set_state(State::Playing).is_err() {
        return;
    }
    let mut server_seeks = true;
    let mut is_seeking = false;
    let mut decoded_any = false;
    while !stopped.load(Ordering::Relaxed) {
        if let Some(sample) = video.sink.try_pull_sample(PULL_TIMEOUT) {
            if let Some(frame) = copy_frame(&sample) {
                publish(latest, frame);
                decoded_any = true;
            }
            continue;
        }
        if video.failed() {
            if !is_seeking || decoded_any || !video.restart() {
                return;
            }
            server_seeks = false;
            is_seeking = false;
            continue;
        }
        if video.sink.is_eos() {
            if !decoded_any {
                return;
            }
            decoded_any = false;
            is_seeking = server_seeks && video.seek_to_start();
            if !is_seeking && !video.restart() {
                return;
            }
        }
    }
}
