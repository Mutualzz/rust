use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_ui::Tooltip;

const MESSAGE_STICKER_SIZE: f32 = 160.0;

pub fn message_sticker(
    key: &str,
    sticker: &mutualzz_protocol::Expression,
    rest: &RestClient,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let accessible_label = sticker
        .details
        .description
        .clone()
        .filter(|description| !description.is_empty())
        .unwrap_or_else(|| sticker.name.clone());
    let image = div()
        .id(SharedString::from(format!(
            "message-sticker-image-{key}-{}",
            sticker.id
        )))
        .role(gpui::accesskit::Role::Image)
        .aria_label(accessible_label)
        .child(
            gpui::img(rest.expression_url(sticker))
                .size(px(MESSAGE_STICKER_SIZE))
                .object_fit(gpui::ObjectFit::Contain),
        )
        .into_any_element();
    Tooltip::new(
        SharedString::from(format!("message-sticker-tooltip-{key}-{}", sticker.id)),
        crate::components::tooltip::props(sticker.name.clone()),
    )
    .child(
        crate::components::markdown::emoji_preview::emoji_with_preview(
            SharedString::from(format!("message-sticker-{key}-{}", sticker.id)),
            image,
            Some(
                crate::components::markdown::emoji_preview::EmojiPreview::Sticker(sticker.clone()),
            ),
            rest,
            window,
            cx,
        ),
    )
    .into_any_element()
}
