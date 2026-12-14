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

pub type SettingsTabChange<Tab> = Rc<dyn Fn(Tab, &mut Window, &mut App)>;

pub fn settings_tabs<Tab: Copy + PartialEq + 'static>(
    id: &'static str,
    tabs: Vec<(Tab, SharedString)>,
    current: Tab,
    on_change: SettingsTabChange<Tab>,
    _cx: &App,
) -> AnyElement {
    SettingsTabs {
        id,
        tabs,
        current,
        on_change,
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct SettingsTabs<Tab: Copy + PartialEq + 'static> {
    id: &'static str,
    tabs: Vec<(Tab, SharedString)>,
    current: Tab,
    on_change: SettingsTabChange<Tab>,
}

impl<Tab: Copy + PartialEq + 'static> RenderOnce for SettingsTabs<Tab> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            tabs,
            current,
            on_change,
        } = self;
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
        let order: Rc<Vec<Tab>> = Rc::new(tabs.iter().map(|(tab, _label)| *tab).collect());
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.0))
            .children(tabs.into_iter().enumerate().map(|(index, (tab, label))| {
                let selected = tab == current;
                let click_change = on_change.clone();
                let key_change = on_change.clone();
                let key_order = order.clone();
                let click_focus = focus.clone();
                div()
                    .id(ElementId::from((id, index)))
                    .relative()
                    .px(theme_spacing(PADDING_X))
                    .py(theme_spacing(PADDING_Y))
                    .rounded(px(RADIUS))
                    .text_size(px(FONT_SIZE))
                    .cursor_pointer()
                    .user_select_none()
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
                    .transition_properties(
                        &[
                            TransitionProperty::Background,
                            TransitionProperty::TextColor,
                        ],
                        TRANSITION,
                        gpui::css_ease,
                    )
                    .map(|element| {
                        if selected {
                            element.bg(primary.opacity(SELECTED_ALPHA))
                        } else {
                            element.hover(move |style| {
                                style.bg(text_colors.primary.opacity(HOVER_ALPHA))
                            })
                        }
                    })
                    .child(label)
                    .when(selected, |element| {
                        element.child(
                            KeyTarget::new(SharedString::from(format!("{id}-key")))
                                .focus_handle(&focus)
                                .radius(px(RADIUS))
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
