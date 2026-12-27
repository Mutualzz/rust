mod channel_access_card;
mod channel_settings_categories;
mod forum;
mod invites;
mod overview;
mod permissions;

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Subscription, Task, Window, div, prelude::*, px,
};
use mutualzz_client::channel_overwrites::{
    OverwriteDraftMap, OverwriteTargetKind, build_overwrite_draft_map, make_overwrite_key,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::{Channel, ChannelType};
use mutualzz_ui::{ActiveTheme, InputState, InputStateEvent};

use crate::components::channel::channel_icon::{
    channel_custom_icon, channel_custom_icon_element, channel_icon, channel_icon_or_glyph,
};
use crate::components::channel::channel_icon_field::{ChannelIconField, ChannelIconFieldOptions};
use crate::components::channel::channel_name::{
    ChannelNameLook, ChannelTextAddons, ChannelTextAddonsOptions, channel_name, channel_name_input,
};
use crate::components::permissions::permission_editor_controls::GroupBounds;
use crate::components::settings::SettingsAction;
use crate::components::settings::settings_identity_card::{
    SettingsIdentityCardProps, settings_identity_card,
};
use crate::components::settings::settings_modal_frame::{
    SettingsModalFrameProps, settings_modal_frame,
};
use crate::components::settings::state::{SettingsState, begin_frame, navigate};
use crate::components::settings::types::{SettingsLocation, resolve_settings_location};
use channel_settings_categories::channel_settings_categories;
use mutualzz_ui_core::TypographyLevel;

const IDENTITY_ICON_SIZE: f32 = 44.0;
const IDENTITY_ICON_RADIUS: f32 = 12.0;
const IDENTITY_GLYPH_SIZE: f32 = 22.0;
const IDENTITY_EMOJI_SIZE: f32 = 28.0;
const IDENTITY_BACKGROUND_ALPHA: f32 = 0.08;
pub enum ChannelSettingsEvent {
    Close,
}

pub struct ChannelSettingsModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    channel_id: String,
    settings: Entity<SettingsState>,
    opened_address: String,
    name: Entity<InputState>,
    topic: Entity<InputState>,
    name_addons: ChannelTextAddons,
    topic_addons: ChannelTextAddons,
    base_name: String,
    base_topic: String,
    base_rate_limit: u32,
    rate_limit_draft: u32,
    icon_field: Entity<ChannelIconField>,
    saving_overview: bool,
    updating_nsfw: bool,
    drafts: OverwriteDraftMap,
    bases: OverwriteDraftMap,
    overwrite_fingerprint: String,
    selected_key: String,
    show_advanced_permissions: bool,
    permission_search: Entity<InputState>,
    permission_group_bounds: GroupBounds,
    permission_group_jump: Option<gpui::Task<()>>,
    saving_overwrite: bool,
    add_picker: Option<permissions::AddPicker>,
    copied_invite: Option<String>,
    hovered_invite: Option<String>,
    forum_settings: forum::ForumSettingsState,
    _invite_ticker: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ChannelSettingsEvent> for ChannelSettingsModal {}

fn overwrite_fingerprint(channel: Option<&Channel>) -> String {
    channel
        .and_then(|channel| channel.overwrites.as_ref())
        .map(|overwrites| {
            overwrites
                .iter()
                .map(|overwrite| {
                    format!(
                        "{}:{}:{}",
                        mutualzz_client::channel_overwrites::overwrite_key(overwrite),
                        overwrite.allow,
                        overwrite.deny
                    )
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .unwrap_or_default()
}

impl ChannelSettingsModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        channel_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let channel = client_state.read(cx).channels.get(&channel_id).cloned();
        let base_name = channel
            .as_ref()
            .and_then(|channel| channel.name.clone())
            .unwrap_or_default();
        let base_topic = channel
            .as_ref()
            .and_then(|channel| channel.topic.clone())
            .unwrap_or_default();
        let base_rate_limit = channel
            .as_ref()
            .map(|channel| channel.rate_limit_seconds())
            .unwrap_or(0);
        let name = channel_name_input(&rest, "", cx);
        let topic = overview::topic_input(&rest, cx);
        name.update(cx, |input, cx| {
            input.set_content(base_name.clone(), window, cx)
        });
        topic.update(cx, |input, cx| {
            input.set_content(base_topic.clone(), window, cx)
        });
        let name_addons = ChannelTextAddons::new(
            ChannelTextAddonsOptions {
                id: "channel-settings-name",
                input: &name,
                rest: &rest,
                space_id: Some(space_id.clone()),
                channel_id: Some(channel_id.clone()),
                mentions: false,
                timestamp_picker: false,
                label_formatting: true,
                style_formatting: true,
            },
            cx,
        );
        let topic_addons = ChannelTextAddons::new(
            ChannelTextAddonsOptions {
                id: "channel-settings-topic",
                input: &topic,
                rest: &rest,
                space_id: Some(space_id.clone()),
                channel_id: Some(channel_id.clone()),
                mentions: true,
                timestamp_picker: true,
                label_formatting: false,
                style_formatting: true,
            },
            cx,
        );
        let permission_search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("space:roles.permissions.searchPlaceholder"))
        });
        let overwrites = channel
            .as_ref()
            .and_then(|channel| channel.overwrites.clone())
            .unwrap_or_default();
        let drafts = build_overwrite_draft_map(&overwrites);
        let selected_key = make_overwrite_key(&space_id, OverwriteTargetKind::Role);
        let settings = cx.new(|cx| SettingsState::new("", &[], cx));
        let icon_field = cx.new(|cx| {
            ChannelIconField::new(
                ChannelIconFieldOptions {
                    rest: rest.clone(),
                    client_state: client_state.clone(),
                    space_id: space_id.clone(),
                    channel_id: Some(channel_id.clone()),
                    channel_type: channel
                        .as_ref()
                        .map_or(ChannelType::Text, |channel| channel.channel_type),
                },
                cx,
            )
        });
        let mut subscriptions = vec![
            cx.observe(&settings, |_modal, _settings, cx| cx.notify()),
            cx.observe(&icon_field, |_modal, _field, cx| cx.notify()),
        ];
        for input in [&name, &topic, &permission_search] {
            subscriptions.push(
                cx.subscribe(input, |_modal, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                }),
            );
        }
        subscriptions.push(cx.observe(&client_state, |modal, _state, cx| {
            modal.sync_overwrites(cx);
            cx.notify();
        }));
        let invite_ticker = cx.spawn(async move |modal, cx| {
            loop {
                cx.background_executor()
                    .timer(crate::components::invite_table::INVITE_TICK)
                    .await;
                let Ok(()) = modal.update(cx, |modal, cx| {
                    if modal.opened_address == "invites" {
                        cx.notify();
                    }
                }) else {
                    break;
                };
            }
        });
        Self {
            rest,
            client_state,
            space_id,
            channel_id,
            settings,
            opened_address: String::new(),
            name,
            topic,
            name_addons,
            topic_addons,
            base_name,
            base_topic,
            base_rate_limit,
            rate_limit_draft: base_rate_limit,
            icon_field,
            saving_overview: false,
            updating_nsfw: false,
            bases: drafts.clone(),
            overwrite_fingerprint: overwrite_fingerprint(channel.as_ref()),
            drafts,
            selected_key,
            show_advanced_permissions: false,
            permission_search,
            permission_group_bounds: GroupBounds::default(),
            permission_group_jump: None,
            saving_overwrite: false,
            add_picker: None,
            copied_invite: None,
            hovered_invite: None,
            forum_settings: forum::ForumSettingsState::new(),
            _invite_ticker: Some(invite_ticker),
            _subscriptions: subscriptions,
        }
    }

    fn channel<'state>(&self, cx: &'state App) -> Option<&'state Channel> {
        self.client_state.read(cx).channels.get(&self.channel_id)
    }

    pub fn settings(&self) -> &Entity<SettingsState> {
        &self.settings
    }

    fn open_page(
        &mut self,
        location: &SettingsLocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match location.page.id {
            "overview" => {
                if let Some(channel) = self.channel(cx).cloned() {
                    self.base_rate_limit = channel.rate_limit_seconds();
                    self.base_name = channel.name.unwrap_or_default();
                    self.base_topic = channel.topic.unwrap_or_default();
                }
                self.reset_overview(window, cx);
            }
            "permissions" => self.open_permissions(window, cx),
            "forum" => self.open_forum_settings(window, cx),
            _ => crate::components::invite_table::ensure_space_invites(
                &self.rest,
                &self.client_state,
                &self.space_id,
                cx,
            ),
        }
    }

    fn identity(
        &self,
        channel: &Channel,
        parent_name: Option<String>,
        can_open_overview: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let primary_text = cx.theme().typography.colors.primary;
        let muted_text = cx.theme().typography.colors.muted;
        let custom_icon = channel_custom_icon(channel, self.client_state.read(cx), &self.rest);
        let icon = match &custom_icon {
            Some(icon) if !icon.is_emoji => channel_custom_icon_element(icon, IDENTITY_ICON_SIZE),
            _ => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(IDENTITY_ICON_SIZE))
                .rounded(px(IDENTITY_ICON_RADIUS))
                .bg(primary_text.opacity(IDENTITY_BACKGROUND_ALPHA))
                .children(channel_icon_or_glyph(
                    custom_icon.as_ref(),
                    channel_icon(channel.channel_type),
                    if custom_icon.is_some() {
                        IDENTITY_EMOJI_SIZE
                    } else {
                        IDENTITY_GLYPH_SIZE
                    },
                ))
                .into_any_element(),
        };
        let on_click: Option<SettingsAction> = can_open_overview.then(|| {
            let settings = self.settings.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                navigate(&settings, "overview", window, cx)
            }) as SettingsAction
        });
        settings_identity_card(
            SettingsIdentityCardProps {
                icon,
                title: channel_name(
                    &format!("channel-settings-identity-{}", channel.id),
                    channel.name.as_deref().unwrap_or_default(),
                    ChannelNameLook {
                        level: None,
                        text_color: primary_text,
                        hash: false,
                    },
                    window,
                    cx,
                ),
                subtitle: parent_name.map(|name| {
                    channel_name(
                        &format!("channel-settings-identity-parent-{}", channel.id),
                        &name,
                        ChannelNameLook {
                            level: Some(TypographyLevel::BodyXs),
                            text_color: muted_text,
                            hash: false,
                        },
                        window,
                        cx,
                    )
                }),
                accent_color: None,
                on_click,
            },
            cx,
        )
    }
}

impl Render for ChannelSettingsModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(channel) = self.channel(cx).cloned() else {
            cx.emit(ChannelSettingsEvent::Close);
            return div();
        };
        let (categories, parent_name) = {
            let state = self.client_state.read(cx);
            (
                channel_settings_categories(state, &channel),
                channel
                    .parent_id
                    .as_ref()
                    .and_then(|parent_id| state.channels.get(parent_id))
                    .and_then(|parent| parent.name.clone()),
            )
        };
        let can_open_overview = resolve_settings_location(&categories, "overview", &[])
            .is_some_and(|location| location.page.id == "overview");
        let location = begin_frame(&self.settings, categories, window, cx);
        let address = location
            .as_ref()
            .map(SettingsLocation::address)
            .unwrap_or_default();
        if self.opened_address != address {
            self.opened_address = address;
            if let Some(location) = &location {
                self.open_page(location, window, cx);
            }
        }
        let identity = self.identity(&channel, parent_name, can_open_overview, window, cx);
        let sections: Vec<AnyElement> = location
            .iter()
            .map(|location| match location.page.id {
                "overview" => self.overview_page(window, cx),
                "permissions" => self.permissions_page(window, cx),
                "forum" => self.forum_page(window, cx),
                _ => self.invites_page(window, cx),
            })
            .collect();
        let close = cx.weak_entity();
        let settings = self.settings.clone();
        let frame = settings_modal_frame(
            SettingsModalFrameProps {
                location,
                identity,
                footer: Vec::new(),
                sections,
                on_close: Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |_modal, cx| cx.emit(ChannelSettingsEvent::Close));
                }),
            },
            &settings,
            window,
            cx,
        );
        div()
            .child(frame)
            .children(self.add_overwrite_picker(window, cx))
            .children(self.name_addons.overlays())
            .children(self.topic_addons.overlays())
    }
}
