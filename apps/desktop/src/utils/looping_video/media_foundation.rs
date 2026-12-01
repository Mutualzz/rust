use std::mem::ManuallyDrop;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer, IMFAttributes, IMFMediaBuffer, IMFSample, IMFSourceReader, MF_MT_DEFAULT_STRIDE,
    MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_SUBTYPE,
    MF_MT_VIDEO_ROTATION, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_VERSION, MFCreateAttributes, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Video, MFSTARTUP_FULL, MFShutdown, MFStartup,
    MFVideoArea, MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Variant::VT_I8;
use windows::core::{GUID, HSTRING, Interface};

use super::{LatestFrame, VisibleArea, opaque_rows, publish, visible_area, wait_until};
use mutualzz_voice::libwebrtc::video_frame::VideoRotation;
use mutualzz_voice::video::{BgraFrame, rotate};

const FIRST_VIDEO_STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const ALL_STREAMS: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
const HUNDRED_NANOSECONDS: u64 = 100;

#[derive(Clone, Copy)]
struct FrameLayout {
    coded_width: u32,
    coded_height: u32,
    stride: i32,
    area: VisibleArea,
    rotation: VideoRotation,
}

struct ReadSample {
    sample: Option<IMFSample>,
    timestamp: i64,
    ended: bool,
}

fn with_media_foundation<Output>(
    decode: impl FnOnce() -> windows::core::Result<Output>,
) -> Option<Output> {
    unsafe {
        let com_ready = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let mut output = None;
        if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_ok() {
            output = decode().ok();
            let _ = MFShutdown();
        }
        if com_ready {
            CoUninitialize();
        }
        output
    }
}

pub fn play(url: &str, latest: &Mutex<LatestFrame>, stopped: &AtomicBool) {
    with_media_foundation(|| unsafe { decode_loop(url, latest, stopped) });
}

pub fn first_frame(url: &str) -> Option<BgraFrame> {
    with_media_foundation(|| unsafe { decode_first_frame(url) }).flatten()
}

unsafe fn decode_first_frame(url: &str) -> windows::core::Result<Option<BgraFrame>> {
    unsafe {
        let reader = open_reader(url)?;
        let mut layout = frame_layout(&reader)?;
        loop {
            let read = read_sample(&reader, &mut layout)?;
            if let Some(sample) = read.sample
                && let Some(frame) = copy_frame(&sample, layout)?
            {
                return Ok(Some(frame));
            }
            if read.ended {
                return Ok(None);
            }
        }
    }
}

unsafe fn read_sample(
    reader: &IMFSourceReader,
    layout: &mut FrameLayout,
) -> windows::core::Result<ReadSample> {
    unsafe {
        let mut stream_flags = 0u32;
        let mut timestamp = 0i64;
        let mut sample: Option<IMFSample> = None;
        reader.ReadSample(
            FIRST_VIDEO_STREAM,
            0,
            None,
            Some(&mut stream_flags),
            Some(&mut timestamp),
            Some(&mut sample),
        )?;
        if stream_flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            *layout = frame_layout(reader)?;
        }
        Ok(ReadSample {
            sample,
            timestamp,
            ended: stream_flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0,
        })
    }
}

fn clockwise_rotation(degrees: u32) -> VideoRotation {
    match degrees {
        90 => VideoRotation::VideoRotation90,
        180 => VideoRotation::VideoRotation180,
        270 => VideoRotation::VideoRotation270,
        _ => VideoRotation::VideoRotation0,
    }
}

unsafe fn open_reader(url: &str) -> windows::core::Result<IMFSourceReader> {
    unsafe {
        let mut attributes: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attributes, 1)?;
        let attributes = attributes.ok_or_else(windows::core::Error::empty)?;
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(url), &attributes)?;
        reader.SetStreamSelection(ALL_STREAMS, false)?;
        reader.SetStreamSelection(FIRST_VIDEO_STREAM, true)?;
        let output = MFCreateMediaType()?;
        output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        output.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, &output)?;
        Ok(reader)
    }
}

unsafe fn frame_layout(reader: &IMFSourceReader) -> windows::core::Result<FrameLayout> {
    unsafe {
        let media_type = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM)?;
        let packed_size = media_type.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let coded_width = (packed_size >> 32) as u32;
        let coded_height = packed_size as u32;
        let stride = media_type
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map(|stride| stride as i32)
            .unwrap_or(coded_width as i32 * 4);
        let mut aperture = MFVideoArea::default();
        let aperture_bytes = std::slice::from_raw_parts_mut(
            (&raw mut aperture).cast::<u8>(),
            size_of::<MFVideoArea>(),
        );
        let has_aperture = media_type
            .GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, aperture_bytes, None)
            .is_ok();
        let aperture = has_aperture.then_some(VisibleArea {
            left: aperture.OffsetX.value.max(0) as u32,
            top: aperture.OffsetY.value.max(0) as u32,
            width: aperture.Area.cx.max(0) as u32,
            height: aperture.Area.cy.max(0) as u32,
        });
        let rotation = media_type.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0);
        Ok(FrameLayout {
            coded_width,
            coded_height,
            stride,
            area: visible_area(aperture, coded_width, coded_height),
            rotation: clockwise_rotation(rotation),
        })
    }
}

fn start_position() -> PROPVARIANT {
    PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_I8,
                Anonymous: PROPVARIANT_0_0_0 { hVal: 0 },
                ..Default::default()
            }),
        },
    }
}

unsafe fn copy_frame(
    sample: &IMFSample,
    layout: FrameLayout,
) -> windows::core::Result<Option<BgraFrame>> {
    unsafe {
        let FrameLayout {
            coded_width,
            coded_height,
            stride,
            area,
            rotation,
        } = layout;
        if area.width == 0 || area.height == 0 {
            return Ok(None);
        }
        let left_bytes = area.left as usize * 4;
        let visible_rows = area.top as isize..(area.top + area.height) as isize;
        let buffer: IMFMediaBuffer = sample.ConvertToContiguousBuffer()?;
        if let Ok(buffer_2d) = buffer.cast::<IMF2DBuffer>() {
            let mut first_row = std::ptr::null_mut();
            let mut pitch = 0i32;
            buffer_2d.Lock2D(&mut first_row, &mut pitch)?;
            let rows = visible_rows.map(|row| {
                first_row
                    .offset(row * pitch as isize)
                    .add(left_bytes)
                    .cast_const()
            });
            let frame = opaque_rows(rows, area.width, area.height);
            buffer_2d.Unlock2D()?;
            return Ok(Some(rotate(frame, rotation)));
        }
        let mut start = std::ptr::null_mut();
        let mut length = 0u32;
        buffer.Lock(&mut start, None, Some(&mut length))?;
        let row_bytes = coded_width as usize * 4;
        let pitch = stride.unsigned_abs() as usize;
        let holds_frame = pitch >= row_bytes && length as usize >= pitch * coded_height as usize;
        let frame = holds_frame.then(|| {
            let first_row = if stride < 0 {
                start.add(pitch * (coded_height as usize - 1))
            } else {
                start
            };
            let rows = visible_rows.map(|row| {
                first_row
                    .offset(row * stride as isize)
                    .add(left_bytes)
                    .cast_const()
            });
            opaque_rows(rows, area.width, area.height)
        });
        buffer.Unlock()?;
        Ok(frame.map(|frame| rotate(frame, rotation)))
    }
}

unsafe fn decode_loop(
    url: &str,
    latest: &Mutex<LatestFrame>,
    stopped: &AtomicBool,
) -> windows::core::Result<()> {
    unsafe {
        let reader = open_reader(url)?;
        let mut layout = frame_layout(&reader)?;
        let mut loop_started = Instant::now();
        let mut decoded_any = false;
        while !stopped.load(Ordering::Relaxed) {
            let read = read_sample(&reader, &mut layout)?;
            if read.ended {
                if !decoded_any {
                    return Ok(());
                }
                reader.SetCurrentPosition(&GUID::zeroed(), &start_position())?;
                loop_started = Instant::now();
                continue;
            }
            let Some(sample) = read.sample else {
                continue;
            };
            let Some(frame) = copy_frame(&sample, layout)? else {
                continue;
            };
            let offset = Duration::from_nanos(read.timestamp.max(0) as u64 * HUNDRED_NANOSECONDS);
            if !wait_until(loop_started + offset, stopped) {
                return Ok(());
            }
            publish(latest, frame);
            decoded_any = true;
        }
        Ok(())
    }
}
