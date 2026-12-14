use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px, relative};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography, icon_slot};
use mutualzz_ui_core::{ColorValue, TypographyLevel, theme_spacing, with_alpha};

use crate::components::channel::channel_list_item::ChannelClickHandler;
use crate::components::paper::paper;
use crate::components::unread_indicator::unread_indicator;

const CONNECTOR_ALPHA: u8 = 45;
const CONNECTOR_INSET: f32 = 7.0;
const CONNECTOR_WIDTH: f32 = 2.0;
const CONNECTOR_RADIUS: f32 = 8.0;
const ROW_RADIUS: f32 = 6.0;
const ICON_SIZE: f32 = 14.0;
const NAME_WEIGHT: f32 = 500.0;
const EMPHASIZED_WEIGHT: f32 = 700.0;

#[derive(Debug, Clone)]
pub struct ChannelThreadEntry {
    pub id: String,
    pub name: String,
    pub is_forum_post: bool,
    pub is_unread: bool,
    pub mention_count: u32,
    pub active: bool,
    pub open_in_panel: bool,
}

fn connector_left() -> gpui::Pixels {
    theme_spacing(1.5) + px(CONNECTOR_INSET)
}

fn thread_row(
    thread: ChannelThreadEntry,
    on_open_thread: ChannelClickHandler,
    cx: &App,
) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let highlighted = thread.active || thread.open_in_panel;
    let emphasized = thread.is_unread || highlighted;
    let divider = mutualzz_ui_core::wallpaper_divider(cx.theme());
    let active = thread.active;
    let open_id = thread.id.clone();
    let menu_id = thread.id.clone();
    paper(
        PaperProps {
            variant: if active {
                PaperVariant::Soft
            } else {
                PaperVariant::Plain
            },
            color: if active {
                ColorValue::Custom(text_colors.primary)
            } else {
                PaperProps::default().color
            },
            surface_role: (active && mutualzz_ui::has_wallpaper()).then_some(
                mutualzz_ui_core::SurfaceRole::Wallpaper(
                    mutualzz_ui_core::WallpaperSurfaceRole::Card,
                ),
            ),
            ..PaperProps::default()
        },
        cx,
    )
    .id(SharedString::from(format!("channel-thread-{}", thread.id)))
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .flex_row()
    .items_center()
    .rounded(px(ROW_RADIUS))
    .px(theme_spacing(1.5))
    .py(theme_spacing(0.75))
    .gap(theme_spacing(2.0))
    .cursor_pointer()
    .when(!active, |row| row.hover(move |style| style.bg(divider)))
    .on_mouse_down(gpui::MouseButton::Left, |_event, _window, cx| {
        cx.stop_propagation()
    })
    .on_mouse_down(gpui::MouseButton::Right, move |event, window, cx| {
        cx.stop_propagation();
        crate::routes::authenticated::open_thread_menu(menu_id.clone(), event.position, window, cx);
    })
    .on_click(move |_event, window, cx| {
        cx.stop_propagation();
        if active {
            return;
        }
        on_open_thread(&open_id, window, cx);
    })
    .child(
        icon_slot(
            ICON_SIZE,
            Icon::new(if thread.is_forum_post {
                IconName::ChatTeardropText
            } else {
                IconName::ChatsCircle
            })
            .weight(if highlighted {
                Weight::Fill
            } else {
                Weight::Regular
            })
            .color(if emphasized {
                text_colors.primary
            } else {
                text_colors.muted
            }),
        )
        .flex_none(),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .typography(TypographyLevel::LabelSm)
            .text_color(if emphasized {
                text_colors.primary
            } else {
                text_colors.secondary
            })
            .font_weight(FontWeight(if emphasized {
                EMPHASIZED_WEIGHT
            } else {
                NAME_WEIGHT
            }))
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .child(thread.name.clone()),
    )
    .children(unread_indicator(
        thread.mention_count,
        thread.is_unread && !highlighted,
        cx,
    ))
    .into_any_element()
}

pub fn channel_thread_rows(
    parent_id: &str,
    threads: Vec<ChannelThreadEntry>,
    on_open_thread: ChannelClickHandler,
    cx: &App,
) -> Option<AnyElement> {
    if threads.is_empty() {
        return None;
    }
    let line_color = with_alpha(cx.theme().typography.colors.muted, CONNECTOR_ALPHA);
    let last_index = threads.len() - 1;
    let rows = threads.into_iter().enumerate().map(|(index, thread)| {
        let is_last = index == last_index;
        div()
            .relative()
            .flex()
            .flex_col()
            .pl(theme_spacing(4.0))
            .py(theme_spacing(0.75))
            .child(
                div()
                    .absolute()
                    .left(connector_left())
                    .top_0()
                    .h(relative(0.5))
                    .w(theme_spacing(1.25))
                    .border_l(px(CONNECTOR_WIDTH))
                    .border_b(px(CONNECTOR_WIDTH))
                    .rounded_bl(px(CONNECTOR_RADIUS))
                    .border_color(line_color),
            )
            .when(!is_last, |row| {
                row.child(
                    div()
                        .absolute()
                        .left(connector_left())
                        .top_0()
                        .bottom_0()
                        .border_l(px(CONNECTOR_WIDTH))
                        .border_color(line_color),
                )
            })
            .child(thread_row(thread, on_open_thread.clone(), cx))
    });
    Some(
        div()
            .id(SharedString::from(format!("channel-threads-{parent_id}")))
            .relative()
            .flex()
            .flex_col()
            .pt(theme_spacing(0.75))
            .child(
                div()
                    .absolute()
                    .left(connector_left())
                    .top_0()
                    .h(theme_spacing(0.75))
                    .border_l(px(CONNECTOR_WIDTH))
                    .border_color(line_color),
            )
            .children(rows)
            .into_any_element(),
    )
}
