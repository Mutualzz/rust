use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, MouseButton, ObjectFit, PathPromptOptions,
    SharedString, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use gpui_tokio::Tokio;
use mutualzz_client::cosmetics::creator::ADDABLE_COSMETIC_LAYER_TYPES;
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::{
    COSMETIC_DECORATION_AVATAR_AREA, COSMETIC_FRAME_IMAGE_OUTSET, COSMETIC_FRAME_IMAGE_SLICE,
    COSMETIC_FRAME_MAX_CARD_RADIUS, CosmeticAnimation, CosmeticAnimationType, CosmeticFillLayer,
    CosmeticGlowLayer, CosmeticImageLayer, CosmeticKind, CosmeticLayer, CosmeticLayerType,
    CosmeticOrbitLayer, CosmeticRingLayer, CosmeticRingStyle, CosmeticShimmerLayer,
    CosmeticSparklesLayer, MAX_COSMETIC_IMAGE_BYTES, MAX_COSMETIC_LAYERS, MAX_COSMETIC_RING_STOPS,
    MIN_DECORATION_ART_AVATAR_SIZE,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonGroup, ButtonGroupProps, ButtonProps, IconButton, IconButtonProps,
    InputColor, InputColorProps, Popover, PopoverAlign, PopoverPlacement, PopoverProps, Slider,
    SliderProps, SliderValueLabelDisplay, StyledTypography, icon_slot,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, parse_color, theme_spacing,
};

use super::CosmeticCreatorPage;
use crate::components::cosmetics::cosmetic_layers::signature;
use crate::components::paper::embossed;
use crate::components::profile::editor::profile_inspector_field::{
    InspectorField, profile_inspector_field,
};
use crate::components::sortable::{DropAnimation, SortableAxis, SortableList, pointer_capture};
use crate::components::{button, icon_button, toast, tooltip};
use crate::stores::cosmetic_creator_store;

const DEFAULT_DURATION_MS: u32 = 4000;
const NAMEPLATE_CONTRAST_TARGET: f32 = 4.5;
const DRAG_ACTIVATION_DISTANCE: f32 = 4.0;
const LAYER_ROW_HEIGHT: f32 = 36.0;
const LAYER_ROW_RADIUS: f32 = 6.0;
const LAYER_ICON_SIZE: f32 = 16.0;
const LAYER_FONT_SIZE: f32 = 14.0;
const GRIP_OPACITY: f32 = 0.5;
const DRAGGING_OPACITY: f32 = 0.6;
const BORDER_ALPHA: f32 = 0.16;
const DIVIDER_ALPHA: f32 = 0.12;
const OUTLINE_WIDTH: f32 = 2.0;
const OUTLINE_OFFSET: f32 = 1.0;
const MENU_ROW_RADIUS: f32 = 6.0;
const MENU_HOVER_ALPHA: f32 = 0.08;
const MENU_MAX_WIDTH_REMS: f32 = 16.0;
const MENU_ICON_SIZE: f32 = 16.0;
const IMAGE_PREVIEW_SIZE: f32 = 96.0;
const IMAGE_PREVIEW_RADIUS: f32 = 8.0;
const UPLOAD_NOTE_RADIUS: f32 = 8.0;
const SEED_RANGE: u64 = 10_000;

pub fn layer_sortable() -> SortableList {
    SortableList::new(SortableAxis::Vertical, DRAG_ACTIVATION_DISTANCE)
}

fn layer_icon(layer_type: CosmeticLayerType) -> IconName {
    match layer_type {
        CosmeticLayerType::Ring => IconName::CircleDashed,
        CosmeticLayerType::Glow => IconName::Sun,
        CosmeticLayerType::Fill => IconName::Gradient,
        CosmeticLayerType::Image => IconName::Image,
        CosmeticLayerType::Sparkles => IconName::Sparkle,
        CosmeticLayerType::Orbit => IconName::Planet,
        CosmeticLayerType::Shimmer => IconName::ShootingStar,
    }
}

fn layer_type_label(layer_type: CosmeticLayerType) -> String {
    t(&format!(
        "settings:cosmeticCreator.layers.types.{}",
        layer_type.value()
    ))
}

fn layer_keys(layers: &[CosmeticLayer]) -> Vec<SharedString> {
    let mut seen: Vec<u64> = Vec::new();
    layers
        .iter()
        .rev()
        .map(|layer| {
            let content = signature(serde_json::to_string(layer).unwrap_or_default());
            let occurrence = seen.iter().filter(|seen| **seen == content).count();
            seen.push(content);
            SharedString::from(format!("cosmetic-layer-{content}-{occurrence}"))
        })
        .collect()
}

fn relative_luminance(color: Hsla) -> f32 {
    let rgb = color.to_rgb();
    let linear = |channel: f32| {
        let channel = (channel * 255.0).round() / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
}

pub fn contrast_ratio(first: Hsla, second: Hsla) -> f32 {
    let first = relative_luminance(first);
    let second = relative_luminance(second);
    let (lighter, darker) = if first > second {
        (first, second)
    } else {
        (second, first)
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn lowest_contrast(text: Hsla, stops: &[String]) -> f32 {
    stops
        .iter()
        .filter_map(|stop| parse_color(stop))
        .map(|stop| contrast_ratio(text, stop))
        .fold(f32::INFINITY, f32::min)
}

fn random_seed() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let random = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (random % SEED_RANGE) as u32
}

fn stack(gap: f32, children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(gap))
        .children(children)
        .into_any_element()
}

fn field(id: &str, label: String, child: impl IntoElement, cx: &App) -> AnyElement {
    profile_inspector_field(
        InspectorField::new(SharedString::from(id.to_owned()), label),
        Some(child.into_any_element()),
        cx,
    )
}

fn muted_xs(text: String, cx: &App) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_color(cx.theme().typography.colors.muted)
        .child(text)
        .into_any_element()
}

fn colored_xs(text: String, color: Hsla) -> AnyElement {
    div()
        .typography(TypographyLevel::BodyXs)
        .text_color(color)
        .child(text)
        .into_any_element()
}

fn update_selected(layer: CosmeticLayer, cx: &mut App) {
    cosmetic_creator_store::update(cx, |state| {
        if let Some(index) = state.selected_layer_index {
            state.update_layer(index, layer);
        }
    });
}

fn slider(
    id: &str,
    range: (f32, f32, f32),
    value: f32,
    format: Option<fn(f32) -> SharedString>,
    on_change: impl Fn(f32, &mut App) + 'static,
) -> AnyElement {
    let (min, max, step) = range;
    let slider = Slider::new(
        SharedString::from(id.to_owned()),
        SliderProps {
            min,
            max,
            step,
            value_label_display: SliderValueLabelDisplay::Auto,
            ..SliderProps::default()
        },
        value,
    )
    .on_change(move |value, _window, cx| on_change(value, cx));
    match format {
        Some(format) => slider.value_label_format(format).into_any_element(),
        None => slider.into_any_element(),
    }
}

fn percent_label(value: f32) -> SharedString {
    format!("{value}%").into()
}

fn degree_label(value: f32) -> SharedString {
    format!("{value}°").into()
}

fn seconds_label(value: f32) -> SharedString {
    format!("{value}s").into()
}

fn percent_slider(
    id: &str,
    label: String,
    value: f32,
    range: (f32, f32),
    on_change: impl Fn(f32, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    field(
        id,
        label,
        slider(
            id,
            (range.0, range.1, 1.0),
            (value * 100.0).round(),
            Some(percent_label),
            move |value, cx| on_change(value / 100.0, cx),
        ),
        cx,
    )
}

fn color_input(
    id: &str,
    value: &str,
    on_change: impl Fn(String, &mut App) + 'static,
) -> AnyElement {
    InputColor::new(
        SharedString::from(id.to_owned()),
        value.to_owned(),
        InputColorProps {
            size: SizeValue::Size(Size::Sm),
            full_width: true,
            show_random: true,
            ..InputColorProps::default()
        },
    )
    .on_change(move |color, _window, cx| on_change(color.to_string(), cx))
    .into_any_element()
}

fn color_field(
    id: &str,
    value: &str,
    on_change: impl Fn(String, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    field(
        id,
        t("settings:cosmeticCreator.layers.color"),
        color_input(id, value, on_change),
        cx,
    )
}

fn count_slider(
    id: &str,
    value: u32,
    range: (f32, f32),
    on_change: impl Fn(u32, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    field(
        id,
        t("settings:cosmeticCreator.layers.count"),
        slider(
            id,
            (range.0, range.1, 1.0),
            value as f32,
            None,
            move |value, cx| on_change(value.round() as u32, cx),
        ),
        cx,
    )
}

fn choice_group<Choice: Copy + PartialEq + 'static>(
    id: &str,
    choices: &[(Choice, String, bool)],
    current: Choice,
    on_change: impl Fn(Choice, &mut App) + 'static,
) -> AnyElement {
    let on_change = Rc::new(on_change);
    choices
        .iter()
        .enumerate()
        .fold(
            ButtonGroup::new(ButtonGroupProps {
                color: Color::Neutral.into(),
                ..ButtonGroupProps::default()
            }),
            |group, (index, (choice, label, disabled))| {
                let choice = *choice;
                let on_change = on_change.clone();
                group.item(
                    Button::new(
                        SharedString::from(format!("{id}-{index}")),
                        label.clone(),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(Size::Sm),
                            selected: choice == current,
                            disabled: *disabled,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(move |_event, _window, cx| on_change(choice, cx)),
                )
            },
        )
        .into_any_element()
}

fn animation_fields(
    id: &str,
    animation: Option<CosmeticAnimation>,
    choices: &[Option<CosmeticAnimationType>],
    on_change: impl Fn(Option<CosmeticAnimation>, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let on_change = Rc::new(on_change);
    let labeled: Vec<(Option<CosmeticAnimationType>, String, bool)> = choices
        .iter()
        .map(|choice| {
            let key = choice.map_or("none", |choice| choice.value());
            (
                *choice,
                t(&format!("settings:cosmeticCreator.layers.animations.{key}")),
                false,
            )
        })
        .collect();
    let choice_change = on_change.clone();
    let mut children = vec![field(
        &format!("{id}-animation"),
        t("settings:cosmeticCreator.layers.animation"),
        choice_group(
            &format!("{id}-animation-choice"),
            &labeled,
            animation.map(|animation| animation.kind),
            move |choice, cx| {
                let next = choice.map(|kind| CosmeticAnimation {
                    kind,
                    duration_ms: animation
                        .map_or(DEFAULT_DURATION_MS, |animation| animation.duration_ms),
                });
                choice_change(next, cx);
            },
        ),
        cx,
    )];
    if let Some(animation) = animation {
        let duration_change = on_change.clone();
        children.push(field(
            &format!("{id}-duration"),
            t("settings:cosmeticCreator.layers.duration"),
            slider(
                &format!("{id}-duration-slider"),
                (0.5, 20.0, 0.5),
                animation.duration_ms as f32 / 1000.0,
                Some(seconds_label),
                move |value, cx| {
                    duration_change(
                        Some(CosmeticAnimation {
                            duration_ms: (value * 1000.0).round() as u32,
                            ..animation
                        }),
                        cx,
                    )
                },
            ),
            cx,
        ));
    }
    stack(3.0, children)
}

fn color_stops_field(
    stops: &[String],
    on_change: impl Fn(Vec<String>, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let on_change = Rc::new(on_change);
    let mut rows: Vec<AnyElement> = stops
        .iter()
        .enumerate()
        .map(|(stop_index, stop)| {
            let change_stops = stops.to_vec();
            let change = on_change.clone();
            let remove_stops = stops.to_vec();
            let remove = on_change.clone();
            let remove_label = t("settings:cosmeticCreator.layers.removeColor");
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.0))
                .child(div().flex_1().min_w_0().child(color_input(
                    &format!("cosmetic-layer-stop-{stop_index}"),
                    stop,
                    move |color, cx| {
                        let mut next = change_stops.clone();
                        if let Some(slot) = next.get_mut(stop_index) {
                            *slot = color;
                        }
                        change(next, cx);
                    },
                )))
                .when(stops.len() > 1, |row| {
                    row.child(
                        mutualzz_ui::Tooltip::new(
                            SharedString::from(format!(
                                "cosmetic-layer-stop-{stop_index}-remove-tooltip"
                            )),
                            tooltip::props(remove_label.clone()),
                        )
                        .child(
                            IconButton::new(
                                SharedString::from(format!(
                                    "cosmetic-layer-stop-{stop_index}-remove"
                                )),
                                Icon::new(IconName::X),
                                IconButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Plain,
                                    ..icon_button::default_props(cx)
                                },
                            )
                            .aria_label(remove_label)
                            .on_click(move |_event, _window, cx| {
                                let mut next = remove_stops.clone();
                                next.remove(stop_index);
                                remove(next, cx);
                            }),
                        ),
                    )
                })
                .into_any_element()
        })
        .collect();
    if stops.len() < MAX_COSMETIC_RING_STOPS {
        let add_stops = stops.to_vec();
        let add = on_change.clone();
        rows.push(
            Button::new(
                "cosmetic-layer-stop-add",
                t("settings:cosmeticCreator.layers.addColor"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    ..button::default_props()
                },
            )
            .start_decorator(Icon::new(IconName::Plus))
            .on_click(move |_event, _window, cx| {
                let mut next = add_stops.clone();
                next.push(next.last().cloned().unwrap_or_else(|| "#ffffff".to_owned()));
                add(next, cx);
            })
            .into_any_element(),
        );
    }
    field(
        "cosmetic-layer-colors",
        t("settings:cosmeticCreator.layers.colors"),
        stack(1.25, rows),
        cx,
    )
}

fn fill_fields(layer: &CosmeticFillLayer, check_contrast: bool, cx: &App) -> AnyElement {
    let ratio = lowest_contrast(cx.theme().typography.colors.primary, &layer.stops);
    let stops_layer = layer.clone();
    let mut children = vec![color_stops_field(
        &layer.stops,
        move |stops, cx| {
            update_selected(
                CosmeticLayer::Fill(CosmeticFillLayer {
                    stops,
                    ..stops_layer.clone()
                }),
                cx,
            )
        },
        cx,
    )];
    if layer.stops.len() > 1 {
        let angle_layer = layer.clone();
        children.push(field(
            "cosmetic-layer-angle",
            t("settings:cosmeticCreator.layers.angle"),
            slider(
                "cosmetic-layer-angle-slider",
                (0.0, 360.0, 5.0),
                layer.angle.unwrap_or(90.0),
                Some(degree_label),
                move |value, cx| {
                    update_selected(
                        CosmeticLayer::Fill(CosmeticFillLayer {
                            angle: Some(value),
                            ..angle_layer.clone()
                        }),
                        cx,
                    )
                },
            ),
            cx,
        ));
    }
    let animation_layer = layer.clone();
    children.push(animation_fields(
        "cosmetic-layer-fill",
        layer.animation,
        &[
            None,
            Some(CosmeticAnimationType::Shift),
            Some(CosmeticAnimationType::Flow),
            Some(CosmeticAnimationType::Pulse),
        ],
        move |animation, cx| {
            update_selected(
                CosmeticLayer::Fill(CosmeticFillLayer {
                    animation,
                    ..animation_layer.clone()
                }),
                cx,
            )
        },
        cx,
    ));
    let shifting = layer.animation.is_some_and(|animation| {
        matches!(
            animation.kind,
            CosmeticAnimationType::Shift | CosmeticAnimationType::Flow
        )
    });
    if shifting && layer.stops.len() < 2 {
        children.push(muted_xs(
            t("settings:cosmeticCreator.layers.shiftNeedsColors"),
            cx,
        ));
    }
    if check_contrast && layer.animation.is_some() {
        children.push(muted_xs(
            t("settings:cosmeticCreator.layers.nameplateAnimationHint"),
            cx,
        ));
    }
    if check_contrast && ratio < NAMEPLATE_CONTRAST_TARGET {
        children.push(colored_xs(
            t_args(
                "settings:cosmeticCreator.layers.lowContrast",
                &[
                    ("ratio", &format!("{ratio:.1}")),
                    ("target", &NAMEPLATE_CONTRAST_TARGET.to_string()),
                ],
            ),
            cx.theme().colors.warning,
        ));
    }
    stack(3.0, children)
}

fn ring_fields(layer: &CosmeticRingLayer, cx: &App) -> AnyElement {
    let with = |change: fn(&mut CosmeticRingLayer, f32)| {
        let layer = layer.clone();
        move |value: f32, cx: &mut App| {
            let mut next = layer.clone();
            change(&mut next, value);
            update_selected(CosmeticLayer::Ring(next), cx);
        }
    };
    let stops_layer = layer.clone();
    let style_layer = layer.clone();
    let animation_layer = layer.clone();
    let style = layer.style.unwrap_or(CosmeticRingStyle::Smooth);
    let mut children = vec![
        color_stops_field(
            &layer.stops,
            move |stops, cx| {
                update_selected(
                    CosmeticLayer::Ring(CosmeticRingLayer {
                        stops,
                        ..stops_layer.clone()
                    }),
                    cx,
                )
            },
            cx,
        ),
        field(
            "cosmetic-layer-style",
            t("settings:cosmeticCreator.layers.style"),
            choice_group(
                "cosmetic-layer-style-choice",
                &[
                    (
                        CosmeticRingStyle::Smooth,
                        t("settings:cosmeticCreator.layers.styles.smooth"),
                        false,
                    ),
                    (
                        CosmeticRingStyle::Bands,
                        t("settings:cosmeticCreator.layers.styles.bands"),
                        layer.stops.len() < 2,
                    ),
                    (
                        CosmeticRingStyle::Dashed,
                        t("settings:cosmeticCreator.layers.styles.dashed"),
                        false,
                    ),
                ],
                style,
                move |style, cx| {
                    update_selected(
                        CosmeticLayer::Ring(CosmeticRingLayer {
                            style: Some(style),
                            ..style_layer.clone()
                        }),
                        cx,
                    )
                },
            ),
            cx,
        ),
    ];
    if layer.style == Some(CosmeticRingStyle::Dashed) {
        children.push(field(
            "cosmetic-layer-dashes",
            t("settings:cosmeticCreator.layers.dashes"),
            slider(
                "cosmetic-layer-dashes-slider",
                (4.0, 48.0, 1.0),
                layer.dashes.unwrap_or(16) as f32,
                None,
                with(|layer, value| layer.dashes = Some(value.round() as u32)),
            ),
            cx,
        ));
    }
    children.push(percent_slider(
        "cosmetic-layer-thickness",
        t("settings:cosmeticCreator.layers.thickness"),
        layer.thickness,
        (1.0, 30.0),
        with(|layer, value| layer.thickness = value),
        cx,
    ));
    children.push(profile_inspector_field(
        InspectorField::new(
            "cosmetic-layer-offset",
            t("settings:cosmeticCreator.layers.offset"),
        )
        .hint(t("settings:cosmeticCreator.layers.offsetHint")),
        Some(slider(
            "cosmetic-layer-offset-slider",
            (-30.0, 30.0, 1.0),
            (layer.offset.unwrap_or(0.0) * 100.0).round(),
            Some(percent_label),
            with(|layer, value| layer.offset = Some(value / 100.0)),
        )),
        cx,
    ));
    children.push(animation_fields(
        "cosmetic-layer-ring",
        layer.animation,
        &[
            None,
            Some(CosmeticAnimationType::Rotate),
            Some(CosmeticAnimationType::Pulse),
        ],
        move |animation, cx| {
            update_selected(
                CosmeticLayer::Ring(CosmeticRingLayer {
                    animation,
                    ..animation_layer.clone()
                }),
                cx,
            )
        },
        cx,
    ));
    if layer
        .animation
        .is_some_and(|animation| animation.kind == CosmeticAnimationType::Rotate)
        && layer.stops.len() < 2
    {
        children.push(muted_xs(
            t("settings:cosmeticCreator.layers.rotateNeedsColors"),
            cx,
        ));
    }
    stack(3.0, children)
}

fn sparkles_fields(layer: &CosmeticSparklesLayer, cx: &App) -> AnyElement {
    let color_layer = layer.clone();
    let count_layer = layer.clone();
    let size_layer = layer.clone();
    let seed_layer = layer.clone();
    let animation_layer = layer.clone();
    stack(
        3.0,
        vec![
            color_field(
                "cosmetic-layer-color",
                &layer.color,
                move |color, cx| {
                    update_selected(
                        CosmeticLayer::Sparkles(CosmeticSparklesLayer {
                            color,
                            ..color_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
            count_slider(
                "cosmetic-layer-count",
                layer.count,
                (1.0, 24.0),
                move |count, cx| {
                    update_selected(
                        CosmeticLayer::Sparkles(CosmeticSparklesLayer {
                            count,
                            ..count_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
            percent_slider(
                "cosmetic-layer-size",
                t("settings:cosmeticCreator.layers.sparkleSize"),
                layer.size,
                (2.0, 15.0),
                move |size, cx| {
                    update_selected(
                        CosmeticLayer::Sparkles(CosmeticSparklesLayer {
                            size,
                            ..size_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
            div()
                .flex()
                .child(
                    Button::new(
                        "cosmetic-layer-shuffle",
                        t("settings:cosmeticCreator.layers.shuffle"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            ..button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::Shuffle))
                    .on_click(move |_event, _window, cx| {
                        update_selected(
                            CosmeticLayer::Sparkles(CosmeticSparklesLayer {
                                seed: Some(random_seed()),
                                ..seed_layer.clone()
                            }),
                            cx,
                        )
                    }),
                )
                .into_any_element(),
            animation_fields(
                "cosmetic-layer-sparkles",
                layer.animation,
                &[None, Some(CosmeticAnimationType::Twinkle)],
                move |animation, cx| {
                    update_selected(
                        CosmeticLayer::Sparkles(CosmeticSparklesLayer {
                            animation,
                            ..animation_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
        ],
    )
}

fn orbit_fields(layer: &CosmeticOrbitLayer, cx: &App) -> AnyElement {
    let with = |change: fn(&mut CosmeticOrbitLayer, f32)| {
        let layer = layer.clone();
        move |value: f32, cx: &mut App| {
            let mut next = layer.clone();
            change(&mut next, value);
            update_selected(CosmeticLayer::Orbit(next), cx);
        }
    };
    let color_layer = layer.clone();
    let count_layer = layer.clone();
    let animation_layer = layer.clone();
    stack(
        3.0,
        vec![
            color_field(
                "cosmetic-layer-color",
                &layer.color,
                move |color, cx| {
                    update_selected(
                        CosmeticLayer::Orbit(CosmeticOrbitLayer {
                            color,
                            ..color_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
            count_slider(
                "cosmetic-layer-count",
                layer.count,
                (1.0, 12.0),
                move |count, cx| {
                    update_selected(
                        CosmeticLayer::Orbit(CosmeticOrbitLayer {
                            count,
                            ..count_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
            percent_slider(
                "cosmetic-layer-size",
                t("settings:cosmeticCreator.layers.dotSize"),
                layer.size,
                (2.0, 12.0),
                with(|layer, value| layer.size = value),
                cx,
            ),
            percent_slider(
                "cosmetic-layer-offset",
                t("settings:cosmeticCreator.layers.offset"),
                layer.offset.unwrap_or(0.0),
                (-30.0, 30.0),
                with(|layer, value| layer.offset = Some(value)),
                cx,
            ),
            animation_fields(
                "cosmetic-layer-orbit",
                layer.animation,
                &[
                    None,
                    Some(CosmeticAnimationType::Rotate),
                    Some(CosmeticAnimationType::Pulse),
                ],
                move |animation, cx| {
                    update_selected(
                        CosmeticLayer::Orbit(CosmeticOrbitLayer {
                            animation,
                            ..animation_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
        ],
    )
}

fn shimmer_fields(layer: &CosmeticShimmerLayer, cx: &App) -> AnyElement {
    let with = |change: fn(&mut CosmeticShimmerLayer, f32)| {
        let layer = layer.clone();
        move |value: f32, cx: &mut App| {
            let mut next = layer.clone();
            change(&mut next, value);
            update_selected(CosmeticLayer::Shimmer(next), cx);
        }
    };
    let color_layer = layer.clone();
    stack(
        3.0,
        vec![
            color_field(
                "cosmetic-layer-color",
                &layer.color,
                move |color, cx| {
                    update_selected(
                        CosmeticLayer::Shimmer(CosmeticShimmerLayer {
                            color,
                            ..color_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
            percent_slider(
                "cosmetic-layer-band-width",
                t("settings:cosmeticCreator.layers.bandWidth"),
                layer.width,
                (5.0, 50.0),
                with(|layer, value| layer.width = value),
                cx,
            ),
            field(
                "cosmetic-layer-angle",
                t("settings:cosmeticCreator.layers.angle"),
                slider(
                    "cosmetic-layer-angle-slider",
                    (0.0, 360.0, 5.0),
                    layer.angle.unwrap_or(20.0),
                    Some(degree_label),
                    with(|layer, value| layer.angle = Some(value)),
                ),
                cx,
            ),
            field(
                "cosmetic-layer-duration",
                t("settings:cosmeticCreator.layers.duration"),
                slider(
                    "cosmetic-layer-duration-slider",
                    (1.0, 20.0, 0.5),
                    layer.duration_ms as f32 / 1000.0,
                    Some(seconds_label),
                    with(|layer, value| layer.duration_ms = (value * 1000.0).round() as u32),
                ),
                cx,
            ),
            muted_xs(t("settings:cosmeticCreator.layers.shimmerHint"), cx),
        ],
    )
}

fn glow_fields(layer: &CosmeticGlowLayer, cx: &App) -> AnyElement {
    let color_layer = layer.clone();
    let blur_layer = layer.clone();
    let animation_layer = layer.clone();
    stack(
        3.0,
        vec![
            color_field(
                "cosmetic-layer-color",
                &layer.color,
                move |color, cx| {
                    update_selected(
                        CosmeticLayer::Glow(CosmeticGlowLayer {
                            color,
                            ..color_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
            percent_slider(
                "cosmetic-layer-glow-size",
                t("settings:cosmeticCreator.layers.glowSize"),
                layer.blur,
                (0.0, 50.0),
                move |blur, cx| {
                    update_selected(
                        CosmeticLayer::Glow(CosmeticGlowLayer {
                            blur,
                            ..blur_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
            animation_fields(
                "cosmetic-layer-glow",
                layer.animation,
                &[None, Some(CosmeticAnimationType::Pulse)],
                move |animation, cx| {
                    update_selected(
                        CosmeticLayer::Glow(CosmeticGlowLayer {
                            animation,
                            ..animation_layer.clone()
                        }),
                        cx,
                    )
                },
                cx,
            ),
        ],
    )
}

pub fn cosmetic_upload_note(kind: CosmeticKind, cx: &App) -> AnyElement {
    let image_size = kind.image_size();
    let megabytes = (MAX_COSMETIC_IMAGE_BYTES / 1024 / 1024).to_string();
    let minimum = (image_size.width / 2).to_string();
    let size = format!("{}×{}", image_size.width, image_size.height);
    let mut lines = vec![t_args(
        "settings:cosmeticCreator.upload.formats",
        &[("megabytes", &megabytes)],
    )];
    lines.push(match kind {
        CosmeticKind::ProfileEffect => t_args(
            "settings:cosmeticCreator.upload.sizeProfileEffect",
            &[
                ("width", &image_size.width.to_string()),
                (
                    "maxHeight",
                    &image_size
                        .max_height
                        .unwrap_or(image_size.height)
                        .to_string(),
                ),
                ("minimum", &minimum),
            ],
        ),
        CosmeticKind::Nameplate => t_args(
            "settings:cosmeticCreator.upload.sizeNameplate",
            &[("size", &size), ("minimum", &minimum)],
        ),
        CosmeticKind::ProfileFrame => t_args(
            "settings:cosmeticCreator.upload.sizeProfileFrame",
            &[("size", &size), ("minimum", &minimum)],
        ),
        _ => t_args(
            "settings:cosmeticCreator.upload.size",
            &[("size", &size), ("minimum", &minimum)],
        ),
    });
    match kind {
        CosmeticKind::Decoration => {
            lines.push(t_args(
                "settings:cosmeticCreator.upload.decorationLayout",
                &[("avatar", &COSMETIC_DECORATION_AVATAR_AREA.to_string())],
            ));
            lines.push(t_args(
                "settings:cosmeticCreator.upload.decorationSmallAvatars",
                &[("minimum", &MIN_DECORATION_ART_AVATAR_SIZE.to_string())],
            ));
        }
        CosmeticKind::Nameplate => {
            lines.push(t("settings:cosmeticCreator.upload.nameplateLayout"));
            lines.push(t("settings:cosmeticCreator.upload.nameplateAnimation"));
        }
        CosmeticKind::ProfileEffect => {
            lines.push(t("settings:cosmeticCreator.upload.profileEffectLayout"));
            lines.push(t("settings:cosmeticCreator.upload.profileEffectAnimation"));
        }
        CosmeticKind::ProfileFrame => {
            lines.push(t_args(
                "settings:cosmeticCreator.upload.profileFrameLayout",
                &[
                    ("slice", &COSMETIC_FRAME_IMAGE_SLICE.to_string()),
                    ("outset", &COSMETIC_FRAME_IMAGE_OUTSET.to_string()),
                ],
            ));
            lines.push(t("settings:cosmeticCreator.upload.profileFrameAnimation"));
        }
        CosmeticKind::Unknown => {}
    }
    let primary = cx.theme().typography.colors.primary;
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(0.75))
        .p(theme_spacing(1.25))
        .border_1()
        .border_color(primary.opacity(BORDER_ALPHA))
        .rounded(px(UPLOAD_NOTE_RADIUS))
        .child(
            div()
                .typography(TypographyLevel::LabelXs)
                .child(t("settings:cosmeticCreator.upload.title")),
        )
        .children(lines.into_iter().map(|line| muted_xs(line, cx)))
        .into_any_element()
}

impl CosmeticCreatorPage {
    fn pick_image(&mut self, replace_index: Option<usize>, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |page, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = page.update(cx, |page, cx| page.upload_image(path, replace_index, cx));
        })
        .detach();
    }

    fn upload_image(
        &mut self,
        path: std::path::PathBuf,
        replace_index: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let kind = cosmetic_creator_store::read(cx).values.kind;
        self.uploading = true;
        self.replace_index = replace_index;
        cx.notify();
        let rest = self.rest.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.upload_cosmetic_asset(kind, path).await },
            );
        cx.spawn(async move |page, cx| {
            let result = request.await;
            let _ = page.update(cx, |page, cx| {
                page.uploading = false;
                match result {
                    Ok(asset) => cosmetic_creator_store::update(cx, |state| match replace_index {
                        Some(index) => state.update_layer(
                            index,
                            CosmeticLayer::Image(CosmeticImageLayer { asset_id: asset.id }),
                        ),
                        None => state.add_image_layer(asset.id),
                    }),
                    Err(error) => {
                        let message = rest_message(&error);
                        toast::show_error(
                            if message.is_empty() {
                                t("settings:cosmeticCreator.actionFailed")
                            } else {
                                message
                            },
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn add_layer_menu(
        &self,
        kind: CosmeticKind,
        layer_count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let allowed = kind.layer_types();
        let addable: Vec<CosmeticLayerType> = ADDABLE_COSMETIC_LAYER_TYPES
            .iter()
            .copied()
            .filter(|layer_type| allowed.contains(layer_type))
            .collect();
        let can_add_image = allowed.contains(&CosmeticLayerType::Image);
        let primary = cx.theme().colors.primary;
        let primary_text = cx.theme().typography.colors.primary;
        let menu_row =
            |layer_type: CosmeticLayerType, on_click: Box<dyn Fn(&mut App)>, cx: &App| {
                div()
                    .id(SharedString::from(format!(
                        "cosmetic-add-layer-{}",
                        layer_type.value()
                    )))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .w_full()
                    .py(theme_spacing(1.0))
                    .px(theme_spacing(1.25))
                    .rounded(px(MENU_ROW_RADIUS))
                    .cursor_pointer()
                    .text_color(primary_text)
                    .hover(move |style| style.bg(primary_text.opacity(MENU_HOVER_ALPHA)))
                    .on_click(move |_event, _window, cx| on_click(cx))
                    .child(
                        Icon::new(layer_icon(layer_type))
                            .size(px(MENU_ICON_SIZE))
                            .color(primary),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(0.25))
                            .min_w_0()
                            .child(
                                div()
                                    .typography(TypographyLevel::LabelSm)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(layer_type_label(layer_type)),
                            )
                            .child(muted_xs(
                                t(&format!(
                                    "settings:cosmeticCreator.layers.hints.{}",
                                    layer_type.value()
                                )),
                                cx,
                            )),
                    )
                    .into_any_element()
            };
        let content = if self.add_menu_image_step {
            let back_page = cx.weak_entity();
            let choose_page = cx.weak_entity();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .p(theme_spacing(0.5))
                .child(cosmetic_upload_note(kind, cx))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(
                            Button::new(
                                "cosmetic-add-layer-back",
                                t("common:back"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Plain,
                                    color: Color::Neutral.into(),
                                    ..button::default_props()
                                },
                            )
                            .start_decorator(Icon::new(IconName::CaretLeft))
                            .on_click(move |_event, _window, cx| {
                                let _ = back_page.update(cx, |page, cx| {
                                    page.add_menu_image_step = false;
                                    cx.notify();
                                });
                            }),
                        )
                        .child(
                            Button::new(
                                "cosmetic-add-layer-choose",
                                t("settings:cosmeticCreator.layers.chooseImage"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    color: Color::Primary.into(),
                                    ..button::default_props()
                                },
                            )
                            .on_click(move |_event, _window, cx| {
                                let _ = choose_page.update(cx, |page, cx| {
                                    page.set_add_menu_open(false, cx);
                                    page.pick_image(None, cx);
                                });
                            }),
                        ),
                )
                .into_any_element()
        } else {
            let mut rows: Vec<AnyElement> = addable
                .iter()
                .copied()
                .map(|layer_type| {
                    let page = cx.weak_entity();
                    menu_row(
                        layer_type,
                        Box::new(move |cx| {
                            let _ = page.update(cx, |page, cx| page.set_add_menu_open(false, cx));
                            cosmetic_creator_store::update(cx, |state| state.add_layer(layer_type));
                        }),
                        cx,
                    )
                })
                .collect();
            if can_add_image {
                let page = cx.weak_entity();
                rows.push(menu_row(
                    CosmeticLayerType::Image,
                    Box::new(move |cx| {
                        let _ = page.update(cx, |page, cx| {
                            page.add_menu_image_step = true;
                            cx.notify();
                        });
                    }),
                    cx,
                ));
            }
            if addable.is_empty() && !can_add_image {
                rows.push(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(cx.theme().typography.colors.muted)
                        .p(theme_spacing(1.0))
                        .child(t("settings:cosmeticCreator.layers.empty"))
                        .into_any_element(),
                );
            }
            stack(0.5, rows)
        };
        let open_page = cx.weak_entity();
        Popover::new(
            "cosmetic-add-layer",
            PopoverProps {
                placement: Some(PopoverPlacement::Bottom),
                align: PopoverAlign::Start,
                elevation: embossed(5, 2),
                padding: theme_spacing(0.75),
                ..PopoverProps::default()
            },
        )
        .open(self.add_menu_open)
        .on_open_change(move |open, _window, cx| {
            let _ = open_page.update(cx, |page, cx| page.set_add_menu_open(open, cx));
        })
        .trigger(
            Button::new(
                "cosmetic-add-layer-trigger",
                t("settings:cosmeticCreator.layers.add"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Primary.into(),
                    disabled: layer_count >= MAX_COSMETIC_LAYERS,
                    loading: self.uploading && self.replace_index.is_none(),
                    ..button::default_props()
                },
            )
            .start_decorator(Icon::new(IconName::Plus)),
        )
        .child(div().max_w(gpui::rems(MENU_MAX_WIDTH_REMS)).child(content))
        .into_any_element()
    }

    fn set_add_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.add_menu_open = open;
        if !open {
            self.add_menu_image_step = false;
        }
        cx.notify();
    }

    fn layer_drag_end(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let layers = cosmetic_creator_store::read(cx).values.spec.layers.clone();
        let keys = layer_keys(&layers);
        let Some(drop) = self.layer_sortable.release(&keys, now) else {
            return;
        };
        let moved = drop.is_move();
        if moved {
            let last = layers.len() - 1;
            let (from_index, to_index) = (last - drop.old_index, last - drop.new_index);
            cosmetic_creator_store::update(cx, |state| state.reorder_layer(from_index, to_index));
        }
        self.layer_sortable
            .settle(drop, moved, DropAnimation::SlideIntoPlace, now);
    }

    fn layer_rows(
        &self,
        layers: &[CosmeticLayer],
        selected_index: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = Instant::now();
        let keys = layer_keys(layers);
        let offsets = self.layer_sortable.offsets(&keys, now);
        let dragging_key = self.layer_sortable.dragging_key().cloned();
        let capturing = self.layer_sortable.is_capturing();
        let frames = self.layer_sortable.animation_frames(now);
        let layer_count = layers.len();
        let primary = cx.theme().colors.primary;
        let primary_text = cx.theme().typography.colors.primary;
        let rows: Vec<AnyElement> = layers
            .iter()
            .enumerate()
            .rev()
            .enumerate()
            .map(|(display_index, (index, layer))| {
                let key = keys[display_index].clone();
                let dragging = dragging_key.as_ref() == Some(&key);
                let selected = selected_index == Some(index);
                let offset = offsets.get(display_index).copied().unwrap_or_default();
                let measure = self.layer_sortable.measure(display_index, layer_count, now);
                let layer_type = layer.layer_type().unwrap_or(CosmeticLayerType::Ring);
                let group = SharedString::from(format!("{key}-group"));
                let grip_page = cx.weak_entity();
                let grip_key = key.clone();
                let actions: [(&str, String, IconName, bool, bool); 3] = [
                    (
                        "up",
                        t("settings:cosmeticCreator.layers.moveUp"),
                        IconName::ArrowUp,
                        index + 1 >= layer_count,
                        false,
                    ),
                    (
                        "down",
                        t("settings:cosmeticCreator.layers.moveDown"),
                        IconName::ArrowDown,
                        index == 0,
                        false,
                    ),
                    (
                        "remove",
                        t("settings:cosmeticCreator.layers.remove"),
                        IconName::Trash,
                        false,
                        true,
                    ),
                ];
                let action_buttons: Vec<AnyElement> = actions
                    .into_iter()
                    .map(|(action_key, label, icon, disabled, danger)| {
                        let group = group.clone();
                        div()
                            .when(!selected, |wrapper| {
                                wrapper
                                    .opacity(0.0)
                                    .group_hover(group, |style| style.opacity(1.0))
                            })
                            .child(
                                mutualzz_ui::Tooltip::new(
                                    SharedString::from(format!("{key}-{action_key}-tooltip")),
                                    mutualzz_ui::TooltipProps {
                                        placement: mutualzz_ui::TooltipPlacement::Top,
                                        ..tooltip::props(label.clone())
                                    },
                                )
                                .child(
                                    IconButton::new(
                                        SharedString::from(format!("{key}-{action_key}")),
                                        Icon::new(icon),
                                        IconButtonProps {
                                            size: SizeValue::Size(Size::Sm),
                                            variant: Variant::Plain,
                                            disabled,
                                            color: if danger {
                                                Color::Danger.into()
                                            } else {
                                                icon_button::default_props(cx).color
                                            },
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .aria_label(label)
                                    .on_click(
                                        move |_event, _window, cx| {
                                            cx.stop_propagation();
                                            cosmetic_creator_store::update(cx, |state| {
                                                match action_key {
                                                    "up" => state.move_layer(index, 1),
                                                    "down" => state.move_layer(index, -1),
                                                    _ => state.remove_layer(index),
                                                }
                                            });
                                        },
                                    ),
                                ),
                            )
                            .into_any_element()
                    })
                    .collect();
                let outline = selected.then(|| {
                    let reach = OUTLINE_WIDTH + OUTLINE_OFFSET;
                    div()
                        .absolute()
                        .top(px(-reach))
                        .left(px(-reach))
                        .right(px(-reach))
                        .bottom(px(-reach))
                        .rounded(px(LAYER_ROW_RADIUS + reach))
                        .border(px(OUTLINE_WIDTH))
                        .border_color(primary)
                });
                div()
                    .id(key.clone())
                    .group(group.clone())
                    .relative()
                    .top(offset.y)
                    .flex()
                    .flex_row()
                    .items_center()
                    .h(px(LAYER_ROW_HEIGHT))
                    .border_1()
                    .border_color(primary_text.opacity(BORDER_ALPHA))
                    .rounded(px(LAYER_ROW_RADIUS))
                    .user_select_none()
                    .when(dragging, |row| row.opacity(DRAGGING_OPACITY))
                    .hover(move |style| style.border_color(primary))
                    .child(
                        div()
                            .id(SharedString::from(format!("{key}-grip")))
                            .flex()
                            .items_center()
                            .self_stretch()
                            .pl(theme_spacing(1.0))
                            .opacity(GRIP_OPACITY)
                            .when(dragging, |grip| grip.cursor_grabbing())
                            .when(!dragging, |grip| grip.cursor_grab())
                            .aria_label(t("settings:cosmeticCreator.layers.drag"))
                            .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                                cx.stop_propagation();
                                let position = event.position;
                                let _ = grip_page.update(cx, |page, cx| {
                                    page.layer_sortable.begin(grip_key.clone(), position);
                                    cx.notify();
                                });
                            })
                            .child(icon_slot(
                                LAYER_ICON_SIZE,
                                Icon::new(IconName::DotsSixVertical),
                            )),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{key}-select")))
                            .flex()
                            .flex_row()
                            .flex_1()
                            .items_center()
                            .self_stretch()
                            .gap(theme_spacing(1.0))
                            .px(theme_spacing(1.0))
                            .rounded(px(LAYER_ROW_RADIUS))
                            .text_size(px(LAYER_FONT_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(primary_text)
                            .cursor_pointer()
                            .on_click(move |_event, _window, cx| {
                                cosmetic_creator_store::update(cx, |state| {
                                    state.select_layer(Some(index))
                                });
                            })
                            .child(
                                Icon::new(layer_icon(layer_type))
                                    .size(px(LAYER_ICON_SIZE))
                                    .color(primary),
                            )
                            .child(layer_type_label(layer_type)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .pr(theme_spacing(0.5))
                            .children(action_buttons),
                    )
                    .children(outline)
                    .child(measure)
                    .into_any_element()
            })
            .collect();
        let move_page = cx.weak_entity();
        let up_page = cx.weak_entity();
        div()
            .relative()
            .child(stack(1.25, rows))
            .children(frames)
            .when(capturing, |list| {
                list.child(pointer_capture(
                    move |position, _window, cx| {
                        let _ = move_page.update(cx, |page, cx| {
                            page.layer_sortable.move_to(position);
                            cx.notify();
                        });
                    },
                    move |_window, cx| {
                        let _ = up_page.update(cx, |page, cx| {
                            page.layer_drag_end(cx);
                            cx.notify();
                        });
                    },
                ))
            })
            .into_any_element()
    }

    pub(super) fn layers_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = cosmetic_creator_store::read(cx);
        let kind = state.values.kind;
        let layers = state.values.spec.layers.clone();
        let selected_index = state.selected_layer_index;
        let selected_layer = state.selected_layer().cloned();
        let card_radius = state.values.spec.frame_card_radius();
        let spec_error = state
            .errors
            .iter()
            .find(|(path, _)| path.starts_with("spec"))
            .map(|(_, message)| message.clone());
        let muted = cx.theme().typography.colors.muted;
        let danger = cx.theme().colors.danger;
        let divider = cx.theme().typography.colors.primary.opacity(DIVIDER_ALPHA);

        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .typography(TypographyLevel::LabelXs)
                    .text_color(muted)
                    .child(t_args(
                        "settings:cosmeticCreator.layers.usage",
                        &[
                            ("count", &layers.len().to_string()),
                            ("max", &MAX_COSMETIC_LAYERS.to_string()),
                        ],
                    )),
            )
            .child(self.add_layer_menu(kind, layers.len(), cx))
            .into_any_element();
        let list = if layers.is_empty() {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(t("settings:cosmeticCreator.layers.empty"))
                .into_any_element()
        } else {
            self.layer_rows(&layers, selected_index, cx)
        };
        let mut top = vec![header, list];
        top.extend(spec_error.map(|message| colored_xs(message, danger)));
        let mut children = vec![stack(1.75, top)];

        if kind == CosmeticKind::ProfileFrame {
            children.push(field(
                "cosmetic-layer-card-radius",
                t("settings:cosmeticCreator.layers.cardRadius"),
                slider(
                    "cosmetic-layer-card-radius-slider",
                    (0.0, COSMETIC_FRAME_MAX_CARD_RADIUS, 1.0),
                    card_radius,
                    None,
                    |value, cx| {
                        cosmetic_creator_store::update(cx, |state| {
                            state.set_card_radius(Some(value))
                        })
                    },
                ),
                cx,
            ));
        }

        match (selected_layer, selected_index) {
            (Some(layer), Some(index)) => {
                let fields = match &layer {
                    CosmeticLayer::Ring(layer) => ring_fields(layer, cx),
                    CosmeticLayer::Fill(layer) => {
                        fill_fields(layer, kind == CosmeticKind::Nameplate, cx)
                    }
                    CosmeticLayer::Image(layer) => self.image_fields(layer, kind, index, cx),
                    CosmeticLayer::Sparkles(layer) => sparkles_fields(layer, cx),
                    CosmeticLayer::Orbit(layer) => orbit_fields(layer, cx),
                    CosmeticLayer::Shimmer(layer) => shimmer_fields(layer, cx),
                    CosmeticLayer::Glow(layer) => glow_fields(layer, cx),
                    CosmeticLayer::Unknown => div().into_any_element(),
                };
                children.push(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(3.0))
                        .pt(theme_spacing(3.0))
                        .border_t_1()
                        .border_color(divider)
                        .child(fields)
                        .into_any_element(),
                );
            }
            _ if !layers.is_empty() => {
                children.push(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t("settings:cosmeticCreator.layers.selectLayer"))
                        .into_any_element(),
                );
            }
            _ => {}
        }
        stack(3.0, children)
    }

    fn image_fields(
        &self,
        layer: &CosmeticImageLayer,
        kind: CosmeticKind,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let primary = cx.theme().typography.colors.primary;
        let page = cx.weak_entity();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(
                img(self.rest.cosmetic_asset_url(&layer.asset_id, true))
                    .w(px(IMAGE_PREVIEW_SIZE))
                    .h(px(IMAGE_PREVIEW_SIZE))
                    .rounded(px(IMAGE_PREVIEW_RADIUS))
                    .border_1()
                    .border_color(primary.opacity(BORDER_ALPHA))
                    .object_fit(ObjectFit::Contain),
            )
            .child(cosmetic_upload_note(kind, cx))
            .child(
                div().flex().child(
                    Button::new(
                        "cosmetic-layer-replace-image",
                        t("settings:cosmeticCreator.layers.replaceImage"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            color: Color::Neutral.into(),
                            loading: self.uploading && self.replace_index == Some(index),
                            ..button::default_props()
                        },
                    )
                    .on_click(move |_event, _window, cx| {
                        let _ = page.update(cx, |page, cx| page.pick_image(Some(index), cx));
                    }),
                ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mutualzz_client::cosmetics::creator::create_default_layer;

    #[test]
    fn contrast_matches_wcag() {
        let black = parse_color("#000000").unwrap();
        let white = parse_color("#ffffff").unwrap();
        assert!((contrast_ratio(black, white) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(white, white) - 1.0).abs() < 0.001);
    }

    #[test]
    fn layer_keys_list_top_first_and_tell_duplicates_apart() {
        let ring = create_default_layer(CosmeticLayerType::Ring);
        let glow = create_default_layer(CosmeticLayerType::Glow);
        let keys = layer_keys(&[ring.clone(), glow, ring]);
        assert_eq!(keys.len(), 3);
        assert_ne!(keys[0], keys[2]);
        assert!(keys[0].ends_with("-0"));
        assert!(keys[2].ends_with("-1"));
    }
}
