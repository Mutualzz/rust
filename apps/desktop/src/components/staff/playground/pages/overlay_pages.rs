use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, px, relative};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Drawer, DrawerAnchor, DrawerProps, Modal, ModalLayout,
    PaperProps, Popover, PopoverAlign, PopoverPlacement, PopoverProps, Select, SelectOption,
    SelectProps, StyledTypography, Tooltip, TooltipPlacement, TooltipProps, paper,
};
use mutualzz_ui_core::{
    Breakpoint, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    breakpoint_for_width, theme_spacing,
};

use super::{StyledKnobs, flag_handler, set_knobs, style_handler};
use crate::components::staff::playground::playground_docs::{
    Demo, KnobValue, PreviewThemeMode, StyleChange, StyleValues, capitalize, docs_page,
    knob_select, knob_switch, style_knobs,
};

const MODAL_WIDTH: f32 = 440.0;
const MODAL_MAX_WIDTH_FRACTION: f32 = 0.95;
const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 4;
const ESCAPE_TEST_OPTIONS: [&str; 3] = ["One", "Two", "Three"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TooltipSource {
    App,
    UiWeb,
}

impl KnobValue for TooltipSource {
    fn knob_name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::UiWeb => "ui-web",
        }
    }
}

const TOOLTIP_SOURCES: [TooltipSource; 2] = [TooltipSource::App, TooltipSource::UiWeb];

impl KnobValue for TooltipPlacement {
    fn knob_name(self) -> &'static str {
        match self {
            TooltipPlacement::Top => "top",
            TooltipPlacement::TopStart => "top-start",
            TooltipPlacement::TopEnd => "top-end",
            TooltipPlacement::Right => "right",
            TooltipPlacement::RightStart => "right-start",
            TooltipPlacement::RightEnd => "right-end",
            TooltipPlacement::Bottom => "bottom",
            TooltipPlacement::BottomStart => "bottom-start",
            TooltipPlacement::BottomEnd => "bottom-end",
            TooltipPlacement::Left => "left",
            TooltipPlacement::LeftStart => "left-start",
            TooltipPlacement::LeftEnd => "left-end",
        }
    }
}

const TOOLTIP_PLACEMENTS: [TooltipPlacement; 8] = [
    TooltipPlacement::Top,
    TooltipPlacement::TopStart,
    TooltipPlacement::TopEnd,
    TooltipPlacement::Right,
    TooltipPlacement::Bottom,
    TooltipPlacement::BottomStart,
    TooltipPlacement::BottomEnd,
    TooltipPlacement::Left,
];

#[derive(Debug, Clone, Copy)]
struct TooltipKnobs {
    source: TooltipSource,
    placement: TooltipPlacement,
    follow_cursor: bool,
    unstyled: bool,
}

pub(super) fn tooltip_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-tooltip-knobs", cx, |_window, _cx| {
        TooltipKnobs {
            source: TooltipSource::App,
            placement: TooltipPlacement::Top,
            follow_cursor: false,
            unstyled: false,
        }
    });
    let knobs = *state.read(cx);
    let source_state = state.clone();
    let placement_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-tooltip-source",
            "source",
            knobs.source,
            &TOOLTIP_SOURCES,
            move |source, _window, cx| set_knobs(&source_state, cx, |knobs| knobs.source = source),
            cx,
        ),
        knob_select(
            "playground-tooltip-placement",
            "placement",
            knobs.placement,
            &TOOLTIP_PLACEMENTS,
            move |placement, _window, cx| {
                set_knobs(&placement_state, cx, |knobs| knobs.placement = placement)
            },
            cx,
        ),
        knob_switch(
            "playground-tooltip-follow-cursor",
            "followCursor",
            knobs.follow_cursor,
            flag_handler(&state, |knobs| &mut knobs.follow_cursor),
            cx,
        ),
        knob_switch(
            "playground-tooltip-unstyled",
            "unstyled",
            knobs.unstyled,
            flag_handler(&state, |knobs| &mut knobs.unstyled),
            cx,
        ),
    ];

    let demos = vec![Demo::new("Playground").knobs(knob_elements).render(
        preview,
        move |_window, _cx| {
            let title = "Hello from the tooltip";
            let base = match knobs.source {
                TooltipSource::App => crate::components::tooltip::props(title),
                TooltipSource::UiWeb => TooltipProps::new(title),
            };
            vec![
                Tooltip::new(
                    "playground-tooltip-preview",
                    TooltipProps {
                        placement: knobs.placement,
                        follow_cursor: knobs.follow_cursor,
                        unstyled: knobs.unstyled,
                        ..base
                    },
                )
                .child(Button::new(
                    "playground-tooltip-trigger",
                    "Hover me",
                    ButtonProps {
                        variant: Variant::Soft,
                        ..ButtonProps::default()
                    },
                ))
                .into_any_element(),
            ]
        },
        window,
        cx,
    )];

    docs_page(
        "Tooltip",
        "Short label shown on hover or focus. ui-web draws the surface (Paper with surfaceRole tooltip); the app's @components/Tooltip only raises elevation when you prefer embossed. unstyled renders the content bare, like the message hover toolbar.",
        demos,
        cx,
    )
}

impl KnobValue for ModalLayout {
    fn knob_name(self) -> &'static str {
        match self {
            ModalLayout::Center => "center",
            ModalLayout::Fullscreen => "fullscreen",
        }
    }
}

const MODAL_LAYOUTS: [ModalLayout; 2] = [ModalLayout::Center, ModalLayout::Fullscreen];

#[derive(Debug, Clone)]
struct ModalKnobs {
    open: bool,
    layout: ModalLayout,
    show_close_button: bool,
    disable_backdrop_click: bool,
    escape_test: Option<SharedString>,
}

fn fullscreen_padding(breakpoint: Breakpoint) -> (f32, f32) {
    match breakpoint {
        Breakpoint::Xs | Breakpoint::Sm => (3.0, 3.0),
        _ => (8.0, 6.0),
    }
}

pub(super) fn modal_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-modal-knobs", cx, |_window, _cx| ModalKnobs {
        open: false,
        layout: ModalLayout::Center,
        show_close_button: true,
        disable_backdrop_click: false,
        escape_test: None,
    });
    let knobs = state.read(cx).clone();
    let layout_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-modal-layout",
            "layout",
            knobs.layout,
            &MODAL_LAYOUTS,
            move |layout, _window, cx| set_knobs(&layout_state, cx, |knobs| knobs.layout = layout),
            cx,
        ),
        knob_switch(
            "playground-modal-close-button",
            "showCloseButton",
            knobs.show_close_button,
            flag_handler(&state, |knobs| &mut knobs.show_close_button),
            cx,
        ),
        knob_switch(
            "playground-modal-backdrop-click",
            "disableBackdropClick",
            knobs.disable_backdrop_click,
            flag_handler(&state, |knobs| &mut knobs.disable_backdrop_click),
            cx,
        ),
    ];

    let open_state = state.clone();
    let mut children = vec![Demo::new("Playground").knobs(knob_elements).render(
        preview,
        move |_window, _cx| {
            vec![
                Button::new(
                    "playground-modal-open",
                    "Open modal",
                    ButtonProps::default(),
                )
                .on_click(move |_event, _window, cx| {
                    set_knobs(&open_state, cx, |knobs| knobs.open = true)
                })
                .into_any_element(),
            ]
        },
        window,
        cx,
    )];

    if knobs.open {
        let fullscreen = knobs.layout == ModalLayout::Fullscreen;
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let (padding_x, padding_y) = fullscreen_padding(breakpoint);
        let viewport_width = window.viewport_size().width;
        let muted = cx.theme().typography.colors.muted;
        let close_state = state.clone();
        let done_state = state.clone();
        let escape_state = state.clone();
        let escape_options = ESCAPE_TEST_OPTIONS
            .iter()
            .map(|option| SelectOption {
                value: SharedString::new_static(option),
                label: SharedString::new_static(option),
                variant: None,
                content: None,
            })
            .collect();
        let content = paper(
            PaperProps {
                elevation: MODAL_ELEVATION,
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..PaperProps::default()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(2.0))
        .map(|surface| {
            if fullscreen {
                surface
                    .w(relative(1.0))
                    .h(relative(1.0))
                    .rounded(px(0.0))
                    .px(theme_spacing(padding_x))
                    .py(theme_spacing(padding_y))
            } else {
                surface
                    .p(theme_spacing(3.0))
                    .w(px(MODAL_WIDTH))
                    .max_w(viewport_width * MODAL_MAX_WIDTH_FRACTION)
                    .rounded(px(MODAL_RADIUS))
            }
        })
        .child(
            div()
                .typography(TypographyLevel::H5)
                .child(format!("{} modal", capitalize(knobs.layout.knob_name()))),
        )
        .child(
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .child(
                    "Press Escape, click the backdrop or use the buttons. Open the select and press Escape: only the select should close.",
                ),
        )
        .child(
            Select::new(
                "playground-modal-escape-test",
                SelectProps::default(),
                escape_options,
                knobs.escape_test.clone(),
            )
            .placeholder("Escape test")
            .on_change(move |value, _window, cx| {
                set_knobs(&escape_state, cx, |knobs| knobs.escape_test = Some(value))
            }),
        )
        .child(
            div().flex().flex_row().justify_end().child(
                Button::new("playground-modal-done", "Done", ButtonProps::default()).on_click(
                    move |_event, _window, cx| {
                        set_knobs(&done_state, cx, |knobs| knobs.open = false)
                    },
                ),
            ),
        );
        children.push(
            Modal::new(
                "playground-modal",
                Rc::new(move |_window, cx| set_knobs(&close_state, cx, |knobs| knobs.open = false)),
                content,
            )
            .layout(knobs.layout)
            .show_close_button(knobs.show_close_button)
            .disable_backdrop_click(knobs.disable_backdrop_click)
            .into_any_element(),
        );
    }

    docs_page(
        "Modal",
        "Blocks the page until it's dismissed. Escape, the backdrop and the close button should all close it, and focus should return to the button that opened it.",
        children,
        cx,
    )
}

impl KnobValue for PopoverPlacement {
    fn knob_name(self) -> &'static str {
        match self {
            PopoverPlacement::Top => "top",
            PopoverPlacement::Bottom => "bottom",
            PopoverPlacement::Left => "left",
            PopoverPlacement::Right => "right",
        }
    }
}

impl KnobValue for PopoverAlign {
    fn knob_name(self) -> &'static str {
        match self {
            PopoverAlign::Start => "start",
            PopoverAlign::Center => "center",
            PopoverAlign::End => "end",
        }
    }
}

const POPOVER_PLACEMENTS: [PopoverPlacement; 4] = [
    PopoverPlacement::Top,
    PopoverPlacement::Bottom,
    PopoverPlacement::Left,
    PopoverPlacement::Right,
];
const POPOVER_ALIGNS: [PopoverAlign; 3] =
    [PopoverAlign::Start, PopoverAlign::Center, PopoverAlign::End];
const POPOVER_ELEVATION: i8 = 4;
const POPOVER_RADIUS: f32 = 12.0;
const POPOVER_CONTENT_MAX_WIDTH: f32 = 220.0;

#[derive(Debug, Clone, Copy)]
struct PopoverKnobs {
    placement: PopoverPlacement,
    align: PopoverAlign,
    close_on_click_outside: bool,
}

pub(super) fn popover_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-popover-knobs", cx, |_window, _cx| {
        PopoverKnobs {
            placement: PopoverPlacement::Bottom,
            align: PopoverAlign::Center,
            close_on_click_outside: true,
        }
    });
    let knobs = *state.read(cx);
    let placement_state = state.clone();
    let align_state = state.clone();
    let knob_elements = vec![
        knob_select(
            "playground-popover-placement",
            "placement",
            knobs.placement,
            &POPOVER_PLACEMENTS,
            move |placement, _window, cx| {
                set_knobs(&placement_state, cx, |knobs| knobs.placement = placement)
            },
            cx,
        ),
        knob_select(
            "playground-popover-align",
            "align",
            knobs.align,
            &POPOVER_ALIGNS,
            move |align, _window, cx| set_knobs(&align_state, cx, |knobs| knobs.align = align),
            cx,
        ),
        knob_switch(
            "playground-popover-click-outside",
            "closeOnClickOutside",
            knobs.close_on_click_outside,
            flag_handler(&state, |knobs| &mut knobs.close_on_click_outside),
            cx,
        ),
    ];

    let demos = vec![
        Demo::new("Playground")
            .description("Also try opening it near the window edge.")
            .knobs(knob_elements)
            .render(
                preview,
                move |_window, cx| {
                    let muted = cx.theme().typography.colors.muted;
                    vec![
                        Popover::new(
                            SharedString::from(format!(
                                "playground-popover-{}-{}",
                                knobs.placement.knob_name(),
                                knobs.align.knob_name()
                            )),
                            PopoverProps {
                                placement: Some(knobs.placement),
                                align: knobs.align,
                                close_on_click_outside: knobs.close_on_click_outside,
                                surface_role: SurfaceRole::Overlay(OverlaySurfaceRole::Popover),
                                elevation: POPOVER_ELEVATION,
                                padding: theme_spacing(2.0),
                                border_radius: px(POPOVER_RADIUS),
                                ..PopoverProps::default()
                            },
                        )
                        .trigger(Button::new(
                            "playground-popover-trigger",
                            "Open popover",
                            ButtonProps {
                                variant: Variant::Soft,
                                ..ButtonProps::default()
                            },
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(0.5))
                                .max_w(px(POPOVER_CONTENT_MAX_WIDTH))
                                .child(div().typography(TypographyLevel::TitleSm).child("Popover"))
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .text_color(muted)
                                        .child(format!(
                                            "Placed {}, aligned {}.",
                                            knobs.placement.knob_name(),
                                            knobs.align.knob_name()
                                        )),
                                ),
                        )
                        .into_any_element(),
                    ]
                },
                window,
                cx,
            ),
    ];

    docs_page(
        "Popover",
        "Floating panel opened by a trigger, for content that's richer than a tooltip.",
        demos,
        cx,
    )
}

impl KnobValue for DrawerAnchor {
    fn knob_name(self) -> &'static str {
        match self {
            DrawerAnchor::Left => "left",
            DrawerAnchor::Right => "right",
            DrawerAnchor::Top => "top",
            DrawerAnchor::Bottom => "bottom",
        }
    }
}

const DRAWER_ANCHORS: [DrawerAnchor; 4] = [
    DrawerAnchor::Left,
    DrawerAnchor::Right,
    DrawerAnchor::Top,
    DrawerAnchor::Bottom,
];

#[derive(Debug, Clone, Copy)]
struct DrawerKnobs {
    open: bool,
    anchor: DrawerAnchor,
    size: Size,
    swipeable: bool,
}

impl StyledKnobs for DrawerKnobs {
    fn apply_style(&mut self, change: StyleChange) {
        if let StyleChange::Size(size) = change {
            self.size = size;
        }
    }
}

pub(super) fn drawer_page(
    preview: PreviewThemeMode,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = window.use_keyed_state("playground-drawer-knobs", cx, |_window, _cx| DrawerKnobs {
        open: false,
        anchor: DrawerAnchor::Left,
        size: Size::Md,
        swipeable: true,
    });
    let knobs = *state.read(cx);
    let anchor_state = state.clone();
    let mut knob_elements = vec![knob_select(
        "playground-drawer-anchor",
        "anchor",
        knobs.anchor,
        &DRAWER_ANCHORS,
        move |anchor, _window, cx| set_knobs(&anchor_state, cx, |knobs| knobs.anchor = anchor),
        cx,
    )];
    knob_elements.extend(style_knobs(
        "playground-drawer",
        StyleValues {
            variant: None,
            color: None,
            size: Some(knobs.size),
        },
        style_handler(&state),
        cx,
    ));
    knob_elements.push(knob_switch(
        "playground-drawer-swipeable",
        "swipeable",
        knobs.swipeable,
        flag_handler(&state, |knobs| &mut knobs.swipeable),
        cx,
    ));

    let open_state = state.clone();
    let close_state = state.clone();
    let button_close_state = state.clone();
    let children = vec![
        Demo::new("Playground").knobs(knob_elements).render(
            preview,
            move |_window, _cx| {
                vec![
                    Button::new(
                        "playground-drawer-open",
                        "Open drawer",
                        ButtonProps::default(),
                    )
                    .on_click(move |_event, _window, cx| {
                        set_knobs(&open_state, cx, |knobs| knobs.open = true)
                    })
                    .into_any_element(),
                ]
            },
            window,
            cx,
        ),
        Drawer::new(
            "playground-drawer",
            knobs.open,
            DrawerProps {
                anchor: knobs.anchor,
                size: SizeValue::Size(knobs.size),
                ..DrawerProps::default()
            },
            Rc::new(move |_window, cx| set_knobs(&close_state, cx, |knobs| knobs.open = false)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.0))
                .p(theme_spacing(3.0))
                .child(
                    div()
                        .typography(TypographyLevel::H6)
                        .child(format!("Drawer ({})", knobs.anchor.knob_name())),
                )
                .child(
                    Button::new("playground-drawer-close", "Close", ButtonProps::default())
                        .on_click(move |_event, _window, cx| {
                            set_knobs(&button_close_state, cx, |knobs| knobs.open = false)
                        }),
                ),
        )
        .into_any_element(),
    ];

    docs_page(
        "Drawer",
        "Panel that slides in from an edge. The app only uses the left edge so far, so top and bottom haven't been tested anywhere else.",
        children,
        cx,
    )
}
