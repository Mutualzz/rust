use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, Context, ImageSource, ObjectFit, PathPromptOptions, SharedString, StyledImage,
    Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::{AvatarFile, RestClient, RoleIconUpdate, role_has_icon};
use mutualzz_i18n::t;
use mutualzz_protocol::{EXPRESSION_TYPE_EMOJI, Role};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Popover, PopoverPlacement, PopoverProps, StyledTypography,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use super::SpaceSettingsModal;
use crate::components::button;
use crate::components::expression::emoji_picker::{EmojiPicker, EmojiPickerEvent, PickerTab};
use crate::components::message::message_reaction_emoji::twemoji_url;
use crate::components::settings::settings_card::{card_heading, settings_card};
use crate::utils::emojis::{unified_for, unified_to_emoji};
use crate::utils::local_image::resource_source;

const ICON_PREVIEW_SIZE: f32 = 48.0;
const ACCEPTED_ICON_TYPES: [(&str, &str); 6] = [
    ("png", "image/png"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("jxl", "image/jxl"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
];

#[derive(Clone)]
pub enum RoleIconChange {
    Upload {
        path: PathBuf,
        content_type: &'static str,
    },
    Unicode {
        emoji: String,
        preview_url: String,
    },
    Custom {
        emoji_id: String,
        preview_url: String,
    },
    Remove,
}

impl RoleIconChange {
    pub fn into_update(self) -> anyhow::Result<Option<RoleIconUpdate>> {
        Ok(match self {
            Self::Upload { path, content_type } => {
                let bytes = std::fs::read(&path)?;
                let filename = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("icon")
                    .to_owned();
                Some(RoleIconUpdate::Upload(AvatarFile {
                    bytes,
                    filename,
                    content_type: content_type.to_owned(),
                }))
            }
            Self::Unicode { emoji, .. } => Some(RoleIconUpdate::Unicode(emoji)),
            Self::Custom { emoji_id, .. } => Some(RoleIconUpdate::Custom(emoji_id)),
            Self::Remove => None,
        })
    }
}

fn icon_content_type(path: &std::path::Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_lowercase();
    ACCEPTED_ICON_TYPES
        .iter()
        .find(|(accepted, _content_type)| *accepted == extension)
        .map(|(_accepted, content_type)| *content_type)
}

pub fn role_icon_preview(
    role: &Role,
    change: Option<&RoleIconChange>,
    rest: &RestClient,
) -> Option<ImageSource> {
    match change {
        None => rest
            .role_icon_source(role)
            .map(|source| ImageSource::from(SharedString::from(source))),
        Some(RoleIconChange::Remove) => None,
        Some(RoleIconChange::Upload { path, .. }) => Some(resource_source(path.clone())),
        Some(RoleIconChange::Unicode { preview_url, .. })
        | Some(RoleIconChange::Custom { preview_url, .. }) => {
            Some(ImageSource::from(SharedString::from(preview_url.clone())))
        }
    }
}

impl SpaceSettingsModal {
    fn set_role_icon_change(&mut self, change: Option<RoleIconChange>, cx: &mut Context<Self>) {
        self.role_icon_change = change;
        self.role_icon_picker = None;
        cx.notify();
    }

    fn pick_role_icon_file(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |modal, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let Some(content_type) = icon_content_type(&path) else {
                return;
            };
            let _ = modal.update(cx, |modal, cx| {
                modal.set_role_icon_change(Some(RoleIconChange::Upload { path, content_type }), cx)
            });
        })
        .detach();
    }

    fn open_role_icon_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let space_id = self.space_id.clone();
        let picker = cx.new(|cx| {
            EmojiPicker::new(PickerTab::Emoji, window, cx)
                .emoji_only()
                .with_custom_emojis(rest, client_state, None, cx)
                .with_custom_emoji_filter(Rc::new(move |expression, state| {
                    if expression.expression_type != EXPRESSION_TYPE_EMOJI {
                        return false;
                    }
                    if expression.space_id.as_deref() == Some(space_id.as_str()) {
                        return true;
                    }
                    let me_id = state.current_user.as_ref().map(|user| user.id.as_str());
                    expression.space_id.is_none()
                        && me_id.is_some()
                        && expression.author_id.as_deref() == me_id
                }))
        });
        let subscription = cx.subscribe(&picker, |modal, _picker, event: &EmojiPickerEvent, cx| {
            let change = match event {
                EmojiPickerEvent::Selected { emoji, tone } => {
                    let value = unified_to_emoji(unified_for(emoji, *tone));
                    Some(RoleIconChange::Unicode {
                        preview_url: twemoji_url(&value),
                        emoji: value,
                    })
                }
                EmojiPickerEvent::SelectedCustom(expression) => Some(RoleIconChange::Custom {
                    emoji_id: expression.id.clone(),
                    preview_url: modal.rest.expression_url(expression),
                }),
                EmojiPickerEvent::Dismissed => {
                    modal.role_icon_picker = None;
                    cx.notify();
                    None
                }
                _ => None,
            };
            if let Some(change) = change {
                modal.set_role_icon_change(Some(change), cx);
            }
        });
        self.role_icon_picker = Some((picker, subscription));
        cx.notify();
    }

    pub(super) fn role_icon_card(
        &mut self,
        role: &Role,
        can_edit: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.typography.colors.muted;
        let shield_color = role
            .color
            .as_deref()
            .and_then(mutualzz_ui_core::parse_color)
            .unwrap_or(theme.typography.colors.primary);
        let preview = role_icon_preview(role, self.role_icon_change.as_ref(), &self.rest);
        let has_preview = preview.is_some();
        let role_has_saved_icon = role_has_icon(role);
        let soft_small = || ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant: Variant::Soft,
            disabled: !can_edit,
            ..button::default_props()
        };
        let preview_box = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(ICON_PREVIEW_SIZE))
            .child(match preview {
                Some(source) => img(source)
                    .id("space-role-icon-preview")
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
                None => Icon::new(IconName::Shield)
                    .weight(Weight::Fill)
                    .size(px(ICON_PREVIEW_SIZE * 0.75))
                    .text_color(shield_color)
                    .into_any_element(),
            });
        let upload = Button::new(
            "space-role-icon-upload",
            t("space:roles.display.uploadIcon"),
            soft_small(),
        )
        .on_click(cx.listener(|modal, _event, _window, cx| modal.pick_role_icon_file(cx)));
        let picker_content = self
            .role_icon_picker
            .as_ref()
            .map(|(picker, _subscription)| picker.clone());
        let choose = Popover::new(
            "space-role-icon-emoji",
            PopoverProps {
                placement: Some(PopoverPlacement::Top),
                ..PopoverProps::default()
            },
        )
        .trigger(Button::new(
            "space-role-icon-choose",
            t("space:roles.display.chooseEmoji"),
            soft_small(),
        ))
        .open(picker_content.is_some())
        .on_open_change({
            let modal = cx.weak_entity();
            move |open, window, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    if !can_edit {
                        return;
                    }
                    if open {
                        modal.open_role_icon_picker(window, cx);
                    } else {
                        modal.role_icon_picker = None;
                        cx.notify();
                    }
                });
            }
        })
        .children(picker_content);
        let remove = has_preview.then(|| {
            Button::new(
                "space-role-icon-remove",
                t("space:roles.display.removeIcon"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    variant: Variant::Plain,
                    color: Color::Danger.into(),
                    disabled: !can_edit,
                    ..button::default_props()
                },
            )
            .on_click(cx.listener(move |modal, _event, _window, cx| {
                modal.set_role_icon_change(
                    role_has_saved_icon.then_some(RoleIconChange::Remove),
                    cx,
                );
            }))
        });
        settings_card(cx)
            .children(card_heading(
                Some(t("space:roles.display.roleIcon").into()),
                Some(t("space:roles.display.roleIconHint").into()),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(3.0))
                    .child(preview_box)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme_spacing(1.5))
                            .child(upload)
                            .child(choose)
                            .children(remove),
                    ),
            )
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("space:roles.display.roleIconSize")),
            )
            .into_any_element()
    }
}
