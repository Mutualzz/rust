use gpui::{AnyElement, App, Entity, Window, div, prelude::*, px};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use crate::components::settings::settings_nav_item::settings_nav_item;
use crate::components::settings::state::SettingsState;
use crate::components::settings::types::SettingsLocation;

pub const SETTINGS_SIDEBAR_WIDTH: f32 = 264.0;
pub const DIVIDER_ALPHA: f32 = 0.12;
const NAV_PADDING: f32 = 3.0;
const NAV_GAP: f32 = 4.5;

pub struct SettingsSidebarProps {
    pub identity: AnyElement,
    pub footer: Vec<AnyElement>,
    pub full_width: bool,
    pub location: Option<SettingsLocation>,
}

pub fn settings_sidebar(
    props: SettingsSidebarProps,
    state: &Entity<SettingsState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let SettingsSidebarProps {
        identity,
        footer,
        full_width,
        location,
    } = props;
    let line = cx.theme().typography.colors.primary.opacity(DIVIDER_ALPHA);
    let muted = cx.theme().typography.colors.muted;
    let active_page = location.as_ref().map(|location| location.page.id);
    let active_subcategory = location
        .as_ref()
        .and_then(|location| location.subcategory)
        .map(|subcategory| subcategory.id);
    let categories = state.read(cx).categories().to_vec();
    let groups: Vec<AnyElement> = categories
        .iter()
        .map(|category| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(theme_spacing(0.25))
                .children(category.title_key.map(|title_key| {
                    div()
                        .typography(TypographyLevel::LabelXs)
                        .text_color(muted)
                        .px(theme_spacing(1.0))
                        .pb(theme_spacing(0.75))
                        .child(t(title_key))
                }))
                .children(category.pages.iter().map(|page| {
                    settings_nav_item(
                        page,
                        active_page == Some(page.id),
                        active_subcategory,
                        state,
                        window,
                        cx,
                    )
                }))
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .map(|sidebar| {
            if full_width {
                sidebar.w_full().flex_1()
            } else {
                sidebar
                    .flex_none()
                    .w(px(SETTINGS_SIDEBAR_WIDTH))
                    .h_full()
                    .border_r_1()
                    .border_color(line)
            }
        })
        .min_h_0()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .px(theme_spacing(1.5))
                .pt(theme_spacing(1.5))
                .child(identity),
        )
        .child(
            div()
                .id("settings-nav")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(theme_spacing(NAV_PADDING))
                .gap(theme_spacing(NAV_GAP))
                .children(groups),
        )
        .when(!footer.is_empty(), |sidebar| {
            sidebar.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .p(theme_spacing(1.5))
                    .gap(theme_spacing(0.5))
                    .border_t_1()
                    .border_color(line)
                    .children(footer),
            )
        })
        .into_any_element()
}
