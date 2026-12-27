use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use mutualzz_ui::{ActiveTheme, Skeleton, SkeletonLength, SkeletonProps, SkeletonVariant};
use mutualzz_ui_core::{theme_spacing, with_alpha};

use crate::components::paper::{self, paper};
use crate::components::skeletons::skeleton_group::{pick_text_width, skeleton_group};

const CARD_RADIUS: f32 = 10.0;
const CARD_BORDER_ALPHA: u8 = 25;
const ICON_SIZE: f32 = 32.0;
const TITLE_FONT_SIZE: f32 = 13.0;
const TITLE_MAX_WIDTH: f32 = 0.45;
const SUBTITLE_FONT_SIZE: f32 = 11.0;
const SUBTITLE_WIDTH: f32 = 0.25;
const LINE_FONT_SIZE: f32 = 13.0;
const LIST_COUNT: usize = 4;
const LIST_SPACING: f32 = 1.25;

fn text_line(id: String, width: f32, font_size: f32) -> Skeleton {
    Skeleton::new(
        SharedString::from(id),
        SkeletonProps {
            width: Some(SkeletonLength::Fraction(width)),
            font_size: Some(font_size),
            ..SkeletonProps::default()
        },
    )
}

pub fn inbox_card_skeleton(index: usize, cx: &App) -> AnyElement {
    let border = with_alpha(cx.theme().colors.neutral, CARD_BORDER_ALPHA);
    paper(paper::default_props(), cx)
        .flex_col()
        .flex_none()
        .rounded(px(CARD_RADIUS))
        .border_1()
        .border_color(border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .px(theme_spacing(2.0))
                .py(theme_spacing(1.5))
                .child(Skeleton::new(
                    SharedString::from(format!("inbox-card-skeleton-{index}-icon")),
                    SkeletonProps {
                        variant: SkeletonVariant::Circular,
                        width: Some(SkeletonLength::Pixels(ICON_SIZE)),
                        height: Some(ICON_SIZE),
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
                            format!("inbox-card-skeleton-{index}-title"),
                            pick_text_width(index, 3).min(TITLE_MAX_WIDTH),
                            TITLE_FONT_SIZE,
                        ))
                        .child(text_line(
                            format!("inbox-card-skeleton-{index}-subtitle"),
                            SUBTITLE_WIDTH,
                            SUBTITLE_FONT_SIZE,
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .px(theme_spacing(2.0))
                .pb(theme_spacing(1.75))
                .child(text_line(
                    format!("inbox-card-skeleton-{index}-line-0"),
                    pick_text_width(index, 0),
                    LINE_FONT_SIZE,
                ))
                .when(index.is_multiple_of(2), |body| {
                    body.child(text_line(
                        format!("inbox-card-skeleton-{index}-line-1"),
                        pick_text_width(index, 1),
                        LINE_FONT_SIZE,
                    ))
                }),
        )
        .into_any_element()
}

pub fn inbox_list_skeleton(label: impl Into<SharedString>, cx: &App) -> AnyElement {
    skeleton_group(
        "inbox-list-skeleton",
        label,
        LIST_COUNT,
        LIST_SPACING,
        |index| inbox_card_skeleton(index, cx),
    )
    .into_any_element()
}
