use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, ObjectFit, PathPromptOptions,
    Subscription, Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::crop_avatar_image;
use mutualzz_client::{AvatarFile, ClientState, GroupDmIconChange, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, IconButton, IconButtonProps, Input,
    InputProps, InputState, InputStateEvent, PaperProps, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing,
};

use crate::components::icon_button;
use crate::components::image_cropper::{
    CropShape, ImageCropperProps, ImageCropperState, image_cropper, is_cropped_by_server,
    rotate_button, sized_magnifier, zoom_slider,
};
use crate::components::paper::{self, paper};

const MODAL_WIDTH_FRACTION: f32 = 0.25;
const MODAL_RADIUS: f32 = 12.0;
const ICON_SIZE: f32 = 72.0;
const ICON_RECT_RADIUS: f32 = 8.0;
const CLEAR_OFFSET: f32 = -8.0;
const MAGNIFIER_SIZE: f32 = 12.0;
const ROTATE_ICON_SIZE: f32 = 14.0;
const UPLOAD_ICON_SIZE: f32 = 16.0;
const UPLOAD_LABEL_SIZE: f32 = 10.0;
const PNG_CONTENT_TYPE: &str = "image/png";

pub enum GroupDmEditEvent {
    Close,
}

pub struct GroupDmEditModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    channel_id: String,
    name: Entity<InputState>,
    base_name: String,
    cropper: Entity<ImageCropperState>,
    rounded_icon: bool,
    base_rounded: bool,
    clear_icon: bool,
    saving: bool,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<GroupDmEditEvent> for GroupDmEditModal {}

impl GroupDmEditModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        channel_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let channel = client_state.read(cx).channels.get(&channel_id).cloned();
        let base_name = channel
            .as_ref()
            .and_then(|channel| channel.name.clone())
            .unwrap_or_default();
        let base_rounded = channel
            .as_ref()
            .is_some_and(|channel| channel.has_rounded_icon());
        let name =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("chat:groupDm.namePlaceholder")));
        name.update(cx, |input, cx| {
            input.set_content(base_name.clone(), window, cx)
        });
        let cropper = cx.new(|_cx| ImageCropperState::new());
        let subscriptions = [
            cx.subscribe(&name, |_modal, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            }),
            cx.observe(&cropper, |_modal, _cropper, cx| cx.notify()),
        ];
        Self {
            rest,
            client_state,
            channel_id,
            name,
            base_name,
            cropper,
            rounded_icon: base_rounded,
            base_rounded,
            clear_icon: false,
            saving: false,
            _subscriptions: subscriptions,
        }
    }

    fn icon_url(&self, cx: &gpui::App) -> Option<String> {
        self.client_state
            .read(cx)
            .channels
            .get(&self.channel_id)
            .and_then(|channel| self.rest.channel_icon_url(channel))
    }

    fn has_changes(&self, cx: &gpui::App) -> bool {
        self.name.read(cx).text().trim() != self.base_name
            || self.cropper.read(cx).file.is_some()
            || self.clear_icon
            || self.rounded_icon != self.base_rounded
    }

    fn pick_icon(&mut self, cx: &mut Context<Self>) {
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
                    modal.clear_icon = false;
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn clear_new_icon(&mut self, cx: &mut Context<Self>) {
        self.cropper.update(cx, |cropper, cx| cropper.reset(cx));
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let cropper = self.cropper.read(cx);
        let area = cropper.cropped_area(ICON_SIZE);
        let rotation = cropper.rotation;
        let file = cropper
            .file
            .as_ref()
            .map(|file| (file.bytes.clone(), file.filename.clone(), file.content_type));
        let name =
            Some(self.name.read(cx).text().trim().to_owned()).filter(|name| !name.is_empty());
        let remove_icon = self.clear_icon;
        let rounded = self.rounded_icon;
        self.saving = true;
        cx.notify();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            let icon = match file {
                Some((bytes, filename, content_type)) => {
                    let server_crops = is_cropped_by_server(content_type, &bytes);
                    match area {
                        Some(area) if !server_crops => GroupDmIconChange::Upload {
                            file: AvatarFile {
                                bytes: crop_avatar_image(&bytes, &area, rotation)?,
                                filename,
                                content_type: PNG_CONTENT_TYPE.to_owned(),
                            },
                            crop: None,
                        },
                        _ => GroupDmIconChange::Upload {
                            file: AvatarFile {
                                bytes: bytes.as_ref().clone(),
                                filename,
                                content_type: content_type.to_owned(),
                            },
                            crop: if server_crops { area } else { None },
                        },
                    }
                }
                None if remove_icon => GroupDmIconChange::Remove,
                None => GroupDmIconChange::Keep,
            };
            rest.update_group_dm(&channel_id, name, icon, rounded).await
        });
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.saving = false;
                if let Ok(channel) = result {
                    modal.client_state.update(cx, |state, cx| {
                        state.upsert_channel(channel);
                        cx.notify();
                    });
                    cx.emit(GroupDmEditEvent::Close);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn corner_button(
        &self,
        id: &'static str,
        tooltip: &str,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .absolute()
            .top(px(CLEAR_OFFSET))
            .right(px(CLEAR_OFFSET))
            .child(
                Tooltip::new(
                    format!("{id}-tooltip"),
                    crate::components::tooltip::props(tooltip),
                )
                .child(
                    IconButton::new(
                        id,
                        Icon::new(IconName::X),
                        IconButtonProps {
                            variant: Variant::Soft,
                            color: Color::Danger.into(),
                            text_color: None,
                            size: SizeValue::Size(Size::Sm),
                            disabled: self.saving,
                            ..icon_button::default_props(cx)
                        },
                    )
                    .on_click(cx.listener(move |modal, _event, _window, cx| on_click(modal, cx))),
                ),
            )
            .into_any_element()
    }

    fn icon_slot(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let saving = self.saving;
        let cropper_props = ImageCropperProps {
            id: "group-dm-edit-cropper".into(),
            size: ICON_SIZE,
            shape: if self.rounded_icon {
                CropShape::Round
            } else {
                CropShape::Rect
            },
            disabled: saving,
            zoom_label: true,
            container_radius: Some(if self.rounded_icon {
                ICON_SIZE / 2.0
            } else {
                ICON_RECT_RADIUS
            }),
            slider_size: Size::Sm,
            rotate_icon_size: Some(ROTATE_ICON_SIZE),
        };
        if let Some(cropper) = image_cropper(&self.cropper, &cropper_props, cx) {
            let clear = self.corner_button(
                "group-dm-edit-clear-new",
                &t("chat:groupDm.manage.remove"),
                |modal, cx| modal.clear_new_icon(cx),
                cx,
            );
            let rounded = self.rounded_icon;
            return div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .relative()
                        .size(px(ICON_SIZE))
                        .child(cropper)
                        .child(clear),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.25))
                        .w(px(ICON_SIZE))
                        .child(sized_magnifier(MAGNIFIER_SIZE))
                        .child(div().flex_1().child(zoom_slider(
                            &self.cropper,
                            &cropper_props,
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.25))
                        .child(
                            Tooltip::new(
                                "group-dm-edit-rotate-tooltip",
                                crate::components::tooltip::props(t("chat:dm.rotate90")),
                            )
                            .child(rotate_button(
                                &self.cropper,
                                &cropper_props,
                                cx,
                            )),
                        )
                        .child(
                            Checkbox::new(
                                "group-dm-edit-round",
                                CheckboxProps {
                                    checked: rounded,
                                    disabled: saving,
                                    size: SizeValue::Size(Size::Sm),
                                    ..CheckboxProps::default()
                                },
                            )
                            .label(t("chat:groupDm.manage.round"))
                            .on_change({
                                let modal = cx.weak_entity();
                                move |checked, _window, cx| {
                                    let _ = modal.update(cx, |modal, cx| {
                                        modal.rounded_icon = checked;
                                        cx.notify();
                                    });
                                }
                            }),
                        ),
                )
                .into_any_element();
        }
        let existing = (!self.clear_icon).then(|| self.icon_url(cx)).flatten();
        if let Some(url) = existing {
            let clear = self.corner_button(
                "group-dm-edit-remove-icon",
                &t("chat:groupDm.manage.removeIcon"),
                |modal, cx| {
                    modal.clear_icon = true;
                    cx.notify();
                },
                cx,
            );
            return div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .relative()
                        .size(px(ICON_SIZE))
                        .child(
                            div()
                                .flex()
                                .size_full()
                                .overflow_hidden()
                                .when(self.base_rounded, |icon| icon.rounded_full())
                                .when(!self.base_rounded, |icon| {
                                    icon.rounded(px(ICON_RECT_RADIUS))
                                })
                                .child(
                                    img(url)
                                        .when(self.base_rounded, |image| image.rounded_full())
                                        .when(!self.base_rounded, |image| {
                                            image.rounded(px(ICON_RECT_RADIUS))
                                        })
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                        .child(clear),
                )
                .child(
                    div()
                        .id("group-dm-edit-change-icon")
                        .typography(TypographyLevel::BodyXs)
                        .text_color(theme.typography.colors.secondary)
                        .cursor_pointer()
                        .on_click(cx.listener(|modal, _event, _window, cx| modal.pick_icon(cx)))
                        .child(t("chat:groupDm.manage.changeIcon")),
                )
                .into_any_element();
        }
        div()
            .id("group-dm-edit-upload")
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(theme_spacing(1.25))
            .size(px(ICON_SIZE))
            .rounded_full()
            .border_1()
            .border_dashed()
            .border_color(theme.colors.neutral)
            .cursor_pointer()
            .on_click(cx.listener(|modal, _event, _window, cx| modal.pick_icon(cx)))
            .child(
                Icon::new(IconName::Camera)
                    .weight(Weight::Fill)
                    .size(px(UPLOAD_ICON_SIZE)),
            )
            .child(
                div()
                    .text_size(px(UPLOAD_LABEL_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(t("chat:groupDm.manage.icon")),
            )
            .into_any_element()
    }
}

impl Render for GroupDmEditModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self
            .client_state
            .read(cx)
            .channels
            .contains_key(&self.channel_id)
        {
            cx.emit(GroupDmEditEvent::Close);
        }
        let viewport = window.viewport_size();
        let saving = self.saving;
        let has_changes = self.has_changes(cx);
        let icon = self.icon_slot(cx);
        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_between()
        .gap(theme_spacing(2.5))
        .rounded(px(MODAL_RADIUS))
        .w(viewport.width * MODAL_WIDTH_FRACTION)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .p(theme_spacing(5.0))
                .child(
                    div()
                        .typography(TypographyLevel::BodyLg)
                        .font_weight(FontWeight::BOLD)
                        .child(t("chat:groupDm.manage.title")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(theme_spacing(2.5))
                        .child(icon)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .gap(theme_spacing(0.75))
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .child(t("chat:groupDm.manage.groupName")),
                                )
                                .child(Input::new(
                                    "group-dm-edit-name",
                                    &self.name,
                                    InputProps {
                                        full_width: true,
                                        disabled: saving,
                                        ..InputProps::default()
                                    },
                                )),
                        ),
                ),
        )
        .child(
            paper(
                PaperProps {
                    elevation: paper::embossed(5, 3),
                    ..paper::default_props()
                },
                cx,
            )
            .border_b_0()
            .border_l_0()
            .border_r_0()
            .flex_row()
            .gap(theme_spacing(2.5))
            .p(theme_spacing(5.0))
            .child(
                Button::new(
                    "group-dm-edit-cancel",
                    t("common:cancel"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Neutral.into(),
                        disabled: saving,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(
                    cx.listener(|_modal, _event, _window, cx| cx.emit(GroupDmEditEvent::Close)),
                ),
            )
            .child(
                Button::new(
                    "group-dm-edit-save",
                    t("chat:groupDm.manage.saveChanges"),
                    ButtonProps {
                        size: SizeValue::Size(Size::Lg),
                        expand: true,
                        color: Color::Primary.into(),
                        disabled: saving || !has_changes,
                        ..crate::components::button::default_props()
                    },
                )
                .on_click(cx.listener(|modal, _event, _window, cx| modal.save(cx))),
            ),
        )
    }
}
