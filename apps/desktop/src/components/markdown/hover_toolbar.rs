use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Focusable, IntoElement, Pixels, Render, SharedString,
    Size, Window, anchored, deferred, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::markdown::format::{
    BOLD, CODE, FormatEdit, ITALIC, SPOILER, STRIKETHROUGH, UNDERLINE, active_formats,
    active_tag_value, is_blockquote, toggle_blockquote, wrap_selection, wrap_selection_with_tag,
};
use mutualzz_client::markdown::{
    ANIM_TAG, COLOR_TAG, EFFECT_TAG, MARKDOWN_COLOR_PRESETS, TEXT_ANIMATIONS, TEXT_EFFECTS,
    TagDefinition, resolve_markdown_text_animation, resolve_markdown_text_color,
    resolve_markdown_text_effect,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DividerColor, DividerOrientation, DividerProps,
    InputColor, InputColorProps, InputState, PaperProps, Tooltip, divider, paper as ui_paper,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Shape, ShapeValue, SurfaceRole, TypographyColor,
    TypographyLevel, Variant, parse_color, theme_spacing, with_alpha,
};

use crate::components::button;
use crate::components::markdown::tag_picker::TagPicker;
use crate::components::markdown::text_animation::{
    AnimationPaint, TextAnimationKind, animated_label,
};
use crate::components::markdown::text_effect::{EffectPaint, TextEffectKind};
use crate::components::paper::{self, paper};
use crate::stores::account_settings_store;

const TOOLBAR_GAP_FROM_SELECTION: f32 = 16.0;
const TOOLBAR_RADIUS: f32 = 12.0;
const TOOLBAR_ELEVATION: i8 = 2;
const TOOLBAR_ELEVATION_EMBOSSED: i8 = 3;
const TOOLBAR_SHADOW: usize = 5;
const TOOLBAR_PRIORITY: usize = 3;
const DIVIDER_OPACITY: f32 = 0.25;
const DIVIDER_MARGIN: f32 = 4.0;
const POPOVER_OFFSET: f32 = 10.0;
const POPOVER_RADIUS: f32 = 4.0;
const POPOVER_MIN_WIDTH: f32 = 200.0;
const SWATCH_SIZE: f32 = 24.0;
const SWATCH_RADIUS: f32 = 6.0;
const SWATCH_BORDER_ALPHA: u8 = 27;
const DEFAULT_CUSTOM_COLOR: &str = "#ed4245";
const EFFECT_POPOVER_MAX_WIDTH: f32 = 240.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolbarPicker {
    Color,
    Effect,
    Animation,
}

pub struct HoverToolbar {
    input: Entity<InputState>,
    tag_picker: Entity<TagPicker>,
    min_priority: usize,
    interacting: bool,
    open_picker: Option<ToolbarPicker>,
    custom_color: SharedString,
    effect_hover: Option<(usize, Instant)>,
    last_rect: Option<Bounds<Pixels>>,
    toolbar_size: Rc<Cell<Option<Size<Pixels>>>>,
    color_button_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    effect_button_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    animation_button_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    label_formatting: bool,
    style_formatting: bool,
}

impl HoverToolbar {
    pub fn new(input: Entity<InputState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&input, |_toolbar, _input, cx| cx.notify())
            .detach();
        let tag_picker = cx.new(|cx| TagPicker::new(input.clone(), cx));
        Self {
            input,
            tag_picker,
            min_priority: 0,
            interacting: false,
            open_picker: None,
            custom_color: SharedString::new_static(DEFAULT_CUSTOM_COLOR),
            effect_hover: None,
            last_rect: None,
            toolbar_size: Rc::new(Cell::new(None)),
            color_button_bounds: Rc::new(Cell::new(None)),
            effect_button_bounds: Rc::new(Cell::new(None)),
            animation_button_bounds: Rc::new(Cell::new(None)),
            label_formatting: false,
            style_formatting: true,
        }
    }

    pub fn label_formatting(mut self) -> Self {
        self.label_formatting = true;
        self
    }

    pub fn without_style_formatting(mut self) -> Self {
        self.style_formatting = false;
        self
    }

    fn active_color(&self, cx: &App) -> Option<String> {
        let input = self.input.read(cx);
        active_tag_value(input.text(), input.selected_range(), COLOR_TAG.name)
            .and_then(|value| resolve_markdown_text_color(&value))
    }

    fn active_effect(&self, cx: &App) -> Option<String> {
        let input = self.input.read(cx);
        active_tag_value(input.text(), input.selected_range(), EFFECT_TAG.name)
            .and_then(|value| resolve_markdown_text_effect(&value))
    }

    fn active_animation(&self, cx: &App) -> Option<String> {
        let input = self.input.read(cx);
        active_tag_value(input.text(), input.selected_range(), ANIM_TAG.name)
            .and_then(|value| resolve_markdown_text_animation(&value))
    }

    pub fn with_min_priority(mut self, priority: usize, cx: &mut Context<Self>) -> Self {
        self.min_priority = priority;
        self.tag_picker.update(cx, |picker, _cx| {
            picker.set_min_priority(priority);
        });
        self
    }

    fn toggle_picker(&mut self, picker: ToolbarPicker, cx: &mut Context<Self>) {
        self.open_picker = if self.open_picker == Some(picker) {
            None
        } else {
            Some(picker)
        };
        cx.notify();
    }

    fn apply(&mut self, edit: Option<FormatEdit>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = edit else {
            return;
        };
        self.input.update(cx, |input, cx| {
            input.replace_and_select(edit.text, edit.selection, window, cx);
        });
        window.focus(&self.input.focus_handle(cx), cx);
    }

    fn format(&mut self, wrapper: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.input.read(cx);
        let text = input.text().to_owned();
        let selection = input.selected_range();
        let active = active_formats(&text, selection.clone());
        self.apply(
            wrap_selection(&text, selection, wrapper, &active),
            window,
            cx,
        );
    }

    fn toggle_quote(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.input.read(cx);
        let edit = toggle_blockquote(input.text(), input.selected_range());
        self.apply(Some(edit), window, cx);
    }

    fn apply_tag(
        &mut self,
        tag: &TagDefinition,
        value: &str,
        keep_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = self.input.read(cx);
        let edit = wrap_selection_with_tag(input.text(), input.selected_range(), tag, value);
        if !keep_open {
            self.open_picker = None;
        }
        self.apply(edit, window, cx);
        cx.notify();
    }

    fn apply_color(
        &mut self,
        color: &str,
        keep_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_tag(&COLOR_TAG, color, keep_open, window, cx);
    }

    fn popover(
        &self,
        id: &'static str,
        anchor: Bounds<Pixels>,
        content: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        deferred(
            anchored()
                .position(point(
                    anchor.left() + anchor.size.width / 2.0,
                    anchor.top() - px(POPOVER_OFFSET),
                ))
                .anchor(gpui::Anchor::BottomCenter)
                .snap_to_window()
                .child(
                    ui_paper(
                        PaperProps {
                            variant: mutualzz_ui::PaperVariant::Elevation,
                            elevation: paper::embossed(
                                TOOLBAR_ELEVATION_EMBOSSED,
                                TOOLBAR_ELEVATION,
                            ),
                            color: ColorValue::Theme(Color::Primary),
                            surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Popover)),
                            ..PaperProps::default()
                        },
                        cx,
                    )
                    .flex_col()
                    .id(id)
                    .rounded(px(POPOVER_RADIUS))
                    .p(theme_spacing(2.0))
                    .occlude()
                    .on_hover(cx.listener(|toolbar, hovered: &bool, _window, cx| {
                        toolbar.interacting = *hovered;
                        cx.notify();
                    }))
                    .child(mutualzz_ui::occluder())
                    .child(content),
                ),
        )
        .with_priority((TOOLBAR_PRIORITY + 1).max(self.min_priority))
        .into_any_element()
    }

    fn effect_popover(
        &self,
        anchor: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active_effect = self.active_effect(cx);
        let theme = cx.theme();
        let effect_color = theme.colors.primary;
        let base_text_color = theme.typography.colors.primary;
        let reduced_motion = mutualzz_ui::reduced_motion();
        let mut needs_frames = false;
        let options: Vec<AnyElement> = TEXT_EFFECTS
            .into_iter()
            .enumerate()
            .filter_map(|(index, effect)| {
                let kind = TextEffectKind::from_name(effect)?;
                let paint = EffectPaint {
                    kind,
                    effect_color,
                    base_text_color,
                    reduced_motion,
                    hovered_since: self
                        .effect_hover
                        .filter(|(hovered, _since)| *hovered == index)
                        .map(|(_hovered, since)| since),
                };
                needs_frames |= paint.needs_frames();
                let label = t(&format!("common:markdown.effects.{effect}"));
                let total = label.chars().count();
                let defaults = button::default_props();
                Some(
                    div()
                        .id(SharedString::from(format!(
                            "markdown-effect-{effect}-hover"
                        )))
                        .on_hover(cx.listener(move |toolbar, hovered: &bool, _window, cx| {
                            if *hovered {
                                toolbar.effect_hover = Some((index, Instant::now()));
                            } else if toolbar
                                .effect_hover
                                .is_some_and(|(hovered_index, _since)| hovered_index == index)
                            {
                                toolbar.effect_hover = None;
                            }
                            cx.notify();
                        }))
                        .child(
                            Button::new(
                                SharedString::from(format!("markdown-effect-{effect}")),
                                "",
                                ButtonProps {
                                    variant: Variant::Plain,
                                    shape: ShapeValue::Shape(Shape::Rounded),
                                    color: if active_effect.as_deref() == Some(effect) {
                                        ButtonColor::from(Color::Success)
                                    } else {
                                        defaults.color
                                    },
                                    ..defaults
                                },
                            )
                            .content(paint.paint_piece(div, &label, 0, total))
                            .on_click(cx.listener(
                                move |toolbar, _event, window, cx| {
                                    toolbar.apply_tag(&EFFECT_TAG, effect, false, window, cx);
                                },
                            )),
                        )
                        .into_any_element(),
                )
            })
            .collect();
        if needs_frames {
            window.request_animation_frame();
        }
        self.popover(
            "markdown-effect-popover",
            anchor,
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(1.0))
                .max_w(px(EFFECT_POPOVER_MAX_WIDTH))
                .children(options),
            cx,
        )
    }

    fn animation_popover(
        &self,
        anchor: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active_animation = self.active_animation(cx);
        let reduced_motion = mutualzz_ui::reduced_motion();
        let font_size = TypographyLevel::BodyMd.style().font_size;
        let mut needs_frames = false;
        let options: Vec<AnyElement> = TEXT_ANIMATIONS
            .into_iter()
            .enumerate()
            .filter_map(|(index, animation)| {
                let kind = TextAnimationKind::from_name(animation)?;
                let paint = AnimationPaint {
                    kind,
                    reduced_motion,
                    hovered_since: self
                        .effect_hover
                        .filter(|(hovered, _since)| *hovered == index)
                        .map(|(_hovered, since)| since),
                };
                needs_frames |= paint.needs_frames();
                let label = t(&format!("common:markdown.animations.{animation}"));
                let defaults = button::default_props();
                Some(
                    div()
                        .id(SharedString::from(format!(
                            "markdown-animation-{animation}-hover"
                        )))
                        .on_hover(cx.listener(move |toolbar, hovered: &bool, _window, cx| {
                            if *hovered {
                                toolbar.effect_hover = Some((index, Instant::now()));
                            } else if toolbar
                                .effect_hover
                                .is_some_and(|(hovered_index, _since)| hovered_index == index)
                            {
                                toolbar.effect_hover = None;
                            }
                            cx.notify();
                        }))
                        .child(
                            Button::new(
                                SharedString::from(format!("markdown-animation-{animation}")),
                                "",
                                ButtonProps {
                                    variant: Variant::Plain,
                                    shape: ShapeValue::Shape(Shape::Rounded),
                                    color: if active_animation.as_deref() == Some(animation) {
                                        ButtonColor::from(Color::Success)
                                    } else {
                                        defaults.color
                                    },
                                    ..defaults
                                },
                            )
                            .content(animated_label(paint, &label, font_size))
                            .on_click(cx.listener(
                                move |toolbar, _event, window, cx| {
                                    toolbar.apply_tag(&ANIM_TAG, animation, false, window, cx);
                                },
                            )),
                        )
                        .into_any_element(),
                )
            })
            .collect();
        if needs_frames {
            window.request_animation_frame();
        }
        self.popover(
            "markdown-animation-popover",
            anchor,
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(theme_spacing(1.0))
                .max_w(px(EFFECT_POPOVER_MAX_WIDTH))
                .children(options),
            cx,
        )
    }

    fn format_button(
        &self,
        id: &'static str,
        title: &str,
        icon: IconName,
        active: bool,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let defaults = button::default_props();
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            crate::components::tooltip::props(title),
        )
        .child(
            Button::new(
                id,
                "",
                ButtonProps {
                    variant: Variant::Plain,
                    shape: ShapeValue::Shape(Shape::Rounded),
                    color: if active {
                        ButtonColor::from(Color::Success)
                    } else {
                        defaults.color
                    },
                    ..defaults
                },
            )
            .content(Icon::new(icon).weight(Weight::Bold))
            .on_click(cx.listener(move |toolbar, _event, window, cx| {
                on_click(toolbar, window, cx);
            })),
        )
        .into_any_element()
    }

    fn color_popover(&self, anchor: Bounds<Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let toolbar = cx.entity();
        let active_color = self.active_color(cx);
        let muted = cx.theme().typography.colors.muted;
        let primary_text = cx.theme().typography.colors.primary;
        let swatches = MARKDOWN_COLOR_PRESETS.iter().map(|(name, hex)| {
            let name = *name;
            let color = parse_color(hex).unwrap_or_default();
            let selected =
                active_color.is_some() && resolve_markdown_text_color(name) == active_color;
            Tooltip::new(
                SharedString::from(format!("markdown-color-{name}-tooltip")),
                crate::components::tooltip::props(name),
            )
            .child(
                div()
                    .id(SharedString::from(format!("markdown-color-{name}")))
                    .size(px(SWATCH_SIZE))
                    .rounded(px(SWATCH_RADIUS))
                    .bg(color)
                    .map(|swatch| {
                        if selected {
                            swatch.border_2().border_color(primary_text)
                        } else {
                            swatch
                                .border_1()
                                .border_color(with_alpha(muted, SWATCH_BORDER_ALPHA))
                        }
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |toolbar, _event, window, cx| {
                        toolbar.apply_color(name, false, window, cx);
                    })),
            )
        });
        let content = div()
            .flex()
            .flex_row()
            .gap(theme_spacing(2.0))
            .min_w(px(POPOVER_MIN_WIDTH))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(theme_spacing(1.0))
                    .children(swatches),
            )
            .child(
                InputColor::new(
                    "markdown-custom-color",
                    active_color
                        .map(SharedString::from)
                        .unwrap_or_else(|| self.custom_color.clone()),
                    InputColorProps::default(),
                )
                .on_change(move |next, window, cx| {
                    toolbar.update(cx, |toolbar, cx| {
                        toolbar.custom_color = next.clone();
                        toolbar.apply_color(&next, true, window, cx);
                    });
                }),
            );
        self.popover("markdown-color-popover", anchor, content, cx)
    }

    fn render_toolbar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let input = self.input.read(cx);
        let text = input.text().to_owned();
        let selection = input.selected_range();
        let has_selection = !selection.is_empty();
        let focused = input.is_focused(window);
        let selection_rect = input.selection_bounds();
        let keep_open = self.interacting || self.open_picker.is_some();
        if (!has_selection || !focused) && !keep_open {
            self.open_picker = None;
            return None;
        }
        if has_selection && let Some(rect) = selection_rect {
            self.last_rect = Some(rect);
        }
        let rect = self.last_rect?;

        let active = active_formats(&text, selection);
        let quoted = is_blockquote(&text);
        let size = self.toolbar_size.get();
        let (width, height) = size.map_or((Pixels::ZERO, Pixels::ZERO), |size| {
            (size.width, size.height)
        });
        let left = rect.left() + rect.size.width / 2.0 - width / 2.0;
        let top = rect.top() - height - px(TOOLBAR_GAP_FROM_SELECTION);

        let size_cell = self.toolbar_size.clone();
        let color_cell = self.color_button_bounds.clone();
        let effect_cell = self.effect_button_bounds.clone();
        let animation_cell = self.animation_button_bounds.clone();
        let color_open = self.open_picker == Some(ToolbarPicker::Color);
        let effect_open = self.open_picker == Some(ToolbarPicker::Effect);
        let color_anchor = color_open.then(|| self.color_button_bounds.get()).flatten();
        let effect_anchor = effect_open
            .then(|| self.effect_button_bounds.get())
            .flatten();
        let animation_open = self.open_picker == Some(ToolbarPicker::Animation);
        let animation_anchor = animation_open
            .then(|| self.animation_button_bounds.get())
            .flatten();
        let shadow = cx.theme().shadow(TOOLBAR_SHADOW);
        let label_formatting = self.label_formatting;
        let style_formatting = self.style_formatting;
        let color_active = color_open || self.active_color(cx).is_some();
        let effect_active = effect_open || self.active_effect(cx).is_some();
        let animation_active = animation_open || self.active_animation(cx).is_some();

        let text_group = div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
            .child(self.format_button(
                "markdown-bold",
                &t("common:markdown.bold"),
                IconName::TextB,
                active.contains(&BOLD),
                |toolbar, window, cx| toolbar.format(BOLD, window, cx),
                cx,
            ))
            .child(self.format_button(
                "markdown-italic",
                &t("common:markdown.italic"),
                IconName::TextItalic,
                active.contains(&ITALIC),
                |toolbar, window, cx| toolbar.format(ITALIC, window, cx),
                cx,
            ))
            .child(self.format_button(
                "markdown-underline",
                &t("common:markdown.underline"),
                IconName::TextUnderline,
                active.contains(&UNDERLINE),
                |toolbar, window, cx| toolbar.format(UNDERLINE, window, cx),
                cx,
            ))
            .child(self.format_button(
                "markdown-strikethrough",
                &t("common:markdown.strikethrough"),
                IconName::TextStrikethrough,
                active.contains(&STRIKETHROUGH),
                |toolbar, window, cx| toolbar.format(STRIKETHROUGH, window, cx),
                cx,
            ));
        let spoiler_active = active.contains(&SPOILER);
        let block_group = div()
            .flex()
            .flex_row()
            .gap(theme_spacing(1.0))
            .when(!label_formatting, |group| {
                group
                    .child(self.format_button(
                        "markdown-blockquote",
                        &t("common:markdown.blockquote"),
                        IconName::Quotes,
                        quoted,
                        |toolbar, window, cx| toolbar.toggle_quote(window, cx),
                        cx,
                    ))
                    .child(self.format_button(
                        "markdown-code",
                        &t("common:markdown.code"),
                        IconName::Code,
                        active.contains(&CODE),
                        |toolbar, window, cx| toolbar.format(CODE, window, cx),
                        cx,
                    ))
                    .child(self.format_button(
                        "markdown-spoiler",
                        &t("common:markdown.spoiler"),
                        if spoiler_active {
                            IconName::EyeSlash
                        } else {
                            IconName::Eye
                        },
                        spoiler_active,
                        |toolbar, window, cx| toolbar.format(SPOILER, window, cx),
                        cx,
                    ))
            })
            .when(style_formatting, |group| {
                group
                    .child(
                        div()
                            .on_children_prepainted(move |children_bounds, _window, _cx| {
                                color_cell.set(children_bounds.first().copied());
                            })
                            .child(self.format_button(
                                "markdown-color",
                                &t("common:markdown.color"),
                                IconName::Palette,
                                color_active,
                                |toolbar, _window, cx| {
                                    toolbar.toggle_picker(ToolbarPicker::Color, cx)
                                },
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .on_children_prepainted(move |children_bounds, _window, _cx| {
                                effect_cell.set(children_bounds.first().copied());
                            })
                            .child(self.format_button(
                                "markdown-effect",
                                &t("common:markdown.effect"),
                                IconName::Sparkle,
                                effect_active,
                                |toolbar, _window, cx| {
                                    toolbar.toggle_picker(ToolbarPicker::Effect, cx)
                                },
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .on_children_prepainted(move |children_bounds, _window, _cx| {
                                animation_cell.set(children_bounds.first().copied());
                            })
                            .child(self.format_button(
                                "markdown-animation",
                                &t("common:markdown.animation"),
                                IconName::WaveSine,
                                animation_active,
                                |toolbar, _window, cx| {
                                    toolbar.toggle_picker(ToolbarPicker::Animation, cx)
                                },
                                cx,
                            )),
                    )
            });

        let toolbar = paper(
            PaperProps {
                elevation: paper::embossed(TOOLBAR_ELEVATION_EMBOSSED, TOOLBAR_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Toolbar)),
                ..paper::default_props()
            },
            cx,
        )
        .id("markdown-hover-toolbar")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .rounded(px(TOOLBAR_RADIUS))
        .p(theme_spacing(1.0))
        .shadow(shadow)
        .occlude()
        .on_hover(cx.listener(|toolbar, hovered: &bool, _window, cx| {
            toolbar.interacting = *hovered;
            cx.notify();
        }))
        .child(mutualzz_ui::occluder())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(text_group)
                .when(!label_formatting || style_formatting, |row| {
                    row.child(
                        div()
                            .self_stretch()
                            .mx(px(DIVIDER_MARGIN))
                            .opacity(DIVIDER_OPACITY)
                            .child(divider(
                                DividerProps {
                                    orientation: DividerOrientation::Vertical,
                                    line_color: DividerColor::Typography(TypographyColor::Muted),
                                    ..DividerProps::default()
                                },
                                cx,
                            )),
                    )
                    .child(block_group)
                }),
        );

        let placed = div()
            .on_children_prepainted(move |children_bounds, window, _cx| {
                let measured = children_bounds.first().map(|bounds| bounds.size);
                if measured != size_cell.get() {
                    size_cell.set(measured);
                    window.refresh();
                }
            })
            .when(size.is_none(), |placed| placed.invisible())
            .child(toolbar);

        Some(
            div()
                .child(
                    deferred(anchored().position(point(left, top)).child(placed))
                        .with_priority(TOOLBAR_PRIORITY.max(self.min_priority)),
                )
                .children(color_anchor.map(|anchor| self.color_popover(anchor, cx)))
                .children(effect_anchor.map(|anchor| self.effect_popover(anchor, window, cx)))
                .children(animation_anchor.map(|anchor| self.animation_popover(anchor, window, cx)))
                .into_any_element(),
        )
    }
}

impl Render for HoverToolbar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !account_settings_store::messages(cx).show_markdown_toolbar {
            self.open_picker = None;
            return div().into_any_element();
        }
        div()
            .children(self.render_toolbar(window, cx))
            .when(self.style_formatting, |root| {
                root.child(self.tag_picker.clone())
            })
            .into_any_element()
    }
}
