use gpui::{AnyElement, App, ObjectFit, Window, div, img, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{PaperProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, parse_css_color};

use super::rotated_layer::{RotatedLayer, rotated_layer};
use super::{BlockContext, BlockFrame, element_key, full_block};
use crate::components::paper::{self, paper};
use crate::stores::expression_store::{ExpressionLookup, lookup};

const STICKER_RENDER_SIZE: u32 = 256;
const PLACEHOLDER_OPACITY: f32 = 0.45;
const PLACEHOLDER_PADDING: f32 = 3.0;
const PLACEHOLDER_ICON_SIZE: f32 = 28.0;
const PAPER_ELEVATION: i8 = 1;
const PAPER_ELEVATION_EMBOSSED: i8 = 5;

pub fn sticker_block(
    expression_id: &str,
    background_color: Option<&str>,
    frame: &BlockFrame,
    context: &BlockContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let expression_id = expression_id.trim();
    let sticker = if expression_id.is_empty() {
        None
    } else {
        match lookup(expression_id, context.rest, cx) {
            ExpressionLookup::Found(expression) => Some(expression),
            ExpressionLookup::Pending | ExpressionLookup::Missing => None,
        }
    };
    let background = background_color
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .and_then(parse_css_color);
    if let Some(sticker) = sticker {
        let url = context.rest.sticker_url(&sticker, STICKER_RENDER_SIZE);
        if let Some(degrees) = frame.rotation {
            return rotated_layer(
                element_key(context, "sticker-rotation"),
                RotatedLayer {
                    url: Some(url),
                    cover: false,
                    crop: Default::default(),
                    background,
                    degrees,
                },
                frame,
                window,
                cx,
            );
        }
        return full_block()
            .items_center()
            .justify_center()
            .rounded(frame.radius())
            .overflow_hidden()
            .when_some(background, |shell, background| shell.bg(background))
            .child(
                img(url)
                    .rounded(frame.radius())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element();
    }
    let scale = frame.scale;
    super::without_outline(
        paper(
            PaperProps {
                elevation: paper::embossed(PAPER_ELEVATION_EMBOSSED, PAPER_ELEVATION),
                ..paper::default_props()
            },
            cx,
        ),
        frame,
    )
    .relative()
    .size_full()
    .items_center()
    .justify_center()
    .rounded(frame.radius())
    .overflow_hidden()
    .children(background.map(|background| div().absolute().inset_0().bg(background)))
    .child(
        div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(scale.spacing(0.75))
            .p(scale.spacing(PLACEHOLDER_PADDING))
            .opacity(PLACEHOLDER_OPACITY)
            .text_center()
            .child(
                Icon::new(IconName::Sticker)
                    .weight(Weight::Fill)
                    .size(scale.px(PLACEHOLDER_ICON_SIZE)),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_size(scale.px(TypographyLevel::BodyXs.style().font_size))
                    .child(if expression_id.is_empty() {
                        t("settings:profile.inspector.chooseSticker")
                    } else {
                        t("settings:profile.blocks.stickerUnavailable")
                    }),
            ),
    )
    .into_any_element()
}
