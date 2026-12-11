use gpui::{
    AnyElement, Context, Entity, EventEmitter, Focusable, FontWeight, PathPromptOptions,
    Subscription, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::crop_avatar_image;
use mutualzz_client::{AvatarFile, CreateChannelRequest, RestClient, rest_error};
use mutualzz_i18n::t;
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, DividerOrientation, DividerProps,
    Input, InputProps, InputState, InputStateEvent, PaperProps, PaperVariant, Radio, RadioProps,
    StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Breakpoint, Color, ColorValue, OverlaySurfaceRole, Responsive, SurfaceRole, TypographyLevel,
    Variant, breakpoint_for_width, theme_spacing,
};

use crate::components::channel::channel_name::{
    ChannelTextAddons, ChannelTextAddonsOptions, channel_name_input,
};
use crate::components::image_cropper::{
    CropShape, GIF_CONTENT_TYPE, ImageCropperProps, ImageCropperState, image_cropper, magnifier,
    rotate_button, zoom_slider,
};
use crate::components::paper::{self, paper};

const CARD_RADIUS: f32 = 8.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const CARD_MAX_WIDTH: f32 = 600.0;
const CARD_MIN_HEIGHT: f32 = 400.0;
const UPLOAD_SIZE: f32 = 72.0;
const UPLOAD_ICON_SIZE: f32 = 16.0;
const UPLOAD_LABEL_SIZE: f32 = 10.0;
const TYPE_PANEL_RADIUS: f32 = 6.0;
const TYPE_OPTION_RADIUS: f32 = 6.0;
const PNG_CONTENT_TYPE: &str = "image/png";
const CHANNEL_TYPE_TEXT: u8 = 0;
const CHANNEL_TYPE_VOICE: u8 = 1;
const MIN_WIDTH: Responsive<f32> = Responsive {
    xs: 0.0,
    sm: Some(150.0),
    md: Some(200.0),
    lg: Some(500.0),
    xl: None,
};
const CROPPER_SIZE: Responsive<f32> = Responsive {
    xs: 180.0,
    sm: Some(220.0),
    md: Some(256.0),
    lg: None,
    xl: None,
};
const CONTROLS_MARGIN_TOP: Responsive<f32> = Responsive {
    xs: 1.0,
    sm: Some(2.0),
    md: Some(2.5),
    lg: None,
    xl: None,
};

pub enum ChannelCreateEvent {
    Close,
    Created {
        space_id: String,
        channel_id: String,
        is_text: bool,
    },
}

pub struct ChannelCreateModal {
    rest: RestClient,
    space_id: String,
    parent_id: Option<String>,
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = channel_name_input(&rest, "new-channel", cx);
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

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cropper.update(cx, |cropper, cx| cropper.reset(cx));
        self.name
            .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        self.name_error = None;
        self.type_error = None;
        self.channel_type = CHANNEL_TYPE_TEXT;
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
                                is_text: channel.channel_type == ChannelType::Text,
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

    fn type_option(
        &self,
        value: u8,
        icon: Icon,
        label: &str,
        description: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let secondary = cx.theme().typography.colors.secondary;
        let checked = self.channel_type == value;
        let styles = mutualzz_ui::resolve_button_container_styles(
            cx.theme(),
            Color::Neutral.into(),
            None,
            Variant::Plain,
            false,
            checked,
        );
        let hover = styles.hover_background;
        div()
            .id(("channel-type", value as usize))
            .flex()
            .flex_row()
            .w_full()
            .py(theme_spacing(1.0))
            .px(theme_spacing(1.5))
            .rounded(px(TYPE_OPTION_RADIUS))
            .cursor_pointer()
            .text_color(styles.text_color)
            .when_some(styles.background, |option, background| {
                option.bg(background)
            })
            .when_some(hover, |option, hover| {
                option.hover(move |style| style.bg(hover))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(2.0))
                    .child(Radio::new(
                        ("channel-type-radio", value as usize),
                        RadioProps {
                            variant: Variant::Outlined,
                            color: ColorValue::Theme(Color::Neutral),
                            checked,
                            ..RadioProps::default()
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme_spacing(2.0))
                            .child(icon)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(1.0))
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyMd)
                                            .child(label.to_owned()),
                                    )
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(secondary)
                                            .child(description.to_owned()),
                                    ),
                            ),
                    ),
            )
            .on_click(cx.listener(move |modal, _event, _window, cx| {
                modal.channel_type = value;
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Render for ChannelCreateModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let viewport_width = f32::from(window.viewport_size().width);
        let breakpoint = breakpoint_for_width(viewport_width);
        let size = CROPPER_SIZE.resolve(breakpoint);
        let min_width = if breakpoint == Breakpoint::Xs {
            viewport_width * 0.9
        } else {
            MIN_WIDTH.resolve(breakpoint)
        };
        let creating = self.creating;
        let cropper_props = ImageCropperProps {
            id: "channel-create-cropper".into(),
            size,
            shape: if self.rounded {
                CropShape::Round
            } else {
                CropShape::Rect
            },
            disabled: creating,
            zoom_label: true,
            container_radius: None,
            slider_size: mutualzz_ui_core::Size::Md,
            rotate_icon_size: None,
        };
        let has_file = self.cropper.read(cx).file.is_some();
        let icon_area =
            match image_cropper(&self.cropper, &cropper_props, cx) {
                Some(cropper) => div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .w_full()
                    .child(cropper)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .w_full()
                            .gap(theme_spacing(2.5))
                            .mt(theme_spacing(CONTROLS_MARGIN_TOP.resolve(breakpoint)))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .flex_1()
                                    .gap(theme_spacing(3.75))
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
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(theme_spacing(5.0))
                                    .child(
                                        Tooltip::new(
                                            "channel-create-rotate-tooltip",
                                            crate::components::tooltip::props(t(
                                                "space:channels.create.rotate",
                                            )),
                                        )
                                        .child(rotate_button(&self.cropper, &cropper_props, cx)),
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
                            ),
                    )
                    .into_any_element(),
                None => div()
                    .id("channel-create-upload")
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(theme_spacing(1.25))
                    .size(px(UPLOAD_SIZE))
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
                            .child(t("space:channels.create.upload")),
                    )
                    .into_any_element(),
            };
        let type_icon = |value: u8| {
            crate::components::channel::channel_icon::channel_icon(ChannelType::from(value))
                .map(|icon| icon.color(theme.typography.colors.muted))
        };
        let empty = self.name.read(cx).text().is_empty();
        let danger = theme.colors.danger;
        let text_option = self.type_option(
            CHANNEL_TYPE_TEXT,
            Icon::new(IconName::Hash),
            &t("space:channels.create.text"),
            &t("space:channels.create.textDescription"),
            cx,
        );
        let voice_option = self.type_option(
            CHANNEL_TYPE_VOICE,
            Icon::new(IconName::SpeakerSimpleHigh).weight(Weight::Fill),
            &t("space:channels.create.voice"),
            &t("space:channels.create.voiceDescription"),
            cx,
        );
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
        .justify_between()
        .w_full()
        .min_w(px(min_width))
        .max_w(px(CARD_MAX_WIDTH))
        .min_h(px(CARD_MIN_HEIGHT))
        .rounded(px(CARD_RADIUS))
        .px(theme_spacing(5.0))
        .on_key_down(
            cx.listener(move |modal, event: &gpui::KeyDownEvent, _window, cx| {
                if event.keystroke.key == "enter" {
                    modal.create(size, cx);
                }
            }),
        )
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .w_full()
                .items_center()
                .justify_center()
                .mt(theme_spacing(2.5))
                .child(icon_area),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .my_auto()
                .gap(theme_spacing(3.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .child(t("space:channels.create.name")),
                        )
                        .child({
                            let input = Input::new(
                                "channel-create-name",
                                &self.name,
                                InputProps {
                                    color: ColorValue::Theme(Color::Neutral),
                                    full_width: true,
                                    ..InputProps::default()
                                },
                            );
                            let input = match self.name_addons.picker_element() {
                                Some(picker) => input.end_decorator(picker),
                                None => input,
                            };
                            match type_icon(self.channel_type) {
                                Some(icon) => input.start_decorator(icon),
                                None => input,
                            }
                        })
                        .children(self.name_error.clone().map(|error| {
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .text_color(danger)
                                .child(error)
                        })),
                )
                .child(
                    paper(
                        PaperProps {
                            variant: PaperVariant::Outlined,
                            color: ColorValue::Theme(Color::Neutral),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .flex_col()
                    .p(theme_spacing(2.0))
                    .rounded(px(TYPE_PANEL_RADIUS))
                    .child(
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .ml(theme_spacing(0.5))
                            .mb(theme_spacing(1.0))
                            .child(t("space:channels.create.type")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme_spacing(5.0))
                            .child(text_option)
                            .child(voice_option),
                    )
                    .children(self.type_error.clone().map(|error| {
                        div()
                            .typography(TypographyLevel::BodyMd)
                            .text_color(danger)
                            .mt(theme_spacing(2.5))
                            .child(error)
                    })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .mx_auto()
                .mb(theme_spacing(5.0))
                .mt(theme_spacing(2.5))
                .gap(theme_spacing(1.25))
                .child(
                    Button::new(
                        "channel-create-cancel",
                        t("common:cancel"),
                        ButtonProps {
                            color: Color::Neutral.into(),
                            variant: Variant::Soft,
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
                .when(has_file, |row| {
                    row.child(
                        Button::new(
                            "channel-create-clear",
                            t("space:channels.create.clear"),
                            ButtonProps {
                                color: Color::Danger.into(),
                                variant: Variant::Soft,
                                expand: true,
                                disabled: creating,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(|modal, _event, window, cx| modal.clear(window, cx))),
                    )
                })
                .child(
                    Button::new(
                        "channel-create-submit",
                        t("space:channels.create.submit"),
                        ButtonProps {
                            expand: true,
                            disabled: creating || empty,
                            ..ButtonProps::default()
                        },
                    )
                    .on_click(
                        cx.listener(move |modal, _event, _window, cx| modal.create(size, cx)),
                    ),
                ),
        )
        .children(self.name_addons.overlays())
    }
}
