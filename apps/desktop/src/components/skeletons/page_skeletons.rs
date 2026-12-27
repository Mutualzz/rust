use gpui::{AnyElement, SharedString, div, prelude::*, px};
use mutualzz_ui::{Skeleton, SkeletonLength, SkeletonProps, SkeletonVariant};
use mutualzz_ui_core::theme_spacing;

const TILE_HEIGHTS: [f32; 8] = [100.0, 140.0, 120.0, 90.0, 130.0, 110.0, 95.0, 125.0];

pub struct TileGridSkeleton {
    pub id: SharedString,
    pub label: SharedString,
    pub count: usize,
    pub columns: usize,
    pub gap: f32,
}

impl TileGridSkeleton {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            count: 8,
            columns: 2,
            gap: 1.0,
        }
    }
}

pub fn tile_grid_skeleton(props: TileGridSkeleton) -> AnyElement {
    let TileGridSkeleton {
        id,
        label,
        count,
        columns,
        gap,
    } = props;
    let indexes: Vec<usize> = (0..count).collect();
    crate::components::skeletons::skeleton_group::loading_status(
        SharedString::from(format!("{id}-status")),
        label,
    )
    .flex()
    .flex_col()
    .gap(theme_spacing(gap))
    .pt(theme_spacing(1.0))
    .pb(theme_spacing(2.0))
    .children(indexes.chunks(columns.max(1)).map(|row| {
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(theme_spacing(gap))
            .children(row.iter().map(|index| {
                div().flex_1().min_w_0().child(Skeleton::new(
                    SharedString::from(format!("{id}-{index}")),
                    SkeletonProps {
                        variant: SkeletonVariant::Rounded,
                        width: Some(SkeletonLength::Fraction(1.0)),
                        height: Some(TILE_HEIGHTS[index % TILE_HEIGHTS.len()]),
                        ..SkeletonProps::default()
                    },
                ))
            }))
    }))
    .into_any_element()
}

const CHANNEL_HEADER_HEIGHT: f32 = 48.0;
const CHANNEL_ICON_SIZE: f32 = 20.0;
const CHANNEL_NAME_WIDTH: f32 = 140.0;
const CHANNEL_NAME_FONT_SIZE: f32 = 15.0;
const COMPOSER_HEIGHT: f32 = 44.0;

pub fn channel_view_skeleton(label: impl Into<SharedString>, cx: &gpui::App) -> AnyElement {
    let label = label.into();
    use crate::components::paper::{self, paper};
    use crate::components::skeletons::message_skeleton::{
        INITIAL_GROUP_COUNT, message_list_skeleton,
    };
    use mutualzz_ui_core::theme_spacing;
    paper(
        mutualzz_ui::PaperProps {
            elevation: 0,
            surface_role: mutualzz_ui::has_wallpaper().then_some(
                mutualzz_ui_core::SurfaceRole::Wallpaper(
                    mutualzz_ui_core::WallpaperSurfaceRole::Content,
                ),
            ),
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .flex_1()
    .min_w_0()
    .overflow_hidden()
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .px(theme_spacing(2.0))
            .h(px(CHANNEL_HEADER_HEIGHT))
            .flex_none()
            .child(Skeleton::new(
                "channel-view-skeleton-icon",
                SkeletonProps {
                    variant: SkeletonVariant::Rounded,
                    width: Some(SkeletonLength::Pixels(CHANNEL_ICON_SIZE)),
                    height: Some(CHANNEL_ICON_SIZE),
                    ..SkeletonProps::default()
                },
            ))
            .child(Skeleton::new(
                "channel-view-skeleton-name",
                SkeletonProps {
                    width: Some(SkeletonLength::Pixels(CHANNEL_NAME_WIDTH)),
                    font_size: Some(CHANNEL_NAME_FONT_SIZE),
                    ..SkeletonProps::default()
                },
            )),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .justify_end()
            .overflow_hidden()
            .px(theme_spacing(1.0))
            .pb(theme_spacing(2.0))
            .child(message_list_skeleton(
                "channel-view",
                label,
                INITIAL_GROUP_COUNT,
            )),
    )
    .child(
        div()
            .flex()
            .px(theme_spacing(2.0))
            .pb(theme_spacing(2.0))
            .flex_none()
            .child(Skeleton::new(
                "channel-view-skeleton-composer",
                SkeletonProps {
                    variant: SkeletonVariant::Rounded,
                    width: Some(SkeletonLength::Fraction(1.0)),
                    height: Some(COMPOSER_HEIGHT),
                    ..SkeletonProps::default()
                },
            )),
    )
    .into_any_element()
}
