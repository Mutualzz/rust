use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use mutualzz_ui::{PaperProps, Skeleton, SkeletonLength, SkeletonProps, SkeletonVariant};
use mutualzz_ui_core::theme_spacing;

use crate::components::paper::{self, paper};
use crate::components::skeletons::skeleton_group::{
    loading_status, pick_name_width, pick_text_width,
};

const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION_EMBOSSED: i8 = 4;
const AVATAR_SIZE: f32 = 40.0;
const NAME_FONT_SIZE: f32 = 15.0;
const TIME_FONT_SIZE: f32 = 11.0;
const TIME_WIDTH: f32 = 72.0;
const MEDIA_HEIGHT: f32 = 240.0;
const ACTION_HEIGHT: f32 = 28.0;

fn skeleton(id: SharedString, props: SkeletonProps) -> AnyElement {
    Skeleton::new(id, props).into_any_element()
}

fn text_line(id: SharedString, width: SkeletonLength, font_size: f32) -> AnyElement {
    skeleton(
        id,
        SkeletonProps {
            width: Some(width),
            font_size: Some(font_size),
            ..SkeletonProps::default()
        },
    )
}

fn header_skeleton(prefix: &str, index: usize) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.25))
        .child(skeleton(
            SharedString::from(format!("{prefix}-avatar")),
            SkeletonProps {
                variant: SkeletonVariant::Circular,
                width: Some(SkeletonLength::Pixels(AVATAR_SIZE)),
                height: Some(AVATAR_SIZE),
                ..SkeletonProps::default()
            },
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(text_line(
                    SharedString::from(format!("{prefix}-name")),
                    SkeletonLength::Pixels(pick_name_width(index, 0)),
                    NAME_FONT_SIZE,
                ))
                .child(text_line(
                    SharedString::from(format!("{prefix}-time")),
                    SkeletonLength::Pixels(TIME_WIDTH),
                    TIME_FONT_SIZE,
                )),
        )
        .into_any_element()
}

fn action_skeleton(id: SharedString, width: f32) -> AnyElement {
    skeleton(
        id,
        SkeletonProps {
            variant: SkeletonVariant::Rounded,
            width: Some(SkeletonLength::Pixels(width)),
            height: Some(ACTION_HEIGHT),
            ..SkeletonProps::default()
        },
    )
}

fn card_paper(cx: &App) -> mutualzz_ui::Surface {
    paper(
        PaperProps {
            elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, 0),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .w_full()
    .overflow_hidden()
    .rounded(px(CARD_RADIUS))
}

pub fn post_card_skeleton(index: usize, cx: &App) -> AnyElement {
    let prefix = format!("post-skeleton-{index}");
    let has_media = index % 2 == 1;
    card_paper(cx)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .p(theme_spacing(3.0))
                .w_full()
                .child(header_skeleton(&prefix, index))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(text_line(
                            SharedString::from(format!("{prefix}-line-1")),
                            SkeletonLength::Fraction(pick_text_width(index, 6)),
                            NAME_FONT_SIZE,
                        ))
                        .child(text_line(
                            SharedString::from(format!("{prefix}-line-2")),
                            SkeletonLength::Fraction(pick_text_width(index, 2)),
                            NAME_FONT_SIZE,
                        ))
                        .when(!has_media, |lines| {
                            lines.child(text_line(
                                SharedString::from(format!("{prefix}-line-3")),
                                SkeletonLength::Fraction(pick_text_width(index, 3)),
                                NAME_FONT_SIZE,
                            ))
                        }),
                )
                .when(has_media, |card| {
                    card.child(skeleton(
                        SharedString::from(format!("{prefix}-media")),
                        SkeletonProps {
                            variant: SkeletonVariant::Rounded,
                            width: Some(SkeletonLength::Fraction(1.0)),
                            height: Some(MEDIA_HEIGHT),
                            ..SkeletonProps::default()
                        },
                    ))
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(theme_spacing(1.5))
                        .child(action_skeleton(
                            SharedString::from(format!("{prefix}-a1")),
                            56.0,
                        ))
                        .child(action_skeleton(
                            SharedString::from(format!("{prefix}-a2")),
                            56.0,
                        ))
                        .child(action_skeleton(
                            SharedString::from(format!("{prefix}-a3")),
                            40.0,
                        )),
                ),
        )
        .into_any_element()
}

pub fn post_list_skeleton(label: impl Into<SharedString>, count: usize, cx: &App) -> AnyElement {
    loading_status("post-list-skeleton", label)
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .children((0..count).map(|index| post_card_skeleton(index, cx)))
        .into_any_element()
}

const COMMENT_AVATAR_SIZE: f32 = 32.0;
const COMMENT_FONT_SIZE: f32 = 13.0;

pub fn comment_skeleton(index: usize) -> AnyElement {
    let prefix = format!("comment-skeleton-{index}");
    div()
        .flex()
        .flex_row()
        .gap(theme_spacing(1.25))
        .child(skeleton(
            SharedString::from(format!("{prefix}-avatar")),
            SkeletonProps {
                variant: SkeletonVariant::Circular,
                width: Some(SkeletonLength::Pixels(COMMENT_AVATAR_SIZE)),
                height: Some(COMMENT_AVATAR_SIZE),
                ..SkeletonProps::default()
            },
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(text_line(
                    SharedString::from(format!("{prefix}-name")),
                    SkeletonLength::Pixels(pick_name_width(index, 1)),
                    COMMENT_FONT_SIZE,
                ))
                .child(text_line(
                    SharedString::from(format!("{prefix}-line-1")),
                    SkeletonLength::Fraction(pick_text_width(index, 0)),
                    COMMENT_FONT_SIZE,
                ))
                .when(index.is_multiple_of(2), |lines| {
                    lines.child(text_line(
                        SharedString::from(format!("{prefix}-line-2")),
                        SkeletonLength::Fraction(pick_text_width(index, 4)),
                        COMMENT_FONT_SIZE,
                    ))
                }),
        )
        .into_any_element()
}

pub fn comment_list_skeleton(label: impl Into<SharedString>, count: usize) -> AnyElement {
    loading_status("comment-list-skeleton", label)
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .w_full()
        .children((0..count).map(comment_skeleton))
        .into_any_element()
}

const EMBED_LINE_FONT_SIZE: f32 = 13.0;
const EMBED_FIRST_LINE_WIDTH: f32 = 0.9;
const EMBED_SECOND_LINE_WIDTH: f32 = 0.6;

pub fn post_embed_skeleton(id_prefix: &str) -> AnyElement {
    let prefix = format!("{id_prefix}-post-embed-skeleton");
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(header_skeleton(&prefix, 0))
        .child(
            div()
                .flex()
                .flex_col()
                .child(text_line(
                    SharedString::from(format!("{prefix}-line-0")),
                    SkeletonLength::Fraction(EMBED_FIRST_LINE_WIDTH),
                    EMBED_LINE_FONT_SIZE,
                ))
                .child(text_line(
                    SharedString::from(format!("{prefix}-line-1")),
                    SkeletonLength::Fraction(EMBED_SECOND_LINE_WIDTH),
                    EMBED_LINE_FONT_SIZE,
                )),
        )
        .into_any_element()
}
