use gpui::{AnyElement, App, ObjectFit, Window, prelude::*, rgba};
use mutualzz_client::profile::image::{
    is_profile_image_video_url, resolve_profile_image_block_url,
};
use mutualzz_ui_core::parse_css_color;

use super::media::ProfileMedia;
use super::rotated_layer::{RotatedLayer, rotated_layer};
use super::{BlockContext, BlockFrame, element_key, full_block};

const DEFAULT_BACKGROUND: u32 = 0x00000026;

pub fn image_block(
    source: &str,
    object_fit: Option<&str>,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let url = resolve_profile_image_block_url(source, |hash, animated| {
        context
            .rest
            .profile_block_image_url(context.owner_id, hash, animated)
    });
    let background = background_color
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(parse_css_color)
        .unwrap_or_else(|| rgba(DEFAULT_BACKGROUND).into());
    let cover = object_fit != Some("contain");
    if let Some(degrees) = frame.rotation {
        return rotated_layer(
            element_key(context, "image-rotation"),
            RotatedLayer {
                url: url.filter(|url| !is_profile_image_video_url(url)),
                cover,
                background: Some(background),
                degrees,
            },
            frame,
            window,
            cx,
        );
    }
    let fit = if cover {
        ObjectFit::Cover
    } else {
        ObjectFit::Contain
    };
    full_block()
        .items_center()
        .justify_center()
        .rounded(frame.radius())
        .overflow_hidden()
        .bg(background)
        .children(url.map(|url| {
            ProfileMedia::new(element_key(context, "image-media"), url)
                .object_fit(fit)
                .rounded(frame.radius())
                .size_full()
        }))
        .into_any_element()
}
