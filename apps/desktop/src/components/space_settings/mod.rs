mod automod;
mod bans;
mod community;
mod discovery;
mod expressions;
mod insights;
mod invites;
pub mod minecraft_bridge;
pub mod onboarding;
mod overview;
mod partner;
pub(crate) mod profile;
pub mod role_add_members;
mod role_edit;
mod role_icon_picker;
pub mod role_members;
mod role_preview;
mod role_row;
mod roles;
mod rules_screening;
mod safety;
pub mod space_settings_categories;
mod theme;
mod vanity;

use mutualzz_i18n::t;
use std::cell::RefCell;
use std::rc::Rc;

use std::collections::HashSet;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, Pixels, Point, Subscription, Task,
    Window, div, prelude::*,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::staff::VANITY_MAX_LENGTH;
use mutualzz_client::{ClientState, RestClient};
use mutualzz_protocol::{
    EXPRESSION_TYPE_EMOJI, EXPRESSION_TYPE_SOUND, EXPRESSION_TYPE_STICKER, Space, SpaceBan,
};
use mutualzz_ui::{Button, ButtonProps, HorizontalAlign, InputState, InputStateEvent};
use mutualzz_ui_core::{Color, Variant};

use crate::components::button;
use crate::components::image_cropper::ImageCropperState;
use crate::components::settings::SettingsAction;
use crate::components::settings::expressions::expressions_settings_page::{
    ExpressionEditorTarget, ExpressionsPageState,
};
use crate::components::settings::settings_card::settings_card;
use crate::components::settings::settings_identity_card::{
    SettingsIdentityCardProps, settings_identity_card,
};
use crate::components::settings::settings_modal_frame::{
    SettingsModalFrameProps, settings_modal_frame,
};
use crate::components::settings::state::{SettingsState, begin_frame, navigate};
use crate::components::settings::types::{SettingsLocation, resolve_settings_location};
use crate::components::space::space_icon::space_icon;
use crate::components::space_audit_log::space_audit_log_list::SpaceAuditLogList;
use space_settings_categories::space_settings_categories;

const IDENTITY_ICON_SIZE: f32 = 44.0;

pub enum SpaceSettingsEvent {
    Close,
    CreateTheme,
    BrowseThemes,
    DeleteSpace,
    Unban(Box<SpaceBan>),
    DeleteRole {
        role_id: String,
        role_name: String,
    },
    RoleMenu {
        role_id: String,
        position: Point<Pixels>,
    },
    AddRoleMembers {
        role_id: String,
    },
    EditExpression(Box<ExpressionEditorTarget>),
    PreviewOnboarding,
}

pub struct SpaceSettingsModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    settings: Entity<SettingsState>,
    opened_address: String,
    name: Entity<InputState>,
    description: Entity<InputState>,
    description_emojis: Entity<crate::components::emoji_autocomplete::EmojiAutocomplete>,
    description_toolbar: Entity<crate::components::markdown::hover_toolbar::HoverToolbar>,
    cropper: Entity<ImageCropperState>,
    remove_icon: bool,
    locale_draft: Option<String>,
    rules_channel_draft: Option<String>,
    saving_community: bool,
    rules_screening: Entity<rules_screening::RulesScreeningSettings>,
    onboarding: Entity<onboarding::space_onboarding_settings::SpaceOnboardingSettings>,
    automod: Entity<automod::space_automod_settings::SpaceAutoModSettings>,
    insights: Entity<insights::SpaceInsightsSettings>,
    system_channel_draft: Option<String>,
    system_channel_flags_draft: u32,
    default_notification_level_draft: u8,
    verification_level_draft: u8,
    saving_safety: bool,
    profile_settings: Entity<profile::SpaceProfileSettings>,
    profile_error: Option<String>,
    saving_profile: bool,
    updating_nsfw: bool,
    copied_invite: Option<String>,
    hovered_invite: Option<String>,
    deleting_all_invites: bool,
    vanity_input: Entity<InputState>,
    vanity_base: Option<String>,
    vanity_error: Option<String>,
    saving_vanity: bool,
    partner_pitch: Entity<InputState>,
    partner_error: Option<String>,
    submitting_application: bool,
    discovery_pitch: Entity<InputState>,
    discovery_error: Option<String>,
    discovery_applying: bool,
    discovery_withdrawing: bool,
    ban_search: Entity<InputState>,
    hovered_ban: Option<String>,
    bans_requested: bool,
    role_search: Entity<InputState>,
    current_role: Option<String>,
    role_tab: roles::RoleTab,
    role_draft: Option<mutualzz_client::roles::RoleDraft>,
    role_base: Option<mutualzz_client::roles::RoleDraft>,
    role_name: Entity<InputState>,
    role_name_addons: crate::components::channel::channel_name::ChannelTextAddons,
    role_icon_change: Option<role_icon_picker::RoleIconChange>,
    role_icon_picker: Option<(
        Entity<crate::components::expression::emoji_picker::EmojiPicker>,
        Subscription,
    )>,
    role_permission_search: Entity<InputState>,
    role_member_search: Entity<InputState>,
    role_member_query: String,
    role_member_search_task: Option<Task<()>>,
    loading_more_role_members: bool,
    removing_role_members: HashSet<String>,
    received_role_members: Option<(std::time::Instant, usize)>,
    role_group_bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    role_group_jump: Option<gpui::Task<()>>,
    creating_role: bool,
    updating_role: bool,
    reordering_roles: bool,
    role_sortable: crate::components::sortable::SortableList,
    expressions_state: Entity<ExpressionsPageState>,
    minecraft_bridge: Entity<minecraft_bridge::MinecraftBridgeSettings>,
    audit_log: Option<Entity<SpaceAuditLogList>>,
    space_themes_requested: bool,
    setting_space_theme: bool,
    _invite_ticker: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SpaceSettingsEvent> for SpaceSettingsModal {}

impl SpaceSettingsModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        redirect_to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let space = client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == space_id)
            .cloned();
        let name = cx.new(InputState::new);
        let description = community::description_input(&rest, cx);
        let description_toolbar = {
            let input = description.clone();
            cx.new(|cx| crate::components::markdown::hover_toolbar::HoverToolbar::new(input, cx))
        };
        let description_emojis = {
            let input = description.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                crate::components::emoji_autocomplete::EmojiAutocomplete::new(
                    input,
                    client_state,
                    rest,
                    None,
                    false,
                    cx,
                )
            })
        };
        name.update(cx, |input, cx| {
            input.set_content(
                space
                    .as_ref()
                    .map(|space| space.name.clone())
                    .unwrap_or_default(),
                window,
                cx,
            )
        });
        description.update(cx, |input, cx| {
            input.set_content(
                space
                    .as_ref()
                    .and_then(|space| space.description.clone())
                    .unwrap_or_default(),
                window,
                cx,
            )
        });
        let vanity_input = cx.new(|cx| InputState::new(cx).with_max_length(VANITY_MAX_LENGTH));
        let partner_pitch = partner::pitch_input(cx);
        let discovery_pitch = discovery::pitch_input(cx);
        let ban_search =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("space:bans.searchPlaceholder")));
        let cropper = cx.new(|_cx| ImageCropperState::new());
        let expressions_state = cx.new(|_cx| ExpressionsPageState::default());
        let settings = cx.new(|cx| SettingsState::new(redirect_to.unwrap_or_default(), &[], cx));
        let minecraft_bridge = {
            let settings = settings.clone();
            let space_id = space_id.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                minecraft_bridge::MinecraftBridgeSettings::new(
                    space_id,
                    rest,
                    client_state,
                    settings,
                    window,
                    cx,
                )
            })
        };
        let profile_settings = {
            let settings = settings.clone();
            let space_id = space_id.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|cx| {
                profile::SpaceProfileSettings::new(
                    rest,
                    client_state,
                    settings,
                    space_id,
                    window,
                    cx,
                )
            })
        };
        let rules_screening = {
            let settings = settings.clone();
            let space_id = space_id.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|_cx| {
                rules_screening::RulesScreeningSettings::new(rest, client_state, settings, space_id)
            })
        };
        let onboarding = {
            let settings = settings.clone();
            let space_id = space_id.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|_cx| {
                onboarding::space_onboarding_settings::SpaceOnboardingSettings::new(
                    rest,
                    client_state,
                    settings,
                    space_id,
                )
            })
        };
        let automod = {
            let settings = settings.clone();
            let space_id = space_id.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|_cx| {
                automod::space_automod_settings::SpaceAutoModSettings::new(
                    rest,
                    client_state,
                    settings,
                    space_id,
                )
            })
        };
        let insights = {
            let space_id = space_id.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            cx.new(|_cx| insights::SpaceInsightsSettings::new(rest, client_state, space_id))
        };
        let role_search =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("space:roles.searchPlaceholder")));
        let role_name = crate::components::channel::channel_name::channel_name_input(&rest, "", cx);
        let role_name_addons = crate::components::channel::channel_name::ChannelTextAddons::new(
            crate::components::channel::channel_name::ChannelTextAddonsOptions {
                id: "space-role-name",
                input: &role_name,
                rest: &rest,
                space_id: None,
                channel_id: None,
                mentions: false,
                timestamp_picker: false,
                label_formatting: true,
                style_formatting: false,
            },
            cx,
        );
        let role_permission_search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("space:roles.permissions.searchPlaceholder"))
        });
        let role_member_search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("space:roles.members.searchPlaceholder"))
        });
        let subscriptions = vec![
            cx.subscribe(&name, |modal, _input, _event: &InputStateEvent, cx| {
                modal.profile_error = None;
                cx.notify();
            }),
            cx.subscribe(
                &description,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &vanity_input,
                |modal, _input, _event: &InputStateEvent, cx| {
                    modal.vanity_error = None;
                    cx.notify();
                },
            ),
            cx.subscribe(
                &partner_pitch,
                |modal, _input, _event: &InputStateEvent, cx| {
                    modal.partner_error = None;
                    cx.notify();
                },
            ),
            cx.subscribe(
                &discovery_pitch,
                |modal, _input, _event: &InputStateEvent, cx| {
                    modal.discovery_error = None;
                    cx.notify();
                },
            ),
            cx.subscribe(
                &ban_search,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.observe(&cropper, |_modal, _cropper, cx| cx.notify()),
            cx.observe(&expressions_state, |_modal, expressions_state, cx| {
                let pending = expressions_state.update(cx, |state, _cx| state.editor.take());
                if let Some(pending) = pending {
                    cx.emit(SpaceSettingsEvent::EditExpression(Box::new(pending)));
                }
                cx.notify();
            }),
            cx.subscribe(&role_name, |modal, input, _event: &InputStateEvent, cx| {
                let name = input.read(cx).text().to_owned();
                if let Some(draft) = modal.role_draft.as_mut()
                    && draft.name != name
                {
                    draft.name = name;
                }
                cx.notify();
            }),
            cx.subscribe(
                &role_search,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &role_permission_search,
                |_modal, _input, _event: &InputStateEvent, cx| cx.notify(),
            ),
            cx.subscribe(
                &role_member_search,
                |modal, _input, _event: &InputStateEvent, cx| modal.debounce_role_member_search(cx),
            ),
            cx.observe(&settings, |_modal, _settings, cx| cx.notify()),
            cx.observe(&profile_settings, |_modal, _profile, cx| cx.notify()),
            cx.observe(&rules_screening, |_modal, _rules, cx| cx.notify()),
            cx.observe(&onboarding, |_modal, _onboarding, cx| cx.notify()),
            cx.observe(&automod, |_modal, _automod, cx| cx.notify()),
            cx.observe(&insights, |_modal, _insights, cx| cx.notify()),
            cx.subscribe(
                &onboarding,
                |_modal,
                 _onboarding,
                 event: &onboarding::space_onboarding_settings::OnboardingSettingsEvent,
                 cx| match event {
                    onboarding::space_onboarding_settings::OnboardingSettingsEvent::Preview => {
                        cx.emit(SpaceSettingsEvent::PreviewOnboarding)
                    }
                },
            ),
            cx.observe(&client_state, |_modal, _state, cx| cx.notify()),
        ];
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
            settings,
            opened_address: String::new(),
            name,
            description,
            description_emojis,
            description_toolbar,
            cropper,
            remove_icon: false,
            locale_draft: space.as_ref().and_then(|space| space.locale.clone()),
            rules_channel_draft: space
                .as_ref()
                .and_then(|space| space.rules_channel_id.clone()),
            saving_community: false,
            rules_screening,
            onboarding,
            automod,
            insights,
            system_channel_draft: space
                .as_ref()
                .and_then(|space| space.system_channel_id.clone()),
            system_channel_flags_draft: space
                .as_ref()
                .and_then(|space| space.system_channel_flags)
                .unwrap_or(0),
            default_notification_level_draft: space
                .as_ref()
                .and_then(|space| space.default_notification_level)
                .unwrap_or(mutualzz_client::DEFAULT_NOTIFICATION_LEVEL),
            verification_level_draft: space
                .as_ref()
                .and_then(|space| space.verification_level)
                .unwrap_or(mutualzz_client::permissions::VERIFICATION_LEVEL_NONE),
            saving_safety: false,
            profile_settings,
            profile_error: None,
            saving_profile: false,
            updating_nsfw: false,
            copied_invite: None,
            hovered_invite: None,
            deleting_all_invites: false,
            vanity_input,
            vanity_base: None,
            vanity_error: None,
            saving_vanity: false,
            partner_pitch,
            partner_error: None,
            submitting_application: false,
            discovery_pitch,
            discovery_error: None,
            discovery_applying: false,
            discovery_withdrawing: false,
            ban_search,
            hovered_ban: None,
            bans_requested: false,
            role_search,
            current_role: None,
            role_tab: roles::RoleTab::Display,
            role_draft: None,
            role_base: None,
            role_name,
            role_name_addons,
            role_icon_change: None,
            role_icon_picker: None,
            role_permission_search,
            role_member_search,
            role_member_query: String::new(),
            role_member_search_task: None,
            loading_more_role_members: false,
            removing_role_members: HashSet::new(),
            received_role_members: None,
            role_group_jump: None,
            role_group_bounds: Rc::new(RefCell::new(Vec::new())),
            creating_role: false,
            updating_role: false,
            reordering_roles: false,
            role_sortable: roles::role_sortable(),
            expressions_state,
            minecraft_bridge,
            audit_log: None,
            space_themes_requested: false,
            setting_space_theme: false,
            _invite_ticker: invite_ticker,
            _subscriptions: subscriptions,
        }
    }

    pub fn settings(&self) -> &Entity<SettingsState> {
        &self.settings
    }

    fn space<'state>(&self, cx: &'state App) -> Option<&'state Space> {
        self.client_state
            .read(cx)
            .spaces
            .iter()
            .find(|space| space.id == self.space_id)
    }

    fn open_page(
        &mut self,
        location: &SettingsLocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match location.page.id {
            "overview" => self.reset_overview(window, cx),
            "community" => self.reset_community(window, cx),
            "safety" => self.reset_safety(cx),
            "onboarding" => self
                .onboarding
                .update(cx, |onboarding, cx| onboarding.reset(cx)),
            "automod" => self.automod.update(cx, |automod, cx| automod.reset(cx)),
            "insights" => self.insights.update(cx, |insights, cx| insights.reset(cx)),
            "profile" => self
                .profile_settings
                .update(cx, |profile, cx| profile.reset(window, cx)),
            "partner" => {
                self.partner_error = None;
                self.partner_pitch
                    .update(cx, |input, cx| input.set_content(String::new(), window, cx));
                self.ensure_vanity_info(cx);
            }
            "explore" => {
                self.discovery_error = None;
                self.discovery_pitch
                    .update(cx, |input, cx| input.set_content(String::new(), window, cx));
                self.ensure_discovery(cx);
            }
            "theme" => {
                self.space_themes_requested = false;
                self.ensure_space_themes(cx);
            }
            "roles" => {
                self.role_search
                    .update(cx, |input, cx| input.set_content(String::new(), window, cx));
                self.select_role(None, window, cx);
            }
            "invites" => {
                crate::components::invite_table::ensure_space_invites(
                    &self.rest,
                    &self.client_state,
                    &self.space_id,
                    cx,
                );
                self.reset_vanity(window, cx);
                self.ensure_vanity_info(cx);
            }
            "bans" => {
                self.ban_search
                    .update(cx, |input, cx| input.set_content(String::new(), window, cx));
                self.ensure_bans(cx);
            }
            _ => {}
        }
    }

    fn render_page(
        &mut self,
        location: &SettingsLocation,
        is_owner: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match location.address().as_str() {
            "theme" => self.theme_page(window, cx),
            "expressions/emojis" => self.expressions_page(EXPRESSION_TYPE_EMOJI, window, cx),
            "expressions/stickers" => self.expressions_page(EXPRESSION_TYPE_STICKER, window, cx),
            "expressions/sounds" => self.expressions_page(EXPRESSION_TYPE_SOUND, window, cx),
            "roles" => self.roles_page(window, cx),
            "invites" => self.invites_page(window, cx),
            "safety" => self.safety_page(window, cx),
            "community" => self.community_page(window, cx),
            "onboarding" => self
                .onboarding
                .update(cx, |onboarding, cx| onboarding.render_page(window, cx)),
            "automod" => self
                .automod
                .update(cx, |automod, cx| automod.render_page(window, cx)),
            "bans" => self.bans_page(window, cx),
            "audit-log" => self.audit_log_page(cx),
            "insights" => self
                .insights
                .update(cx, |insights, cx| insights.render_page(window, cx)),
            "minecraft-bridge/servers" | "minecraft-bridge/players" => {
                self.minecraft_bridge.clone().into_any_element()
            }
            "profile" => self
                .profile_settings
                .update(cx, |profile, cx| profile.render_page(window, cx)),
            "partner" if is_owner => self
                .partner_card(cx)
                .unwrap_or_else(|| div().into_any_element()),
            "explore" if is_owner => self.discovery_page(cx),
            _ => self.overview_page(window, cx),
        }
    }

    fn audit_log_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let rest = self.rest.clone();
        let client_state = self.client_state.clone();
        let space_id = self.space_id.clone();
        let list = self
            .audit_log
            .get_or_insert_with(|| {
                cx.new(|cx| SpaceAuditLogList::new(rest, client_state, space_id, cx))
            })
            .clone();
        settings_card(cx).child(list).into_any_element()
    }

    fn identity(&self, space: &Space, can_open_overview: bool, cx: &mut App) -> AnyElement {
        let icon = space_icon(
            "space-settings-identity-icon",
            &space.name,
            self.rest.space_icon_url(space),
            false,
            IDENTITY_ICON_SIZE,
            cx,
        )
        .into_any_element();
        let on_click: Option<SettingsAction> = can_open_overview.then(|| {
            let settings = self.settings.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                navigate(&settings, "overview", window, cx)
            }) as SettingsAction
        });
        settings_identity_card(
            SettingsIdentityCardProps {
                icon,
                title: div().child(space.name.clone()).into_any_element(),
                subtitle: None,
                accent_color: None,
                on_click,
            },
            cx,
        )
    }
}

impl Render for SpaceSettingsModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(space) = self.space(cx).cloned() else {
            cx.emit(SpaceSettingsEvent::Close);
            return div();
        };
        let (permissions, is_owner) = {
            let state = self.client_state.read(cx);
            (
                state.own_space_permissions(&self.space_id),
                state.owns_space(&self.space_id),
            )
        };
        let categories = space_settings_categories(permissions, is_owner);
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
        let identity = self.identity(&space, can_open_overview, cx);
        let footer = if is_owner {
            vec![
                Button::new(
                    "space-settings-delete-space",
                    t("space:actions.deleteSpace"),
                    ButtonProps {
                        color: Color::Danger.into(),
                        variant: Variant::Plain,
                        horizontal_align: HorizontalAlign::Left,
                        ..button::default_props()
                    },
                )
                .start_decorator(Icon::new(IconName::Trash).weight(Weight::Fill))
                .on_click(cx.listener(|_modal, _event, _window, cx| {
                    cx.emit(SpaceSettingsEvent::DeleteSpace)
                }))
                .into_any_element(),
            ]
        } else {
            Vec::new()
        };
        let sections: Vec<AnyElement> = location
            .iter()
            .map(|location| self.render_page(location, is_owner, window, cx))
            .collect();
        let close = cx.weak_entity();
        let settings = self.settings.clone();
        let frame = settings_modal_frame(
            SettingsModalFrameProps {
                location,
                identity,
                footer,
                sections,
                on_close: Rc::new(move |_window, cx| {
                    let _ = close.update(cx, |_modal, cx| cx.emit(SpaceSettingsEvent::Close));
                }),
            },
            &settings,
            window,
            cx,
        );
        div()
            .child(frame)
            .child(self.description_emojis.clone())
            .child(self.description_toolbar.clone())
            .children(self.role_name_addons.overlays())
    }
}
