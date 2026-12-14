use gpui::{
    AnyElement, Context, Entity, EventEmitter, Focusable, FontWeight, PathPromptOptions,
    Subscription, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::crop_avatar_image;
use mutualzz_client::{AvatarFile, CreateChannelRequest, RestClient, rest_error};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, DividerOrientation, DividerProps,
    Input, InputProps, InputState, InputStateEvent, PaperProps, Radio, RadioProps,
    StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing, with_alpha,
};

use crate::components::channel::channel_name::{
    ChannelTextAddons, ChannelTextAddonsOptions, channel_name_input,
};
use crate::components::image_cropper::{
    CropShape, GIF_CONTENT_TYPE, ImageCropperProps, ImageCropperState, image_cropper, magnifier,
    rotate_button, zoom_slider,
};
use crate::components::paper::{self, paper};

const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const CARD_WIDTH: f32 = 520.0;
const CARD_MAX_WIDTH_FRACTION: f32 = 0.9;
const CARD_MAX_HEIGHT_FRACTION: f32 = 0.85;
const CROPPER_SIZE: f32 = 200.0;
const CROPPER_RADIUS: f32 = 8.0;
const CREATING_BLUR: f32 = 4.0;
const NAME_ICON_SIZE: f32 = 18.0;
const TYPE_CARD_RADIUS: f32 = 10.0;
const TYPE_CARD_ICON_SIZE: f32 = 20.0;
const TYPE_CARD_BORDER_ALPHA: u8 = 24;
const TYPE_CARD_SELECTED_ALPHA: u8 = 14;
const TYPE_CARD_SELECTED_HOVER_ALPHA: u8 = 20;
const TYPE_CARD_HOVER_ALPHA: u8 = 10;
const TYPE_CARD_TRANSITION: std::time::Duration = std::time::Duration::from_millis(120);
const PNG_CONTENT_TYPE: &str = "image/png";
const CHANNEL_TYPE_TEXT: u8 = 0;
const CHANNEL_TYPE_VOICE: u8 = 1;
const CHANNEL_TYPE_FORUM: u8 = 7;

pub enum ChannelCreateEvent {
    Close,
    Created {
        space_id: String,
        channel_id: String,
        navigable: bool,
    },
}

pub struct ChannelCreateModal {
    rest: RestClient,
    space_id: String,
    parent_id: Option<String>,
    parent_name: Option<String>,
    name: Entity<InputState>,
    name_addons: ChannelTextAddons,
    channel_type: u8,
    rounded: bool,
    cropper: Entity<ImageCropperState>,
    name_error: Option<String>,
    type_error: Option<String>,
    creating: bool,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<ChannelCreateEvent> for ChannelCreateModal {}

impl ChannelCreateModal {
    pub fn new(
        rest: RestClient,
        space_id: String,
        parent_id: Option<String>,
        parent_name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = channel_name_input(&rest, t("space:channels.create.namePlaceholder"), cx);
        window.focus(&name.focus_handle(cx), cx);
        let cropper = cx.new(|_cx| ImageCropperState::new());
        let subscriptions = [
            cx.subscribe(&name, |modal, _input, _event: &InputStateEvent, cx| {
                modal.name_error = None;
                modal.type_error = None;
                cx.notify();
            }),
            cx.observe(&cropper, |_modal, _cropper, cx| cx.notify()),
        ];
        let name_addons = ChannelTextAddons::new(
            ChannelTextAddonsOptions {
                id: "channel-create-name",
                input: &name,
                rest: &rest,
                space_id: Some(space_id.clone()),
                channel_id: None,
                mentions: false,
                timestamp_picker: false,
                label_formatting: true,
                style_formatting: true,
            },
            cx,
        );
        Self {
            rest,
            space_id,
            parent_id,
            parent_name,
            name,
            name_addons,
            channel_type: CHANNEL_TYPE_TEXT,
            rounded: false,
            cropper,
            name_error: None,
            type_error: None,
            creating: false,
            _subscriptions: subscriptions,
        }
    }

    fn clear_icon(&mut self, cx: &mut Context<Self>) {
        self.cropper.update(cx, |cropper, cx| cropper.reset(cx));
        self.rounded = false;
        cx.notify();
    }

    fn pick_icon(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        let cropper = self.cropper.clone();
        cx.spawn(async move |_modal, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            cx.update(|cx| cropper.update(cx, |cropper, cx| cropper.load(path, cx)));
        })
        .detach();
        self.name_error = None;
        self.type_error = None;
        cx.notify();
    }

    fn create(&mut self, size: f32, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().to_owned();
        if name.trim().is_empty() {
            self.name_error = Some(t("space:channels.nameEmpty").to_owned());
            cx.notify();
            return;
        }
        if self.creating {
            return;
        }
        let cropper = self.cropper.read(cx);
        let area = cropper.cropped_area(size);
        let rotation = cropper.rotation;
        let file = cropper
            .file
            .as_ref()
            .map(|file| (file.bytes.clone(), file.filename.clone(), file.content_type));
        let request = CreateChannelRequest {
            space_id: self.space_id.clone(),
            name,
            channel_type: self.channel_type,
            parent_id: self.parent_id.clone(),
            icon: None,
            crop: None,
            rounded: self.rounded,
        };
        self.creating = true;
        cx.notify();
        let rest = self.rest.clone();
        let task = Tokio::spawn_result(cx, async move {
            let mut request = request;
            if let Some((bytes, filename, content_type)) = file {
                let is_gif = content_type == GIF_CONTENT_TYPE;
                request.icon = Some(match area {
                    Some(area) if !is_gif => AvatarFile {
                        bytes: crop_avatar_image(&bytes, &area, rotation)?,
                        filename,
                        content_type: PNG_CONTENT_TYPE.to_owned(),
                    },
                    _ => AvatarFile {
                        bytes: bytes.as_ref().clone(),
                        filename,
                        content_type: content_type.to_owned(),
                    },
                });
                if is_gif {
                    request.crop = area;
                }
            }
            rest.create_channel(request).await
        });
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.creating = false;
                match result {
                    Ok(channel) => {
                        if let Some(space_id) = channel.space_id.clone() {
                            cx.emit(ChannelCreateEvent::Created {
                                space_id,
                                navigable: matches!(
                                    channel.channel_type,
                                    ChannelType::Text | ChannelType::Forum
                                ),
                                channel_id: channel.id,
                            });
                        }
                    }
                    Err(error) => {
                        for field_error in rest_error(&error)
                            .map(|rest_error| rest_error.errors.clone())
                            .unwrap_or_default()
                        {
                            match field_error.path.as_str() {
                                "name" => modal.name_error = Some(field_error.message),
                                "type" => modal.type_error = Some(field_error.message),
                                _ => {}
                            }
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn type_card(
        &self,
        channel_type: u8,
        icon: Icon,
        label: String,
        description: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let selected = self.channel_type == channel_type;
        let disabled = self.creating;
        let border_color = if selected {
            theme.colors.primary
        } else {
            with_alpha(theme.colors.neutral, TYPE_CARD_BORDER_ALPHA)
        };
        let background =
            selected.then(|| with_alpha(theme.colors.primary, TYPE_CARD_SELECTED_ALPHA));
        let hover_background = if selected {
            with_alpha(theme.colors.primary, TYPE_CARD_SELECTED_HOVER_ALPHA)
        } else {
            with_alpha(theme.colors.neutral, TYPE_CARD_HOVER_ALPHA)
        };
        div()
            .id(("channel-create-type", channel_type as usize))
            .role(gpui::accesskit::Role::RadioButton)
            .aria_label(label.clone())
            .aria_toggled(if selected {
                gpui::accesskit::Toggled::True
            } else {
                gpui::accesskit::Toggled::False
            })
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.5))
            .w_full()
            .p(theme_spacing(2.5))
            .rounded(px(TYPE_CARD_RADIUS))
            .border_1()
            .border_color(border_color)
            .when_some(background, |card, background| card.bg(background))
            .text_color(theme.typography.colors.primary)
            .transition_properties(
                &[
                    gpui::TransitionProperty::Background,
                    gpui::TransitionProperty::BorderColor,
                ],
                TYPE_CARD_TRANSITION,
                gpui::css_ease,
            )
            .when(disabled, |card| card.cursor_not_allowed().opacity(0.6))
            .when(!disabled, |card| {
                card.cursor_pointer()
                    .hover(move |style| style.bg(hover_background))
                    .on_click(cx.listener(move |modal, _event, _window, cx| {
                        modal.channel_type = channel_type;
                        cx.notify();
                    }))
            })
            .child(icon.size(px(TYPE_CARD_ICON_SIZE)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(theme_spacing(0.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(theme.typography.colors.muted)
                            .child(description),
                    ),
            )
            .child(Radio::new(
                ("channel-create-type-radio", channel_type as usize),
                RadioProps {
                    variant: Variant::Outlined,
                    color: ColorValue::Theme(if selected {
                        Color::Primary
                    } else {
                        Color::Neutral
                    }),
                    checked: selected,
                    ..RadioProps::default()
                },
            ))
            .into_any_element()
    }
}

fn section_label(text: String) -> gpui::Div {
    div()
        .typography(TypographyLevel::BodySm)
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

fn field_error(error: Option<String>, danger: gpui::Hsla) -> Option<gpui::Div> {
    error.map(|error| {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(danger)
            .child(error)
    })
}

impl Render for ChannelCreateModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let viewport = window.viewport_size();
        let creating = self.creating;
        let danger = theme.colors.danger;
        let muted = theme.typography.colors.muted;
        let cropper_props = ImageCropperProps {
            id: "channel-create-cropper".into(),
            size: CROPPER_SIZE,
            shape: if self.rounded {
                CropShape::Round
            } else {
                CropShape::Rect
            },
            disabled: creating,
            zoom_label: true,
            container_radius: Some(CROPPER_RADIUS),
            slider_size: Size::Md,
            rotate_icon_size: None,
        };
        let has_file = self.cropper.read(cx).file.is_some();
        let cropper_area = image_cropper(&self.cropper, &cropper_props, cx).map(|cropper| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(
                    div()
                        .when(creating, |cropper| cropper.filter_blur(px(CREATING_BLUR)))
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
                                    &cropper_props,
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
                                "channel-create-rotate-tooltip",
                                crate::components::tooltip::props(t(
                                    "space:channels.create.rotate",
                                )),
                            )
                            .child(rotate_button(
                                &self.cropper,
                                &cropper_props,
                                cx,
                            )),
                        )
                        .child(
                            Checkbox::new(
                                "channel-create-rounded",
                                CheckboxProps {
                                    checked: self.rounded,
                                    disabled: creating,
                                    ..CheckboxProps::default()
                                },
                            )
                            .label(t("space:channels.create.rounded"))
                            .on_change({
                                let modal = cx.weak_entity();
                                move |checked, _window, cx| {
                                    let _ = modal.update(cx, |modal, cx| {
                                        modal.rounded = checked;
                                        cx.notify();
                                    });
                                }
                            }),
                        ),
                )
        });
        let icon_button = if has_file {
            Button::new(
                "channel-create-remove-icon",
                t("space:channels.removeIcon"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Danger.into(),
                    variant: Variant::Soft,
                    disabled: creating,
                    ..ButtonProps::default()
                },
            )
            .on_click(cx.listener(|modal, _event, _window, cx| modal.clear_icon(cx)))
        } else {
            Button::new(
                "channel-create-upload",
                t("space:channels.create.upload"),
                ButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    color: Color::Neutral.into(),
                    variant: Variant::Soft,
                    disabled: creating,
                    ..ButtonProps::default()
                },
            )
            .start_decorator(Icon::new(IconName::UploadSimple).weight(Weight::Bold))
            .on_click(cx.listener(|modal, _event, _window, cx| modal.pick_icon(cx)))
        };
        let type_cards = vec![
            self.type_card(
                CHANNEL_TYPE_TEXT,
                Icon::new(IconName::Hash).weight(Weight::Bold),
                t("space:channels.create.text").to_owned(),
                t("space:channels.create.textDescription").to_owned(),
                cx,
            ),
            self.type_card(
                CHANNEL_TYPE_VOICE,
                Icon::new(IconName::SpeakerSimpleHigh).weight(Weight::Fill),
                t("space:channels.create.voice").to_owned(),
                t("space:channels.create.voiceDescription").to_owned(),
                cx,
            ),
            self.type_card(
                CHANNEL_TYPE_FORUM,
                Icon::new(IconName::ChatsTeardrop).weight(Weight::Fill),
                t("space:channels.create.forum").to_owned(),
                t("space:channels.create.forumDescription").to_owned(),
                cx,
            ),
        ];
        let name_icon = crate::components::channel::channel_icon::channel_icon(ChannelType::from(
            self.channel_type,
        ))
        .map(|icon| icon.size(px(NAME_ICON_SIZE)));
        let name_input = {
            let input = Input::new(
                "channel-create-name",
                &self.name,
                InputProps {
                    color: ColorValue::Theme(Color::Neutral),
                    full_width: true,
                    ..InputProps::default()
                },
            );
            match self.name_addons.picker_element() {
                Some(picker) => input.end_decorator(picker),
                None => input,
            }
        };
        let empty = self.name.read(cx).text().trim().is_empty();
        paper(
            PaperProps {
                elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .id("channel-create-modal")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .flex_col()
        .gap(theme_spacing(3.0))
        .p(theme_spacing(5.0))
        .rounded(px(CARD_RADIUS))
        .w(px(CARD_WIDTH))
        .max_w(viewport.width * CARD_MAX_WIDTH_FRACTION)
        .max_h(viewport.height * CARD_MAX_HEIGHT_FRACTION)
        .overflow_y_scroll()
        .on_key_down(
            cx.listener(move |modal, event: &gpui::KeyDownEvent, _window, cx| {
                if event.keystroke.key == "enter" {
                    modal.create(CROPPER_SIZE, cx);
                }
            }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::H5)
                        .font_weight(FontWeight::BOLD)
                        .child(t("space:channels.create.title")),
                )
                .children(self.parent_name.clone().map(|parent_name| {
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(t_args(
                            "space:channels.create.inCategory",
                            &[("name", &parent_name)],
                        ))
                })),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(section_label(t("space:channels.create.type").to_owned()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .children(type_cards),
                )
                .children(field_error(self.type_error.clone(), danger)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(section_label(t("space:channels.create.name").to_owned()))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.5))
                        .children(name_icon.map(|icon| div().flex().opacity(0.7).child(icon)))
                        .child(div().flex_1().min_w_0().child(name_input)),
                )
                .children(field_error(self.name_error.clone(), danger)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap(theme_spacing(0.5))
                                .child(section_label(t("space:channels.create.icon").to_owned()))
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(t("space:channels.create.iconHint")),
                                ),
                        )
                        .child(icon_button),
                )
                .children(cropper_area),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "channel-create-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            expand: true,
                            disabled: creating,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(
                        cx.listener(|_modal, _event, _window, cx| {
                            cx.emit(ChannelCreateEvent::Close)
                        }),
                    ),
                )
                .child(
                    Button::new(
                        "channel-create-submit",
                        t("space:channels.create.submit"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            expand: true,
                            loading: creating,
                            disabled: empty,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(
                        cx.listener(move |modal, _event, _window, cx| {
                            modal.create(CROPPER_SIZE, cx)
                        }),
                    ),
                ),
        )
        .children(self.name_addons.overlays())
    }
}
