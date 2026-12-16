use gpui::{AnyElement, App, ElementId, Entity, SharedString, Window, div, prelude::*, px};
use mutualzz_ui_core::{
    Color, ColorValueFormat, Size, SizeValue, TypographyLevel, Variant, channels_to_hsva,
    hsva_to_field_values, parse_hex_field, theme_spacing,
};

use super::{PickerState, apply};
use crate::button::{Button, ButtonProps};
use crate::input::{Input, InputProps};
use crate::input_base::InputState;
use crate::slider::{Slider, SliderProps};
use crate::tooltip::{Tooltip, TooltipProps};
use crate::typography::StyledTypography;
use crate::ui_labels::UiLabels;
use crate::use_theme::ActiveTheme;

const FORMAT_BUTTON_WIDTH: f32 = 52.0;
const FIELD_GAP: f32 = 1.0;
const ANGLE_MAX: u32 = 360;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum FieldInput {
    Hex,
    Channel(usize),
    Position,
    Angle,
}

fn parse_number(text: &str, max: u32) -> Option<u32> {
    if text.is_empty() || !text.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    Some(text.parse::<u64>().ok()?.min(u64::from(max)) as u32)
}

pub(super) fn handle_field_edit(state: &mut PickerState, field: FieldInput, text: &str) -> bool {
    let selected = state.selected();
    match field {
        FieldInput::Hex => {
            let Some(parsed) = parse_hex_field(text) else {
                return false;
            };
            state.set_selected_color(if parsed.s == 0.0 {
                mutualzz_ui_core::Hsva {
                    h: selected.hsva.h,
                    ..parsed
                }
            } else {
                parsed
            });
        }
        FieldInput::Channel(channel) => {
            let format = state.format;
            let Some(value) = parse_number(text, format.channel_max(channel)) else {
                return false;
            };
            let mut channels = hsva_to_field_values(selected.hsva).channels(format);
            let Some(slot) = channels.get_mut(channel) else {
                return false;
            };
            *slot = value;
            state.set_selected_color(channels_to_hsva(format, channels, selected.hsva.h));
        }
        FieldInput::Position => {
            let Some(value) = parse_number(text, 100) else {
                return false;
            };
            let position =
                super::gradient::clamp_stop_position(&state.stops, selected.id, f64::from(value));
            if let Some(stop) = state.stops.iter_mut().find(|stop| stop.id == selected.id) {
                stop.position = position;
            }
            super::gradient::sort_stops_stable(&mut state.stops);
        }
        FieldInput::Angle => {
            let Some(value) = parse_number(text, ANGLE_MAX) else {
                return false;
            };
            state.angle = (value % ANGLE_MAX) as f32;
        }
    }
    true
}

fn sync_text(input: &Entity<InputState>, text: String, window: &mut Window, cx: &mut App) {
    let current = input.read(cx);
    if current.is_focused(window) || current.text() == text {
        return;
    }
    input.update(cx, |input, cx| input.set_content(text, window, cx));
}

fn field(
    id: ElementId,
    input: &Entity<InputState>,
    label: impl Into<SharedString>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex_1()
        .min_w_0()
        .child(
            Input::new(
                id,
                input,
                InputProps {
                    size: SizeValue::Size(Size::Sm),
                    full_width: true,
                    ..InputProps::default()
                },
            )
            .start_decorator(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(label.into()),
            ),
        )
        .into_any_element()
}

pub(super) fn color_picker_fields(
    id: &ElementId,
    state: &Entity<PickerState>,
    labels: &UiLabels,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (format, values, hex_input, channel_inputs) = {
        let snapshot = state.read(cx);
        (
            snapshot.format,
            hsva_to_field_values(snapshot.selected().hsva),
            snapshot.hex_input.clone(),
            snapshot.channel_inputs.clone(),
        )
    };

    let format_state = state.clone();
    let format_label = labels.change_color_format.clone();
    let format_button = Tooltip::new(
        ElementId::from((id.clone(), "format-tooltip")),
        TooltipProps::new(format_label.clone()),
    )
    .child(
        div().flex_none().min_w(px(FORMAT_BUTTON_WIDTH)).child(
            Button::new(
                ElementId::from((id.clone(), "format")),
                format.label(),
                ButtonProps {
                    variant: Variant::Soft,
                    color: Color::Neutral.into(),
                    size: SizeValue::Size(Size::Sm),
                    full_width: true,
                    ..ButtonProps::default()
                },
            )
            .aria_label(format!("{format_label}: {}", format.label()))
            .on_click(move |_event, _window, cx| {
                format_state.update(cx, |state, cx| {
                    state.format = state.format.next();
                    cx.notify();
                });
            }),
        ),
    );

    let inputs: Vec<AnyElement> = if format == ColorValueFormat::Hex {
        sync_text(&hex_input, values.hex.clone(), window, cx);
        vec![field(
            ElementId::from((id.clone(), "hex")),
            &hex_input,
            "#",
            cx,
        )]
    } else {
        let channels = values.channels(format);
        format
            .channel_labels()
            .into_iter()
            .enumerate()
            .map(|(index, label)| {
                let input = &channel_inputs[index];
                sync_text(input, channels[index].to_string(), window, cx);
                field(
                    ElementId::from((id.clone(), SharedString::from(format!("channel-{index}")))),
                    input,
                    label,
                    cx,
                )
            })
            .collect()
    };

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(FIELD_GAP))
        .child(format_button)
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_w_0()
                .gap(theme_spacing(FIELD_GAP))
                .children(inputs),
        )
        .into_any_element()
}

pub(super) fn gradient_fields(
    id: &ElementId,
    state: &Entity<PickerState>,
    labels: &UiLabels,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (position, angle, position_input, angle_input) = {
        let snapshot = state.read(cx);
        (
            snapshot.selected().position,
            snapshot.angle,
            snapshot.position_input.clone(),
            snapshot.angle_input.clone(),
        )
    };
    sync_text(
        &position_input,
        (position.round() as i64).to_string(),
        window,
        cx,
    );
    sync_text(&angle_input, (angle.round() as i64).to_string(), window, cx);

    let slider_state = state.clone();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(FIELD_GAP))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(FIELD_GAP))
                .child(field(
                    ElementId::from((id.clone(), "position")),
                    &position_input,
                    labels.stop_position.clone(),
                    cx,
                ))
                .child(field(
                    ElementId::from((id.clone(), "angle")),
                    &angle_input,
                    labels.gradient_angle.clone(),
                    cx,
                )),
        )
        .child(
            Slider::new(
                ElementId::from((id.clone(), "angle-slider")),
                SliderProps {
                    min: 0.0,
                    max: ANGLE_MAX as f32,
                    step: 1.0,
                    ..SliderProps::default()
                },
                angle,
            )
            .on_change(move |next, window, cx| {
                apply(&slider_state, window, cx, |state| state.angle = next);
            }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_fields_accept_digits_only_and_cap_at_the_max() {
        assert_eq!(parse_number("42", 100), Some(42));
        assert_eq!(parse_number("420", 360), Some(360));
        assert_eq!(parse_number("4a", 100), None);
        assert_eq!(parse_number("", 100), None);
    }
}
