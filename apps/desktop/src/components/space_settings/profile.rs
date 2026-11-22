use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{
    AnyElement, App, BoxShadow, Context, CursorStyle, Entity, Focusable, FontWeight, MouseButton,
    PathPromptOptions, Window, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::{
    AvatarFile, RestClient, SpaceIconChange, UpdateSpaceProfileRequest, rest_error,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, PaperProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::SpaceSettingsModal;
use crate::components::image_cropper::{
    CropShape, ImageCropperProps, image_cropper, rotate_button, sized_magnifier, zoom_slider,
};
use crate::components::markdown::markdown_input::element::MarkdownInputElements;
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;
use crate::components::paper::{self, paper};
use crate::components::space::space_icon::space_icon;

const CROPPER_SIZE: f32 = 128.0;
const MAGNIFIER_SIZE: f32 = 14.0;
const PREVIEW_ICON_SIZE: f32 = 80.0;
const PREVIEW_ICON_OPACITY: f32 = 0.6;
const PREVIEW_DIM_ALPHA: f32 = 0.3;
const PLACEHOLDER_RADIUS: f32 = 10.0;
const CAMERA_ICON_SIZE: f32 = 18.0;
const CHANGE_LABEL_SIZE: f32 = 9.0;
const DESCRIPTION_ROWS: usize = 1;
const DESCRIPTION_MIN_HEIGHT: f32 = 80.0;
const DESCRIPTION_PADDING: f32 = 8.0;
const DESCRIPTION_RADIUS: f32 = 8.0;
const DESCRIPTION_EDITABLE_PADDING_EM: f32 = 0.25;
const DESCRIPTION_FOCUS_OUTLINE: f32 = 2.0;
const DESCRIPTION_DISABLED_OPACITY: f32 = 0.5;
const SAVE_BUTTON_GAP: f32 = 5.0;

pub(super) fn description_input(
    rest: &RestClient,
    cx: &mut Context<SpaceSettingsModal>,
) -> Entity<InputState> {
    let atoms: Rc<dyn mutualzz_ui::InputAtoms> = Rc::new(MarkdownInputElements::new(
        rest.clone(),
        Rc::new(|_user_id: &str, _cx: &App| None),
        Rc::new(|_role_id: &str, _cx: &App| None),
    ));
    cx.new(|cx| {
        InputState::new(cx)
            .with_atoms(atoms)
            .with_multiline(DESCRIPTION_ROWS, None)
            .with_placeholder(t("space:profile.descriptionPlaceholder"))
    })
}

impl SpaceSettingsModal {
    fn description_field(&self, disabled: bool, window: &Window, cx: &App) -> AnyElement {
        let neutral = cx.theme().colors.neutral;
        let focus_handle = self.description.read(cx).focus_handle(cx);
        let focused = focus_handle.is_focused(window);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        div()
            .id("space-settings-description")
            .relative()
            .flex()
            .flex_row()
            .items_start()
            .w_full()
            .min_h(px(DESCRIPTION_MIN_HEIGHT))
            .p(px(DESCRIPTION_PADDING))
            .rounded(px(DESCRIPTION_RADIUS))
            .border_1()
            .border_color(neutral)
            .when(focused && !disabled, |field| {
                field.shadow(vec![BoxShadow {
                    color: neutral,
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(DESCRIPTION_FOCUS_OUTLINE),
                    inset: false,
                }])
            })
            .map(|field| {
                if disabled {
                    field
                        .opacity(DESCRIPTION_DISABLED_OPACITY)
                        .cursor(CursorStyle::OperationNotAllowed)
                } else {
                    field
                        .cursor(CursorStyle::IBeam)
                        .on_mouse_down(MouseButton::Left, move |_event, window, cx| {
                            window.focus(&focus_handle, cx)
                        })
                }
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .p(font_size * DESCRIPTION_EDITABLE_PADDING_EM)
                    .child(self.description.clone()),
            )
            .into_any_element()
    }

    fn profile_has_changes(&self, cx: &App) -> bool {
        let Some(space) = self.space(cx) else {
            return false;
        };
        self.name.read(cx).text().trim() != space.name
            || self.description.read(cx).text() != space.description.as_deref().unwrap_or_default()
            || self.cropper.read(cx).file.is_some()
            || self.remove_icon
    }

    fn pick_space_icon(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        let cropper = self.cropper.clone();
        cx.spawn(async move |modal, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            cx.update(|cx| {
                cropper.update(cx, |cropper, cx| cropper.load(path, cx));
                let _ = modal.update(cx, |modal, cx| {
                    modal.remove_icon = false;
                    modal.profile_error = None;
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn clear_space_icon(&mut self, cx: &mut Context<Self>) {
        self.cropper.update(cx, |cropper, cx| cropper.reset(cx));
        cx.notify();
    }

    fn reset_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (name, description) = self
            .space(cx)
            .map(|space| {
                (
                    space.name.clone(),
                    space.description.clone().unwrap_or_default(),
                )
            })
            .unwrap_or_default();
        self.name
            .update(cx, |input, cx| input.set_content(name, window, cx));
        self.description
            .update(cx, |input, cx| input.set_content(description, window, cx));
        self.clear_space_icon(cx);
        self.remove_icon = false;
        self.profile_error = None;
        cx.notify();
    }

    fn save_profile(&mut self, cx: &mut Context<Self>) {
        if self.saving_profile {
            return;
        }
        let cropper = self.cropper.read(cx);
        let icon = if self.remove_icon {
            SpaceIconChange::Remove
        } else if let Some(file) = cropper.file.as_ref() {
            let crop = if cropper.is_adjusted() {
                cropper.cropped_area(CROPPER_SIZE)
            } else {
                None
            };
            SpaceIconChange::Upload {
                file: AvatarFile {
                    bytes: file.bytes.as_ref().clone(),
                    filename: file.filename.clone(),
                    content_type: file.content_type.to_owned(),
                },
                crop,
            }
        } else {
            SpaceIconChange::Keep
        };
        let request = UpdateSpaceProfileRequest {
            name: self.name.read(cx).text().trim().to_owned(),
            description: self.description.read(cx).text().to_owned(),
            icon,
        };
        self.saving_profile = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let task = Tokio::spawn_result(cx, async move {
            rest.update_space_profile(&space_id, request).await
        });
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.saving_profile = false;
                match result {
                    Ok(space) => {
                        modal.client_state.update(cx, |state, cx| {
                            state.update_space(space);
                            cx.notify();
                        });
                        modal.clear_space_icon(cx);
                        modal.remove_icon = false;
                        modal.profile_error = None;
                        crate::components::toast::show_success(
                            t("space:profile.updatedSuccess"),
                            cx,
                        );
                    }
                    Err(error) => {
                        let message = rest_error(&error)
                            .and_then(|rest_error| {
                                rest_error
                                    .errors
                                    .first()
                                    .map(|field_error| field_error.message.clone())
                                    .or_else(|| Some(rest_error.message.clone()))
                            })
                            .filter(|message| !message.is_empty())
                            .unwrap_or_else(|| t("space:profile.genericError"));
                        modal.profile_error = Some(message.clone());
                        crate::components::toast::show_error(message, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn icon_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let space = self.space(cx).cloned();
        let icon = match space.filter(|_space| !self.remove_icon) {
            Some(space) => space_icon(
                "space-settings-icon-preview",
                &space.name,
                self.rest.space_icon_url(&space),
                false,
                PREVIEW_ICON_SIZE,
                cx,
            )
            .into_any_element(),
            None => paper(
                PaperProps {
                    elevation: paper::embossed(5, 1),
                    ..paper::default_props()
                },
                cx,
            )
            .size(px(PREVIEW_ICON_SIZE))
            .items_center()
            .justify_center()
            .rounded(px(PLACEHOLDER_RADIUS))
            .child(Icon::new(IconName::Question))
            .into_any_element(),
        };
        div()
            .id("space-settings-icon-upload")
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_click(cx.listener(|modal, _event, _window, cx| modal.pick_space_icon(cx)))
            .child(
                div()
                    .relative()
                    .opacity(PREVIEW_ICON_OPACITY)
                    .child(icon)
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(PLACEHOLDER_RADIUS))
                            .bg(gpui::black().opacity(PREVIEW_DIM_ALPHA)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(theme_spacing(0.5))
                    .child(
                        Icon::new(IconName::Camera)
                            .weight(Weight::Fill)
                            .size(px(CAMERA_ICON_SIZE)),
                    )
                    .child(
                        div()
                            .text_size(px(CHANGE_LABEL_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .child(t("settings:account.change")),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn profile_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let danger = cx.theme().colors.danger;
        let description_field = self.description_field(self.saving_profile, window, cx);
        let saving = self.saving_profile;
        let has_icon = self.space(cx).is_some_and(|space| space.icon.is_some());
        let cropper_props = ImageCropperProps {
            id: "space-settings-cropper".into(),
            size: CROPPER_SIZE,
            shape: CropShape::Round,
            disabled: saving,
            zoom_label: false,
            container_radius: Some(CROPPER_SIZE / 2.0),
            slider_size: Size::Md,
            rotate_icon_size: None,
        };
        let has_file = self.cropper.read(cx).file.is_some();
        let icon_column = match image_cropper(&self.cropper, &cropper_props, cx) {
            Some(cropper) => div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(div().relative().size(px(CROPPER_SIZE)).child(cropper))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .w(px(CROPPER_SIZE))
                        .child(sized_magnifier(MAGNIFIER_SIZE))
                        .child(
                            div()
                                .flex_1()
                                .child(zoom_slider(&self.cropper, &cropper_props, cx)),
                        )
                        .child(rotate_button(&self.cropper, &cropper_props, cx)),
                )
                .child(
                    Button::new(
                        "space-settings-icon-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            size: SizeValue::Size(Size::Sm),
                            variant: Variant::Plain,
                            color: Color::Danger.into(),
                            disabled: saving,
                            ..crate::components::button::default_props()
                        },
                    )
                    .on_click(cx.listener(|modal, _event, _window, cx| modal.clear_space_icon(cx))),
                )
                .into_any_element(),
            None => div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(self.icon_preview(cx))
                .into_any_element(),
        };
        let remove_button = (!has_file && has_icon && !self.remove_icon).then(|| {
            Button::new(
                "space-settings-remove-icon",
                t("space:channels.removeIcon"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Soft,
                    color: Color::Danger.into(),
                    disabled: saving,
                    ..crate::components::button::default_props()
                },
            )
            .start_decorator(Icon::new(IconName::Trash).weight(Weight::Fill))
            .on_click(cx.listener(|modal, _event, _window, cx| {
                modal.remove_icon = true;
                cx.notify();
            }))
        });
        let restore_button = self.remove_icon.then(|| {
            Button::new(
                "space-settings-restore-icon",
                t("space:channels.restoreIcon"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Plain,
                    disabled: saving,
                    ..crate::components::button::default_props()
                },
            )
            .on_click(cx.listener(|modal, _event, _window, cx| {
                modal.remove_icon = false;
                cx.notify();
            }))
        });
        let has_changes = self.profile_has_changes(cx);
        let name_empty = self.name.read(cx).text().trim().is_empty();
        let field_label = |label: &str, required: bool| {
            div()
                .flex()
                .flex_row()
                .typography(TypographyLevel::BodyMd)
                .font_weight(FontWeight::MEDIUM)
                .child(if required {
                    format!("{label} ")
                } else {
                    label.to_owned()
                })
                .when(required, |row| {
                    row.child(div().text_color(danger).child("*"))
                })
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .mt(theme_spacing(1.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(2.0))
                    .child(
                        div()
                            .font_family(MONOSPACE_FONT)
                            .child(t("space:profile.spaceIcon")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap(theme_spacing(3.0))
                            .child(icon_column)
                            .children(remove_button)
                            .children(restore_button),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(field_label(&t("space:profile.name"), true))
                    .child(Input::new(
                        "space-settings-name",
                        &self.name,
                        InputProps {
                            full_width: true,
                            disabled: saving,
                            ..InputProps::default()
                        },
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(field_label(&t("space:profile.description"), false))
                    .child(description_field),
            )
            .children(self.profile_error.clone().map(|error| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .child(error)
            }))
            .child(
                div().flex().flex_row().justify_end().child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(SAVE_BUTTON_GAP))
                        .when(has_changes, |group| {
                            group.child(
                                Button::new(
                                    "space-settings-profile-reset",
                                    t("settings:profile.avatar.upload.reset"),
                                    ButtonProps {
                                        variant: Variant::Plain,
                                        disabled: saving,
                                        ..crate::components::button::default_props()
                                    },
                                )
                                .on_click(cx.listener(
                                    |modal, _event, window, cx| modal.reset_profile(window, cx),
                                )),
                            )
                        })
                        .child(
                            Button::new(
                                "space-settings-profile-save",
                                if saving {
                                    t("settings:profile.saving")
                                } else {
                                    t("settings:profile.saveChanges")
                                },
                                ButtonProps {
                                    variant: Variant::Solid,
                                    color: Color::Success.into(),
                                    disabled: !has_changes
                                        || saving
                                        || name_empty
                                        || self.profile_error.is_some(),
                                    ..crate::components::button::default_props()
                                },
                            )
                            .on_click(
                                cx.listener(|modal, _event, _window, cx| modal.save_profile(cx)),
                            ),
                        ),
                ),
            )
            .into_any_element()
    }
}
