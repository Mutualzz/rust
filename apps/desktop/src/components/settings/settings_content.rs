use gpui::{AnyElement, App, Div, Entity, FontWeight, SharedString, div, prelude::*};
use gpui_phosphor::{Icon, IconName};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, IconButton, IconButtonProps, StyledTypography, Tooltip};
use mutualzz_ui_core::{Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::settings::SettingsAction;
use crate::components::settings::settings_stack::settings_stack_section;
use crate::components::settings::settings_unsaved_bar::settings_unsaved_bar;
use crate::components::settings::state::SettingsState;
use crate::components::settings::types::SettingsLocation;
use crate::components::{icon_button, tooltip};

pub struct SettingsContentProps {
    pub sidebar: Option<AnyElement>,
    pub location: Option<SettingsLocation>,
    pub sections: Vec<AnyElement>,
    pub on_close: SettingsAction,
}

fn title(location: &SettingsLocation, cx: &App) -> Div {
    let muted = cx.theme().typography.colors.muted;
    let page = &location.page;
    let subcategory = location
        .subcategory
        .filter(|_subcategory| !page.is_stacked() && page.unfolds());
    let row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .typography(TypographyLevel::TitleMd)
        .font_weight(FontWeight::BOLD);
    match subcategory {
        Some(subcategory) => row
            .child(
                div()
                    .text_color(muted)
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .child(format!("{} /\u{a0}", t(page.title_key))),
            )
            .child(t(subcategory.title_key)),
        None => row.child(t(page.title_key)),
    }
}

fn header(props: &SettingsContentProps, state: &Entity<SettingsState>, cx: &App) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    let close = props.on_close.clone();
    let nav_button = props.sidebar.is_some().then(|| {
        let toggle_state = state.clone();
        Tooltip::new(
            "settings-nav-toggle-tooltip",
            tooltip::props(t("settings:title")),
        )
        .child(
            IconButton::new(
                "settings-nav-toggle",
                Icon::new(IconName::List),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("settings:title"))
            .on_click(move |_event, _window, cx| {
                toggle_state.update(cx, |state, cx| state.toggle_nav(cx));
            }),
        )
    });
    let description = props.location.as_ref().and_then(|location| {
        let page = &location.page;
        location
            .subcategory
            .filter(|_subcategory| !page.is_stacked())
            .and_then(|subcategory| subcategory.description_key)
            .or(page.description_key)
    });
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(theme_spacing(1.5))
        .px(theme_spacing(3.0))
        .py(theme_spacing(2.0))
        .children(nav_button)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(0.25))
                .children(props.location.as_ref().map(|location| title(location, cx)))
                .children(description.map(|description| {
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t(description))
                })),
        )
        .child(
            Tooltip::new("settings-close-tooltip", tooltip::props(t("common:close"))).child(
                IconButton::new(
                    "settings-close",
                    Icon::new(IconName::X),
                    IconButtonProps {
                        size: SizeValue::Size(Size::Sm),
                        ..icon_button::default_props(cx)
                    },
                )
                .aria_label(t("common:close"))
                .on_click(move |_event, window, cx| close(window, cx)),
            ),
        )
        .into_any_element()
}

fn section_elements(
    location: Option<&SettingsLocation>,
    sections: Vec<AnyElement>,
    cx: &App,
) -> Vec<AnyElement> {
    if let Some(location) = location.filter(|location| location.page.is_stacked()) {
        return location
            .page
            .subcategories
            .iter()
            .zip(sections)
            .enumerate()
            .map(|(index, (subcategory, section))| {
                settings_stack_section(index, *subcategory, section, cx)
            })
            .collect();
    }
    let full_width = location.is_some_and(|location| location.page.full_width);
    sections
        .into_iter()
        .map(|section| {
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w_0()
                .map(|wrapper| {
                    if full_width {
                        wrapper.flex_1().min_h_0()
                    } else {
                        wrapper.flex_grow(1.0).flex_shrink_0()
                    }
                })
                .child(section)
                .into_any_element()
        })
        .collect()
}

pub fn settings_content(
    props: SettingsContentProps,
    state: &Entity<SettingsState>,
    cx: &mut App,
) -> AnyElement {
    let show_sidebar = props.sidebar.is_some() && state.read(cx).nav_open();
    let header = header(&props, state, cx);
    let SettingsContentProps {
        sidebar,
        location,
        sections,
        ..
    } = props;
    let content = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .min_h_0()
        .child(header);
    if show_sidebar {
        return content
            .child(div().flex().flex_col().flex_1().min_h_0().children(sidebar))
            .into_any_element();
    }

    let full_width = location
        .as_ref()
        .is_some_and(|location| location.page.full_width);
    let scroll_id = SharedString::from(format!(
        "settings-scroll-{}",
        location
            .as_ref()
            .map(SettingsLocation::scroll_area)
            .unwrap_or_default()
    ));
    let sections = section_elements(location.as_ref(), sections, cx);
    let wheel_state = state.clone();
    let mouse_state = state.clone();
    let key_state = state.clone();
    let bar = settings_unsaved_bar(state, cx);
    content
        .child(
            div()
                .id(scroll_id)
                .track_focus(state.read(cx).content_focus())
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .on_scroll(move |_event, _window, cx| {
                    wheel_state.update(cx, |state, _cx| state.unlock_scroll());
                })
                .capture_any_mouse_down(move |_event, _window, cx| {
                    mouse_state.update(cx, |state, _cx| state.unlock_scroll());
                })
                .on_key_down(move |_event, _window, cx| {
                    key_state.update(cx, |state, _cx| state.unlock_scroll());
                })
                .map(|area| {
                    if full_width {
                        area.overflow_hidden()
                    } else {
                        area.overflow_y_scroll()
                            .track_scroll(state.read(cx).scroll())
                            .px(theme_spacing(3.0))
                            .pb(theme_spacing(3.0))
                    }
                })
                .children(sections),
        )
        .children(bar)
        .into_any_element()
}
