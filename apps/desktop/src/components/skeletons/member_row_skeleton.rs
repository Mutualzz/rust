use gpui::{AnyElement, SharedString, div, prelude::*, px};
use mutualzz_ui::{Skeleton, SkeletonLength, SkeletonProps, SkeletonVariant};
use mutualzz_ui_core::theme_spacing;

use crate::components::skeletons::skeleton_group::{pick_name_width, skeleton_group};

const AVATAR_SIZE: f32 = 36.0;
const ROW_MAX_WIDTH: f32 = 224.0;
const NAME_FONT_SIZE: f32 = 14.0;
const STATUS_FONT_SIZE: f32 = 11.0;
const STATUS_WIDTH_REDUCTION: f32 = 16.0;
const PLACEHOLDER_ROWS: usize = 12;
const PLACEHOLDER_TITLE_WIDTH: f32 = 120.0;
const PLACEHOLDER_TITLE_FONT_SIZE: f32 = 12.0;
const PLACEHOLDER_TITLE_GAP: f32 = 2.0;
const PLACEHOLDER_PADDING_TOP: f32 = 6.0;
const PLACEHOLDER_PADDING_SIDE: f32 = 2.0;
const PLACEHOLDER_SPACING: f32 = 1.25;

pub fn member_row_skeleton(index: usize) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.75))
        .p(theme_spacing(1.0))
        .max_w(px(ROW_MAX_WIDTH))
        .child(Skeleton::new(
            SharedString::from(format!("member-row-skeleton-{index}-avatar")),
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
                .child(Skeleton::new(
                    SharedString::from(format!("member-row-skeleton-{index}-name")),
                    SkeletonProps {
                        width: Some(SkeletonLength::Pixels(pick_name_width(index, 0))),
                        font_size: Some(NAME_FONT_SIZE),
                        ..SkeletonProps::default()
                    },
                ))
                .when(index % 3 == 1, |column| {
                    column.child(Skeleton::new(
                        SharedString::from(format!("member-row-skeleton-{index}-status")),
                        SkeletonProps {
                            width: Some(SkeletonLength::Pixels(
                                pick_name_width(index, 2) - STATUS_WIDTH_REDUCTION,
                            )),
                            font_size: Some(STATUS_FONT_SIZE),
                            ..SkeletonProps::default()
                        },
                    ))
                }),
        )
        .into_any_element()
}

pub fn member_list_placeholder(label: impl Into<SharedString>) -> AnyElement {
    div()
        .pt(theme_spacing(PLACEHOLDER_PADDING_TOP))
        .px(theme_spacing(PLACEHOLDER_PADDING_SIDE))
        .child(
            div()
                .mb(theme_spacing(PLACEHOLDER_TITLE_GAP))
                .ml(theme_spacing(PLACEHOLDER_TITLE_GAP))
                .child(Skeleton::new(
                    "member-list-placeholder-title",
                    SkeletonProps {
                        width: Some(SkeletonLength::Pixels(PLACEHOLDER_TITLE_WIDTH)),
                        font_size: Some(PLACEHOLDER_TITLE_FONT_SIZE),
                        ..SkeletonProps::default()
                    },
                )),
        )
        .child(skeleton_group(
            "member-list-placeholder-rows",
            label,
            PLACEHOLDER_ROWS,
            PLACEHOLDER_SPACING,
            member_row_skeleton,
        ))
        .into_any_element()
}
