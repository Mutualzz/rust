mod helpers;

pub use helpers::{
    OptionStyles, SelectSize, SelectStyles, resolve_option_styles, resolve_select_size,
    resolve_select_styles,
};

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, CursorStyle, ElementId, FocusHandle, KeyDownEvent,
    Pixels, SharedString, Window, anchored, deferred, div, hsla, point, prelude::*, px, svg,
};
use mutualzz_ui_core::{Color, ColorValue, Size, SizeValue, Variant, theme_spacing};

use crate::assets::SELECT_DROPDOWN_ICON;
use crate::focus_target::FocusTarget;
use crate::use_theme::ActiveTheme;

const SELECT_RADIUS: f32 = 6.0;
const DROPDOWN_OFFSET: f32 = 5.0;
const DROPDOWN_MAX_HEIGHT: f32 = 200.0;
const DROPDOWN_PADDING_Y: f32 = 1.0;
const DROPDOWN_SHADOW_ALPHA: f32 = 0.1;
const ICON_SIZE_EM: f32 = 1.2;
const ICON_OPACITY: f32 = 0.7;
const DECORATOR_SPACING_EM: f32 = 0.5;
const DISABLED_OPACITY: f32 = 0.5;
const FOCUS_RING_WIDTH: f32 = 2.0;
const SELECT_PRIORITY: usize = 3;
const PLACEHOLDER: &str = "Select an option";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectProps {
    pub color: ColorValue,
    pub variant: Variant,
    pub size: SizeValue,
    pub disabled: bool,
}

impl Default for SelectProps {
    fn default() -> Self {
        Self {
            color: ColorValue::Theme(Color::Primary),
            variant: Variant::Solid,
            size: SizeValue::Size(Size::Md),
            disabled: false,
        }
    }
}

pub type OptionContent = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

#[derive(Clone)]
pub struct SelectOption {
    pub value: SharedString,
    pub label: SharedString,
    pub variant: Option<Variant>,
    pub content: Option<OptionContent>,
}

const FOCUS_RING_ALPHA: u8 = 30;

type ChangeHandler = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type MultipleChangeHandler = Rc<dyn Fn(Vec<SharedString>, &mut Window, &mut App)>;

#[derive(Default)]
struct SelectState {
    open: bool,
    highlighted: Option<SharedString>,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    listbox_focus: Option<FocusHandle>,
    return_focus: Option<FocusHandle>,
}

impl SelectState {
    fn open_listbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.highlighted = None;
        self.return_focus = window.focused(cx);
        let handle = cx.focus_handle();
        window.focus(&handle, cx);
        self.listbox_focus = Some(handle);
        cx.notify();
    }

    fn close_listbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        self.highlighted = None;
        let listbox_focused = self
            .listbox_focus
            .take()
            .is_some_and(|handle| handle.is_focused(window));
        if let Some(previous) = self.return_focus.take()
            && listbox_focused
        {
            window.focus(&previous, cx);
        }
        cx.notify();
    }
}

#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    props: SelectProps,
    options: Vec<SelectOption>,
    selected: Vec<SharedString>,
    multiple: bool,
    placeholder: Option<SharedString>,
    aria_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    on_change_multiple: Option<MultipleChangeHandler>,
}

impl Select {
    pub fn new(
        id: impl Into<ElementId>,
        props: SelectProps,
        options: Vec<SelectOption>,
        value: Option<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            props,
            options,
            selected: value.into_iter().collect(),
            multiple: false,
            placeholder: None,
            aria_label: None,
            on_change: None,
            on_change_multiple: None,
        }
    }

    pub fn multiple(
        id: impl Into<ElementId>,
        props: SelectProps,
        options: Vec<SelectOption>,
        values: Vec<SharedString>,
    ) -> Self {
        Self {
            selected: values,
            multiple: true,
            ..Self::new(id, props, options, None)
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn on_change_multiple(
        mut self,
        handler: impl Fn(Vec<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change_multiple = Some(Rc::new(handler));
        self
    }
}

fn toggle_value(selected: &[SharedString], value: &SharedString) -> Vec<SharedString> {
    if selected.contains(value) {
        selected
            .iter()
            .filter(|selected_value| *selected_value != value)
            .cloned()
            .collect()
    } else {
        selected
            .iter()
            .cloned()
            .chain(std::iter::once(value.clone()))
            .collect()
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let props = self.props;
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_window, _cx| SelectState::default());
        let size = resolve_select_size(props.size);
        let styles = resolve_select_styles(cx.theme(), props.color, props.variant);
        let open = state.read(cx).open;
        let highlighted = state.read(cx).highlighted.clone();
        let bounds_cell = state.read(cx).bounds.clone();
        let listbox_focus = state.read(cx).listbox_focus.clone();
        let selected_label = if self.multiple {
            let joined: String = self
                .options
                .iter()
                .filter(|option| self.selected.contains(&option.value))
                .map(|option| option.label.as_ref())
                .collect();
            (!joined.is_empty()).then(|| SharedString::from(joined))
        } else {
            self.options
                .iter()
                .find(|option| self.selected.contains(&option.value))
                .map(|option| option.label.clone())
        };
        let selected_content = if self.multiple {
            None
        } else {
            self.options
                .iter()
                .find(|option| self.selected.contains(&option.value))
                .and_then(|option| option.content.clone())
                .map(|content| content(window, cx))
        };
        let mut option_contents: Vec<Option<AnyElement>> = if open {
            self.options
                .iter()
                .map(|option| option.content.as_ref().map(|content| content(window, cx)))
                .collect()
        } else {
            Vec::new()
        };
        let multiple = self.multiple;
        let hover_background = styles.hover_background;
        let hover_border = styles.hover_border_color;

        let dropdown = open.then(|| bounds_cell.get()).flatten().map(|bounds| {
            let theme = cx.theme();
            let base = mutualzz_ui_core::resolve_color(props.color, theme);
            let option_height = size.font_size * 1.2 + size.option_padding_block * 2.0;
            let list_height = (self.options.len() as f32 * option_height
                + f32::from(theme_spacing(DROPDOWN_PADDING_Y)) * 2.0)
                .min(DROPDOWN_MAX_HEIGHT);
            let viewport_height = f32::from(window.viewport_size().height);
            let space_below = viewport_height - f32::from(bounds.bottom());
            let space_above = f32::from(bounds.top());
            let opens_upward = space_below < list_height && space_above > list_height;
            let top = if opens_upward {
                f32::from(bounds.top()) - DROPDOWN_OFFSET - list_height
            } else {
                f32::from(bounds.bottom()) + DROPDOWN_OFFSET
            };
            let close_state = state.clone();
            let options = self
                .options
                .iter()
                .enumerate()
                .map(|(option_index, option)| {
                    let rendered_content =
                        option_contents.get_mut(option_index).and_then(Option::take);
                    let selected = self.selected.contains(&option.value);
                    let option_styles = resolve_option_styles(
                        theme,
                        props.color,
                        option.variant.unwrap_or(props.variant),
                        selected,
                    );
                    let is_highlighted = highlighted.as_ref() == Some(&option.value);
                    let highlight_background = option_styles.highlight_background;
                    let value = option.value.clone();
                    let hover_value = option.value.clone();
                    let select_state = state.clone();
                    let hover_state = state.clone();
                    let on_change = self.on_change.clone();
                    let on_change_multiple = self.on_change_multiple.clone();
                    let current_selection = self.selected.clone();
                    div()
                        .id(SharedString::from(format!(
                            "{}-option-{}",
                            self.id, option.value
                        )))
                        .transition_properties(
                            &[gpui::TransitionProperty::Background],
                            crate::QUICK_TRANSITION,
                            gpui::css_ease,
                        )
                        .flex()
                        .flex_none()
                        .px(px(size.padding_inline))
                        .py(px(size.option_padding_block))
                        .text_size(px(size.font_size))
                        .text_color(option_styles.text_color)
                        .cursor_pointer()
                        .when_some(option_styles.background, |row, background| {
                            row.bg(background)
                        })
                        .when(is_highlighted, |row| {
                            row.bg(highlight_background).shadow(vec![BoxShadow {
                                color: option_styles.focus_ring,
                                offset: point(px(0.0), px(0.0)),
                                blur_radius: px(0.0),
                                spread_radius: px(FOCUS_RING_WIDTH),
                                inset: true,
                            }])
                        })
                        .hover(move |row| row.bg(highlight_background))
                        .on_mouse_move(move |_event, _window, cx| {
                            hover_state.update(cx, |state, cx| {
                                if state.highlighted.as_ref() != Some(&hover_value) {
                                    state.highlighted = Some(hover_value.clone());
                                    cx.notify();
                                }
                            });
                        })
                        .on_click(move |_event, window, cx| {
                            cx.stop_propagation();
                            if multiple {
                                let next_selection = toggle_value(&current_selection, &value);
                                if let Some(on_change_multiple) = &on_change_multiple {
                                    on_change_multiple(next_selection, window, cx);
                                }
                                return;
                            }
                            select_state.update(cx, |state, cx| state.close_listbox(window, cx));
                            if let Some(on_change) = &on_change {
                                on_change(value.clone(), window, cx);
                            }
                        })
                        .map(|row| match rendered_content {
                            Some(content) => row.child(content),
                            None => row.child(option.label.clone()),
                        })
                });
            deferred(
                anchored().position(point(bounds.left(), px(top))).child(
                    div()
                        .id(SharedString::from(format!("{}-listbox", self.id)))
                        .user_select_none()
                        .occlude()
                        .child(crate::occluder::occluder())
                        .flex()
                        .flex_col()
                        .w(bounds.size.width)
                        .max_h(px(DROPDOWN_MAX_HEIGHT))
                        .overflow_y_scroll()
                        .py(theme_spacing(DROPDOWN_PADDING_Y))
                        .rounded(px(SELECT_RADIUS))
                        .bg(theme.colors.background.solid())
                        .text_color(theme.typography.colors.primary)
                        .border_1()
                        .border_color(base)
                        .shadow(vec![BoxShadow {
                            color: hsla(0.0, 0.0, 0.0, DROPDOWN_SHADOW_ALPHA),
                            offset: point(px(0.0), px(4.0)),
                            blur_radius: px(6.0),
                            spread_radius: px(0.0),
                            inset: false,
                        }])
                        .when_some(listbox_focus.clone(), |listbox, handle| {
                            let escape_state = close_state.clone();
                            listbox.track_focus(&handle).on_key_down(
                                move |event: &KeyDownEvent, window, cx| {
                                    if event.keystroke.key == "escape" {
                                        cx.stop_propagation();
                                        escape_state.update(cx, |state, cx| {
                                            state.close_listbox(window, cx)
                                        });
                                    }
                                },
                            )
                        })
                        .on_mouse_down_out(move |event, window, cx| {
                            if bounds.contains(&event.position) {
                                return;
                            }
                            close_state.update(cx, |state, cx| state.close_listbox(window, cx));
                        })
                        .children(options),
                ),
            )
            .with_priority(SELECT_PRIORITY)
        });

        let toggle_state = state.clone();
        let disabled = props.disabled;
        let on_click: Option<crate::focus_target::ClickHandler> = (!disabled).then(|| {
            Rc::new(
                move |_event: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    toggle_state.update(cx, |state, cx| {
                        if state.open {
                            state.close_listbox(window, cx);
                        } else {
                            state.open_listbox(window, cx);
                        }
                    });
                },
            ) as crate::focus_target::ClickHandler
        });
        let focus_target = on_click
            .is_some()
            .then(|| FocusTarget::new(&self.id, window, cx));
        let focus_ring = focus_target.as_ref().and_then(|target| {
            target.button_ring(mutualzz_ui_core::with_alpha(
                styles.text_color,
                FOCUS_RING_ALPHA,
            ))
        });
        let decorator_spacing = size.font_size * DECORATOR_SPACING_EM;
        div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                bounds_cell.set(children_bounds.first().copied());
            })
            .w_full()
            .child(
                div()
                    .id(self.id.clone())
                    .when_some(self.aria_label.clone(), |select, label| {
                        select
                            .role(gpui::accesskit::Role::ComboBox)
                            .aria_label(label)
                    })
                    .transition(crate::QUICK_TRANSITION, gpui::css_ease)
                    .group(SharedString::from(format!("{}-group", self.id)))
                    .relative()
                    .flex()
                    .flex_row()
                    .items_center()
                    .w_full()
                    .overflow_hidden()
                    .rounded(px(SELECT_RADIUS))
                    .min_h(px(size.min_height))
                    .min_w(px(size.min_width))
                    .px(px(size.padding_inline))
                    .py(px(size.padding_block))
                    .gap(px(size.gap))
                    .text_size(px(size.font_size))
                    .text_color(styles.text_color)
                    .when_some(styles.background, |select, background| {
                        select.bg(background)
                    })
                    .when_some(styles.border_color, |select, border_color| {
                        select.border_1().border_color(border_color)
                    })
                    .map(|select| {
                        if disabled {
                            select
                                .opacity(DISABLED_OPACITY)
                                .cursor(CursorStyle::OperationNotAllowed)
                        } else {
                            select.cursor_pointer().hover(move |select| {
                                let select = select.bg(hover_background);
                                match hover_border {
                                    Some(border_color) => select.border_color(border_color),
                                    None => select,
                                }
                            })
                        }
                    })
                    .when_some(focus_ring, |select, ring| select.shadow(vec![ring]))
                    .when_some(on_click.clone(), |select, on_click| {
                        select.on_click(move |event, window, cx| on_click(event, window, cx))
                    })
                    .children(
                        focus_target
                            .zip(on_click)
                            .map(|(target, on_click)| target.element(on_click)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .map(|trigger_text| match selected_content {
                                Some(content) => trigger_text.child(content),
                                None => trigger_text.child(selected_label.unwrap_or_else(|| {
                                    self.placeholder
                                        .clone()
                                        .unwrap_or_else(|| PLACEHOLDER.into())
                                })),
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .mr(px(decorator_spacing))
                            .child(
                                svg()
                                    .path(SELECT_DROPDOWN_ICON)
                                    .size(px(size.font_size * ICON_SIZE_EM))
                                    .text_color(styles.text_color)
                                    .opacity(ICON_OPACITY)
                                    .group_hover(
                                        SharedString::from(format!("{}-group", self.id)),
                                        |icon| icon.opacity(1.0),
                                    ),
                            ),
                    ),
            )
            .children(dropdown)
    }
}
