use gpui::{Context, EventEmitter, FontWeight, SharedString, Window, div, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_client::fonts::library::{ApiFont, FontLicenseKind};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    Button, ButtonProps, Checkbox, CheckboxProps, PaperProps, Select, SelectOption, SelectProps,
    StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, theme_spacing,
};

use crate::components::font_picker::use_fonts::run_font_action;
use crate::components::paper::{self, paper};

const MODAL_WIDTH: f32 = 440.0;
const MODAL_MAX_WIDTH_FRACTION: f32 = 0.9;
const MODAL_RADIUS: f32 = 12.0;
const MODAL_ELEVATION: i8 = 1;
const MODAL_ELEVATION_EMBOSSED: i8 = 5;

pub struct PublishFontClosed;

pub struct PublishFontModal {
    font: ApiFont,
    rest: RestClient,
    license_kind: Option<FontLicenseKind>,
    confirm_rights: bool,
    pending: bool,
}

impl EventEmitter<PublishFontClosed> for PublishFontModal {}

impl PublishFontModal {
    pub fn new(font: ApiFont, rest: RestClient) -> Self {
        let license_kind =
            (font.license_declared && font.license_kind.is_known()).then_some(font.license_kind);
        Self {
            font,
            rest,
            license_kind,
            confirm_rights: false,
            pending: false,
        }
    }

    fn detected(&self) -> bool {
        self.font.license_kind.is_known() && !self.font.license_declared
    }

    fn can_publish(&self) -> bool {
        self.detected() || (self.license_kind.is_some() && self.confirm_rights)
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending || !self.can_publish() {
            return;
        }
        self.pending = true;
        cx.notify();
        let rest = self.rest.clone();
        let font_id = self.font.id.clone();
        let declared = if self.detected() {
            None
        } else {
            self.license_kind
        };
        let modal = cx.weak_entity();
        run_font_action(
            async move { rest.publish_font(&font_id, declared).await },
            Some(t("settings:fonts.publish.success")),
            move |succeeded, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    if succeeded {
                        cx.emit(PublishFontClosed);
                    } else {
                        modal.pending = false;
                        cx.notify();
                    }
                });
            },
            cx,
        );
    }
}

impl Render for PublishFontModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width =
            MODAL_WIDTH.min(f32::from(window.viewport_size().width) * MODAL_MAX_WIDTH_FRACTION);
        let pending = self.pending;
        let can_publish = self.can_publish();
        let license_body = if self.detected() {
            div()
                .mb(theme_spacing(2.5))
                .child(t_args(
                    "settings:fonts.publish.detected",
                    &[("license", &t(self.font.license_kind.label_key()))],
                ))
                .into_any_element()
        } else {
            let select_modal = cx.weak_entity();
            let checkbox_modal = cx.weak_entity();
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.5))
                .mb(theme_spacing(2.5))
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .child(t("settings:fonts.publish.notDetected")),
                )
                .child(
                    Select::new(
                        "publish-font-license",
                        SelectProps::default(),
                        FontLicenseKind::DECLARABLE
                            .iter()
                            .map(|license| SelectOption {
                                value: license.value().into(),
                                label: t(license.label_key()).into(),
                                variant: None,
                                content: None,
                            })
                            .collect(),
                        self.license_kind
                            .map(|license| SharedString::from(license.value())),
                    )
                    .placeholder(t("settings:fonts.publish.licensePlaceholder"))
                    .on_change(move |value, _window, cx| {
                        let _ = select_modal.update(cx, |modal, cx| {
                            modal.license_kind = FontLicenseKind::DECLARABLE
                                .into_iter()
                                .find(|license| license.value() == value.as_ref());
                            cx.notify();
                        });
                    }),
                )
                .child(
                    Checkbox::new(
                        "publish-font-confirm-rights",
                        CheckboxProps {
                            checked: self.confirm_rights,
                            ..CheckboxProps::default()
                        },
                    )
                    .label(t("settings:fonts.publish.confirmRights"))
                    .on_change(move |checked, _window, cx| {
                        let _ = checkbox_modal.update(cx, |modal, cx| {
                            modal.confirm_rights = checked;
                            cx.notify();
                        });
                    }),
                )
                .into_any_element()
        };
        paper(
            PaperProps {
                elevation: paper::embossed(MODAL_ELEVATION_EMBOSSED, MODAL_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(width))
        .child(
            div()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .mb(theme_spacing(2.0))
                .child(t_args(
                    "settings:fonts.publish.title",
                    &[("name", &self.font.display_name)],
                )),
        )
        .child(
            div()
                .mb(theme_spacing(2.0))
                .child(t("settings:fonts.publish.description")),
        )
        .child(license_body)
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "publish-font-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            disabled: pending,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(
                        cx.listener(|_modal, _event, _window, cx| cx.emit(PublishFontClosed)),
                    ),
                )
                .child(
                    Button::new(
                        "publish-font-submit",
                        t("settings:fonts.publish.action"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            size: SizeValue::Size(Size::Lg),
                            expand: true,
                            loading: pending,
                            disabled: !can_publish,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(cx.listener(|modal, _event, _window, cx| modal.submit(cx))),
                ),
        )
    }
}
