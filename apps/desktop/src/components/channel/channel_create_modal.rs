use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable, FontWeight, Subscription, Window,
    div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::permissions::{PERMISSION_MANAGE_ROLES, has_permission};
use mutualzz_client::{ClientState, CreateChannelRequest, RestClient, rest_error};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, PaperProps,
    StyledTypography,
};
use mutualzz_ui_core::{
    Color, ColorValue, OverlaySurfaceRole, SurfaceRole, TypographyLevel, theme_spacing,
};

use crate::components::channel::channel_icon_field::{
    ChannelIconField, ChannelIconFieldOptions, PendingChannelIcon, channel_icon_error,
};
use crate::components::channel::channel_name::{
    ChannelTextAddons, ChannelTextAddonsOptions, channel_name_input,
};
use crate::components::paper::{self, paper};
use crate::components::radio_card::{RadioCardProps, radio_card};
use crate::components::user_settings::settings_field::{ToggleRowProps, settings_toggle_row_with};

const CARD_RADIUS: f32 = 12.0;
const CARD_ELEVATION: i8 = 1;
const CARD_ELEVATION_EMBOSSED: i8 = 5;
const CARD_WIDTH: f32 = 520.0;
const CARD_MAX_WIDTH_FRACTION: f32 = 0.9;
const CARD_MAX_HEIGHT_FRACTION: f32 = 0.85;
const NAME_ICON_SIZE: f32 = 18.0;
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
    client_state: Entity<ClientState>,
    space_id: String,
    parent_id: Option<String>,
    parent_name: Option<String>,
    is_private: bool,
    name: Entity<InputState>,
    name_addons: ChannelTextAddons,
    channel_type: u8,
    icon_field: Entity<ChannelIconField>,
    name_error: Option<String>,
    type_error: Option<String>,
    icon_error: Option<String>,
    creating: bool,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<ChannelCreateEvent> for ChannelCreateModal {}

impl ChannelCreateModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        parent_id: Option<String>,
        parent_name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = channel_name_input(&rest, t("space:channels.create.namePlaceholder"), cx);
        window.focus(&name.focus_handle(cx), cx);
        let icon_field = cx.new(|cx| {
            ChannelIconField::new(
                ChannelIconFieldOptions {
                    rest: rest.clone(),
                    client_state: client_state.clone(),
                    space_id: space_id.clone(),
                    channel_id: None,
                    channel_type: ChannelType::from(CHANNEL_TYPE_TEXT),
                },
                cx,
            )
        });
        let subscriptions = [
            cx.subscribe(&name, |modal, _input, _event: &InputStateEvent, cx| {
                modal.name_error = None;
                modal.type_error = None;
                cx.notify();
            }),
            cx.observe(&icon_field, |modal, _field, cx| {
                modal.icon_error = None;
                cx.notify();
            }),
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
            client_state,
            space_id,
            parent_id,
            parent_name,
            is_private: false,
            name,
            name_addons,
            channel_type: CHANNEL_TYPE_TEXT,
            icon_field,
            name_error: None,
            type_error: None,
            icon_error: None,
            creating: false,
            _subscriptions: subscriptions,
        }
    }

    fn is_in_private_category(&self, cx: &App) -> bool {
        self.parent_id
            .as_ref()
            .is_some_and(|parent_id| self.client_state.read(cx).is_channel_private(parent_id))
    }

    fn can_make_private(&self, cx: &App) -> bool {
        let state = self.client_state.read(cx);
        match &self.parent_id {
            Some(parent_id) => state.has_channel_permission(parent_id, PERMISSION_MANAGE_ROLES),
            None => has_permission(
                state.own_space_permissions(&self.space_id),
                PERMISSION_MANAGE_ROLES,
            ),
        }
    }

    fn private_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let is_in_private_category = self.is_in_private_category(cx);
        if !is_in_private_category && !self.can_make_private(cx) {
            return None;
        }
        let description = if is_in_private_category {
            t("space:channels.permissions.syncedHint")
        } else {
            t("space:channels.permissions.privateHint")
        };
        let modal = cx.weak_entity();
        Some(
            settings_toggle_row_with(
                "channel-create-private",
                ToggleRowProps {
                    title: t("space:channels.permissions.private").into(),
                    description: Some(description.into()),
                    checked: self.is_private || is_in_private_category,
                    disabled: self.creating || is_in_private_category,
                    before_switch: None,
                    description_danger: None,
                },
                move |is_private, _window, cx| {
                    let _ = modal.update(cx, |modal, cx| {
                        modal.is_private = is_private;
                        cx.notify();
                    });
                },
                cx,
            )
            .into_any_element(),
        )
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().to_owned();
        if name.trim().is_empty() {
            self.name_error = Some(t("space:channels.nameEmpty").to_owned());
            cx.notify();
            return;
        }
        if self.creating {
            return;
        }
        let icon = self.icon_field.read(cx).pending(cx);
        let request = CreateChannelRequest {
            space_id: self.space_id.clone(),
            name,
            channel_type: self.channel_type,
            parent_id: self.parent_id.clone(),
            icon: None,
            is_private: self.is_private
                && self.can_make_private(cx)
                && !self.is_in_private_category(cx),
        };
        self.icon_error = None;
        self.icon_field
            .update(cx, |field, cx| field.set_disabled(true, cx));
        self.creating = true;
        cx.notify();
        let rest = self.rest.clone();
        let task = Tokio::spawn_result(cx, async move {
            let icon = icon.map(PendingChannelIcon::into_update).transpose()?;
            rest.create_channel(CreateChannelRequest { icon, ..request })
                .await
        });
        cx.spawn(async move |modal, cx| {
            let result = task.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.creating = false;
                modal
                    .icon_field
                    .update(cx, |field, cx| field.set_disabled(false, cx));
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
                        let field_errors = rest_error(&error)
                            .map(|rest_error| rest_error.errors.clone())
                            .unwrap_or_default();
                        modal.icon_error = channel_icon_error(&field_errors);
                        for field_error in field_errors {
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
        let modal = cx.weak_entity();
        radio_card(
            format!("channel-create-type-{channel_type}"),
            RadioCardProps {
                selected: self.channel_type == channel_type,
                disabled: self.creating,
                icon: Some(icon),
                title: label,
                description: Some(description),
            },
            move |_window, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    modal.channel_type = channel_type;
                    modal.icon_field.update(cx, |field, cx| {
                        field.set_channel_type(ChannelType::from(channel_type), cx)
                    });
                    cx.notify();
                });
            },
            cx,
        )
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
        let private_row = self.private_row(cx);
        let muted = theme.typography.colors.muted;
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
                    modal.create(cx);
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
                .child(self.icon_field.clone())
                .children(field_error(self.icon_error.clone(), danger)),
        )
        .children(private_row)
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
                    .on_click(cx.listener(move |modal, _event, _window, cx| modal.create(cx))),
                ),
        )
        .children(self.name_addons.overlays())
    }
}
