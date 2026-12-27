use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, ElementId, FontWeight, RenderOnce, SharedString, TransitionProperty, Window,
    div, prelude::*, px,
};
use mutualzz_ui::{ActiveTheme, KeyTarget};
use mutualzz_ui_core::theme_spacing;

const TRANSITION: Duration = Duration::from_millis(120);
const PADDING_Y: f32 = 1.75;
const PADDING_X: f32 = 3.5;
const RADIUS: f32 = 9.0;
const FONT_SIZE: f32 = 14.0;
const SELECTED_ALPHA: f32 = 0.22;
const HOVER_ALPHA: f32 = 0.08;
const UNDERLINE_LIST_ALPHA: f32 = 0.12;
const BADGE_ALPHA: f32 = 0.12;
const BADGE_FONT_SIZE: f32 = 12.0;
const BADGE_LINE_HEIGHT: f32 = 18.0;

pub type SettingsTabChange<Tab> = Rc<dyn Fn(Tab, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SettingsTabsVariant {
    Pill,
    Underline,
}

pub struct SettingsTabItem<Tab> {
    pub id: Tab,
    pub label: SharedString,
    pub badge: Option<SharedString>,
}

pub fn settings_tabs<Tab: Copy + PartialEq + 'static>(
    id: &'static str,
    tabs: Vec<(Tab, SharedString)>,
    current: Tab,
    on_change: SettingsTabChange<Tab>,
    cx: &App,
) -> AnyElement {
    settings_tabs_with(
        id,
        tabs.into_iter()
            .map(|(tab, label)| SettingsTabItem {
                id: tab,
                label,
                badge: None,
            })
            .collect(),
        current,
        SettingsTabsVariant::Pill,
        on_change,
        cx,
    )
}

pub fn settings_tabs_with<Tab: Copy + PartialEq + 'static>(
    id: &'static str,
    tabs: Vec<SettingsTabItem<Tab>>,
    current: Tab,
    variant: SettingsTabsVariant,
    on_change: SettingsTabChange<Tab>,
    _cx: &App,
) -> AnyElement {
    SettingsTabs {
        id,
        tabs,
        current,
        variant,
        on_change,
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct SettingsTabs<Tab: Copy + PartialEq + 'static> {
    id: &'static str,
    tabs: Vec<SettingsTabItem<Tab>>,
    current: Tab,
    variant: SettingsTabsVariant,
    on_change: SettingsTabChange<Tab>,
}

impl<Tab: Copy + PartialEq + 'static> RenderOnce for SettingsTabs<Tab> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            tabs,
            current,
            variant,
            on_change,
        } = self;
        let underline = variant == SettingsTabsVariant::Underline;
        let focus = window
            .use_keyed_state(
                SharedString::from(format!("{id}-focus")),
                cx,
                |_window, cx| cx.focus_handle().tab_stop(true),
            )
            .read(cx)
            .clone();
        let primary = cx.theme().colors.primary;
        let text_colors = cx.theme().typography.colors;
        let order: Rc<Vec<Tab>> = Rc::new(tabs.iter().map(|item| item.id).collect());
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(if underline { 5.0 } else { 1.0 }))
            .when(underline, |list| {
                list.border_b_1()
                    .border_color(text_colors.primary.opacity(UNDERLINE_LIST_ALPHA))
            })
            .children(tabs.into_iter().enumerate().map(|(index, item)| {
                let SettingsTabItem {
                    id: tab,
                    label,
                    badge,
                } = item;
                let selected = tab == current;
                let click_change = on_change.clone();
                let key_change = on_change.clone();
                let key_order = order.clone();
                let click_focus = focus.clone();
                let badge_element = badge.map(|badge| {
                    div()
                        .px(theme_spacing(1.5))
                        .rounded_full()
                        .text_size(px(BADGE_FONT_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(BADGE_LINE_HEIGHT))
                        .text_color(text_colors.primary)
                        .bg(text_colors.primary.opacity(BADGE_ALPHA))
                        .child(badge)
                });
                div()
                    .id(ElementId::from((id, index)))
                    .relative()
                    .text_size(px(FONT_SIZE))
                    .cursor_pointer()
                    .user_select_none()
                    .transition_properties(
                        &[
                            TransitionProperty::Background,
                            TransitionProperty::TextColor,
                            TransitionProperty::BorderColor,
                        ],
                        TRANSITION,
                        gpui::css_ease,
                    )
                    .map(|element| {
                        if underline {
                            element
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(1.5))
                                .py(theme_spacing(2.0))
                                .mb(px(-1.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .border_b_2()
                                .map(|element| {
                                    if selected {
                                        element.text_color(primary).border_color(primary)
                                    } else {
                                        element
                                            .text_color(text_colors.secondary)
                                            .border_color(gpui::transparent_black())
                                            .hover(move |style| {
                                                style.text_color(text_colors.primary)
                                            })
                                    }
                                })
                        } else {
                            element
                                .px(theme_spacing(PADDING_X))
                                .py(theme_spacing(PADDING_Y))
                                .rounded(px(RADIUS))
                                .font_weight(if selected {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if selected {
                                    text_colors.primary
                                } else {
                                    text_colors.secondary
                                })
                                .map(|element| {
                                    if selected {
                                        element.bg(primary.opacity(SELECTED_ALPHA))
                                    } else {
                                        element.hover(move |style| {
                                            style.bg(text_colors.primary.opacity(HOVER_ALPHA))
                                        })
                                    }
                                })
                        }
                    })
                    .child(label)
                    .children(badge_element)
                    .when(selected, |element| {
                        element.child(
                            KeyTarget::new(SharedString::from(format!("{id}-key")))
                                .focus_handle(&focus)
                                .radius(px(if underline { 0.0 } else { RADIUS }))
                                .on_key(move |event, window, cx| {
                                    let count = key_order.len();
                                    let next = match event.keystroke.key.as_str() {
                                        "right" => (index + 1) % count,
                                        "left" => (index + count - 1) % count,
                                        _ => return,
                                    };
                                    cx.stop_propagation();
                                    key_change(key_order[next], window, cx);
                                }),
                        )
                    })
                    .on_click(move |_event, window, cx| {
                        window.focus(&click_focus, cx);
                        click_change(tab, window, cx);
                    })
            }))
    }
}
