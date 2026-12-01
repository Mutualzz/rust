use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    App, Context, FontWeight, Global, SharedString, WeakEntity, Window, div, prelude::*, px,
    relative,
};
use mutualzz_client::links::{LinkAction, classify_link, external_target};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, Checkbox, CheckboxProps, Modal, PaperProps,
    StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, SurfaceRole, TypographyLevel, Variant, theme_spacing,
};

use crate::components::paper::{self, paper};
use crate::stores::app_store::AppStore;

const MODAL_WIDTH: f32 = 560.0;
const MODAL_HEIGHT: f32 = 240.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;
const BLOCKED_BUTTON_WIDTH: f32 = 0.8;

pub type NavigatePath = Rc<dyn Fn(String, &mut Window, &mut App)>;

struct LinkHandler {
    navigate: NavigatePath,
    modal: WeakEntity<OpenLinkModal>,
}

impl Global for LinkHandler {}

pub fn install(navigate: NavigatePath, modal: WeakEntity<OpenLinkModal>, cx: &mut App) {
    cx.set_global(LinkHandler { navigate, modal });
}

fn open_external(url: &str, cx: &mut App) {
    match url::Url::parse(url) {
        Ok(parsed) => cx.open_url(&external_target(&parsed)),
        Err(_) => cx.open_url(url),
    }
}

pub fn open_path(path: String, window: &mut Window, cx: &mut App) {
    if let Some(handler) = cx.try_global::<LinkHandler>() {
        let navigate = handler.navigate.clone();
        navigate(path, window, cx);
    }
}

pub fn open_link(href: &str, window: &mut Window, cx: &mut App) {
    let skip_warning = cx.global::<AppStore>().dont_show_link_warning;
    let Some(handler) = cx.try_global::<LinkHandler>() else {
        return;
    };
    let navigate = handler.navigate.clone();
    let modal = handler.modal.clone();
    match classify_link(href, skip_warning) {
        LinkAction::Navigate(path) => navigate(path, window, cx),
        LinkAction::Open(url) => open_external(&url, cx),
        LinkAction::WarnUnsafe(url) => {
            let _ = modal.update(cx, |modal, cx| modal.show(url, true, cx));
        }
        LinkAction::Warn(url) => {
            let _ = modal.update(cx, |modal, cx| modal.show(url, false, cx));
        }
        LinkAction::Invalid => {}
    }
}

struct PendingLink {
    url: String,
    unsafe_link: bool,
}

#[derive(Default)]
pub struct OpenLinkModal {
    pending: Option<PendingLink>,
    skip_warning: bool,
}

impl OpenLinkModal {
    fn show(&mut self, url: String, unsafe_link: bool, cx: &mut Context<Self>) {
        self.pending = Some(PendingLink { url, unsafe_link });
        self.skip_warning = false;
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.pending = None;
        cx.notify();
    }

    fn proceed(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        if self.skip_warning {
            cx.update_global::<AppStore, _>(|store, _cx| store.set_dont_show_link_warning(true));
        }
        open_external(&pending.url, cx);
        cx.notify();
    }
}

impl Render for OpenLinkModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(pending) = self.pending.as_ref() else {
            return div().into_any_element();
        };
        let colors = cx.theme().colors;
        let surface = paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .items_center()
        .justify_between()
        .w(px(MODAL_WIDTH))
        .h(px(MODAL_HEIGHT));
        let content = if pending.unsafe_link {
            surface
                .py(theme_spacing(4.0))
                .child(
                    div()
                        .mt(theme_spacing(15.0))
                        .px(theme_spacing(4.0))
                        .text_center()
                        .text_color(colors.warning)
                        .child(t("common:externalLink.blockedInApp")),
                )
                .child(
                    div().w(relative(BLOCKED_BUTTON_WIDTH)).child(
                        Button::new(
                            "open-link-close",
                            t("common:externalLink.close"),
                            ButtonProps {
                                full_width: true,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(|modal, _event, _window, cx| modal.close(cx))),
                    ),
                )
                .into_any_element()
        } else {
            let skip_warning = self.skip_warning;
            surface
                .child(
                    div()
                        .mt(theme_spacing(7.0))
                        .typography(TypographyLevel::H5)
                        .font_weight(FontWeight::BOLD)
                        .child(t("common:externalLink.title")),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(
                            div()
                                .mx(theme_spacing(5.0))
                                .text_center()
                                .child(t("common:externalLink.aboutToOpen")),
                        )
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_center()
                                .child(SharedString::from(pending.url.clone())),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme_spacing(2.5))
                        .w_full()
                        .mb(theme_spacing(4.0))
                        .px(theme_spacing(4.0))
                        .child(
                            Checkbox::new(
                                "open-link-skip",
                                CheckboxProps {
                                    checked: skip_warning,
                                    ..CheckboxProps::default()
                                },
                            )
                            .label(t("common:externalLink.dontShowAgain"))
                            .on_change({
                                let modal = cx.weak_entity();
                                move |checked, _window, cx| {
                                    let _ = modal.update(cx, |modal, cx| {
                                        modal.skip_warning = checked;
                                        cx.notify();
                                    });
                                }
                            }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(theme_spacing(2.0))
                                .w_full()
                                .child(
                                    div().flex_1().child(
                                        Button::new(
                                            "open-link-proceed",
                                            t("common:externalLink.proceed"),
                                            ButtonProps {
                                                variant: Variant::Soft,
                                                color: ButtonColor::from(Color::Success),
                                                full_width: true,
                                                ..ButtonProps::default()
                                            },
                                        )
                                        .on_click(
                                            cx.listener(|modal, _event, _window, cx| {
                                                modal.proceed(cx)
                                            }),
                                        ),
                                    ),
                                )
                                .child(
                                    div().flex_1().child(
                                        Button::new(
                                            "open-link-cancel",
                                            t("common:cancel"),
                                            ButtonProps {
                                                color: ButtonColor::from(Color::Danger),
                                                full_width: true,
                                                ..ButtonProps::default()
                                            },
                                        )
                                        .on_click(
                                            cx.listener(|modal, _event, _window, cx| {
                                                modal.close(cx)
                                            }),
                                        ),
                                    ),
                                ),
                        ),
                )
                .into_any_element()
        };
        let modal = cx.weak_entity();
        Modal::new(
            "open-link-modal",
            Rc::new(move |_window, cx| {
                let _ = modal.update(cx, |modal, cx| modal.close(cx));
            }),
            content,
        )
        .show_close_button(false)
        .into_any_element()
    }
}
