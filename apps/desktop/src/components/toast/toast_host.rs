use std::time::{Duration, Instant};

use gpui::{
    Anchor, App, BoxShadow, Context, EventEmitter, Global, SharedString, WeakEntity, Window,
    anchored, deferred, div, point, prelude::*, px, relative, svg,
};
use mutualzz_client::{MessageNotification, RestClient};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{darken, dynamic_elevation, lighten, with_alpha};

use crate::assets::{
    TOAST_CLOSE_ICON, TOAST_ERROR_ICON, TOAST_INFO_ICON, TOAST_SUCCESS_ICON, TOAST_WARNING_ICON,
};
use crate::components::toast::message_toast::message_toast;

const TOAST_DEFAULT_WIDTH: f32 = 320.0;
const TOAST_ICON_SIZE: f32 = 22.0;
const TOAST_ICON_MARGIN: f32 = 10.0;
const ERROR_ICON_HUE: f32 = 6.0 / 360.0;
const ERROR_ICON_SATURATION: f32 = 0.78;
const ERROR_ICON_LIGHTNESS: f32 = 0.57;
const SUCCESS_ICON_COLOR: u32 = 0x07bc0c;
const INFO_ICON_COLOR: u32 = 0x3498db;
const WARNING_ICON_COLOR: u32 = 0xf1c40f;
const AUTO_CLOSE: Duration = Duration::from_secs(5);
const TOAST_PRIORITY: usize = 3;
const CONTAINER_OFFSET: f32 = 16.0;
const TOAST_MAX_WIDTH: f32 = 520.0;
const TOAST_MIN_HEIGHT: f32 = 64.0;
const TOAST_PADDING: f32 = 14.0;
const TOAST_RADIUS: f32 = 12.0;
const TOAST_GAP: f32 = 16.0;
const TOAST_ELEVATION: i8 = 1;
const TOAST_ELEVATION_EMBOSSED: i8 = 5;
const SHADOW_OFFSET_Y: f32 = 10.0;
const SHADOW_BLUR: f32 = 30.0;
const SHADOW_DARKEN_RATIO: f32 = 0.7;
const BORDER_LIGHTEN_RATIO: f32 = 0.35;
const CLOSE_OFFSET: f32 = 6.0;
const CLOSE_WIDTH: f32 = 14.0;
const CLOSE_HEIGHT: f32 = 16.0;
const CLOSE_OPACITY: f32 = 0.75;
const PROGRESS_TRACK_HEIGHT: f32 = 5.0;
const PROGRESS_BAR_HEIGHT: f32 = 3.0;
const PROGRESS_TRACK_ALPHA: u8 = 20;
const PROGRESS_BAR_ALPHA: u8 = 70;

pub struct OpenChannelFromToast {
    pub channel_id: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusKind {
    Error,
    Success,
    Info,
    Warning,
}

enum ToastContent {
    Message(Box<MessageNotification>),
    Status(StatusKind, String),
}

struct Toast {
    id: u64,
    key: Option<&'static str>,
    auto_close: Duration,
    content: ToastContent,
    elapsed: Duration,
    resumed_at: Option<Instant>,
    hovered: bool,
}

impl Toast {
    fn elapsed_now(&self) -> Duration {
        self.elapsed
            + self
                .resumed_at
                .map(|resumed_at| resumed_at.elapsed())
                .unwrap_or_default()
    }

    fn pause(&mut self) {
        if let Some(resumed_at) = self.resumed_at.take() {
            self.elapsed += resumed_at.elapsed();
        }
    }

    fn resume(&mut self) {
        if self.resumed_at.is_none() {
            self.resumed_at = Some(Instant::now());
        }
    }
}

pub struct ToastHost {
    rest: RestClient,
    toasts: Vec<Toast>,
    next_id: u64,
}

impl EventEmitter<OpenChannelFromToast> for ToastHost {}

pub struct ActiveToastHost(pub WeakEntity<ToastHost>);

impl Global for ActiveToastHost {}

pub fn show_success(message: impl Into<String>, cx: &mut App) {
    let Some(host) = cx
        .try_global::<ActiveToastHost>()
        .and_then(|active| active.0.upgrade())
    else {
        return;
    };
    let message = message.into();
    host.update(cx, |host, cx| host.show_success(message, cx));
}

pub fn show_info(message: impl Into<String>, cx: &mut App) {
    let Some(host) = cx
        .try_global::<ActiveToastHost>()
        .and_then(|active| active.0.upgrade())
    else {
        return;
    };
    let message = message.into();
    host.update(cx, |host, cx| {
        host.push_status(StatusKind::Info, message, None, AUTO_CLOSE, cx)
    });
}

pub fn show_warning(message: impl Into<String>, cx: &mut App) {
    let Some(host) = cx
        .try_global::<ActiveToastHost>()
        .and_then(|active| active.0.upgrade())
    else {
        return;
    };
    let message = message.into();
    host.update(cx, |host, cx| {
        host.push_status(StatusKind::Warning, message, None, AUTO_CLOSE, cx)
    });
}

pub fn show_info_keyed(
    key: &'static str,
    message: impl Into<String>,
    auto_close: Duration,
    replace: bool,
    cx: &mut App,
) {
    let Some(host) = cx
        .try_global::<ActiveToastHost>()
        .and_then(|active| active.0.upgrade())
    else {
        return;
    };
    let message = message.into();
    host.update(cx, |host, cx| {
        if replace {
            host.toasts.retain(|toast| toast.key != Some(key));
        } else if host.toasts.iter().any(|toast| toast.key == Some(key)) {
            return;
        }
        host.push_status(StatusKind::Info, message, Some(key), auto_close, cx);
    });
}

pub fn show_error(message: impl Into<String>, cx: &mut App) {
    let Some(host) = cx
        .try_global::<ActiveToastHost>()
        .and_then(|active| active.0.upgrade())
    else {
        return;
    };
    let message = message.into();
    host.update(cx, |host, cx| host.show_error(message, cx));
}

fn safety_toast_key(outcome: &str) -> &'static str {
    match outcome {
        "review" => "safety-filter-review",
        "unavailable" => "safety-filter-unavailable",
        _ => "safety-filter-blocked",
    }
}

fn safety_toast_kind(outcome: &str) -> StatusKind {
    match outcome {
        "review" => StatusKind::Info,
        "unavailable" => StatusKind::Warning,
        _ => StatusKind::Error,
    }
}

impl ToastHost {
    pub fn new(rest: RestClient) -> Self {
        Self {
            rest,
            toasts: Vec::new(),
            next_id: 0,
        }
    }

    pub fn show_message(&mut self, notification: MessageNotification, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        self.toasts.push(Toast {
            id,
            key: None,
            auto_close: AUTO_CLOSE,
            content: ToastContent::Message(Box::new(notification)),
            elapsed: Duration::ZERO,
            resumed_at: Some(Instant::now()),
            hovered: false,
        });
        cx.notify();
    }

    pub fn show_error(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        let message = message.into();
        if let Some(outcome) = mutualzz_client::safety_outcome_for_message(&message) {
            let key = safety_toast_key(outcome);
            if self.toasts.iter().any(|toast| toast.key == Some(key)) {
                return;
            }
            self.push_status(
                safety_toast_kind(outcome),
                message,
                Some(key),
                AUTO_CLOSE,
                cx,
            );
            return;
        }
        self.show_status(StatusKind::Error, message, cx);
    }

    pub fn show_success(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.show_status(StatusKind::Success, message.into(), cx);
    }

    fn show_status(&mut self, kind: StatusKind, message: String, cx: &mut Context<Self>) {
        self.push_status(kind, message, None, AUTO_CLOSE, cx);
    }

    fn push_status(
        &mut self,
        kind: StatusKind,
        message: String,
        key: Option<&'static str>,
        auto_close: Duration,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        self.toasts.push(Toast {
            id,
            key,
            auto_close,
            content: ToastContent::Status(kind, message),
            elapsed: Duration::ZERO,
            resumed_at: Some(Instant::now()),
            hovered: false,
        });
        cx.notify();
    }

    fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|toast| toast.id != id);
        cx.notify();
    }

    fn set_hovered(&mut self, id: u64, hovered: bool, cx: &mut Context<Self>) {
        if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) {
            toast.hovered = hovered;
            cx.notify();
        }
    }
}

impl Render for ToastHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let window_active = window.is_window_active();
        for toast in &mut self.toasts {
            if toast.hovered || !window_active {
                toast.pause();
            } else {
                toast.resume();
            }
        }
        self.toasts
            .retain(|toast| toast.elapsed_now() < toast.auto_close);
        if self.toasts.is_empty() {
            return div().into_any_element();
        }
        if window_active {
            window.request_animation_frame();
        }

        let theme = cx.theme();
        let primary = theme.colors.primary;
        let text_color = theme.typography.colors.primary;
        let background = dynamic_elevation(
            theme.colors.surface.solid(),
            crate::components::paper::embossed(TOAST_ELEVATION_EMBOSSED, TOAST_ELEVATION),
        );
        let border_color = lighten(theme.colors.neutral, BORDER_LIGHTEN_RATIO);
        let shadow = BoxShadow {
            color: darken(primary, SHADOW_DARKEN_RATIO),
            offset: point(px(0.0), px(SHADOW_OFFSET_Y)),
            blur_radius: px(SHADOW_BLUR),
            spread_radius: px(0.0),
            inset: false,
        };
        let viewport_width = window.viewport_size().width;
        let host = cx.entity();
        let error_icon_color = gpui::hsla(
            ERROR_ICON_HUE,
            ERROR_ICON_SATURATION,
            ERROR_ICON_LIGHTNESS,
            1.0,
        );

        let mut top_right = Vec::new();
        let mut top_center = Vec::new();
        for toast in &self.toasts {
            let id = toast.id;
            let remaining =
                1.0 - toast.elapsed_now().as_secs_f32() / toast.auto_close.as_secs_f32();
            let is_status = matches!(toast.content, ToastContent::Status(..));
            let content = match &toast.content {
                ToastContent::Message(notification) => {
                    let channel_id = notification.channel_id.clone();
                    let open_host = host.clone();
                    message_toast(
                        id,
                        notification,
                        &self.rest,
                        Box::new(move |_window, cx| {
                            let channel_id = channel_id.clone();
                            open_host.update(cx, |host, cx| {
                                cx.emit(OpenChannelFromToast { channel_id });
                                host.dismiss(id, cx);
                            });
                        }),
                        window,
                        cx,
                    )
                }
                ToastContent::Status(kind, message) => div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        svg()
                            .path(match kind {
                                StatusKind::Error => TOAST_ERROR_ICON,
                                StatusKind::Success => TOAST_SUCCESS_ICON,
                                StatusKind::Info => TOAST_INFO_ICON,
                                StatusKind::Warning => TOAST_WARNING_ICON,
                            })
                            .flex_none()
                            .size(px(TOAST_ICON_SIZE))
                            .mr(px(TOAST_ICON_MARGIN))
                            .text_color(match kind {
                                StatusKind::Error => error_icon_color,
                                StatusKind::Success => gpui::rgb(SUCCESS_ICON_COLOR).into(),
                                StatusKind::Info => gpui::rgb(INFO_ICON_COLOR).into(),
                                StatusKind::Warning => gpui::rgb(WARNING_ICON_COLOR).into(),
                            }),
                    )
                    .child(div().flex_1().min_w_0().child(message.clone()))
                    .into_any_element(),
            };

            let element = div()
                .id(SharedString::from(format!("toast-{id}")))
                .relative()
                .flex()
                .items_center()
                .map(|toast| {
                    if is_status {
                        toast.w(px(TOAST_DEFAULT_WIDTH))
                    } else {
                        toast.max_w(px(TOAST_MAX_WIDTH))
                    }
                })
                .min_h(px(TOAST_MIN_HEIGHT))
                .p(px(TOAST_PADDING))
                .rounded(px(TOAST_RADIUS))
                .border_1()
                .border_color(border_color)
                .bg(background)
                .text_color(text_color)
                .shadow(vec![shadow.clone()])
                .overflow_hidden()
                .cursor_pointer()
                .occlude()
                .child(mutualzz_ui::occluder())
                .on_hover(cx.listener(move |host, hovered: &bool, _window, cx| {
                    host.set_hovered(id, *hovered, cx);
                }))
                .on_click(cx.listener(move |host, _event, _window, cx| {
                    host.dismiss(id, cx);
                }))
                .child(content)
                .child(
                    div()
                        .id(("toast-close", id))
                        .absolute()
                        .top(px(CLOSE_OFFSET))
                        .right(px(CLOSE_OFFSET))
                        .cursor_pointer()
                        .opacity(CLOSE_OPACITY)
                        .hover(|style| style.opacity(1.0))
                        .child(
                            svg()
                                .path(TOAST_CLOSE_ICON)
                                .w(px(CLOSE_WIDTH))
                                .h(px(CLOSE_HEIGHT))
                                .text_color(text_color),
                        )
                        .on_click(cx.listener(move |host, _event, _window, cx| {
                            cx.stop_propagation();
                            host.dismiss(id, cx);
                        })),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .w_full()
                        .h(px(PROGRESS_TRACK_HEIGHT))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .bg(with_alpha(primary, PROGRESS_TRACK_ALPHA)),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .h(px(PROGRESS_BAR_HEIGHT))
                                .w(relative(remaining.max(0.0)))
                                .bg(with_alpha(primary, PROGRESS_BAR_ALPHA)),
                        ),
                );
            if is_status {
                top_center.push(element);
            } else {
                top_right.push(element);
            }
        }

        let container = |position: gpui::Point<gpui::Pixels>, anchor: Anchor, toasts: Vec<_>| {
            deferred(
                anchored().position(position).anchor(anchor).child(
                    div()
                        .flex()
                        .flex_col()
                        .when(anchor == Anchor::TopRight, |column| column.items_end())
                        .when(anchor == Anchor::TopCenter, |column| column.items_center())
                        .gap(px(TOAST_GAP))
                        .children(toasts),
                ),
            )
            .with_priority(TOAST_PRIORITY)
        };
        div()
            .when(!top_right.is_empty(), |host| {
                host.child(container(
                    point(viewport_width - px(CONTAINER_OFFSET), px(CONTAINER_OFFSET)),
                    Anchor::TopRight,
                    top_right,
                ))
            })
            .when(!top_center.is_empty(), |host| {
                host.child(container(
                    point(viewport_width / 2.0, px(CONTAINER_OFFSET)),
                    Anchor::TopCenter,
                    top_center,
                ))
            })
            .into_any_element()
    }
}
