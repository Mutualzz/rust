use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Context, FontWeight, PathPromptOptions, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::system_channel::{
    SUPPRESS_JOIN_NOTIFICATION_REPLIES, SUPPRESS_JOIN_NOTIFICATIONS, has_system_channel_flag,
};
use mutualzz_client::{
    AvatarFile, DEFAULT_NOTIFICATION_LEVEL, NOTIFICATION_LEVEL_ALL, NOTIFICATION_LEVEL_MENTIONS,
    SpaceIconChange, UpdateSpaceProfileRequest, rest_error,
};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, PaperProps, Select, SelectOption,
    SelectProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};
use std::collections::HashSet;

use super::SpaceSettingsModal;
use super::profile::space_profile_field::{
    SpaceProfileFieldProps, section_divider, space_profile_field, with_dividers,
};
use crate::components::channel::channel_name::{channel_name_option_content, channel_name_plain};
use crate::components::image_cropper::{
    CropShape, ImageCropperProps, image_cropper, rotate_button, sized_magnifier, zoom_slider,
};
use crate::components::paper::{self, paper};
use crate::components::radio_card::{RadioCardProps, radio_card};
use crate::components::settings::state::register_draft;
use crate::components::settings::types::SettingsDraft;
use crate::components::space::space_icon::space_icon;

const CROPPER_SIZE: f32 = 128.0;
const MAGNIFIER_SIZE: f32 = 14.0;
const PREVIEW_ICON_SIZE: f32 = 80.0;
const PREVIEW_ICON_OPACITY: f32 = 0.6;
const PREVIEW_DIM_ALPHA: f32 = 0.3;
const PLACEHOLDER_RADIUS: f32 = 10.0;
const CAMERA_ICON_SIZE: f32 = 18.0;
const CHANGE_LABEL_SIZE: f32 = 9.0;
const OVERVIEW_MAX_WIDTH: f32 = 640.0;
const NO_SYSTEM_CHANNEL: &str = "none";

impl SpaceSettingsModal {
    fn overview_has_changes(&self, cx: &App) -> bool {
        let Some(space) = self.space(cx) else {
            return false;
        };
        self.name.read(cx).text().trim() != space.name
            || self.cropper.read(cx).file.is_some()
            || self.remove_icon
            || self.system_channel_draft != space.system_channel_id
            || self.system_channel_flags_draft != space.system_channel_flags.unwrap_or(0)
            || self.default_notification_level_draft
                != space
                    .default_notification_level
                    .unwrap_or(DEFAULT_NOTIFICATION_LEVEL)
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

    pub(super) fn reset_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (name, system_channel_id, system_channel_flags) = self
            .space(cx)
            .map(|space| {
                (
                    space.name.clone(),
                    space.system_channel_id.clone(),
                    space.system_channel_flags.unwrap_or(0),
                )
            })
            .unwrap_or_default();
        self.default_notification_level_draft = self.space_default_notification_level(cx);
        self.system_channel_draft = system_channel_id;
        self.system_channel_flags_draft = system_channel_flags;
        self.name
            .update(cx, |input, cx| input.set_content(name, window, cx));
        self.clear_space_icon(cx);
        self.remove_icon = false;
        self.profile_error = None;
        cx.notify();
    }

    fn space_default_notification_level(&self, cx: &App) -> u8 {
        self.space(cx)
            .and_then(|space| space.default_notification_level)
            .unwrap_or(DEFAULT_NOTIFICATION_LEVEL)
    }

    fn default_notifications_section(&self, saving: bool, cx: &mut Context<Self>) -> AnyElement {
        let cards = [
            (NOTIFICATION_LEVEL_ALL, "space:defaultNotifications.all"),
            (
                NOTIFICATION_LEVEL_MENTIONS,
                "space:defaultNotifications.mentions",
            ),
        ]
        .into_iter()
        .map(|(level, title_key)| {
            let modal = cx.weak_entity();
            radio_card(
                format!("space-default-notifications-{level}"),
                RadioCardProps {
                    selected: self.default_notification_level_draft == level,
                    disabled: saving,
                    icon: None,
                    title: t(title_key),
                    description: None,
                },
                move |_window, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.default_notification_level_draft = level;
                        cx.notify();
                    });
                },
                cx,
            )
            .into_any_element()
        })
        .collect::<Vec<_>>();
        div()
            .id("space-default-notifications")
            .role(gpui::accesskit::Role::RadioGroup)
            .flex()
            .flex_col()
            .gap(theme_spacing(1.25))
            .children(cards)
            .into_any_element()
    }

    fn save_overview(&mut self, cx: &mut Context<Self>) {
        if self.saving_profile {
            return;
        }
        let (space_system_channel_id, space_system_channel_flags) = self
            .space(cx)
            .map(|space| {
                (
                    space.system_channel_id.clone(),
                    space.system_channel_flags.unwrap_or(0),
                )
            })
            .unwrap_or_default();
        let system_channel_id = (self.system_channel_draft != space_system_channel_id)
            .then(|| self.system_channel_draft.clone());
        let system_channel_flags = (self.system_channel_flags_draft != space_system_channel_flags)
            .then_some(self.system_channel_flags_draft);
        let default_notification_level = (self.default_notification_level_draft
            != self.space_default_notification_level(cx))
        .then_some(self.default_notification_level_draft);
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
            icon,
            system_channel_id,
            system_channel_flags,
            default_notification_level,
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
                        modal.system_channel_draft = space.system_channel_id.clone();
                        modal.system_channel_flags_draft = space.system_channel_flags.unwrap_or(0);
                        modal.default_notification_level_draft = space
                            .default_notification_level
                            .unwrap_or(DEFAULT_NOTIFICATION_LEVEL);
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

    fn update_nsfw(&mut self, nsfw: bool, cx: &mut Context<Self>) {
        if self.updating_nsfw {
            return;
        }
        self.updating_nsfw = true;
        cx.notify();
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request = Tokio::spawn_result(
            cx,
            async move { rest.set_space_nsfw(&space_id, nsfw).await },
        );
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.updating_nsfw = false;
                match result {
                    Ok(space) => modal.client_state.update(cx, |state, cx| {
                        state.update_space(space);
                        cx.notify();
                    }),
                    Err(error) => crate::components::toast::show_error(
                        mutualzz_client::format_rest_error(
                            &error,
                            &t("space:profile.genericError"),
                        ),
                        cx,
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn nsfw_row(&self, cx: &mut Context<Self>) -> AnyElement {
        use crate::components::user_settings::settings_field::{
            ToggleRowProps, settings_toggle_row_with,
        };
        let marked = self.space(cx).is_some_and(|space| space.is_nsfw());
        let locked_by_staff = self
            .space(cx)
            .is_some_and(|space| space.nsfw_locked_by_staff());
        let can_mark = marked || self.client_state.read(cx).nsfw_enabled;
        let modal = cx.weak_entity();
        settings_toggle_row_with(
            "space-settings-nsfw",
            ToggleRowProps {
                title: t("space:nsfwSetting.spaceTitle").into(),
                description: Some(if locked_by_staff {
                    t("space:nsfwSetting.lockedByStaff").into()
                } else if can_mark {
                    t("space:nsfwSetting.spaceDescription").into()
                } else {
                    t("space:nsfwSetting.needsNsfw").into()
                }),
                checked: marked,
                disabled: self.updating_nsfw || !can_mark || locked_by_staff,
                before_switch: None,
                description_danger: None,
            },
            move |checked, _window, cx| {
                let _ = modal.update(cx, |modal, cx| modal.update_nsfw(checked, cx));
            },
            cx,
        )
        .into_any_element()
    }

    fn system_channel_flag_on(&self, flag: u32) -> bool {
        has_system_channel_flag(Some(self.system_channel_flags_draft), flag)
    }

    fn set_system_channel_flag(&mut self, flag: u32, on: bool, cx: &mut Context<Self>) {
        if on {
            self.system_channel_flags_draft |= flag;
        } else {
            self.system_channel_flags_draft &= !flag;
        }
        cx.notify();
    }

    fn system_messages_section(&self, saving: bool, cx: &mut Context<Self>) -> AnyElement {
        use crate::components::user_settings::settings_field::{
            ToggleRowProps, settings_toggle_row_with,
        };
        let options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: NO_SYSTEM_CHANNEL.into(),
            label: t("space:systemMessages.none").into(),
            variant: None,
            content: None,
        })
        .chain(
            self.client_state
                .read(cx)
                .flattened_space_channels(&self.space_id, &HashSet::new())
                .into_iter()
                .filter(|channel| channel.channel_type == ChannelType::Text)
                .map(|channel| {
                    let raw_name = channel.name.clone().unwrap_or_default();
                    SelectOption {
                        value: channel.id.clone().into(),
                        label: format!("#{}", channel_name_plain(&raw_name)).into(),
                        variant: None,
                        content: Some(channel_name_option_content(
                            format!("system-channel-{}", channel.id),
                            raw_name,
                            true,
                        )),
                    }
                }),
        )
        .collect();
        let has_channel = self.system_channel_draft.is_some();
        let join_messages_on = !self.system_channel_flag_on(SUPPRESS_JOIN_NOTIFICATIONS);
        let wave_button_on = !self.system_channel_flag_on(SUPPRESS_JOIN_NOTIFICATION_REPLIES);
        let select_modal = cx.weak_entity();
        let join_modal = cx.weak_entity();
        let wave_modal = cx.weak_entity();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .child(
                Select::new(
                    "space-settings-system-channel",
                    SelectProps {
                        color: Color::Neutral.into(),
                        disabled: saving,
                        ..SelectProps::default()
                    },
                    options,
                    Some(
                        self.system_channel_draft
                            .clone()
                            .unwrap_or_else(|| NO_SYSTEM_CHANNEL.to_owned())
                            .into(),
                    ),
                )
                .on_change(move |value, _window, cx| {
                    let _ = select_modal.update(cx, |modal, cx| {
                        modal.system_channel_draft =
                            (value.as_ref() != NO_SYSTEM_CHANNEL).then(|| value.to_string());
                        cx.notify();
                    });
                }),
            )
            .child(settings_toggle_row_with(
                "space-settings-join-messages",
                ToggleRowProps {
                    title: t("space:systemMessages.joinMessages").into(),
                    description: None,
                    checked: join_messages_on,
                    disabled: saving || !has_channel,
                    before_switch: None,
                    description_danger: None,
                },
                move |checked, _window, cx| {
                    let _ = join_modal.update(cx, |modal, cx| {
                        modal.set_system_channel_flag(SUPPRESS_JOIN_NOTIFICATIONS, !checked, cx)
                    });
                },
                cx,
            ))
            .child(settings_toggle_row_with(
                "space-settings-wave-button",
                ToggleRowProps {
                    title: t("space:systemMessages.waveButton").into(),
                    description: Some(t("space:systemMessages.waveButtonDescription").into()),
                    checked: wave_button_on,
                    disabled: saving || !has_channel || !join_messages_on,
                    before_switch: None,
                    description_danger: None,
                },
                move |checked, _window, cx| {
                    let _ = wave_modal.update(cx, |modal, cx| {
                        modal.set_system_channel_flag(
                            SUPPRESS_JOIN_NOTIFICATION_REPLIES,
                            !checked,
                            cx,
                        )
                    });
                },
                cx,
            ))
            .into_any_element()
    }

    pub(super) fn overview_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let danger = cx.theme().colors.danger;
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
                    ..ButtonProps::default()
                },
            )
            .on_click(cx.listener(|modal, _event, _window, cx| {
                modal.remove_icon = false;
                cx.notify();
            }))
        });
        let has_changes = self.overview_has_changes(cx);
        let name_empty = self.name.read(cx).text().trim().is_empty();
        let field_label = |label: &str, required: bool| {
            div()
                .flex()
                .flex_row()
                .child(if required {
                    format!("{label} ")
                } else {
                    label.to_owned()
                })
                .when(required, |row| {
                    row.child(div().text_color(danger).child("*"))
                })
        };
        if has_changes {
            let save = cx.weak_entity();
            let reset = cx.weak_entity();
            register_draft(
                &self.settings,
                SettingsDraft {
                    saving,
                    can_save: !name_empty,
                    on_save: Rc::new(move |_window, cx| {
                        let _ = save.update(cx, |modal, cx| modal.save_overview(cx));
                    }),
                    on_reset: Rc::new(move |window, cx| {
                        let _ = reset.update(cx, |modal, cx| modal.reset_overview(window, cx));
                    }),
                },
                cx,
            );
        }
        let nsfw_row = self.nsfw_row(cx);
        let system_messages = self.system_messages_section(saving, cx);
        let default_notifications = self.default_notifications_section(saving, cx);
        let sections = vec![
            space_profile_field(
                SpaceProfileFieldProps {
                    label: field_label(&t("space:profile.name"), true).into_any_element(),
                    description: None,
                    count: None,
                    header_action: None,
                },
                vec![
                    Input::new(
                        "space-settings-name",
                        &self.name,
                        InputProps {
                            full_width: true,
                            disabled: saving,
                            ..InputProps::default()
                        },
                    )
                    .into_any_element(),
                ],
                cx,
            ),
            space_profile_field(
                SpaceProfileFieldProps {
                    label: div().child(t("space:profile.spaceIcon")).into_any_element(),
                    description: None,
                    count: None,
                    header_action: None,
                },
                vec![
                    div()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(theme_spacing(3.0))
                        .child(icon_column)
                        .children(remove_button)
                        .children(restore_button)
                        .into_any_element(),
                ],
                cx,
            ),
            space_profile_field(
                SpaceProfileFieldProps {
                    label: div()
                        .child(t("space:systemMessages.channel"))
                        .into_any_element(),
                    description: Some(t("space:systemMessages.channelDescription")),
                    count: None,
                    header_action: None,
                },
                vec![system_messages],
                cx,
            ),
            space_profile_field(
                SpaceProfileFieldProps {
                    label: div()
                        .child(t("space:defaultNotifications.title"))
                        .into_any_element(),
                    description: Some(t("space:defaultNotifications.description")),
                    count: None,
                    header_action: None,
                },
                vec![default_notifications],
                cx,
            ),
        ];
        let divider = section_divider(cx);
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .max_w(px(OVERVIEW_MAX_WIDTH))
            .children(self.profile_error.clone().map(|error| {
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(danger)
                    .child(error)
            }))
            .children(with_dividers(sections, cx))
            .child(divider)
            .child(nsfw_row)
            .into_any_element()
    }
}
