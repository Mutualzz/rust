use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, FontWeight, KeyDownEvent, MouseButton, Window,
    anchored, deferred, div, point, prelude::*, px, relative,
};
use mutualzz_ui_core::{Color, Variant, theme_spacing};

use crate::button::{ButtonColor, resolve_button_container_styles};
use crate::use_theme::ActiveTheme;

const BACKDROP_BLUR: f32 = 8.0;
const PADDING_BLOCK: f32 = 8.0;
const CLOSE_BUTTON_RADIUS: f32 = 10.0;
const MODAL_PRIORITY: usize = 2;

pub type ModalCloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModalLayout {
    #[default]
    Center,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CloseButtonMetrics {
    pub size: f32,
    pub offset: f32,
    pub glyph: f32,
}

impl ModalLayout {
    pub fn close_button(self) -> CloseButtonMetrics {
        match self {
            Self::Center => CloseButtonMetrics {
                size: 32.0,
                offset: 10.0,
                glyph: 13.0,
            },
            Self::Fullscreen => CloseButtonMetrics {
                size: 40.0,
                offset: 16.0,
                glyph: 16.0,
            },
        }
    }
}

struct ModalFocus {
    handle: FocusHandle,
    focused_once: bool,
}

#[derive(IntoElement)]
pub struct Modal {
    id: ElementId,
    on_close: ModalCloseHandler,
    show_close_button: bool,
    layout: ModalLayout,
    disable_backdrop_click: bool,
    disable_escape_key_down: bool,
    content: AnyElement,
}

impl Modal {
    pub fn new(
        id: impl Into<ElementId>,
        on_close: ModalCloseHandler,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            on_close,
            show_close_button: true,
            layout: ModalLayout::Center,
            disable_backdrop_click: false,
            disable_escape_key_down: false,
            content: content.into_any_element(),
        }
    }

    pub fn show_close_button(mut self, show: bool) -> Self {
        self.show_close_button = show;
        self
    }

    pub fn layout(mut self, layout: ModalLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn disable_backdrop_click(mut self, disable: bool) -> Self {
        self.disable_backdrop_click = disable;
        self
    }

    pub fn disable_escape_key_down(mut self, disable: bool) -> Self {
        self.disable_escape_key_down = disable;
        self
    }
}

impl RenderOnce for Modal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window.use_keyed_state(self.id.clone(), cx, |_window, cx| ModalFocus {
            handle: cx.focus_handle(),
            focused_once: false,
        });
        let focus_handle = focus.read(cx).handle.clone();
        if !focus.read(cx).focused_once {
            window.focus(&focus_handle, cx);
            focus.update(cx, |focus, _cx| focus.focused_once = true);
            crate::focus_target::register_trap(&focus_handle, cx);
        }

        let close_styles = resolve_button_container_styles(
            cx.theme(),
            ButtonColor::from(Color::Neutral),
            None,
            Variant::Plain,
            false,
            false,
        );
        let viewport = window.viewport_size();
        let layout = self.layout;
        let fullscreen = layout == ModalLayout::Fullscreen;
        let close_metrics = layout.close_button();
        let disable_backdrop_click = self.disable_backdrop_click;
        let disable_escape_key_down = self.disable_escape_key_down;
        let escape_close = self.on_close.clone();
        let backdrop_close = self.on_close.clone();
        let key_close = self.on_close.clone();
        let button_close = self.on_close;

        deferred(
            anchored().position(point(px(0.0), px(0.0))).child(
                div()
                    .id(self.id)
                    .track_focus(&focus_handle)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" && !disable_escape_key_down {
                            cx.stop_propagation();
                            escape_close(window, cx);
                        }
                    })
                    .relative()
                    .w(viewport.width)
                    .h(viewport.height)
                    .child(crate::occluder::occluder())
                    .when(!fullscreen, |root| {
                        root.flex()
                            .items_center()
                            .justify_center()
                            .py(theme_spacing(PADDING_BLOCK))
                    })
                    .child(
                        div()
                            .id("modal-backdrop")
                            .absolute()
                            .inset_0()
                            .backdrop_blur(px(BACKDROP_BLUR))
                            .occlude()
                            .when(!disable_backdrop_click, |backdrop| {
                                backdrop.on_mouse_down(
                                    MouseButton::Left,
                                    move |_event, window, cx| {
                                        backdrop_close(window, cx);
                                    },
                                )
                            }),
                    )
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .occlude()
                            .map(|container| {
                                if fullscreen {
                                    container.size_full().child(
                                        div()
                                            .id("modal-content")
                                            .relative()
                                            .w_full()
                                            .h_full()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .child(self.content),
                                    )
                                } else {
                                    container
                                        .items_center()
                                        .justify_center()
                                        .max_h(relative(1.0))
                                        .overflow_hidden()
                                        .child(self.content)
                                }
                            })
                            .when(self.show_close_button, |container| {
                                container.child(
                                    div()
                                        .id("modal-close")
                                        .absolute()
                                        .top(px(close_metrics.offset))
                                        .right(px(close_metrics.offset))
                                        .size(px(close_metrics.size))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(CLOSE_BUTTON_RADIUS))
                                        .text_size(px(close_metrics.glyph))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(close_styles.text_color)
                                        .cursor_pointer()
                                        .hover(move |style| match close_styles.hover_background {
                                            Some(background) => style.bg(background),
                                            None => style,
                                        })
                                        .active(move |style| match close_styles.active_background {
                                            Some(background) => style.bg(background),
                                            None => style,
                                        })
                                        .child("✕")
                                        .child(
                                            crate::KeyTarget::new("modal-close-key")
                                                .radius(px(CLOSE_BUTTON_RADIUS))
                                                .on_click(move |_event, window, cx| {
                                                    key_close(window, cx)
                                                }),
                                        )
                                        .on_click(move |_event, window, cx| {
                                            button_close(window, cx)
                                        }),
                                )
                            }),
                    ),
            ),
        )
        .with_priority(MODAL_PRIORITY)
    }
}
