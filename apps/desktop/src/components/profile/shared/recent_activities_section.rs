use gpui::{AnyElement, App, FontWeight, Pixels, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::presence::{
    PresenceActivity, format_activity_primary, format_activity_secondary,
};
use mutualzz_client::recent_activity::{
    RecentActivity, recent_activity_time_line, recent_activity_type_label,
    visible_recent_activities,
};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, PaperProps, Skeleton, SkeletonLength, SkeletonProps, SkeletonVariant,
    StyledTypography,
};
use mutualzz_ui_core::{TypographyLevel, theme_spacing, with_alpha};

use crate::components::paper::{self, paper};
use crate::components::presence::activities_list::ToggleExpanded;
use crate::components::presence::activity_icon::activity_icon_rounded;
use mutualzz_ui::StyledNumerals;

const CARD_RADIUS: f32 = 8.0;
const CARD_ELEVATION: u8 = 1;
const ICON_RADIUS: f32 = 8.0;
const SCRIM_SURFACE_ALPHA: u8 = 72;
const SCRIM_BORDER_ALPHA: u8 = 15;
const HOVER_BORDER_ALPHA: u8 = 27;
const SMALL_TEXT_SIZE: f32 = 10.4;
const TYPE_LABEL_OPACITY: f32 = 0.65;
const SECONDARY_OPACITY: f32 = 0.7;
const TIME_OPACITY: f32 = 0.55;
const EMPTY_OPACITY: f32 = 0.55;
const COLLAPSE_OPACITY: f32 = 0.65;
const CARET_SIZE: f32 = 12.0;
const SKELETON_ROWS: [f32; 2] = [0.55, 0.45];
const SKELETON_SUBLINE_WIDTH: f32 = 0.35;
const SKELETON_TITLE_FONT: f32 = 13.0;
const SKELETON_SUBLINE_FONT: f32 = 11.0;

pub struct RecentActivitiesProps<'a> {
    pub id: SharedString,
    pub rows: Option<&'a [RecentActivity]>,
    pub live: &'a [PresenceActivity],
    pub hidden_types: &'a [&'static str],
    pub icon_size: f32,
    pub show_empty: bool,
    pub compact: bool,
    pub expanded: bool,
    pub now_ms: i64,
    pub on_toggle: ToggleExpanded,
    pub scale: f32,
}

fn scaled(value: f32, scale: f32) -> Pixels {
    px(value * scale)
}

fn spacing(factor: f32, scale: f32) -> Pixels {
    theme_spacing(factor) * scale
}

fn body_xs(scale: f32) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_size(scaled(TypographyLevel::BodyXs.style().font_size, scale))
}

fn ellipsis(element: gpui::Div) -> gpui::Div {
    element
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
}

fn card(spacing_factor: f32, scale: f32, cx: &App) -> mutualzz_ui::Surface {
    let theme = cx.theme();
    paper(
        PaperProps {
            elevation: CARD_ELEVATION,
            ..paper::default_props()
        },
        cx,
    )
    .flex_col()
    .gap(spacing(spacing_factor, scale))
    .p(spacing(1.25, scale))
    .rounded(scaled(CARD_RADIUS, scale))
    .min_w_0()
    .bg(with_alpha(
        theme.colors.surface.solid(),
        SCRIM_SURFACE_ALPHA,
    ))
    .border_color(with_alpha(theme.colors.neutral, SCRIM_BORDER_ALPHA))
}

fn skeleton_card(props: &RecentActivitiesProps, cx: &App) -> AnyElement {
    let scale = props.scale;
    let icon_size = props.icon_size * scale;
    card(1.0, scale, cx)
        .children(SKELETON_ROWS.iter().enumerate().map(|(index, width)| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(spacing(1.0, scale))
                .min_w_0()
                .child(Skeleton::new(
                    SharedString::from(format!("{}-skeleton-icon-{index}", props.id)),
                    SkeletonProps {
                        variant: SkeletonVariant::Rounded,
                        width: Some(SkeletonLength::Pixels(icon_size)),
                        height: Some(icon_size),
                        ..SkeletonProps::default()
                    },
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .flex_1()
                        .child(Skeleton::new(
                            SharedString::from(format!("{}-skeleton-title-{index}", props.id)),
                            SkeletonProps {
                                variant: SkeletonVariant::Text,
                                width: Some(SkeletonLength::Fraction(*width)),
                                font_size: Some(SKELETON_TITLE_FONT * scale),
                                ..SkeletonProps::default()
                            },
                        ))
                        .child(Skeleton::new(
                            SharedString::from(format!("{}-skeleton-subline-{index}", props.id)),
                            SkeletonProps {
                                variant: SkeletonVariant::Text,
                                width: Some(SkeletonLength::Fraction(SKELETON_SUBLINE_WIDTH)),
                                font_size: Some(SKELETON_SUBLINE_FONT * scale),
                                ..SkeletonProps::default()
                            },
                        )),
                )
        }))
        .into_any_element()
}

fn activity_line(
    row: &RecentActivity,
    props: &RecentActivitiesProps,
    rest: &RestClient,
    cx: &App,
) -> AnyElement {
    let scale = props.scale;
    let theme = cx.theme();
    let activity = row.to_presence_activity();
    let type_label = recent_activity_type_label(&row.activity_type);
    let primary = format_activity_primary(&activity);
    let secondary = format_activity_secondary(&activity).filter(|_| !props.compact);
    let primary_text = if props.compact {
        format!("{type_label} {primary}")
    } else {
        primary
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(spacing(1.0, scale))
        .min_w_0()
        .child(activity_icon_rounded(
            &activity,
            props.icon_size * scale,
            theme.colors.success,
            ICON_RADIUS * scale,
            rest,
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(spacing(0.15, scale))
                .min_w_0()
                .flex_1()
                .when(!props.compact, |column| {
                    column.child(
                        body_xs(scale)
                            .text_size(scaled(SMALL_TEXT_SIZE, scale))
                            .font_weight(FontWeight::BOLD)
                            .opacity(TYPE_LABEL_OPACITY)
                            .letter_spacing(gpui::LetterSpacing::Em(0.04))
                            .child(type_label.to_uppercase()),
                    )
                })
                .child(ellipsis(
                    body_xs(scale)
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.typography.colors.accent)
                        .child(primary_text),
                ))
                .children(secondary.map(|secondary| {
                    ellipsis(body_xs(scale).opacity(SECONDARY_OPACITY).child(secondary))
                }))
                .child(
                    body_xs(scale)
                        .text_size(scaled(SMALL_TEXT_SIZE, scale))
                        .opacity(TIME_OPACITY)
                        .tabular_numbers()
                        .child(recent_activity_time_line(row, props.now_ms)),
                ),
        )
        .into_any_element()
}

pub fn recent_activities_section(
    props: RecentActivitiesProps,
    rest: &RestClient,
    cx: &App,
) -> Option<AnyElement> {
    let scale = props.scale;
    let Some(rows) = props.rows else {
        return (!props.compact).then(|| skeleton_card(&props, cx));
    };
    let recent: Vec<RecentActivity> = visible_recent_activities(rows, props.live)
        .into_iter()
        .filter(|row| !props.hidden_types.contains(&row.activity_type.as_str()))
        .collect();
    if recent.is_empty() {
        return props.show_empty.then(|| {
            card(0.5, scale, cx)
                .child(
                    body_xs(scale)
                        .opacity(EMPTY_OPACITY)
                        .child(t("settings:profile.blocks.noRecentActivity")),
                )
                .into_any_element()
        });
    }
    let theme = cx.theme();
    let can_collapse = recent.len() > 1;
    let expanded = props.expanded;
    let visible = if can_collapse && !expanded {
        &recent[..1]
    } else {
        &recent[..]
    };
    let hidden_count = recent.len() - 1;
    let lines: Vec<AnyElement> = visible
        .iter()
        .map(|row| activity_line(row, &props, rest, cx))
        .collect();
    let collapse_toggle = props.on_toggle.clone();
    let collapse = can_collapse.then(|| {
        let (label, caret) = if expanded {
            (t("common:activity.showLess").to_owned(), IconName::CaretUp)
        } else {
            (format!("+{hidden_count}"), IconName::CaretDown)
        };
        div()
            .id(SharedString::from(format!("{}-collapse", props.id)))
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(spacing(0.35, scale))
            .opacity(COLLAPSE_OPACITY)
            .child(body_xs(scale).child(label))
            .child(
                Icon::new(caret)
                    .weight(Weight::Bold)
                    .size(scaled(CARET_SIZE, scale)),
            )
            .when(expanded, |control| {
                control
                    .cursor_pointer()
                    .on_click(move |_event, window, cx| {
                        cx.stop_propagation();
                        collapse_toggle(window, cx);
                    })
            })
    });
    let neutral_hover = with_alpha(theme.colors.neutral, HOVER_BORDER_ALPHA);
    let on_toggle = props.on_toggle.clone();
    Some(
        card(1.0, scale, cx)
            .id(props.id.clone())
            .when(can_collapse, |card| {
                card.hover(move |card| card.border_color(neutral_hover))
            })
            .when(can_collapse && !expanded, |card| {
                card.cursor_pointer().on_click(move |_event, window, cx| {
                    cx.stop_propagation();
                    on_toggle(window, cx);
                })
            })
            .children(lines)
            .children(collapse)
            .into_any_element(),
    )
}
