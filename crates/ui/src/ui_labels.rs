use gpui::{App, Global, SharedString};

#[derive(Debug, Clone, PartialEq)]
pub struct UiLabels {
    pub close_modal: SharedString,
    pub increment: SharedString,
    pub decrement: SharedString,
    pub show_password: SharedString,
    pub select_placeholder: SharedString,
    pub previous_month: SharedString,
    pub next_month: SharedString,
    pub previous_year: SharedString,
    pub next_year: SharedString,
    pub previous_years: SharedString,
    pub next_years: SharedString,
    pub choose_date: SharedString,
    pub choose_time: SharedString,
    pub hours: SharedString,
    pub minutes: SharedString,
    pub day_period: SharedString,
    pub done: SharedString,
    pub color_solid: SharedString,
    pub color_gradient: SharedString,
    pub color_stop: SharedString,
    pub add_color_stop: SharedString,
    pub remove_color_stop: SharedString,
    pub stop_position: SharedString,
    pub gradient_angle: SharedString,
    pub theme_colors: SharedString,
    pub recent_colors: SharedString,
    pub hue: SharedString,
    pub saturation: SharedString,
    pub change_color_format: SharedString,
}

impl Default for UiLabels {
    fn default() -> Self {
        Self {
            close_modal: "Close modal".into(),
            increment: "Increment".into(),
            decrement: "Decrement".into(),
            show_password: "Show password".into(),
            select_placeholder: "Select an option".into(),
            previous_month: "Previous month".into(),
            next_month: "Next month".into(),
            previous_year: "Previous year".into(),
            next_year: "Next year".into(),
            previous_years: "Previous years".into(),
            next_years: "Next years".into(),
            choose_date: "Choose date".into(),
            choose_time: "Choose time".into(),
            hours: "Hours".into(),
            minutes: "Minutes".into(),
            day_period: "AM/PM".into(),
            done: "Done".into(),
            color_solid: "Solid".into(),
            color_gradient: "Gradient".into(),
            color_stop: "Color Stop".into(),
            add_color_stop: "Add Color".into(),
            remove_color_stop: "Remove Color".into(),
            stop_position: "Position".into(),
            gradient_angle: "Angle".into(),
            theme_colors: "Theme".into(),
            recent_colors: "Recent".into(),
            hue: "Hue".into(),
            saturation: "Saturation and Brightness".into(),
            change_color_format: "Change Format".into(),
        }
    }
}

#[derive(Default)]
struct UiLabelsGlobal {
    labels: UiLabels,
    locale: Option<SharedString>,
}

impl Global for UiLabelsGlobal {}

pub fn set_ui_labels(labels: UiLabels, locale: Option<SharedString>, cx: &mut App) {
    cx.set_global(UiLabelsGlobal { labels, locale });
}

pub fn ui_labels(cx: &App) -> UiLabels {
    cx.try_global::<UiLabelsGlobal>()
        .map(|global| global.labels.clone())
        .unwrap_or_default()
}

pub fn ui_locale(cx: &App) -> Option<SharedString> {
    cx.try_global::<UiLabelsGlobal>()
        .and_then(|global| global.locale.clone())
}
