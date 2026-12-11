use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, Global, SharedString, Task, Window, div, prelude::*, px};
use mutualzz_ui::{Button, ButtonProps, Modal, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, theme_spacing};

use crate::components::paper::{self, paper};
use crate::stores::app_store::AppStore;

const CONFIRM_WIDTH: f32 = 420.0;
const CONFIRM_MAX_WIDTH_FRACTION: f32 = 0.9;
const CONFIRM_RADIUS: f32 = 12.0;
const CONFIRM_ELEVATION: i8 = 1;
const CONFIRM_ELEVATION_EMBOSSED: i8 = 5;

pub type DeleteAction = Rc<dyn Fn(&mut Window, &mut App) -> Task<bool>>;

pub struct DeleteRequest {
    pub modal_id: String,
    pub title: SharedString,
    pub description: SharedString,
    pub on_confirm: DeleteAction,
}

#[derive(Default)]
struct DeleteConfirmState {
    request: Option<Rc<DeleteRequest>>,
    pending: bool,
}

impl Global for DeleteConfirmState {}

pub fn confirm_delete(request: DeleteRequest, window: &mut Window, cx: &mut App) {
    if !cx.global::<AppStore>().confirm_deletes || window.modifiers().shift {
        window.defer(cx, move |window, cx| {
            (request.on_confirm)(window, cx).detach();
        });
        return;
    }
    let state = cx.default_global::<DeleteConfirmState>();
    state.request = Some(Rc::new(request));
    state.pending = false;
    cx.refresh_windows();
}

fn close(cx: &mut App) {
    let state = cx.default_global::<DeleteConfirmState>();
    state.request = None;
    state.pending = false;
    cx.refresh_windows();
}

fn run_confirm(request: Rc<DeleteRequest>, window: &mut Window, cx: &mut App) {
    cx.default_global::<DeleteConfirmState>().pending = true;
    cx.refresh_windows();
    let deleted = (request.on_confirm)(window, cx);
    cx.spawn(async move |cx| {
        let succeeded = deleted.await;
        cx.update(|cx| {
            let state = cx.default_global::<DeleteConfirmState>();
            let still_open = state
                .request
                .as_ref()
                .is_some_and(|open| Rc::ptr_eq(open, &request));
            if !still_open {
                return;
            }
            if succeeded {
                close(cx);
            } else {
                state.pending = false;
                cx.refresh_windows();
            }
        });
    })
    .detach();
}

pub fn delete_confirm_modal(window: &Window, cx: &App) -> Option<AnyElement> {
    let state = cx.try_global::<DeleteConfirmState>()?;
    let request = state.request.clone()?;
    let pending = state.pending;
    let width =
        CONFIRM_WIDTH.min(f32::from(window.viewport_size().width) * CONFIRM_MAX_WIDTH_FRACTION);
    let confirm_request = request.clone();
    Some(
        Modal::new(
            SharedString::from(request.modal_id.clone()),
            Rc::new(|_window, cx| close(cx)),
            paper(
                PaperProps {
                    elevation: paper::embossed(CONFIRM_ELEVATION_EMBOSSED, CONFIRM_ELEVATION),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_col()
            .p(theme_spacing(5.0))
            .rounded(px(CONFIRM_RADIUS))
            .w(px(width))
            .child(
                div()
                    .typography(TypographyLevel::H5)
                    .font_weight(FontWeight::BOLD)
                    .mb(theme_spacing(2.0))
                    .child(request.title.clone()),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .mb(theme_spacing(2.5))
                    .child(request.description.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(1.25))
                    .child(
                        Button::new(
                            SharedString::from(format!("{}-cancel", request.modal_id)),
                            t("common:cancel"),
                            ButtonProps {
                                color: Color::Neutral.into(),
                                size: SizeValue::Size(Size::Lg),
                                expand: true,
                                disabled: pending,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(|_event, _window, cx| close(cx)),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("{}-confirm", request.modal_id)),
                            request.title.clone(),
                            ButtonProps {
                                color: Color::Danger.into(),
                                size: SizeValue::Size(Size::Lg),
                                expand: true,
                                loading: pending,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(move |_event, window, cx| {
                            run_confirm(confirm_request.clone(), window, cx)
                        }),
                    ),
            ),
        )
        .show_close_button(false)
        .into_any_element(),
    )
}
