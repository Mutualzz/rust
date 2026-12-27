use std::rc::Rc;

use gpui::{AnyElement, App, Entity, Global, SharedString, Subscription, Window, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::library::ApiFont;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::Modal;

use super::font_library_browser::FontLibraryBrowser;
use super::use_fonts::run_font_action;
use crate::components::modals::browse_fonts_modal::browse_fonts_modal;
use crate::components::modals::confirm_dialog::{ConfirmDialogProps, confirm_dialog};
use crate::components::modals::publish_font_modal::{PublishFontClosed, PublishFontModal};
use crate::components::modals::report_content_modal::{ReportClosed, ReportContentModal};

enum FontModal {
    Browse(Entity<FontLibraryBrowser>),
    Publish(Entity<PublishFontModal>, Subscription),
    Delete {
        font: Box<ApiFont>,
        rest: RestClient,
        pending: bool,
    },
    Report(Entity<ReportContentModal>, Subscription),
}

#[derive(Default)]
struct FontModals {
    stack: Vec<FontModal>,
}

impl Global for FontModals {}

fn push(modal: FontModal, cx: &mut App) {
    cx.default_global::<FontModals>().stack.push(modal);
    cx.refresh_windows();
}

fn close_top(cx: &mut App) {
    cx.default_global::<FontModals>().stack.pop();
    cx.refresh_windows();
}

pub fn open_browse(rest: RestClient, cx: &mut App) {
    let browser = cx.new(|_cx| FontLibraryBrowser::new(rest));
    push(FontModal::Browse(browser), cx);
}

pub fn open_publish(font: ApiFont, rest: RestClient, cx: &mut App) {
    let modal = cx.new(|_cx| PublishFontModal::new(font, rest));
    let subscription = cx.subscribe(&modal, |_modal, _event: &PublishFontClosed, cx| {
        close_top(cx);
    });
    push(FontModal::Publish(modal, subscription), cx);
}

pub fn open_delete(font: ApiFont, rest: RestClient, cx: &mut App) {
    push(
        FontModal::Delete {
            font: Box::new(font),
            rest,
            pending: false,
        },
        cx,
    );
}

pub fn open_report(
    target_type: &'static str,
    target_id: String,
    content_label: String,
    rest: RestClient,
    cx: &mut App,
) {
    let modal =
        cx.new(|cx| ReportContentModal::new(target_type, target_id, content_label, rest, cx));
    let subscription = cx.subscribe(&modal, |_modal, _event: &ReportClosed, cx| {
        close_top(cx);
    });
    push(FontModal::Report(modal, subscription), cx);
}

fn confirm_delete(cx: &mut App) {
    let Some(FontModal::Delete {
        font,
        rest,
        pending,
    }) = cx.default_global::<FontModals>().stack.last_mut()
    else {
        return;
    };
    if *pending {
        return;
    }
    *pending = true;
    let font_id = font.id.clone();
    let rest = rest.clone();
    cx.refresh_windows();
    run_font_action(
        async move { rest.delete_font(&font_id).await },
        None,
        |succeeded, cx| {
            if succeeded {
                close_top(cx);
            } else if let Some(FontModal::Delete { pending, .. }) =
                cx.default_global::<FontModals>().stack.last_mut()
            {
                *pending = false;
                cx.refresh_windows();
            }
        },
        cx,
    );
}

pub fn overlay(window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let Some(modals) = cx.try_global::<FontModals>() else {
        return Vec::new();
    };
    let on_close: mutualzz_ui::ModalCloseHandler = Rc::new(|_window, cx| close_top(cx));
    modals
        .stack
        .iter()
        .enumerate()
        .map(|(index, modal)| {
            let id = SharedString::from(format!("font-modal-{index}"));
            match modal {
                FontModal::Browse(browser) => Modal::new(
                    id,
                    on_close.clone(),
                    browse_fonts_modal(browser, window, cx),
                )
                .into_any_element(),
                FontModal::Publish(modal, _subscription) => {
                    Modal::new(id, on_close.clone(), modal.clone())
                        .show_close_button(false)
                        .into_any_element()
                }
                FontModal::Report(modal, _subscription) => {
                    Modal::new(id, on_close.clone(), modal.clone())
                        .show_close_button(false)
                        .into_any_element()
                }
                FontModal::Delete { font, pending, .. } => {
                    let title = t("settings:fonts.delete");
                    confirm_dialog(
                        ConfirmDialogProps {
                            id: "delete-font-confirm",
                            title: title.clone().into(),
                            body: t_args(
                                "settings:fonts.deleteDescription",
                                &[("name", &font.display_name)],
                            )
                            .into(),
                            confirm_label: title.into(),
                            cancel_label: t("common:cancel").into(),
                            pending: *pending,
                            body_opacity: 1.0,
                            confirm_color: mutualzz_ui_core::Color::Danger,
                            confirm_loading: false,
                            on_close: on_close.clone(),
                            on_confirm: Rc::new(|_window, cx| confirm_delete(cx)),
                        },
                        window,
                        cx,
                    )
                    .into_any_element()
                }
            }
        })
        .collect()
}
