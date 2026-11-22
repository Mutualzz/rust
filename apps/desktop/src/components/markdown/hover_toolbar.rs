use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Context, Entity, Focusable, IntoElement, Pixels, Render, SharedString,
    Size, Window, anchored, deferred, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::markdown::MARKDOWN_COLOR_PRESETS;
use mutualzz_client::markdown::format::{
    BOLD, CODE, FormatEdit, ITALIC, SPOILER, STRIKETHROUGH, UNDERLINE, active_formats,
    is_blockquote, toggle_blockquote, wrap_selection, wrap_selection_with_color,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DividerColor, DividerOrientation, DividerProps,
    InputColor, InputColorProps, InputState, PaperProps, Tooltip, divider, paper as ui_paper,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Shape, ShapeValue, SurfaceRole, TypographyColor,
    Variant, parse_color, theme_spacing, with_alpha,
};

use crate::components::button;
use crate::components::paper::{self, paper};
use crate::stores::account_settings_store;

const TOOLBAR_GAP_FROM_SELECTION: f32 = 16.0;
const TOOLBAR_RADIUS: f32 = 12.0;
const TOOLBAR_ELEVATION: u8 = 2;
const TOOLBAR_ELEVATION_EMBOSSED: u8 = 3;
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

pub struct HoverToolbar {
    input: Entity<InputState>,
    interacting: bool,
    color_open: bool,
    custom_color: SharedString,
    last_rect: Option<Bounds<Pixels>>,
    toolbar_size: Rc<Cell<Option<Size<Pixels>>>>,
    color_button_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl HoverToolbar {
    pub fn new(input: Entity<InputState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&input, |_toolbar, _input, cx| cx.notify())
            .detach();
        Self {
            input,
            interacting: false,
            color_open: false,
            custom_color: SharedString::new_static(DEFAULT_CUSTOM_COLOR),
            last_rect: None,
            toolbar_size: Rc::new(Cell::new(None)),
            color_button_bounds: Rc::new(Cell::new(None)),
        }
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

    fn apply_color(
        &mut self,
        color: &str,
        keep_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = self.input.read(cx);
        let edit = wrap_selection_with_color(input.text(), input.selected_range(), color);
        if !keep_open {
            self.color_open = false;
        }
        self.apply(edit, window, cx);
        cx.notify();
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
        let muted = cx.theme().typography.colors.muted;
        let swatches = MARKDOWN_COLOR_PRESETS.iter().map(|(name, hex)| {
            let name = *name;
            let color = parse_color(hex).unwrap_or_default();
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
                    .border_1()
                    .border_color(with_alpha(muted, SWATCH_BORDER_ALPHA))
                    .cursor_pointer()
                    .on_click(cx.listener(move |toolbar, _event, window, cx| {
                        toolbar.apply_color(name, false, window, cx);
                    })),
            )
        });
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
                    .id("markdown-color-popover")
                    .rounded(px(POPOVER_RADIUS))
                    .p(theme_spacing(2.0))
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
                                    self.custom_color.clone(),
                                    InputColorProps::default(),
                                )
                                .on_change(
                                    move |next, window, cx| {
                                        toolbar.update(cx, |toolbar, cx| {
                                            toolbar.custom_color = next.clone();
                                            toolbar.apply_color(&next, true, window, cx);
                                        });
                                    },
                                ),
                            ),
                    ),
                ),
        )
        .with_priority(TOOLBAR_PRIORITY + 1)
        .into_any_element()
    }
}

impl Render for HoverToolbar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !account_settings_store::messages(cx).show_markdown_toolbar {
            self.color_open = false;
            return div().into_any_element();
        }
        let input = self.input.read(cx);
        let text = input.text().to_owned();
        let selection = input.selected_range();
        let has_selection = !selection.is_empty();
        let focused = input.is_focused(window);
        let selection_rect = input.selection_bounds();
        let keep_open = self.interacting || self.color_open;
        if (!has_selection || !focused) && !keep_open {
            self.color_open = false;
            return div().into_any_element();
        }
        if has_selection && let Some(rect) = selection_rect {
            self.last_rect = Some(rect);
        }
        let Some(rect) = self.last_rect else {
            return div().into_any_element();
        };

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
        let color_anchor = self
            .color_open
            .then(|| self.color_button_bounds.get())
            .flatten();
        let shadow = cx.theme().shadow(TOOLBAR_SHADOW);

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
            .child(
                div()
                    .on_children_prepainted(move |children_bounds, _window, _cx| {
                        color_cell.set(children_bounds.first().copied());
                    })
                    .child(self.format_button(
                        "markdown-color",
                        &t("common:markdown.color"),
                        IconName::Palette,
                        self.color_open,
                        |toolbar, _window, cx| {
                            toolbar.color_open = !toolbar.color_open;
                            cx.notify();
                        },
                        cx,
                    )),
            );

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
                .child(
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
                .child(block_group),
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

        div()
            .child(
                deferred(anchored().position(point(left, top)).child(placed))
                    .with_priority(TOOLBAR_PRIORITY),
            )
            .children(color_anchor.map(|anchor| self.color_popover(anchor, cx)))
            .into_any_element()
    }
}
