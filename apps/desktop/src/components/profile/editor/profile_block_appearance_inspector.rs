use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window, div, prelude::*};
use gpui_phosphor::{Icon, IconName};
use mutualzz_protocol::ProfileBlockAppearance;
use mutualzz_ui::{
    Button, ButtonGroup, ButtonGroupProps, ButtonProps, InputColor, InputColorProps, Slider,
    SliderProps, SliderValueLabelDisplay,
};
use mutualzz_ui_core::profile_block_style::{
    PROFILE_BLOCK_BLUR_MAX, PROFILE_BLOCK_BORDER_WIDTH_MAX, PROFILE_BLOCK_OPACITY_MAX,
    PROFILE_BLOCK_OPACITY_MIN, PROFILE_BLOCK_PADDING_MAX, supports_profile_block_padding,
    supports_profile_block_text_align,
};
use mutualzz_ui_core::{Color, Hsva, Size, SizeValue, theme_spacing};

use crate::components::profile::editor::profile_inspector_field::{
    InspectorAction, InspectorField, profile_inspector_field,
};

const NO_OPTION: &str = "none";
const DEFAULT_PADDING: f64 = 12.0;
const GRID_COLUMNS: usize = 3;
const GRID_GAP: f32 = 1.5;
const TEXT_EFFECTS_WITH_COLOR: [&str; 4] = ["glow", "neon", "shadow", "outline"];

const TEXT_ALIGNS: [(&str, &str); 3] = [
    (
        "left",
        "settings:profile.inspector.blockStyle.textAligns.left",
    ),
    (
        "center",
        "settings:profile.inspector.blockStyle.textAligns.center",
    ),
    (
        "right",
        "settings:profile.inspector.blockStyle.textAligns.right",
    ),
];
const OUTLINES: [(&str, &str); 2] = [
    (
        "show",
        "settings:profile.inspector.blockStyle.outlines.show",
    ),
    (
        "hide",
        "settings:profile.inspector.blockStyle.outlines.hide",
    ),
];

const BORDER_STYLES: [(&str, &str); 3] = [
    (
        "solid",
        "settings:profile.inspector.blockStyle.borderStyles.solid",
    ),
    (
        "dashed",
        "settings:profile.inspector.blockStyle.borderStyles.dashed",
    ),
    (
        "dotted",
        "settings:profile.inspector.blockStyle.borderStyles.dotted",
    ),
];
const SHADOWS: [(&str, &str); 4] = [
    ("none", "settings:profile.inspector.blockStyle.shadows.none"),
    ("soft", "settings:profile.inspector.blockStyle.shadows.soft"),
    (
        "strong",
        "settings:profile.inspector.blockStyle.shadows.strong",
    ),
    ("glow", "settings:profile.inspector.blockStyle.shadows.glow"),
];
const TEXT_EFFECTS: [(&str, &str); 7] = [
    ("none", "settings:profile.inspector.appearance.effects.none"),
    ("glow", "settings:profile.inspector.appearance.effects.glow"),
    ("neon", "settings:profile.inspector.appearance.effects.neon"),
    (
        "shadow",
        "settings:profile.inspector.appearance.effects.shadow",
    ),
    (
        "outline",
        "settings:profile.inspector.appearance.effects.outline",
    ),
    (
        "shimmer",
        "settings:profile.inspector.appearance.effects.shimmer",
    ),
    (
        "rainbow",
        "settings:profile.inspector.appearance.effects.rainbow",
    ),
];
const ENTRANCES: [(&str, &str); 9] = [
    (
        "none",
        "settings:profile.inspector.blockStyle.entrances.none",
    ),
    (
        "fade",
        "settings:profile.inspector.blockStyle.entrances.fade",
    ),
    (
        "slide",
        "settings:profile.inspector.blockStyle.entrances.slide",
    ),
    (
        "slideDown",
        "settings:profile.inspector.blockStyle.entrances.slideDown",
    ),
    (
        "slideLeft",
        "settings:profile.inspector.blockStyle.entrances.slideLeft",
    ),
    (
        "slideRight",
        "settings:profile.inspector.blockStyle.entrances.slideRight",
    ),
    (
        "zoom",
        "settings:profile.inspector.blockStyle.entrances.zoom",
    ),
    (
        "blur",
        "settings:profile.inspector.blockStyle.entrances.blur",
    ),
    (
        "flip",
        "settings:profile.inspector.blockStyle.entrances.flip",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppearanceSection {
    Layout,
    Text,
    Fill,
    Shape,
    Effects,
    Reset,
    Motion,
}

pub const ALL_SECTIONS: [AppearanceSection; 7] = [
    AppearanceSection::Layout,
    AppearanceSection::Text,
    AppearanceSection::Fill,
    AppearanceSection::Shape,
    AppearanceSection::Effects,
    AppearanceSection::Reset,
    AppearanceSection::Motion,
];

pub type AppearancePatch = Box<dyn Fn(&mut ProfileBlockAppearance)>;

pub type AppearanceChange = Rc<dyn Fn(AppearancePatch, &mut Window, &mut App)>;

pub fn normalize_appearance(appearance: ProfileBlockAppearance) -> Option<ProfileBlockAppearance> {
    let mut normalized = ProfileBlockAppearance::default();
    if appearance.border_width.is_some_and(|width| width != 0.0) {
        normalized.border_width = appearance.border_width;
        normalized.border_style = appearance
            .border_style
            .filter(|style| !style.is_empty() && style != "solid");
        normalized.border_color = appearance.border_color.filter(|color| !color.is_empty());
    }
    normalized.hide_outline = appearance.hide_outline.filter(|hidden| *hidden);
    if appearance
        .shadow
        .as_deref()
        .is_some_and(|shadow| !shadow.is_empty())
    {
        normalized.shadow = appearance.shadow;
        normalized.shadow_color = appearance.shadow_color.filter(|color| !color.is_empty());
    }
    if appearance
        .opacity
        .is_some_and(|opacity| opacity < PROFILE_BLOCK_OPACITY_MAX)
    {
        normalized.opacity = appearance.opacity;
    }
    if appearance.blur.is_some_and(|blur| blur != 0.0) {
        normalized.blur = appearance.blur;
    }
    normalized.padding = appearance.padding;
    normalized.text_align = appearance
        .text_align
        .filter(|align| !align.is_empty() && align != "left");
    normalized.font = appearance.font.filter(|font| !font.is_empty());
    normalized.entrance = appearance.entrance.filter(|entrance| !entrance.is_empty());
    if appearance
        .text_effect
        .as_deref()
        .is_some_and(|effect| !effect.is_empty())
    {
        normalized.text_effect = appearance.text_effect;
        normalized.text_effect_color = appearance
            .text_effect_color
            .filter(|color| !color.is_empty());
    }
    (normalized != ProfileBlockAppearance::default()).then_some(normalized)
}

fn to_hex_color(color: &str) -> Option<String> {
    Hsva::from_hex(color.trim()).map(Hsva::to_hex)
}

struct AppearanceContext {
    id: SharedString,
    on_change: AppearanceChange,
}

impl AppearanceContext {
    fn updater(
        &self,
        patch: impl Fn(&mut ProfileBlockAppearance) + 'static,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let on_change = self.on_change.clone();
        let patch = Rc::new(patch);
        move |window, cx| {
            let patch = patch.clone();
            on_change(Box::new(move |appearance| patch(appearance)), window, cx);
        }
    }

    fn updater_with_value(&self) -> impl Fn(AppearancePatch, &mut Window, &mut App) + 'static {
        let on_change = self.on_change.clone();
        move |patch, window, cx| on_change(patch, window, cx)
    }

    fn reset(
        &self,
        visible: bool,
        patch: impl Fn(&mut ProfileBlockAppearance) + 'static,
    ) -> Option<InspectorAction> {
        visible.then(|| Rc::new(self.updater(patch)) as InspectorAction)
    }

    fn element_id(&self, suffix: &str) -> SharedString {
        SharedString::from(format!("{}-{suffix}", self.id))
    }

    fn slider(
        &self,
        suffix: &str,
        range: (f64, f64, f64),
        value: f64,
        unit: &'static str,
        patch: impl Fn(&mut ProfileBlockAppearance, f64) + 'static,
    ) -> AnyElement {
        let (min, max, step) = range;
        let on_change = self.on_change.clone();
        let patch = Rc::new(patch);
        Slider::new(
            self.element_id(suffix),
            SliderProps {
                min: min as f32,
                max: max as f32,
                step: step as f32,
                value_label_display: SliderValueLabelDisplay::Auto,
                ..SliderProps::default()
            },
            value as f32,
        )
        .value_label_format(move |value| format!("{value}{unit}").into())
        .on_change(move |value, window, cx| {
            let patch = patch.clone();
            on_change(
                Box::new(move |appearance| patch(appearance, f64::from(value))),
                window,
                cx,
            );
        })
        .into_any_element()
    }

    fn color_input(
        &self,
        suffix: &str,
        value: String,
        patch: impl Fn(&mut ProfileBlockAppearance, String) + 'static,
    ) -> AnyElement {
        let on_change = self.on_change.clone();
        let patch = Rc::new(patch);
        InputColor::new(
            self.element_id(suffix),
            value,
            InputColorProps {
                size: SizeValue::Size(Size::Sm),
                full_width: true,
                ..InputColorProps::default()
            },
        )
        .on_change(move |color, window, cx| {
            let Some(hex_color) = to_hex_color(&color) else {
                return;
            };
            let patch = patch.clone();
            on_change(
                Box::new(move |appearance| patch(appearance, hex_color.clone())),
                window,
                cx,
            );
        })
        .into_any_element()
    }

    fn toggle_group(
        &self,
        suffix: &str,
        options: &[(&'static str, &'static str)],
        selected: &str,
        patch: impl Fn(&mut ProfileBlockAppearance, &'static str) + 'static,
    ) -> AnyElement {
        let patch = Rc::new(patch);
        options
            .iter()
            .map(|(value, label)| {
                let value = *value;
                let patch = patch.clone();
                Button::new(
                    self.element_id(&format!("{suffix}-{value}")),
                    t(label),
                    ButtonProps {
                        color: Color::Neutral.into(),
                        size: SizeValue::Size(Size::Sm),
                        selected: selected == value,
                        full_width: true,
                        expand: true,
                        ..ButtonProps::default()
                    },
                )
                .on_click({
                    let update = self.updater(move |appearance| patch(appearance, value));
                    move |_event, window, cx| update(window, cx)
                })
            })
            .fold(
                ButtonGroup::new(ButtonGroupProps {
                    color: Color::Neutral.into(),
                    full_width: true,
                    ..ButtonGroupProps::default()
                }),
                |group, button| group.item(button),
            )
            .into_any_element()
    }

    fn choice_grid(
        &self,
        suffix: &str,
        options: &[(&'static str, &'static str)],
        selected: &str,
        patch: impl Fn(&mut ProfileBlockAppearance, Option<String>) + 'static,
    ) -> AnyElement {
        let patch = Rc::new(patch);
        let rows = options.chunks(GRID_COLUMNS).map(|row| {
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(GRID_GAP))
                .children(row.iter().map(|(value, label)| {
                    let value = *value;
                    let is_selected = selected == value;
                    let patch = patch.clone();
                    let update = self.updater(move |appearance| {
                        patch(appearance, (value != NO_OPTION).then(|| value.to_owned()))
                    });
                    div().flex_1().min_w_0().child(
                        Button::new(
                            self.element_id(&format!("{suffix}-{value}")),
                            t(label),
                            ButtonProps {
                                color: if is_selected {
                                    Color::Primary.into()
                                } else {
                                    Color::Neutral.into()
                                },
                                size: SizeValue::Size(Size::Sm),
                                full_width: true,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| update(window, cx)),
                    )
                }))
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(GRID_GAP))
            .children(rows)
            .into_any_element()
    }
}

pub struct AppearanceInspectorProps {
    pub id: SharedString,
    pub rest: mutualzz_client::RestClient,
    pub owner_id: Option<String>,
    pub sections: Vec<AppearanceSection>,
    pub block_types: Vec<String>,
    pub appearance: Option<ProfileBlockAppearance>,
    pub on_change: AppearanceChange,
}

pub fn profile_block_appearance_inspector(props: AppearanceInspectorProps, cx: &App) -> AnyElement {
    let AppearanceInspectorProps {
        id,
        rest,
        owner_id,
        sections,
        block_types,
        appearance,
        on_change,
    } = props;
    let current = appearance.unwrap_or_default();
    let border_width = current.border_width.unwrap_or(0.0);
    let opacity = current.opacity.unwrap_or(PROFILE_BLOCK_OPACITY_MAX);
    let blur = current.blur.unwrap_or(0.0);
    let show_padding = block_types
        .iter()
        .any(|block_type| supports_profile_block_padding(block_type));
    let show_text_align = block_types
        .iter()
        .any(|block_type| supports_profile_block_text_align(block_type));
    let has_style_values = current.border_width.is_some_and(|width| width != 0.0)
        || current.hide_outline == Some(true)
        || current
            .shadow
            .as_deref()
            .is_some_and(|shadow| !shadow.is_empty())
        || current.opacity.is_some()
        || current.blur.is_some_and(|blur| blur != 0.0)
        || current.font.as_deref().is_some_and(|font| !font.is_empty())
        || current
            .text_effect
            .as_deref()
            .is_some_and(|effect| !effect.is_empty());
    let text_effect_uses_color = current
        .text_effect
        .as_deref()
        .is_some_and(|effect| TEXT_EFFECTS_WITH_COLOR.contains(&effect));
    let context = AppearanceContext { id, on_change };
    let mut children: Vec<AnyElement> = Vec::new();

    if sections.contains(&AppearanceSection::Layout) {
        if show_text_align {
            children.push(profile_inspector_field(
                InspectorField::new(
                    context.element_id("text-align"),
                    t("settings:profile.inspector.blockStyle.textAlign"),
                )
                .on_reset(
                    context.reset(current.text_align.is_some(), |appearance| {
                        appearance.text_align = None
                    }),
                ),
                Some(context.toggle_group(
                    "text-align",
                    &TEXT_ALIGNS,
                    current.text_align.as_deref().unwrap_or("left"),
                    |appearance, value| appearance.text_align = Some(value.to_owned()),
                )),
                cx,
            ));
        }
        if show_padding {
            children.push(profile_inspector_field(
                InspectorField::new(
                    context.element_id("padding"),
                    t("settings:profile.inspector.fields.padding"),
                )
                .value(match current.padding {
                    Some(padding) => format!("{padding}px"),
                    None => t("settings:profile.inspector.fields.default").to_owned(),
                })
                .on_reset(context.reset(current.padding.is_some(), |appearance| {
                    appearance.padding = None
                })),
                Some(context.slider(
                    "padding-slider",
                    (0.0, PROFILE_BLOCK_PADDING_MAX, 2.0),
                    current.padding.unwrap_or(DEFAULT_PADDING),
                    "px",
                    |appearance, value| appearance.padding = Some(value),
                )),
                cx,
            ));
        }
    }

    let show_font = block_types.iter().any(|block_type| {
        mutualzz_ui_core::profile_block_style::supports_profile_block_font(block_type)
    });
    if sections.contains(&AppearanceSection::Text) && show_font {
        let font_update = context.updater_with_value();
        children.push(
            crate::components::profile::editor::compact_font_picker::CompactFontPicker {
                id: context.element_id("font"),
                label: t("settings:profile.inspector.blockStyle.font").into(),
                description: Some(
                    t("settings:profile.inspector.blockStyle.fontDescription").into(),
                ),
                owner_id: owner_id.clone(),
                value: current.font.clone(),
                allow_clear: true,
                rest: rest.clone(),
                on_change: Rc::new(move |font, window, cx| {
                    font_update(
                        Box::new(move |appearance| appearance.font = font.clone()),
                        window,
                        cx,
                    )
                }),
            }
            .into_any_element(),
        );
    }
    if sections.contains(&AppearanceSection::Text) && show_text_align {
        children.push(profile_inspector_field(
            InspectorField::new(
                context.element_id("text-effect"),
                t("settings:profile.inspector.blockStyle.textEffect"),
            )
            .on_reset(context.reset(current.text_effect.is_some(), |appearance| {
                appearance.text_effect = None;
                appearance.text_effect_color = None;
            })),
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(context.choice_grid(
                        "text-effect",
                        &TEXT_EFFECTS,
                        current.text_effect.as_deref().unwrap_or(NO_OPTION),
                        |appearance, value| appearance.text_effect = value,
                    ))
                    .when(text_effect_uses_color, |field| {
                        field.child(
                            context.color_input(
                                "text-effect-color",
                                current
                                    .text_effect_color
                                    .clone()
                                    .unwrap_or_else(|| "#ffffff".to_owned()),
                                |appearance, color| appearance.text_effect_color = Some(color),
                            ),
                        )
                    })
                    .into_any_element(),
            ),
            cx,
        ));
    }

    if sections.contains(&AppearanceSection::Fill) {
        children.push(profile_inspector_field(
            InspectorField::new(
                context.element_id("opacity"),
                t("settings:profile.inspector.fields.opacity"),
            )
            .value(format!("{opacity}%"))
            .on_reset(context.reset(current.opacity.is_some(), |appearance| {
                appearance.opacity = None
            })),
            Some(context.slider(
                "opacity-slider",
                (PROFILE_BLOCK_OPACITY_MIN, PROFILE_BLOCK_OPACITY_MAX, 5.0),
                opacity,
                "%",
                |appearance, value| appearance.opacity = Some(value),
            )),
            cx,
        ));
        children.push(profile_inspector_field(
            InspectorField::new(
                context.element_id("glass"),
                t("settings:profile.inspector.fields.glass"),
            )
            .value(format!("{blur}px"))
            .hint(t("settings:profile.inspector.blockStyle.glassHint"))
            .on_reset(context.reset(blur > 0.0, |appearance| appearance.blur = None)),
            Some(context.slider(
                "glass-slider",
                (0.0, PROFILE_BLOCK_BLUR_MAX, 1.0),
                blur,
                "px",
                |appearance, value| appearance.blur = Some(value),
            )),
            cx,
        ));
    }

    if sections.contains(&AppearanceSection::Shape) {
        children.push(profile_inspector_field(
            InspectorField::new(
                context.element_id("border"),
                t("settings:profile.inspector.fields.border"),
            )
            .value(format!("{border_width}px"))
            .on_reset(context.reset(border_width > 0.0, |appearance| {
                appearance.border_width = None;
                appearance.border_style = None;
                appearance.border_color = None;
            })),
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(context.slider(
                        "border-slider",
                        (0.0, PROFILE_BLOCK_BORDER_WIDTH_MAX, 1.0),
                        border_width,
                        "px",
                        |appearance, value| appearance.border_width = Some(value),
                    ))
                    .when(border_width > 0.0, |field| {
                        field
                            .child(context.toggle_group(
                                "border-style",
                                &BORDER_STYLES,
                                current.border_style.as_deref().unwrap_or("solid"),
                                |appearance, value| {
                                    appearance.border_style = Some(value.to_owned())
                                },
                            ))
                            .child(
                                context.color_input(
                                    "border-color",
                                    current
                                        .border_color
                                        .clone()
                                        .unwrap_or_else(|| "#ffffff".to_owned()),
                                    |appearance, color| appearance.border_color = Some(color),
                                ),
                            )
                    })
                    .into_any_element(),
            ),
            cx,
        ));
        let outline_hidden = current.hide_outline == Some(true);
        children.push(profile_inspector_field(
            InspectorField::new(
                context.element_id("outline"),
                t("settings:profile.inspector.blockStyle.outline"),
            )
            .hint(t("settings:profile.inspector.blockStyle.outlineHint"))
            .on_reset(context.reset(outline_hidden, |appearance| appearance.hide_outline = None)),
            Some(context.toggle_group(
                "outline",
                &OUTLINES,
                if outline_hidden { "hide" } else { "show" },
                |appearance, value| appearance.hide_outline = Some(value == "hide"),
            )),
            cx,
        ));
    }

    if sections.contains(&AppearanceSection::Effects) {
        let shadow = current.shadow.clone().filter(|shadow| !shadow.is_empty());
        let default_shadow_color = if shadow.as_deref() == Some("glow") {
            "#ffffff"
        } else {
            "#000000"
        };
        children.push(profile_inspector_field(
            InspectorField::new(
                context.element_id("shadow"),
                t("settings:profile.inspector.blockStyle.shadow"),
            )
            .on_reset(context.reset(shadow.is_some(), |appearance| {
                appearance.shadow = None;
                appearance.shadow_color = None;
            })),
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(context.toggle_group(
                        "shadow",
                        &SHADOWS,
                        shadow.as_deref().unwrap_or(NO_OPTION),
                        |appearance, value| {
                            appearance.shadow = (value != NO_OPTION).then(|| value.to_owned())
                        },
                    ))
                    .when(shadow.is_some(), |field| {
                        field.child(
                            context.color_input(
                                "shadow-color",
                                current
                                    .shadow_color
                                    .clone()
                                    .unwrap_or_else(|| default_shadow_color.to_owned()),
                                |appearance, color| appearance.shadow_color = Some(color),
                            ),
                        )
                    })
                    .into_any_element(),
            ),
            cx,
        ));
    }

    if sections.contains(&AppearanceSection::Reset) && has_style_values {
        let reset_all = context.updater(|appearance| {
            appearance.border_width = None;
            appearance.border_style = None;
            appearance.border_color = None;
            appearance.hide_outline = None;
            appearance.shadow = None;
            appearance.shadow_color = None;
            appearance.opacity = None;
            appearance.blur = None;
            appearance.font = None;
            appearance.text_effect = None;
            appearance.text_effect_color = None;
        });
        children.push(
            Button::new(
                context.element_id("reset-style"),
                t("settings:profile.inspector.blockStyle.reset"),
                ButtonProps {
                    color: Color::Neutral.into(),
                    size: SizeValue::Size(Size::Sm),
                    ..ButtonProps::default()
                },
            )
            .start_decorator(Icon::new(IconName::ArrowsCounterClockwise))
            .on_click(move |_event, window, cx| reset_all(window, cx))
            .into_any_element(),
        );
    }

    if sections.contains(&AppearanceSection::Motion) {
        children.push(profile_inspector_field(
            InspectorField::new(
                context.element_id("entrance"),
                t("settings:profile.inspector.blockStyle.entrance"),
            )
            .hint(t("settings:profile.inspector.blockStyle.entranceHint"))
            .on_reset(context.reset(current.entrance.is_some(), |appearance| {
                appearance.entrance = None
            })),
            Some(context.choice_grid(
                "entrance",
                &ENTRANCES,
                current.entrance.as_deref().unwrap_or(NO_OPTION),
                |appearance, value| appearance.entrance = value,
            )),
            cx,
        ));
    }

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(2.0))
        .children(children)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizing_drops_defaults_like_electron() {
        assert_eq!(
            normalize_appearance(ProfileBlockAppearance {
                border_width: Some(0.0),
                border_color: Some("#fff".to_owned()),
                opacity: Some(100.0),
                text_align: Some("left".to_owned()),
                hide_outline: Some(false),
                ..ProfileBlockAppearance::default()
            }),
            None
        );
        let normalized = normalize_appearance(ProfileBlockAppearance {
            border_width: Some(2.0),
            border_style: Some("solid".to_owned()),
            opacity: Some(60.0),
            padding: Some(0.0),
            hide_outline: Some(true),
            ..ProfileBlockAppearance::default()
        })
        .unwrap();
        assert_eq!(normalized.border_width, Some(2.0));
        assert_eq!(normalized.border_style, None);
        assert_eq!(normalized.opacity, Some(60.0));
        assert_eq!(normalized.padding, Some(0.0));
        assert_eq!(normalized.hide_outline, Some(true));
    }
}
