use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use mutualzz_ui::{
    PaperProps, PaperVariant, Skeleton, SkeletonLength, SkeletonProps, SkeletonVariant,
};
use mutualzz_ui_core::theme_spacing;

use crate::components::paper::{self, paper};
use crate::components::skeletons::skeleton_group::{pick_text_width, skeleton_group};

const ROW_RADIUS: f32 = 10.0;
const FIRST_LINE_FONT_SIZE: f32 = 14.0;
const LINE_FONT_SIZE: f32 = 12.0;
const FIRST_LINE_MAX_WIDTH: f32 = 0.5;
const ACTION_WIDTH: f32 = 72.0;
const ACTION_HEIGHT: f32 = 28.0;
const LIST_SPACING: f32 = 0.75;
const LEADING_SIZE: f32 = 36.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListRowSkeletonLeading {
    #[default]
    None,
    Avatar,
    Icon,
}

#[derive(Debug, Clone, Copy)]
pub struct ListRowSkeletonProps {
    pub leading: ListRowSkeletonLeading,
    pub lines: usize,
    pub action: bool,
}

impl Default for ListRowSkeletonProps {
    fn default() -> Self {
        Self {
            leading: ListRowSkeletonLeading::None,
            lines: 2,
            action: false,
        }
    }
}

pub fn list_row_skeleton(
    id: &str,
    index: usize,
    props: ListRowSkeletonProps,
    cx: &App,
) -> AnyElement {
    let lines = (0..props.lines).map(|line_index| {
        let (width, font_size) = if line_index == 0 {
            (
                pick_text_width(index, 3).min(FIRST_LINE_MAX_WIDTH),
                FIRST_LINE_FONT_SIZE,
            )
        } else {
            (pick_text_width(index, line_index), LINE_FONT_SIZE)
        };
        Skeleton::new(
            SharedString::from(format!("{id}-{index}-line-{line_index}")),
            SkeletonProps {
                variant: SkeletonVariant::Text,
                width: Some(SkeletonLength::Fraction(width)),
                font_size: Some(font_size),
                ..SkeletonProps::default()
            },
        )
    });
    paper(
        PaperProps {
            variant: PaperVariant::Soft,
            ..paper::default_props()
        },
        cx,
    )
    .flex_row()
    .items_center()
    .gap(theme_spacing(1.5))
    .p(theme_spacing(1.5))
    .rounded(px(ROW_RADIUS))
    .when(props.leading == ListRowSkeletonLeading::Avatar, |row| {
        row.child(Skeleton::new(
            SharedString::from(format!("{id}-{index}-leading")),
            SkeletonProps {
                variant: SkeletonVariant::Circular,
                width: Some(SkeletonLength::Pixels(LEADING_SIZE)),
                height: Some(LEADING_SIZE),
                ..SkeletonProps::default()
            },
        ))
    })
    .when(props.leading == ListRowSkeletonLeading::Icon, |row| {
        row.child(Skeleton::new(
            SharedString::from(format!("{id}-{index}-leading")),
            SkeletonProps {
                variant: SkeletonVariant::Rounded,
                width: Some(SkeletonLength::Pixels(LEADING_SIZE)),
                height: Some(LEADING_SIZE),
                ..SkeletonProps::default()
            },
        ))
    })
    .child(div().flex().flex_col().flex_1().min_w_0().children(lines))
    .when(props.action, |row| {
        row.child(Skeleton::new(
            SharedString::from(format!("{id}-{index}-action")),
            SkeletonProps {
                variant: SkeletonVariant::Rounded,
                width: Some(SkeletonLength::Pixels(ACTION_WIDTH)),
                height: Some(ACTION_HEIGHT),
                ..SkeletonProps::default()
            },
        ))
    })
    .into_any_element()
}

pub fn list_skeleton(
    id: &'static str,
    label: impl Into<SharedString>,
    count: usize,
    props: ListRowSkeletonProps,
    cx: &App,
) -> impl IntoElement {
    skeleton_group(id, label, count, LIST_SPACING, move |index| {
        list_row_skeleton(id, index, props, cx)
    })
}
