use std::rc::Rc;

use gpui::{App, Global};
use mutualzz_ui_core::merge_recent_colors;

type RecentColorsListener = Rc<dyn Fn(&[String], &mut App)>;

#[derive(Default)]
struct RecentColorsGlobal {
    colors: Vec<String>,
    on_change: Option<RecentColorsListener>,
}

impl Global for RecentColorsGlobal {}

pub fn recent_colors(cx: &App) -> Vec<String> {
    cx.try_global::<RecentColorsGlobal>()
        .map(|global| global.colors.clone())
        .unwrap_or_default()
}

pub fn set_recent_colors(colors: Vec<String>, cx: &mut App) {
    let merged = merge_recent_colors(&[], &colors);
    cx.default_global::<RecentColorsGlobal>().colors = merged;
}

pub fn on_recent_colors_change(handler: impl Fn(&[String], &mut App) + 'static, cx: &mut App) {
    cx.default_global::<RecentColorsGlobal>().on_change = Some(Rc::new(handler));
}

pub fn add_recent_colors(colors: &[String], cx: &mut App) {
    let global = cx.default_global::<RecentColorsGlobal>();
    let merged = merge_recent_colors(&global.colors, colors);
    if merged == global.colors {
        return;
    }
    global.colors = merged.clone();
    let listener = global.on_change.clone();
    if let Some(listener) = listener {
        listener(&merged, cx);
    }
    cx.refresh_windows();
}
