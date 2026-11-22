use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Entity, SharedString, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName};
use mutualzz_themes::{BUILT_IN_THEME_SNAPSHOTS, ThemeSnapshot};
use mutualzz_ui::{ActiveTheme, Button, ButtonProps, InputProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, parse_css_color, theme_spacing};

use crate::components::controlled_input::{ControlledInput, ControlledInputKind};
use crate::components::profile::editor::profile_editor_page::ProfileEditorState;
use crate::components::profile::editor::profile_editor_popover::{
    EditorPopover, editor_popover, popover_trigger,
};

const SWATCH_SIZE: f32 = 32.0;
const ACCENT_SIZE: f32 = 12.0;
const OUTLINE_WIDTH: f32 = 2.0;
const OUTLINE_OFFSET: f32 = 2.0;
const PROHIBIT_ICON_SIZE: f32 = 16.0;
const SECTION_LABEL_OPACITY: f32 = 0.6;
const POPOVER_WIDTH: f32 = 300.0;
const POPOVER_MAX_HEIGHT: f32 = 420.0;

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

fn picker_content(
    state: &Entity<ProfileEditorState>,
    selected_id: Option<String>,
    cx: &App,
) -> AnyElement {
    let search = state.read(cx).theme_search.clone();
    let query = search.trim().to_lowercase();
    let matching: Vec<&ThemeSnapshot> = BUILT_IN_THEME_SNAPSHOTS
        .iter()
        .filter(|snapshot| query.is_empty() || snapshot.name.to_lowercase().contains(&query))
        .collect();
    let dark: Vec<&ThemeSnapshot> = matching
        .iter()
        .copied()
        .filter(|snapshot| snapshot.kind == "dark")
        .collect();
    let light: Vec<&ThemeSnapshot> = matching
        .iter()
        .copied()
        .filter(|snapshot| snapshot.kind != "dark")
        .collect();
    let section = |label: &str, themes: &[&ThemeSnapshot], cx: &App| -> Option<AnyElement> {
        if themes.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.75))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .opacity(SECTION_LABEL_OPACITY)
                        .child(label.to_owned()),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(theme_spacing(1.0))
                        .children(themes.iter().map(|snapshot| {
                            let colors =
                                serde_json::from_str::<serde_json::Value>(snapshot.colors_json)
                                    .unwrap_or_default();
                            let pick_state = state.clone();
                            let value = create_profile_theme_snapshot(snapshot);
                            theme_swatch(
                                Swatch {
                                    id: SharedString::from(format!("theme-swatch-{}", snapshot.id)),
                                    label: snapshot.name.into(),
                                    selected: selected_id.as_deref() == Some(snapshot.id),
                                    background: color_string(&colors, "background"),
                                    accent: color_string(&colors, "primary"),
                                    prohibit: false,
                                },
                                move |cx| {
                                    let value = value.clone();
                                    pick_state
                                        .update(cx, |state, cx| state.pick_theme(Some(value), cx));
                                },
                                cx,
                            )
                        })),
                )
                .into_any_element(),
        )
    };
    let search_state = state.clone();
    let none_state = state.clone();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(1.5))
        .child(
            ControlledInput::new(
                "theme-picker-search",
                ControlledInputKind::Single(InputProps {
                    size: SizeValue::Size(Size::Sm),
                    ..InputProps::default()
                }),
            )
            .value(search)
            .placeholder(t("settings:profile.inspector.appearance.searchThemes"))
            .on_change(move |value, _window, cx| {
                search_state.update(cx, |state, cx| {
                    state.theme_search = value.to_string();
                    cx.notify();
                });
            }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(theme_swatch(
                    Swatch {
                        id: "theme-swatch-none".into(),
                        label: t("settings:profile.inspector.appearance.noTheme").into(),
                        selected: selected_id.is_none(),
                        background: None,
                        accent: None,
                        prohibit: true,
                    },
                    move |cx| none_state.update(cx, |state, cx| state.pick_theme(None, cx)),
                    cx,
                ))
                .child(
                    div()
                        .typography(TypographyLevel::BodyXs)
                        .opacity(SECTION_LABEL_OPACITY)
                        .child(t("settings:profile.inspector.appearance.noTheme")),
                ),
        )
        .children(section(
            &t("settings:profile.inspector.appearance.darkThemes"),
            &dark,
            cx,
        ))
        .children(section(
            &t("settings:profile.inspector.appearance.lightThemes"),
            &light,
            cx,
        ))
        .when(dark.is_empty() && light.is_empty(), |content| {
            content.child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .opacity(SECTION_LABEL_OPACITY)
                    .child(t("settings:profile.inspector.appearance.noThemesFound")),
            )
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
    let popover = open
        .then(|| {
            editor_popover(
                EditorPopover {
                    id: "theme-picker-popover".into(),
                    trigger_bounds: trigger_bounds.clone(),
                    width: POPOVER_WIDTH,
                    max_height: POPOVER_MAX_HEIGHT,
                    on_close: Rc::new(move |_window, cx| {
                        close_state.update(cx, |state, cx| {
                            state.theme_picker_open = false;
                            cx.notify();
                        });
                    }),
                },
                picker_content(state, selected_id.clone(), cx),
                cx,
            )
        })
        .flatten();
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
