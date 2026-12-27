use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, Context, Entity, FontWeight, PathPromptOptions, Subscription, Window, div,
    prelude::*, px,
};
use mutualzz_client::avatar::{CroppedAreaPixels, crop_avatar_image};
use mutualzz_client::{
    AvatarFile, ChannelIconUpdate, ChannelIconUpload, ClientState, RestClient, RestFieldError,
};
use mutualzz_i18n::t;
use mutualzz_protocol::{ChannelType, EXPRESSION_TYPE_EMOJI};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, DividerOrientation, DividerProps,
    Popover, PopoverPlacement, PopoverProps, StyledTypography, Tooltip, icon_slot,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::channel::channel_icon::{
    ChannelCustomIcon, channel_custom_icon, channel_custom_icon_element, channel_icon,
};
use crate::components::expression::emoji_picker::{EmojiPicker, EmojiPickerEvent, PickerTab};
use crate::components::image_cropper::{
    CropShape, ImageCropperProps, ImageCropperState, image_cropper, is_cropped_by_server,
    magnifier, rotate_button, zoom_slider,
};
use crate::components::message::message_reaction_emoji::twemoji_url;
use crate::utils::emojis::{unified_for, unified_to_emoji};

const ICON_PREVIEW_SIZE: f32 = 32.0;
const ICON_GLYPH_SIZE: f32 = 24.0;
const CROPPER_SIZE: f32 = 200.0;
const CROPPER_RADIUS: f32 = 8.0;
const DISABLED_BLUR: f32 = 4.0;
const PNG_CONTENT_TYPE: &str = "image/png";

pub struct ChannelIconFieldOptions {
    pub rest: RestClient,
    pub client_state: Entity<ClientState>,
    pub space_id: String,
    pub channel_id: Option<String>,
    pub channel_type: ChannelType,
}

enum ChannelIconChange {
    UnicodeEmoji {
        emoji: String,
        preview_url: String,
    },
    CustomEmoji {
        emoji_id: String,
        preview_url: String,
    },
    Remove,
}

pub enum PendingChannelIcon {
    Image {
        bytes: Arc<Vec<u8>>,
        filename: String,
        content_type: &'static str,
        area: Option<CroppedAreaPixels>,
        rotation: i32,
        rounded: bool,
    },
    Ready(ChannelIconUpdate),
}

impl PendingChannelIcon {
    pub fn into_update(self) -> anyhow::Result<ChannelIconUpdate> {
        let (bytes, filename, content_type, area, rotation, rounded) = match self {
            Self::Ready(update) => return Ok(update),
            Self::Image {
                bytes,
                filename,
                content_type,
                area,
                rotation,
                rounded,
            } => (bytes, filename, content_type, area, rotation, rounded),
        };
        let server_crops = is_cropped_by_server(content_type, &bytes);
        let file = match &area {
            Some(area) if !server_crops => AvatarFile {
                bytes: crop_avatar_image(&bytes, area, rotation)?,
                filename,
                content_type: PNG_CONTENT_TYPE.to_owned(),
            },
            _ => AvatarFile {
                bytes: bytes.as_ref().clone(),
                filename,
                content_type: content_type.to_owned(),
            },
        };
        Ok(ChannelIconUpdate::Upload(ChannelIconUpload {
            file,
            crop: area.filter(|_area| server_crops),
            rounded,
        }))
    }
}

pub fn channel_icon_error(errors: &[RestFieldError]) -> Option<String> {
    ["icon", "iconEmojiId", "iconEmojiName"]
        .iter()
        .find_map(|path| errors.iter().find(|error| error.path == *path))
        .map(|error| error.message.clone())
}

pub struct ChannelIconField {
    options: ChannelIconFieldOptions,
    cropper: Entity<ImageCropperState>,
    rounded: bool,
    change: Option<ChannelIconChange>,
    picker: Option<(Entity<EmojiPicker>, Subscription)>,
    disabled: bool,
    _subscriptions: [Subscription; 2],
}

impl ChannelIconField {
    pub fn new(options: ChannelIconFieldOptions, cx: &mut Context<Self>) -> Self {
        let cropper = cx.new(|_cx| ImageCropperState::new());
        let subscriptions = [
            cx.observe(&cropper, |field, cropper, cx| {
                if cropper.read(cx).file.is_some() {
                    field.change = None;
                }
                cx.notify();
            }),
            cx.observe(&options.client_state, |_field, _state, cx| cx.notify()),
        ];
        Self {
            options,
            cropper,
            rounded: false,
            change: None,
            picker: None,
            disabled: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_channel_type(&mut self, channel_type: ChannelType, cx: &mut Context<Self>) {
        self.options.channel_type = channel_type;
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        if disabled {
            self.picker = None;
        }
        cx.notify();
    }

    pub fn is_dirty(&self, cx: &gpui::App) -> bool {
        self.change.is_some() || self.cropper.read(cx).file.is_some()
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.select(None, cx);
    }

    pub fn pending(&self, cx: &gpui::App) -> Option<PendingChannelIcon> {
        let cropper = self.cropper.read(cx);
        if let Some(file) = &cropper.file {
            return Some(PendingChannelIcon::Image {
                bytes: file.bytes.clone(),
                filename: file.filename.clone(),
                content_type: file.content_type,
                area: cropper.cropped_area(CROPPER_SIZE),
                rotation: cropper.rotation,
                rounded: self.rounded,
            });
        }
        self.change.as_ref().map(|change| {
            PendingChannelIcon::Ready(match change {
                ChannelIconChange::UnicodeEmoji { emoji, .. } => {
                    ChannelIconUpdate::UnicodeEmoji(emoji.clone())
                }
                ChannelIconChange::CustomEmoji { emoji_id, .. } => {
                    ChannelIconUpdate::CustomEmoji(emoji_id.clone())
                }
                ChannelIconChange::Remove => ChannelIconUpdate::Remove,
            })
        })
    }

    fn saved_icon(&self, cx: &gpui::App) -> Option<ChannelCustomIcon> {
        let state = self.options.client_state.read(cx);
        let channel = state.channels.get(self.options.channel_id.as_ref()?)?;
        channel_custom_icon(channel, state, &self.options.rest)
    }

    fn select(&mut self, change: Option<ChannelIconChange>, cx: &mut Context<Self>) {
        self.change = change;
        self.picker = None;
        self.rounded = false;
        self.cropper.update(cx, |cropper, cx| cropper.reset(cx));
        cx.notify();
    }

    fn pick_image(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |field, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = field.update(cx, |field, cx| {
                if field.disabled {
                    return;
                }
                field.rounded = false;
                field
                    .cropper
                    .update(cx, |cropper, cx| cropper.load(path, cx));
                cx.notify();
            });
        })
        .detach();
    }

    fn open_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rest = self.options.rest.clone();
        let client_state = self.options.client_state.clone();
        let space_id = self.options.space_id.clone();
        let picker = cx.new(|cx| {
            EmojiPicker::new(PickerTab::Emoji, window, cx)
                .emoji_only()
                .with_custom_emojis(rest, client_state, None, cx)
                .with_custom_emoji_filter(Rc::new(move |expression, _state| {
                    expression.expression_type == EXPRESSION_TYPE_EMOJI
                        && expression.space_id.as_deref() == Some(space_id.as_str())
                }))
        });
        let subscription =
            cx.subscribe(
                &picker,
                |field, _picker, event: &EmojiPickerEvent, cx| match event {
                    EmojiPickerEvent::Selected { emoji, tone } => {
                        let emoji = unified_to_emoji(unified_for(emoji, *tone));
                        field.select(
                            Some(ChannelIconChange::UnicodeEmoji {
                                preview_url: twemoji_url(&emoji),
                                emoji,
                            }),
                            cx,
                        );
                    }
                    EmojiPickerEvent::SelectedCustom(expression) => field.select(
                        Some(ChannelIconChange::CustomEmoji {
                            emoji_id: expression.id.clone(),
                            preview_url: field.options.rest.expression_url(expression),
                        }),
                        cx,
                    ),
                    EmojiPickerEvent::Dismissed => {
                        field.picker = None;
                        cx.notify();
                    }
                    _ => {}
                },
            );
        self.picker = Some((picker, subscription));
        cx.notify();
    }

    fn preview(&self, saved_icon: Option<ChannelCustomIcon>) -> AnyElement {
        let custom_icon = match &self.change {
            None => saved_icon,
            Some(ChannelIconChange::Remove) => None,
            Some(ChannelIconChange::UnicodeEmoji { preview_url, .. })
            | Some(ChannelIconChange::CustomEmoji { preview_url, .. }) => Some(ChannelCustomIcon {
                url: preview_url.clone(),
                rounded: false,
                is_emoji: true,
            }),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(ICON_PREVIEW_SIZE))
            .children(match custom_icon {
                Some(icon) => Some(channel_custom_icon_element(&icon, ICON_PREVIEW_SIZE)),
                None => {
                    let glyph_size = if self.change.is_none() && self.options.channel_id.is_some() {
                        ICON_PREVIEW_SIZE
                    } else {
                        ICON_GLYPH_SIZE
                    };
                    channel_icon(self.options.channel_type)
                        .map(|glyph| icon_slot(glyph_size, glyph).into_any_element())
                }
            })
            .into_any_element()
    }

    fn emoji_button(&self, cx: &mut Context<Self>) -> Popover {
        let picker = self
            .picker
            .as_ref()
            .map(|(picker, _subscription)| picker.clone());
        let field = cx.weak_entity();
        Popover::new(
            "channel-icon-emoji",
            PopoverProps {
                placement: Some(PopoverPlacement::Top),
                ..PopoverProps::default()
            },
        )
        .trigger(Button::new(
            "channel-icon-choose",
            t("space:roles.display.chooseEmoji"),
            self.button_props(Variant::Soft, Color::Neutral),
        ))
        .open(picker.is_some())
        .on_open_change(move |open, window, cx| {
            let _ = field.update(cx, |field, cx| {
                if open && !field.disabled {
                    field.open_picker(window, cx);
                } else {
                    field.picker = None;
                    cx.notify();
                }
            });
        })
        .children(picker)
    }

    fn button_props(&self, variant: Variant, color: Color) -> ButtonProps {
        ButtonProps {
            size: SizeValue::Size(Size::Sm),
            variant,
            color: color.into(),
            disabled: self.disabled,
            ..button::default_props()
        }
    }

    fn cropper_area(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let props = ImageCropperProps {
            id: "channel-icon-cropper".into(),
            size: CROPPER_SIZE,
            shape: if self.rounded {
                CropShape::Round
            } else {
                CropShape::Rect
            },
            disabled: self.disabled,
            zoom_label: true,
            container_radius: Some(CROPPER_RADIUS),
            slider_size: Size::Md,
            rotate_icon_size: None,
        };
        let cropper = image_cropper(&self.cropper, &props, cx)?;
        let field = cx.weak_entity();
        Some(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .when(self.disabled, |cropper| {
                            cropper.filter_blur(px(DISABLED_BLUR))
                        })
                        .child(cropper),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .w_full()
                        .gap(theme_spacing(2.5))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .flex_1()
                                .min_w_0()
                                .gap(theme_spacing(2.0))
                                .child(magnifier())
                                .child(div().flex_1().child(zoom_slider(
                                    &self.cropper,
                                    &props,
                                    cx,
                                ))),
                        )
                        .child(mutualzz_ui::divider(
                            DividerProps {
                                orientation: DividerOrientation::Vertical,
                                ..DividerProps::default()
                            },
                            cx,
                        ))
                        .child(
                            Tooltip::new(
                                "channel-icon-rotate-tooltip",
                                crate::components::tooltip::props(t(
                                    "space:channels.create.rotate",
                                )),
                            )
                            .child(rotate_button(
                                &self.cropper,
                                &props,
                                cx,
                            )),
                        )
                        .child(
                            Checkbox::new(
                                "channel-icon-rounded",
                                CheckboxProps {
                                    checked: self.rounded,
                                    disabled: self.disabled,
                                    ..CheckboxProps::default()
                                },
                            )
                            .label(t("space:channels.create.rounded"))
                            .on_change(move |checked, _window, cx| {
                                let _ = field.update(cx, |field, cx| {
                                    field.rounded = checked;
                                    cx.notify();
                                });
                            }),
                        ),
                )
                .into_any_element(),
        )
    }
}

impl Render for ChannelIconField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().typography.colors.muted;
        let is_category = self.options.channel_type == ChannelType::Category;
        let has_image = self.cropper.read(cx).file.is_some();
        let saved_icon = self.saved_icon(cx);
        let has_saved_icon = self
            .options
            .channel_id
            .as_ref()
            .and_then(|channel_id| self.options.client_state.read(cx).channels.get(channel_id))
            .is_some_and(|channel| {
                channel.icon.is_some()
                    || channel.icon_emoji_id.is_some()
                    || channel.icon_emoji_name.is_some()
            });
        let can_remove = has_image
            || match &self.change {
                Some(change) => !matches!(change, ChannelIconChange::Remove),
                None => has_saved_icon,
            };
        let (title, hint) = if is_category {
            (
                t("space:channels.createCategory.icon"),
                t("space:channels.createCategory.iconHint"),
            )
        } else {
            (
                t("space:channels.create.icon"),
                t("space:channels.create.iconHint"),
            )
        };
        let upload = Button::new(
            "channel-icon-upload",
            t("space:roles.display.uploadIcon"),
            self.button_props(Variant::Soft, Color::Neutral),
        )
        .on_click(cx.listener(|field, _event, _window, cx| field.pick_image(cx)));
        let remove = can_remove.then(|| {
            Button::new(
                "channel-icon-remove",
                t("space:channels.removeIcon"),
                self.button_props(Variant::Plain, Color::Danger),
            )
            .on_click(cx.listener(move |field, _event, _window, cx| {
                field.select(has_saved_icon.then_some(ChannelIconChange::Remove), cx)
            }))
        });
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(2.0))
            .on_key_down(|event, _window, cx| {
                if event.keystroke.key == "enter" {
                    cx.stop_propagation();
                }
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(muted)
                            .child(hint),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(2.5))
                    .children((!has_image).then(|| self.preview(saved_icon)))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(theme_spacing(1.5))
                            .child(self.emoji_button(cx))
                            .child(upload)
                            .children(remove),
                    ),
            )
            .children(self.cropper_area(cx))
    }
}
