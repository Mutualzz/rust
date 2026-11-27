use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, PathPromptOptions, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::avatar::crop_avatar_image;
use mutualzz_client::{AvatarFile, ClientState, RestClient};
use mutualzz_i18n::{t, t_count};
use mutualzz_protocol::{Channel, User};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Checkbox, CheckboxProps, IconButton, IconButtonProps, Input,
    InputProps, InputState, InputStateEvent, PaperProps, PaperVariant, StyledTypography, Tooltip,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing,
};

use crate::components::icon_button;
use crate::components::image_cropper::{
    CropShape, GIF_CONTENT_TYPE, ImageCropperProps, ImageCropperState, image_cropper,
    rotate_button, sized_magnifier, zoom_slider,
};
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;
use crate::stores::member_search;

const MAX_RECIPIENTS: usize = 9;
const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const CARD_WIDTH_FRACTION: f32 = 0.25;
const CARD_HEIGHT_FRACTION: f32 = 0.8;
const LIST_MAX_HEIGHT_FRACTION: f32 = 0.4;
const FOOTER_ELEVATION: i8 = 3;
const FOOTER_ELEVATION_EMBOSSED: i8 = 5;
const ROW_RADIUS: f32 = 10.0;
const ROW_ELEVATION: i8 = 1;
const ROW_ELEVATION_ACTIVE: i8 = 3;
const ROW_AVATAR_SIZE: f32 = 36.0;
const ICON_SIZE: f32 = 72.0;
const ICON_RECT_RADIUS: f32 = 8.0;
const CLEAR_OFFSET: f32 = -8.0;
const MAGNIFIER_SIZE: f32 = 12.0;
const ROTATE_ICON_SIZE: f32 = 14.0;
const UPLOAD_ICON_SIZE: f32 = 16.0;
const UPLOAD_LABEL_SIZE: f32 = 10.0;
const PNG_CONTENT_TYPE: &str = "image/png";

pub enum DmChannelCreateEvent {
    Close,
    Opened(String, Option<Box<Channel>>),
}

pub struct DmChannelCreate {
    rest: RestClient,
    client_state: Entity<ClientState>,
    search: Entity<InputState>,
    group_name: Entity<InputState>,
    cropper: Entity<ImageCropperState>,
    recipients: Vec<String>,
    recipient_names: Vec<String>,
    hovered: Option<String>,
    rounded_icon: bool,
    creating: bool,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<DmChannelCreateEvent> for DmChannelCreate {}

fn add_friends_hint(count: i64) -> String {
    t_count("chat:dm.addFriendsHint", count, &[])
}

impl DmChannelCreate {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(InputState::new);
        let group_name = cx.new(InputState::new);
        let cropper = cx.new(|_cx| ImageCropperState::new());
        let search_state = client_state.clone();
        let subscriptions = [
            cx.subscribe(
                &search,
                move |_modal, input, _event: &InputStateEvent, cx| {
                    let query = input.read(cx).text().to_owned();
                    member_search::search_mutual(&search_state, &query, cx);
                    cx.notify();
                },
            ),
            cx.subscribe(
                &group_name,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.observe(&cropper, |_modal, _cropper, cx| cx.notify()),
        ];
        Self {
            rest,
            client_state,
            search,
            group_name,
            cropper,
            recipients: Vec::new(),
            recipient_names: Vec::new(),
            hovered: None,
            rounded_icon: false,
            creating: false,
            _subscriptions: subscriptions,
        }
    }

    fn toggle_recipient(&mut self, user: &User, cx: &mut Context<Self>) {
        if self.recipients.contains(&user.id) {
            self.recipients.retain(|recipient| recipient != &user.id);
            let name = user.display_name();
            self.recipient_names.retain(|recipient| recipient != name);
        } else {
            self.recipients.push(user.id.clone());
            self.recipient_names.push(user.display_name().to_owned());
        }
        let placeholder = SharedString::from(self.recipient_names.join(", "));
        self.group_name
            .update(cx, |input, cx| input.set_placeholder(Some(placeholder), cx));
        cx.notify();
    }

    fn clear_icon(&mut self, cx: &mut Context<Self>) {
        self.cropper.update(cx, |cropper, cx| cropper.reset(cx));
        self.rounded_icon = false;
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
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        if self.creating || self.recipients.is_empty() || self.recipients.len() > MAX_RECIPIENTS {
            return;
        }
        let rest = self.rest.clone();
        if let [recipient_id] = self.recipients.as_slice() {
            let existing = self
                .client_state
                .read(cx)
                .direct_message_channel_with(recipient_id)
                .map(|channel| channel.id.clone());
            if let Some(channel_id) = existing {
                cx.emit(DmChannelCreateEvent::Opened(channel_id, None));
                return;
            }
            let recipient_id = recipient_id.clone();
            self.creating = true;
            cx.notify();
            let request =
                Tokio::spawn_result(
                    cx,
                    async move { rest.open_direct_message(&recipient_id).await },
                );
            self.finish(request, cx);
            return;
        }
        let cropper = self.cropper.read(cx);
        let area = cropper.cropped_area(ICON_SIZE);
        let rotation = cropper.rotation;
        let file = cropper
            .file
            .as_ref()
            .map(|file| (file.bytes.clone(), file.filename.clone(), file.content_type));
        let recipient_ids = self.recipients.clone();
        let name =
            Some(self.group_name.read(cx).text().trim().to_owned()).filter(|name| !name.is_empty());
        let rounded = self.rounded_icon;
        self.creating = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            let icon = match file {
                Some((bytes, filename, content_type)) => Some(match area {
                    Some(area) if content_type != GIF_CONTENT_TYPE => AvatarFile {
                        bytes: crop_avatar_image(&bytes, &area, rotation)?,
                        filename,
                        content_type: PNG_CONTENT_TYPE.to_owned(),
                    },
                    _ => AvatarFile {
                        bytes: bytes.as_ref().clone(),
                        filename,
                        content_type: content_type.to_owned(),
                    },
                }),
                None => None,
            };
            rest.open_group_direct_message(&recipient_ids, name, icon, rounded)
                .await
        });
        self.finish(request, cx);
    }

    fn finish(&mut self, request: gpui::Task<anyhow::Result<Channel>>, cx: &mut Context<Self>) {
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.creating = false;
                if let Ok(channel) = result {
                    cx.emit(DmChannelCreateEvent::Opened(
                        channel.id.clone(),
                        Some(Box::new(channel)),
                    ));
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn suggestion_row(&self, user: User, cx: &mut Context<Self>) -> AnyElement {
        let secondary = cx.theme().typography.colors.secondary;
        let selected = self.recipients.contains(&user.id);
        let active = selected || self.hovered.as_deref() == Some(user.id.as_str());
        let hover_id = user.id.clone();
        let avatar = user_avatar(Some(&user), &self.rest, ROW_AVATAR_SIZE, false, cx);
        paper(
            PaperProps {
                variant: PaperVariant::Elevation,
                elevation: if active {
                    ROW_ELEVATION_ACTIVE
                } else {
                    ROW_ELEVATION
                },
                ..paper::default_props()
            },
            cx,
        )
        .id(SharedString::from(format!("dm-create-user-{}", user.id)))
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .shadow_none()
        .flex_row()
        .justify_between()
        .items_center()
        .p(theme_spacing(2.5))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .on_hover(cx.listener(move |modal, hovered: &bool, _window, cx| {
            if *hovered {
                modal.hovered = Some(hover_id.clone());
            } else if modal.hovered.as_deref() == Some(hover_id.as_str()) {
                modal.hovered = None;
            }
            cx.notify();
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.5))
                .child(avatar)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.25))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(FontWeight::MEDIUM)
                                .child(user.display_name().to_owned()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(secondary)
                                .child(format!("@{}", user.username)),
                        ),
                ),
        )
        .child(Checkbox::new(
            SharedString::from(format!("dm-create-check-{}", user.id)),
            CheckboxProps {
                checked: selected,
                size: SizeValue::Size(Size::Lg),
                ..CheckboxProps::default()
            },
        ))
        .on_click(cx.listener(move |modal, _event, _window, cx| modal.toggle_recipient(&user, cx)))
        .into_any_element()
    }

    fn group_info(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let disabled = self.creating;
        let cropper_props = ImageCropperProps {
            id: "dm-create-cropper".into(),
            size: ICON_SIZE,
            shape: if self.rounded_icon {
                CropShape::Round
            } else {
                CropShape::Rect
            },
            disabled,
            zoom_label: true,
            container_radius: Some(if self.rounded_icon {
                ICON_SIZE / 2.0
            } else {
                ICON_RECT_RADIUS
            }),
            slider_size: Size::Sm,
            rotate_icon_size: Some(ROTATE_ICON_SIZE),
        };
        let icon = match image_cropper(&self.cropper, &cropper_props, cx) {
            Some(cropper) => div()
                .flex()
                .flex_col()
                .gap(theme_spacing(1.25))
                .child(
                    div().relative().size(px(ICON_SIZE)).child(cropper).child(
                        div()
                            .absolute()
                            .top(px(CLEAR_OFFSET))
                            .right(px(CLEAR_OFFSET))
                            .child(
                                Tooltip::new(
                                    "dm-create-clear-icon-tooltip",
                                    crate::components::tooltip::props(t(
                                        "chat:groupDm.manage.removeIcon",
                                    )),
                                )
                                .child(
                                    IconButton::new(
                                        "dm-create-clear-icon",
                                        Icon::new(IconName::X),
                                        IconButtonProps {
                                            variant: Variant::Soft,
                                            color: Color::Danger.into(),
                                            text_color: None,
                                            size: SizeValue::Size(Size::Sm),
                                            disabled,
                                            ..icon_button::default_props(cx)
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |modal, _event, _window, cx| modal.clear_icon(cx),
                                    )),
                                ),
                            ),
                    ),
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
                                "dm-create-rotate-tooltip",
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
                                "dm-create-round",
                                CheckboxProps {
                                    checked: self.rounded_icon,
                                    disabled,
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
                .into_any_element(),
            None => div()
                .id("dm-create-upload")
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
                        .typography(TypographyLevel::BodyMd)
                        .text_size(px(UPLOAD_LABEL_SIZE))
                        .font_weight(FontWeight::BOLD)
                        .child(t("chat:groupDm.manage.icon")),
                )
                .into_any_element(),
        };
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
                        "dm-create-group-name",
                        &self.group_name,
                        InputProps {
                            full_width: true,
                            disabled,
                            ..InputProps::default()
                        },
                    )),
            )
            .into_any_element()
    }
}

impl Render for DmChannelCreate {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let search = self.search.read(cx).text().to_owned();
        let filter = (!search.trim().is_empty()).then_some(search);
        let suggestions: Vec<User> = self
            .client_state
            .read(cx)
            .suggested_group_dm_recipients()
            .into_iter()
            .filter(|user| {
                filter.as_deref().is_none_or(|search| {
                    user.display_name().contains(search) || user.username.contains(search)
                })
            })
            .cloned()
            .collect();
        let rows: Vec<AnyElement> = suggestions
            .into_iter()
            .map(|user| self.suggestion_row(user, cx))
            .collect();
        let recipient_count = self.recipients.len();
        let creating = self.creating;
        let group_info = (recipient_count > 1).then(|| self.group_info(cx));
        paper(
            PaperProps {
                elevation: paper::embossed(CARD_ELEVATION_EMBOSSED, CARD_ELEVATION),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .justify_between()
        .gap(theme_spacing(2.5))
        .w(viewport.width * CARD_WIDTH_FRACTION)
        .h(viewport.height * CARD_HEIGHT_FRACTION)
        .rounded(px(CARD_RADIUS))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .p(theme_spacing(5.0))
                .gap(theme_spacing(2.5))
                .min_h_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(2.5))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyLg)
                                .font_weight(FontWeight::BOLD)
                                .child(t("chat:dm.createTitle")),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .child(add_friends_hint(
                                    MAX_RECIPIENTS as i64 - recipient_count as i64,
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(2.5))
                        .min_h_0()
                        .child(Input::new(
                            "dm-create-search",
                            &self.search,
                            InputProps {
                                full_width: true,
                                ..InputProps::default()
                            },
                        ))
                        .child(
                            div()
                                .id("dm-create-suggestions")
                                .flex()
                                .flex_col()
                                .gap(theme_spacing(1.25))
                                .max_h(viewport.height * LIST_MAX_HEIGHT_FRACTION)
                                .overflow_y_scroll()
                                .children(rows),
                        ),
                ),
        )
        .child(
            paper(
                PaperProps {
                    elevation: paper::embossed(FOOTER_ELEVATION_EMBOSSED, FOOTER_ELEVATION),
                    ..paper::default_props()
                },
                cx,
            )
            .border_b_0()
            .border_l_0()
            .border_r_0()
            .flex_col()
            .flex_none()
            .p(theme_spacing(5.0))
            .gap(theme_spacing(2.5))
            .children(group_info)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(theme_spacing(2.5))
                    .child(
                        Button::new(
                            "dm-create-cancel",
                            t("common:cancel"),
                            ButtonProps {
                                size: SizeValue::Size(Size::Lg),
                                expand: true,
                                color: Color::Neutral.into(),
                                disabled: creating,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(
                            |modal, _event, _window, cx| {
                                modal.clear_icon(cx);
                                cx.emit(DmChannelCreateEvent::Close);
                            },
                        )),
                    )
                    .child(
                        Button::new(
                            "dm-create-submit",
                            if recipient_count > 1 {
                                t("chat:dm.createGroupMessage")
                            } else {
                                t("chat:dm.createMessage")
                            },
                            ButtonProps {
                                size: SizeValue::Size(Size::Lg),
                                expand: true,
                                color: Color::Primary.into(),
                                disabled: recipient_count == 0
                                    || creating
                                    || recipient_count > MAX_RECIPIENTS,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(|modal, _event, _window, cx| modal.create(cx))),
                    ),
            ),
        )
    }
}
