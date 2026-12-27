use gpui::{AnyElement, SharedString, div, prelude::*, px};
use mutualzz_ui::{Skeleton, SkeletonLength, SkeletonProps, SkeletonVariant};
use mutualzz_ui_core::theme_spacing;

use crate::components::skeletons::skeleton_group::{
    pick_name_width, pick_text_width, skeleton_group,
};

const AVATAR_COLUMN_WIDTH: f32 = 62.0;
const AVATAR_SIZE: f32 = 40.0;
const AVATAR_TOP_PADDING: f32 = 2.0;
const NAME_FONT_SIZE: f32 = 15.0;
const TIMESTAMP_WIDTH: f32 = 56.0;
const TIMESTAMP_FONT_SIZE: f32 = 11.0;
const LINE_FONT_SIZE: f32 = 14.0;
const MEDIA_WIDTH: f32 = 280.0;
const MEDIA_HEIGHT: f32 = 160.0;
const GROUP_SPACING: f32 = 1.5;
pub const INITIAL_GROUP_COUNT: usize = 8;
pub const MORE_HISTORY_GROUP_COUNT: usize = 3;

fn skeleton(id: String, props: SkeletonProps) -> Skeleton {
    Skeleton::new(SharedString::from(id), props)
}

pub fn message_group_skeleton(id_prefix: &str, index: usize) -> AnyElement {
    let prefix = format!("{id_prefix}-message-skeleton-{index}");
    let line_count = (index % 3) + 1;
    let has_media = index % 5 == 3;
    div()
        .flex()
        .flex_row()
        .py(theme_spacing(0.5))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .w(px(AVATAR_COLUMN_WIDTH))
                .flex_none()
                .pt(px(AVATAR_TOP_PADDING))
                .child(skeleton(
                    format!("{prefix}-avatar"),
                    SkeletonProps {
                        variant: SkeletonVariant::Circular,
                        width: Some(SkeletonLength::Pixels(AVATAR_SIZE)),
                        height: Some(AVATAR_SIZE),
                        ..SkeletonProps::default()
                    },
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .pr(theme_spacing(6.0))
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .child(skeleton(
                            format!("{prefix}-name"),
                            SkeletonProps {
                                width: Some(SkeletonLength::Pixels(pick_name_width(index, 0))),
                                font_size: Some(NAME_FONT_SIZE),
                                ..SkeletonProps::default()
                            },
                        ))
                        .child(skeleton(
                            format!("{prefix}-time"),
                            SkeletonProps {
                                width: Some(SkeletonLength::Pixels(TIMESTAMP_WIDTH)),
                                font_size: Some(TIMESTAMP_FONT_SIZE),
                                ..SkeletonProps::default()
                            },
                        )),
                )
                .children((0..line_count).map(|line_index| {
                    skeleton(
                        format!("{prefix}-line-{line_index}"),
                        SkeletonProps {
                            width: Some(SkeletonLength::Fraction(pick_text_width(
                                index, line_index,
                            ))),
                            font_size: Some(LINE_FONT_SIZE),
                            ..SkeletonProps::default()
                        },
                    )
                }))
                .when(has_media, |column| {
                    column.child(div().flex().max_w_full().child(skeleton(
                        format!("{prefix}-media"),
                        SkeletonProps {
                            variant: SkeletonVariant::Rounded,
                            width: Some(SkeletonLength::Pixels(MEDIA_WIDTH)),
                            height: Some(MEDIA_HEIGHT),
                            ..SkeletonProps::default()
                        },
                    )))
                }),
        )
        .into_any_element()
}

pub fn message_list_skeleton(
    id_prefix: &str,
    label: impl Into<SharedString>,
    count: usize,
) -> AnyElement {
    let group_id = SharedString::from(format!("{id_prefix}-message-list-skeleton"));
    skeleton_group(group_id, label, count, GROUP_SPACING, |index| {
        message_group_skeleton(id_prefix, index)
    })
    .into_any_element()
}
