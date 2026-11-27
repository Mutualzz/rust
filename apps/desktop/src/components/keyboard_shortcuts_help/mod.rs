use gpui::{AnyElement, App, FontWeight, Window, div, prelude::*, px};
use mutualzz_client::keyboard_shortcuts::{
    ShortcutId, current_platform, format_for_display, merge_keyboard_shortcuts,
};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, DividerProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};
use crate::stores::app_store::AppStore;

const CARD_WIDTH: f32 = 520.0;
const CARD_WIDTH_FRACTION: f32 = 0.9;
const CARD_MAX_HEIGHT_FRACTION: f32 = 0.8;
const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const KEY_TEXT_SIZE: f32 = 12.8;
const KEY_PADDING_Y: f32 = 2.4;
const KEY_PADDING_X: f32 = 8.0;
const KEY_RADIUS: f32 = 6.0;

const FIXED_SHORTCUTS: [(&str, &str); 16] = [
    ("settings:keybinds.help.fixedShortcuts.sendMessage", "Enter"),
    (
        "settings:keybinds.help.fixedShortcuts.newLine",
        "Shift+Enter",
    ),
    (
        "settings:keybinds.help.fixedShortcuts.editLastMessage",
        "ArrowUp",
    ),
    (
        "settings:keybinds.help.fixedShortcuts.closeOrCancel",
        "Escape",
    ),
    (
        "settings:keybinds.help.fixedShortcuts.switcherNavigate",
        "ArrowDown",
    ),
    ("settings:keybinds.help.fixedShortcuts.zoomIn", "Mod+="),
    ("settings:keybinds.help.fixedShortcuts.zoomOut", "Mod+-"),
    ("settings:keybinds.help.fixedShortcuts.zoomReset", "Mod+0"),
    (
        "settings:keybinds.help.fixedShortcuts.messageNavigate",
        "ArrowUp",
    ),
    ("settings:keybinds.help.fixedShortcuts.messageReply", "R"),
    ("settings:keybinds.help.fixedShortcuts.messageEdit", "E"),
    ("settings:keybinds.help.fixedShortcuts.messageBookmark", "B"),
    ("settings:keybinds.help.fixedShortcuts.messagePin", "P"),
    ("settings:keybinds.help.fixedShortcuts.messageReact", "+"),
    (
        "settings:keybinds.help.fixedShortcuts.messageDelete",
        "Shift+Delete",
    ),
    (
        "settings:keybinds.help.fixedShortcuts.messageMenu",
        "Shift+F10",
    ),
];

fn shortcut_row(label: &str, keys: String, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(theme_spacing(2.0))
        .py(theme_spacing(1.0))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .child(label.to_owned()),
        )
        .child(
            div()
                .text_size(px(KEY_TEXT_SIZE))
                .py(px(KEY_PADDING_Y))
                .px(px(KEY_PADDING_X))
                .rounded(px(KEY_RADIUS))
                .border_1()
                .border_color(cx.theme().colors.neutral)
                .whitespace_nowrap()
                .child(keys),
        )
        .into_any_element()
}

fn section_label(text: &str, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_color(cx.theme().typography.colors.muted)
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.to_owned())
        .into_any_element()
}

pub fn keyboard_shortcuts_help(window: &mut Window, cx: &mut App) -> AnyElement {
    let platform = current_platform();
    let viewport = window.viewport_size();
    let width = CARD_WIDTH.min(f32::from(viewport.width) * CARD_WIDTH_FRACTION);
    let shortcuts = merge_keyboard_shortcuts(&cx.global::<AppStore>().keyboard_shortcuts);
    let yours: Vec<AnyElement> = shortcuts
        .into_iter()
        .map(|(id, hotkey): (ShortcutId, String)| {
            let keys = if hotkey.trim().is_empty() {
                t("settings:keybinds.disabled").to_owned()
            } else {
                format_for_display(&hotkey, platform)
            };
            shortcut_row(&mutualzz_i18n::t(id.label_key()), keys, cx)
        })
        .collect();
    let fixed: Vec<AnyElement> = FIXED_SHORTCUTS
        .iter()
        .map(|(label, hotkey)| {
            let keys = if *hotkey == "+" {
                "+".to_owned()
            } else {
                format_for_display(hotkey, platform)
            };
            shortcut_row(&t(label), keys, cx)
        })
        .collect();
    paper(
        PaperProps {
            elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
            ..paper::default_props()
        },
        cx,
    )
    .id("keyboard-shortcuts-help")
    .transition_properties(
        &[gpui::TransitionProperty::Background],
        mutualzz_ui::QUICK_TRANSITION,
        gpui::css_ease,
    )
    .flex_col()
    .gap(theme_spacing(2.0))
    .p(theme_spacing(5.0))
    .w(px(width))
    .max_h(viewport.height * CARD_MAX_HEIGHT_FRACTION)
    .overflow_y_scroll()
    .rounded(px(CARD_RADIUS))
    .child(
        div()
            .typography(TypographyLevel::H5)
            .font_weight(FontWeight::BOLD)
            .child(t("settings:keybinds.help.title")),
    )
    .child(section_label(&t("settings:keybinds.help.yours"), cx))
    .child(div().flex().flex_col().children(yours))
    .child(mutualzz_ui::divider(DividerProps::default(), cx))
    .child(section_label(&t("settings:keybinds.help.fixed"), cx))
    .child(div().flex().flex_col().children(fixed))
    .child(
        div()
            .typography(TypographyLevel::BodyXs)
            .text_color(cx.theme().typography.colors.muted)
            .child(t("settings:keybinds.help.customizeHint")),
    )
    .into_any_element()
}
