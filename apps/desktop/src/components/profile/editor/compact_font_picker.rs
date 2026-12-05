use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{App, SharedString, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_ui::{Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

pub use crate::components::font_picker::google_font_picker::FontChange;
use crate::components::font_picker::google_font_picker::GoogleFontPicker;
use crate::components::profile::editor::profile_editor_popover::{
    EditorPopover, TriggerBounds, editor_popover, popover_trigger,
};
use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field,
};

const POPOVER_WIDTH: f32 = 360.0;
const POPOVER_MAX_HEIGHT: f32 = 560.0;
const POPOVER_VIEWPORT_MARGIN: f32 = 48.0;
const POPOVER_PADDING: f32 = 2.0;

#[derive(Default)]
struct FontPickerState {
    open: bool,
    trigger: TriggerBounds,
}

#[derive(IntoElement)]
pub struct CompactFontPicker {
    pub id: SharedString,
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub owner_id: Option<String>,
    pub value: Option<String>,
    pub allow_clear: bool,
    pub rest: RestClient,
    pub on_change: FontChange,
}

impl RenderOnce for CompactFontPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_window, _cx| {
            FontPickerState::default()
        });
        let current_name = match self.value.as_deref() {
            None | Some("") => t("settings:profile.inspector.fontDefault").to_owned(),
            Some(value) if value.starts_with("font:") => t("settings:fonts.uploaded").to_owned(),
            Some(value) => value.to_owned(),
        };
        let open = state.read(cx).open;
        let trigger = state.read(cx).trigger.clone();
        let close_state = state.clone();
        let select_state = state.clone();
        let parent_change = self.on_change.clone();
        let select: FontChange = Rc::new(move |font, window, cx| {
            parent_change(font, window, cx);
            select_state.update(cx, |state, cx| {
                state.open = false;
                cx.notify();
            });
        });
        let popover = open
            .then(|| {
                editor_popover(
                    EditorPopover {
                        id: SharedString::from(format!("{}-popover", self.id)),
                        trigger_bounds: trigger.clone(),
                        width: POPOVER_WIDTH,
                        max_height: POPOVER_MAX_HEIGHT.min(
                            f32::from(window.viewport_size().height) - POPOVER_VIEWPORT_MARGIN,
                        ),
                        padding: POPOVER_PADDING,
                        on_close: Rc::new(move |_window, cx| {
                            close_state.update(cx, |state, cx| {
                                state.open = false;
                                cx.notify();
                            });
                        }),
                    },
                    GoogleFontPicker {
                        id: SharedString::from(format!("{}-picker", self.id)),
                        label: self.label.clone(),
                        description: None,
                        owner_id: self.owner_id.clone(),
                        value: self.value.clone(),
                        allow_clear: self.allow_clear,
                        rest: self.rest.clone(),
                        on_change: select.clone(),
                    }
                    .into_any_element(),
                    cx,
                )
            })
            .flatten();
        let reset_change = self.on_change.clone();
        let on_reset: Option<InspectorAction> =
            (self.allow_clear && self.value.is_some()).then(|| {
                Rc::new(move |window: &mut Window, cx: &mut App| reset_change(None, window, cx))
                    as InspectorAction
            });
        let toggle_state = state.clone();
        let mut field = InspectorField::new(self.id.clone(), self.label.clone()).on_reset(on_reset);
        if let Some(description) = self.description.clone() {
            field = field.hint(description);
        }
        profile_inspector_field(
            field,
            Some(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(current_name),
                    )
                    .child(popover_trigger(
                        &trigger,
                        Button::new(
                            SharedString::from(format!("{}-change", self.id)),
                            t("settings:profile.inspector.change"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                color: Color::Neutral.into(),
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            toggle_state.update(cx, |state, cx| {
                                state.open = !state.open;
                                cx.notify();
                            });
                        }),
                    ))
                    .children(popover)
                    .into_any_element(),
            ),
            cx,
        )
    }
}
