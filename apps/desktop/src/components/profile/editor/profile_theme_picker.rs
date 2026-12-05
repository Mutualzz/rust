use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_protocol::ApiTheme;
use mutualzz_themes::{BUILT_IN_THEME_SNAPSHOTS, ThemeSnapshot};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, parse_css_color, theme_spacing};

use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_editor_popover::{
    EditorPopover, editor_popover, popover_trigger,
};
use crate::components::theme_list::{ThemeList, ThemeListProps};
use crate::stores::theme_store::build_custom_theme;

const SWATCH_SIZE: f32 = 32.0;
const ACCENT_SIZE: f32 = 12.0;
const OUTLINE_WIDTH: f32 = 2.0;
const OUTLINE_OFFSET: f32 = 2.0;
const PROHIBIT_ICON_SIZE: f32 = 16.0;
const POPOVER_WIDTH: f32 = 300.0;
const POPOVER_MAX_HEIGHT: f32 = 420.0;
const LIST_MAX_HEIGHT: f32 = 320.0;

pub fn create_profile_theme_snapshot(snapshot: &ThemeSnapshot) -> serde_json::Value {
    serde_json::json!({
        "sourceId": snapshot.id,
        "name": snapshot.name,
        "type": snapshot.kind,
        "style": snapshot.style,
        "colors": serde_json::from_str::<serde_json::Value>(snapshot.colors_json).unwrap_or_default(),
        "typographyColors": serde_json::from_str::<serde_json::Value>(snapshot.typography_colors_json).unwrap_or_default(),
    })
}

fn color_string(colors: &serde_json::Value, key: &str) -> Option<String> {
    colors
        .get(key)
        .and_then(|value| value.as_str())
        .map(str::to_owned)
}

struct Swatch {
    id: SharedString,
    label: SharedString,
    selected: bool,
    background: Option<String>,
    accent: Option<String>,
    prohibit: bool,
}

fn theme_swatch(swatch: Swatch, on_click: impl Fn(&mut App) + 'static, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let primary = theme.colors.primary;
    let neutral = theme.colors.neutral;
    let ring = div()
        .id(swatch.id.clone())
        .flex()
        .items_center()
        .justify_center()
        .size(px(SWATCH_SIZE))
        .rounded_full()
        .border_1()
        .border_color(neutral)
        .cursor_pointer()
        .when_some(
            swatch.background.as_deref().and_then(parse_css_color),
            |ring, background| ring.bg(background),
        )
        .on_click(move |_event, _window, cx| on_click(cx))
        .children(
            swatch
                .accent
                .as_deref()
                .and_then(parse_css_color)
                .map(|accent| div().size(px(ACCENT_SIZE)).rounded_full().bg(accent)),
        )
        .when(swatch.prohibit, |ring| {
            ring.child(Icon::new(IconName::Prohibit).size(px(PROHIBIT_ICON_SIZE)))
        });
    let outlined = if swatch.selected {
        div()
            .p(px(OUTLINE_OFFSET))
            .rounded_full()
            .border(px(OUTLINE_WIDTH))
            .border_color(primary)
            .m(px(-(OUTLINE_OFFSET + OUTLINE_WIDTH)))
            .child(ring)
            .into_any_element()
    } else {
        ring.into_any_element()
    };
    mutualzz_ui::Tooltip::new(
        SharedString::from(format!("{}-tooltip", swatch.id)),
        crate::components::tooltip::props(swatch.label),
    )
    .child(outlined)
    .into_any_element()
}

impl ProfileEditorState {
    fn pick_theme(&mut self, theme: Option<serde_json::Value>, cx: &mut gpui::Context<Self>) {
        self.update_draft(cx, |draft| draft.theme = theme);
        self.theme_picker_open = false;
        cx.notify();
    }
}

fn own_themes(state: &Entity<ProfileEditorState>, cx: &App) -> Vec<ApiTheme> {
    state
        .read(cx)
        .client_state
        .as_ref()
        .map(|client_state| {
            client_state
                .read(cx)
                .custom_themes
                .iter()
                .filter(|theme| theme.author_id.is_some() && theme.space_id.is_none())
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn custom_theme_snapshot(theme: &ApiTheme) -> serde_json::Value {
    serde_json::json!({
        "sourceId": theme.id,
        "name": theme.name,
        "type": theme.kind,
        "style": theme.style,
        "colors": theme.colors,
        "typographyColors": theme.typography.colors,
    })
}

fn theme_snapshot(theme_id: &str, own_themes: &[ApiTheme]) -> Option<serde_json::Value> {
    BUILT_IN_THEME_SNAPSHOTS
        .iter()
        .find(|snapshot| snapshot.id == theme_id)
        .map(create_profile_theme_snapshot)
        .or_else(|| {
            own_themes
                .iter()
                .find(|theme| theme.id == theme_id)
                .map(custom_theme_snapshot)
        })
}

fn picker_content(
    state: &Entity<ProfileEditorState>,
    selected_id: Option<String>,
    cx: &App,
) -> AnyElement {
    let pick_state = state.clone();
    let own_themes = own_themes(state, cx);
    let custom_themes = own_themes.iter().map(build_custom_theme).collect();
    ThemeList(ThemeListProps {
        id: "profile-themes",
        width: POPOVER_WIDTH - f32::from(theme_spacing(1.5)) * 2.0,
        max_height: Some(LIST_MAX_HEIGHT),
        selected_id,
        none_label: t("settings:profile.inspector.appearance.noTheme"),
        none_theme: None,
        custom_themes,
        removed_theme_ids: Vec::new(),
        saved_themes: Vec::new(),
        custom_label: t("settings:appearance.yourThemes"),
        custom_empty_label: None,
        on_select: Rc::new(move |theme_id, _window, cx| {
            let snapshot = theme_id
                .as_deref()
                .and_then(|theme_id| theme_snapshot(theme_id, &own_themes));
            pick_state.update(cx, |state, cx| state.pick_theme(snapshot, cx));
        }),
        on_delete: None,
    })
    .into_any_element()
}

pub fn profile_theme_picker(
    state: &Entity<ProfileEditorState>,
    value: Option<&serde_json::Value>,
    cx: &App,
) -> AnyElement {
    let snapshot = state.read(cx);
    let open = snapshot.theme_picker_open;
    let trigger_bounds = snapshot.theme_picker_trigger.clone();
    let name = value
        .and_then(|theme| theme.get("name"))
        .and_then(|name| name.as_str())
        .map(str::to_owned);
    let selected_id = value
        .and_then(|theme| theme.get("sourceId"))
        .and_then(|id| id.as_str())
        .map(str::to_owned);
    let colors = value
        .and_then(|theme| theme.get("colors"))
        .cloned()
        .unwrap_or_default();
    let open_state = state.clone();
    let swatch_state = state.clone();
    let close_state = state.clone();
    let current = match &name {
        Some(name) => Swatch {
            id: "theme-current".into(),
            label: name.clone().into(),
            selected: true,
            background: color_string(&colors, "background"),
            accent: color_string(&colors, "primary"),
            prohibit: false,
        },
        None => Swatch {
            id: "theme-current".into(),
            label: t("settings:profile.inspector.appearance.noTheme").into(),
            selected: false,
            background: None,
            accent: None,
            prohibit: true,
        },
    };
    let picker = open.then(|| picker_content(state, selected_id.clone(), cx));
    let popover = picker.and_then(|picker| {
        editor_popover(
            EditorPopover {
                id: "theme-picker-popover".into(),
                trigger_bounds: trigger_bounds.clone(),
                width: POPOVER_WIDTH,
                max_height: POPOVER_MAX_HEIGHT,
                padding: 1.5,
                on_close: Rc::new(move |_window, cx| {
                    close_state.update(cx, |state, cx| {
                        state.theme_picker_open = false;
                        cx.notify();
                    });
                }),
            },
            picker,
            cx,
        )
    });
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(1.0))
        .child(theme_swatch(
            current,
            move |cx| {
                swatch_state.update(cx, |state, cx| {
                    state.theme_picker_open = true;
                    cx.notify();
                })
            },
            cx,
        ))
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(name.unwrap_or_else(|| t("settings:profile.inspector.appearance.noTheme"))),
        )
        .child(popover_trigger(
            &trigger_bounds,
            Button::new(
                "theme-picker-change",
                t("settings:profile.inspector.appearance.changeTheme"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    ..ButtonProps::default()
                },
            )
            .on_click(move |_event, _window, cx| {
                open_state.update(cx, |state, cx| {
                    state.theme_picker_open = !state.theme_picker_open;
                    cx.notify();
                });
            }),
        ))
        .children(popover)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_match_the_electron_shape() {
        let snapshot = create_profile_theme_snapshot(&BUILT_IN_THEME_SNAPSHOTS[0]);
        assert_eq!(snapshot["sourceId"], BUILT_IN_THEME_SNAPSHOTS[0].id);
        assert!(snapshot["colors"]["primary"].is_string());
        assert!(snapshot["typographyColors"]["primary"].is_string());
    }
}
