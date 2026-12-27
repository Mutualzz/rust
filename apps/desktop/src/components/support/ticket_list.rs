use gpui::{AnyElement, App, div, prelude::*};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::SupportAction;
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};

const PADDING: f32 = 2.5;
const GAP: f32 = 0.5;
const SKELETON_COUNT: usize = 5;
const EMPTY_PADDING_Y: f32 = 6.0;
const EMPTY_PADDING_X: f32 = 3.0;
const LOAD_MORE_MARGIN: f32 = 2.0;

pub struct TicketListProps {
    pub id: &'static str,
    pub leading: Option<AnyElement>,
    pub rows: Vec<AnyElement>,
    pub loading: bool,
    pub loading_more: bool,
    pub loading_label: String,
    pub empty_label: String,
    pub load_more_label: String,
    pub on_load_more: Option<SupportAction>,
}

pub fn ticket_list(props: TicketListProps, cx: &App) -> AnyElement {
    let empty = !props.loading && props.rows.is_empty();
    let skeleton_label = props.loading_label.clone();
    let load_more = props.on_load_more.map(|on_load_more| {
        div()
            .flex()
            .flex_none()
            .justify_center()
            .mt(theme_spacing(LOAD_MORE_MARGIN))
            .child(
                Button::new(
                    "ticket-list-load-more",
                    if props.loading_more {
                        props.loading_label
                    } else {
                        props.load_more_label
                    },
                    ButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        variant: Variant::Soft,
                        color: Color::Neutral.into(),
                        disabled: props.loading_more,
                        ..ButtonProps::default()
                    },
                )
                .on_click(move |_event, window, cx| on_load_more(window, cx)),
            )
    });
    div()
        .id(props.id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(theme_spacing(PADDING))
        .gap(theme_spacing(GAP))
        .children(props.leading)
        .when(props.loading, |list| {
            list.child(list_skeleton(
                "ticket-list-skeleton",
                skeleton_label,
                SKELETON_COUNT,
                ListRowSkeletonProps {
                    leading: ListRowSkeletonLeading::Icon,
                    ..ListRowSkeletonProps::default()
                },
                cx,
            ))
        })
        .when(empty, |list| {
            list.child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(cx.theme().typography.colors.muted)
                    .text_center()
                    .px(theme_spacing(EMPTY_PADDING_X))
                    .py(theme_spacing(EMPTY_PADDING_Y))
                    .child(props.empty_label),
            )
        })
        .children(props.rows)
        .children(load_more)
        .into_any_element()
}
