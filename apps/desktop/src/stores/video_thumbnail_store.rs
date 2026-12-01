use std::sync::Arc;

use anyhow::Context as _;
use gpui::{App, RenderImage};
use image::RgbaImage;
use image::imageops::{FilterType, crop_imm, resize};
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_voice::video::BgraFrame;
use tokio::sync::Semaphore;

use crate::components::voice::video_view::bgra_image;
use crate::stores::query_client;
use crate::utils::looping_video;

const THUMBNAIL_SIDE: u32 = 192;
const MAX_CONCURRENT_DECODES: usize = 2;

static DECODE_SLOTS: Semaphore = Semaphore::const_new(MAX_CONCURRENT_DECODES);

fn square_thumbnail(frame: BgraFrame) -> Option<BgraFrame> {
    let side = frame.width.min(frame.height);
    let left = (frame.width - side) / 2;
    let top = (frame.height - side) / 2;
    let full = RgbaImage::from_raw(frame.width, frame.height, frame.data)?;
    let square = crop_imm(&full, left, top, side, side).to_image();
    let thumbnail_side = side.min(THUMBNAIL_SIDE);
    let data = if thumbnail_side == side {
        square.into_raw()
    } else {
        resize(
            &square,
            thumbnail_side,
            thumbnail_side,
            FilterType::Triangle,
        )
        .into_raw()
    };
    Some(BgraFrame {
        width: thumbnail_side,
        height: thumbnail_side,
        data,
    })
}

pub fn get(url: &str, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = QueryKey::new(["video-thumbnail", url]);
    let request_url = url.to_owned();
    query_client::ensure_finished(
        &key,
        QueryOptions {
            refetch_after_error: true,
            ..QueryOptions::once()
        },
        move || {
            let request_url = request_url.clone();
            async move {
                let _slot = DECODE_SLOTS.acquire().await?;
                tokio::task::spawn_blocking(move || {
                    looping_video::first_frame(&request_url).and_then(square_thumbnail)
                })
                .await?
                .context("video has no decodable frame")
            }
        },
        |frame, _cx| bgra_image(frame),
        cx,
    );
    query_client::data::<Option<Arc<RenderImage>>>(&key, cx)
        .cloned()
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_frames_keep_their_centre_square() {
        let edge = [1, 2, 3, 255].repeat(100);
        let centre = [10, 20, 30, 255].repeat(400);
        let row = [edge.clone(), centre, edge].concat();
        let thumbnail = square_thumbnail(BgraFrame {
            width: 600,
            height: 400,
            data: row.repeat(400),
        })
        .expect("the frame should shrink");
        assert_eq!((thumbnail.width, thumbnail.height), (192, 192));
        assert_eq!(thumbnail.data, [10, 20, 30, 255].repeat(192 * 192));
    }

    #[test]
    fn small_frames_are_not_enlarged() {
        let thumbnail = square_thumbnail(BgraFrame {
            width: 90,
            height: 160,
            data: vec![255; 90 * 160 * 4],
        })
        .expect("the frame should be cropped");
        assert_eq!((thumbnail.width, thumbnail.height), (90, 90));
    }
}
