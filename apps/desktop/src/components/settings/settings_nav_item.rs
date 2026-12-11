use std::time::Duration;

use gpui::{
    AnyElement, App, Div, Entity, FontWeight, Hsla, SharedString, Stateful, TransitionProperty,
    Window, div, prelude::*, px, relative,
};
use gpui_phosphor::{Icon, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, KeyTarget};
use mutualzz_ui_core::theme_spacing;

use crate::components::settings::motion::unfold;
use crate::components::settings::state::{SettingsState, navigate};
use crate::components::settings::types::{SettingsPage, SettingsSubcategory};

const TRANSITION: Duration = Duration::from_millis(120);
const NAV_GAP: f32 = 2.5;
const NAV_PADDING: f32 = 1.25;
const NAV_RADIUS: f32 = 10.0;
const NAV_FONT_SIZE: f32 = 14.0;
const TILE_SIZE: f32 = 30.0;
const TILE_RADIUS: f32 = 9.0;
const TILE_ICON_SIZE: f32 = 17.0;
const TILE_ACTIVE_ALPHA: f32 = 0.22;
const HOVER_ALPHA: f32 = 0.08;
const LABEL_LINE_HEIGHT: f32 = 1.25;
const SUB_LINE_OFFSET: f32 = 14.0;
const SUB_MARGIN_Y: f32 = 1.0;
const SUB_LINE_ALPHA: f32 = 0.18;
const SUB_PADDING_LEFT: f32 = 4.5;
const SUB_PADDING_RIGHT: f32 = 2.0;
const SUB_PADDING_Y: f32 = 1.5;
const SUB_RADIUS: f32 = 8.0;
const SUB_FONT_SIZE: f32 = 13.0;
const MARK_WIDTH: f32 = 3.0;
const MARK_INSET: f32 = 4.0;

fn page_icon(page: &SettingsPage, color: Hsla, hover: Option<(SharedString, Hsla)>) -> AnyElement {
    let icon = Icon::new(page.icon).weight(Weight::Fill);
    match icon.path() {
        Ok(path) => gpui::svg()
            .path(path)
            .with_transformation(gpui::Transformation::rotate(gpui::percentage(
                page.icon_turns,
            )))
            .flex_none()
            .size(px(TILE_ICON_SIZE))
            .text_color(color)
            .when_some(hover, |svg, (group, hover_color)| {
                svg.group_hover(group, move |style| style.text_color(hover_color))
            })
            .id(SharedString::from(format!("settings-nav-icon-{}", page.id)))
            .transition_properties(&[TransitionProperty::TextColor], TRANSITION, gpui::css_ease)
            .into_any_element(),
        Err(_) => icon
            .size(px(TILE_ICON_SIZE))
            .color(color)
            .into_any_element(),
    }
}

fn label(title_key: &str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .line_height(relative(LABEL_LINE_HEIGHT))
        .child(t(title_key))
}

fn nav_button(
    address: &str,
    radius: f32,
    state: &Entity<SettingsState>,
    cx: &App,
) -> Stateful<Div> {
    let primary_text = cx.theme().typography.colors.primary;
    let click_state = state.clone();
    let key_state = state.clone();
    let click_address = address.to_owned();
    let key_address = address.to_owned();
    div()
        .id(SharedString::from(format!("settings-nav-{address}")))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .min_w_0()
        .cursor_pointer()
        .user_select_none()
        .transition_properties(
            &[
                TransitionProperty::Background,
                TransitionProperty::TextColor,
            ],
            TRANSITION,
            gpui::css_ease,
        )
        .hover(move |style| {
            style
                .text_color(primary_text)
                .bg(primary_text.opacity(HOVER_ALPHA))
        })
        .child(
            KeyTarget::new(SharedString::from(format!("settings-nav-key-{address}")))
                .radius(px(radius))
                .on_click(move |_event, window, cx| {
                    navigate(&key_state, key_address.clone(), window, cx)
                }),
        )
        .on_click(move |_event, window, cx| {
            navigate(&click_state, click_address.clone(), window, cx)
        })
}

pub fn settings_nav_item(
    page: &SettingsPage,
    active: bool,
    active_subcategory: Option<&'static str>,
    state: &Entity<SettingsState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let primary = cx.theme().colors.primary;
    let text_colors = cx.theme().typography.colors;
    let icon_color = if active {
        primary
    } else {
        text_colors.secondary
    };
    let group = SharedString::from(format!("settings-nav-group-{}", page.id));
    let icon_hover = (!active).then(|| (group.clone(), text_colors.primary));
    let button = nav_button(page.id, NAV_RADIUS, state, cx)
        .group(group)
        .gap(theme_spacing(NAV_GAP))
        .p(theme_spacing(NAV_PADDING))
        .rounded(px(NAV_RADIUS))
        .text_size(px(NAV_FONT_SIZE))
        .font_weight(if active {
            FontWeight::BOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(if active {
            text_colors.primary
        } else {
            text_colors.secondary
        })
        .child(
            div()
                .id(SharedString::from(format!("settings-nav-tile-{}", page.id)))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .transition_properties(
                    &[TransitionProperty::Background],
                    TRANSITION,
                    gpui::css_ease,
                )
                .size(px(TILE_SIZE))
                .rounded(px(TILE_RADIUS))
                .bg(if active {
                    primary.opacity(TILE_ACTIVE_ALPHA)
                } else {
                    text_colors.primary.opacity(HOVER_ALPHA)
                })
                .child(page_icon(page, icon_color, icon_hover)),
        )
        .child(label(page.title_key));
    let subcategories = page.unfolds().then(|| {
        unfold(
            SharedString::from(format!("settings-unfold-{}", page.id)),
            active,
            |_window, cx| {
                div()
                    .flex()
                    .flex_col()
                    .my(theme_spacing(SUB_MARGIN_Y))
                    .ml(theme_spacing(NAV_PADDING) + px(SUB_LINE_OFFSET))
                    .border_l_1()
                    .border_color(text_colors.primary.opacity(SUB_LINE_ALPHA))
                    .children(page.subcategories.iter().map(|subcategory| {
                        subcategory_row(
                            page.id,
                            subcategory,
                            active && active_subcategory == Some(subcategory.id),
                            state,
                            cx,
                        )
                    }))
                    .into_any_element()
            },
            window,
            cx,
        )
    });
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(button)
        .children(subcategories.flatten())
        .into_any_element()
}

fn subcategory_row(
    page_id: &'static str,
    subcategory: &SettingsSubcategory,
    selected: bool,
    state: &Entity<SettingsState>,
    cx: &App,
) -> AnyElement {
    let primary = cx.theme().colors.primary;
    let text_colors = cx.theme().typography.colors;
    let address = format!("{page_id}/{}", subcategory.id);
    nav_button(&address, SUB_RADIUS, state, cx)
        .pl(theme_spacing(SUB_PADDING_LEFT))
        .pr(theme_spacing(SUB_PADDING_RIGHT))
        .py(theme_spacing(SUB_PADDING_Y))
        .rounded_r(px(SUB_RADIUS))
        .text_size(px(SUB_FONT_SIZE))
        .font_weight(if selected {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(if selected {
            text_colors.primary
        } else {
            text_colors.muted
        })
        .child(
            div()
                .id(SharedString::from(format!("settings-nav-mark-{address}")))
                .absolute()
                .left(px(-1.0))
                .top(px(MARK_INSET))
                .bottom(px(MARK_INSET))
                .w(px(MARK_WIDTH))
                .rounded(px(MARK_WIDTH))
                .bg(primary)
                .transition_properties(&[TransitionProperty::Opacity], TRANSITION, gpui::css_ease)
                .opacity(if selected { 1.0 } else { 0.0 }),
        )
        .child(label(subcategory.title_key))
        .into_any_element()
}
