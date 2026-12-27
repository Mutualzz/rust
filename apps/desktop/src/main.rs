#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod assets;
mod components;
mod contexts;
mod fonts;
mod i18n;
mod logger;
mod main_process;
mod overlay;
mod routes;
mod storages;
mod stores;
mod utils;

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, Global, SharedString, Subscription, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_phosphor::PhosphorAssets;
use gpui_platform::application;
use gpui_tokio::Tokio;
use mutualzz_client::auth::{ConnectionCallback, DiscordExchange};
use mutualzz_client::query::QueryOptions;
use mutualzz_client::{RestClient, rest_message};
use mutualzz_i18n::t;
use mutualzz_protocol::{INVITE_TYPE_FRIEND, InviteDetails};
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::TypographyLevel;
use reqwest_client::ReqwestClient;
use std::collections::HashSet;
use std::sync::Arc;

use crate::components::window_title_bar::WindowTitleBar;
use crate::contexts::app_theme::apply_user_theme;
use crate::main_process::protocols::{self, DeepLink};
use crate::main_process::{InstanceLock, tray, windows};
use crate::routes::authenticated::{ChatEvent, ChatView};
use crate::routes::invite::{RETRY_COUNT, invite_key};
use crate::routes::login::{JoiningSpace, LoginEvent, LoginView, auth_toast_host};
use crate::routes::register::{RegisterEvent, RegisterView};
use crate::routes::register_discord::{DiscordRegistered, RegisterDiscordView};
use crate::routes::reset::{PasswordChanged, ResetView};
use crate::storages::token_storage;
use crate::stores::joining_store::{self, Joining};
use crate::stores::oauth_verifier_store;

enum Screen {
    Login(Entity<LoginView>),
    Register(Entity<RegisterView>),
    RegisterDiscord(Entity<RegisterDiscordView>),
    Chat(Entity<ChatView>),
    UpdateRequired,
}

pub(crate) struct AppRootFocus(FocusHandle);

impl Global for AppRootFocus {}

pub(crate) fn nothing_focused(window: &Window, cx: &App) -> bool {
    window.focused(cx).is_none_or(|focused| {
        cx.try_global::<AppRootFocus>()
            .is_some_and(|root| root.0 == focused)
    })
}

struct AppRoot {
    focus_handle: FocusHandle,
    gateway_url: String,
    api_url: String,
    cdn_url: String,
    screen: Screen,
    handled_deep_links: HashSet<String>,
    pending_invite: Option<String>,
    joining_space: Option<JoiningSpace>,
    reset: Option<(Entity<ResetView>, Subscription)>,
    is_checking_version: bool,
    last_danger_color: Option<gpui::Hsla>,
    applied_icon: Option<(String, gpui::Hsla)>,
    editable_menu: Entity<components::context_menu::ContextMenu>,
    link_modal: Entity<components::open_link::OpenLinkModal>,
    _screen_subscription: Subscription,
}

impl AppRoot {
    fn new(
        gateway_url: String,
        api_url: String,
        cdn_url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let joining = joining_store::load();
        let joining_space = joining.as_ref().and_then(|joining| joining.space.clone());
        let (screen, screen_subscription) =
            Self::first_screen(&gateway_url, &api_url, &cdn_url, joining_space, window, cx);

        let editable_menu = components::context_menu::ContextMenu::entity(cx);
        components::context_menu::editable_context_menu::install(editable_menu.clone(), cx);
        let link_modal = cx.new(|_cx| components::open_link::OpenLinkModal::default());
        let link_root = cx.weak_entity();
        components::open_link::install(
            std::rc::Rc::new(move |path, window, cx| {
                let _ = link_root.update(cx, |root, cx| root.navigate_path(path, window, cx));
            }),
            link_modal.downgrade(),
            cx,
        );
        let focus_handle = cx.focus_handle();
        cx.set_global(AppRootFocus(focus_handle.clone()));
        utils::system_motion::sync(cx);
        cx.observe_window_activation(window, |_root, window, cx| {
            if window.is_window_active() {
                utils::system_motion::sync(cx);
            }
        })
        .detach();
        let mut root = Self {
            focus_handle,
            editable_menu,
            link_modal,
            gateway_url,
            api_url,
            cdn_url,
            screen,
            handled_deep_links: HashSet::new(),
            pending_invite: None,
            joining_space: None,
            reset: None,
            is_checking_version: false,
            last_danger_color: None,
            applied_icon: None,
            _screen_subscription: screen_subscription,
        };
        if let Some(joining) = joining {
            root.restore_joining(joining, cx);
        }
        root.check_client_version(window, cx);
        root
    }

    fn first_screen(
        gateway_url: &str,
        api_url: &str,
        cdn_url: &str,
        joining_space: Option<JoiningSpace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Screen, Subscription) {
        let saved_session = token_storage::load().and_then(|token| {
            RestClient::new(api_url.to_owned(), cdn_url.to_owned(), &token)
                .ok()
                .map(|rest| (token, rest))
        });
        match saved_session {
            Some((token, rest)) => Self::chat_screen(gateway_url, token, rest, window, cx),
            None => Self::login_screen(api_url, cdn_url, None, joining_space, window, cx),
        }
    }

    fn check_client_version(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_checking_version {
            return;
        }
        let Ok(rest) = RestClient::new(self.api_url.clone(), self.cdn_url.clone(), "") else {
            return;
        };
        self.is_checking_version = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move { rest.client_versions().await });
        cx.spawn_in(window, async move |root, cx| {
            let result = request.await;
            let _ = root.update_in(cx, |root, window, cx| {
                root.is_checking_version = false;
                cx.notify();
                match result {
                    Ok(versions) if versions.requires_update(env!("CARGO_PKG_VERSION")) => {
                        root.require_update(cx)
                    }
                    Ok(_versions) => root.leave_update_required(window, cx),
                    Err(error) => eprintln!("failed to check the minimum version: {error:#}"),
                }
            });
        })
        .detach();
    }

    fn require_update(&mut self, cx: &mut Context<Self>) {
        stores::updater_store::check_for_updates(cx);
        if matches!(self.screen, Screen::UpdateRequired) {
            return;
        }
        stores::query_client::clear(cx);
        stores::message_store::clear(cx);
        stores::cosmetic_store::clear(cx);
        self.reset = None;
        self._screen_subscription = Subscription::new(|| {});
        main_process::windows::set_unload_guard(None, cx);
        self.screen = Screen::UpdateRequired;
    }

    fn leave_update_required(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen, Screen::UpdateRequired) {
            return;
        }
        let (screen, subscription) = Self::first_screen(
            &self.gateway_url,
            &self.api_url,
            &self.cdn_url,
            self.joining_space.clone(),
            window,
            cx,
        );
        self.screen = screen;
        self._screen_subscription = subscription;
    }

    fn restore_joining(&mut self, joining: Joining, cx: &mut Context<Self>) {
        match joining.space {
            Some(space) if !matches!(self.screen, Screen::Chat(_)) => {
                self.pending_invite = Some(joining.code);
                self.joining_space = Some(space);
            }
            _ => {
                joining_store::save(None);
                self.open_invite(joining.code, cx);
            }
        }
    }

    fn set_pending_invite(&mut self, code: Option<String>) {
        joining_store::save(code.clone().map(|code| Joining { code, space: None }));
        self.pending_invite = code;
    }

    fn login_screen(
        api_url: &str,
        cdn_url: &str,
        notice: Option<SharedString>,
        joining_space: Option<JoiningSpace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Screen, Subscription) {
        let toast_host = auth_toast_host(api_url, cdn_url, cx);
        let login_view = cx.new(|cx| {
            LoginView::new(
                api_url.to_owned(),
                toast_host,
                notice,
                joining_space,
                window,
                cx,
            )
        });
        let subscription = cx.subscribe_in(
            &login_view,
            window,
            |root, _login_view, event: &LoginEvent, window, cx| match event {
                LoginEvent::LoggedIn(outcome) => {
                    root.on_logged_in(outcome.token.clone(), window, cx);
                    if outcome.deletion_cancelled {
                        components::toast::show_success(t("auth:login.deletionCancelled"), cx);
                    }
                }
                LoginEvent::OpenRegister => root.show_register(window, cx),
            },
        );
        (Screen::Login(login_view), subscription)
    }

    fn show_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (screen, subscription) = Self::login_screen(
            &self.api_url,
            &self.cdn_url,
            None,
            self.joining_space.clone(),
            window,
            cx,
        );
        self.screen = screen;
        self._screen_subscription = subscription;
        cx.notify();
    }

    fn show_register(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let toast_host = auth_toast_host(&self.api_url, &self.cdn_url, cx);
        let api_url = self.api_url.clone();
        let register_view = cx.new(|cx| RegisterView::new(api_url, toast_host, window, cx));
        self._screen_subscription = cx.subscribe_in(
            &register_view,
            window,
            |root, _register_view, event: &RegisterEvent, window, cx| match event {
                RegisterEvent::Registered(token) => root.on_logged_in(token.clone(), window, cx),
                RegisterEvent::OpenLogin => root.show_login(window, cx),
            },
        );
        self.screen = Screen::Register(register_view);
        cx.notify();
    }

    fn show_register_discord(
        &mut self,
        pending_id: String,
        verifier: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.screen, Screen::Chat(_) | Screen::UpdateRequired) {
            return;
        }
        let toast_host = auth_toast_host(&self.api_url, &self.cdn_url, cx);
        let api_url = self.api_url.clone();
        let view =
            cx.new(|cx| RegisterDiscordView::new(api_url, pending_id, verifier, toast_host, cx));
        self._screen_subscription = cx.subscribe_in(
            &view,
            window,
            |root, _view, event: &DiscordRegistered, window, cx| {
                root.on_logged_in(event.0.clone(), window, cx);
            },
        );
        self.screen = Screen::RegisterDiscord(view);
        self.reset = None;
        cx.notify();
    }

    fn chat_screen(
        gateway_url: &str,
        token: String,
        rest: RestClient,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Screen, Subscription) {
        let chat_view = cx.new(|cx| ChatView::new(gateway_url.to_owned(), token, rest, window, cx));
        let subscription = cx.subscribe_in(
            &chat_view,
            window,
            |root, _chat_view, event: &ChatEvent, window, cx| {
                root.on_chat_event(event, window, cx);
            },
        );
        (Screen::Chat(chat_view), subscription)
    }

    fn on_logged_in(&mut self, token: String, window: &mut Window, cx: &mut Context<Self>) {
        let rest = match RestClient::new(self.api_url.clone(), self.cdn_url.clone(), &token) {
            Ok(rest) => rest,
            Err(error) => {
                eprintln!("failed to create REST client: {error:#}");
                return;
            }
        };
        token_storage::save(&token);
        if matches!(self.screen, Screen::UpdateRequired) {
            return;
        }
        let (screen, subscription) = Self::chat_screen(&self.gateway_url, token, rest, window, cx);
        self.screen = screen;
        self._screen_subscription = subscription;
        self.reset = None;
        self.joining_space = None;
        if let Some(code) = self.pending_invite.take() {
            joining_store::save(None);
            self.open_invite(code, cx);
        }
        cx.notify();
    }

    fn open_invite(&mut self, code: String, cx: &mut Context<Self>) {
        match &self.screen {
            Screen::Chat(chat_view) => {
                chat_view.update(cx, |chat_view, cx| chat_view.open_invite(code, cx));
            }
            Screen::Login(_)
            | Screen::Register(_)
            | Screen::RegisterDiscord(_)
            | Screen::UpdateRequired => self.load_joining_space(code, cx),
        }
        self.close_reset(cx);
    }

    fn load_joining_space(&mut self, code: String, cx: &mut Context<Self>) {
        self.set_pending_invite(Some(code.clone()));
        self.set_joining_space(None, cx);
        let Ok(rest) = RestClient::new(self.api_url.clone(), self.cdn_url.clone(), "") else {
            return;
        };
        let key = invite_key(&code);
        let fetch_rest = rest.clone();
        let fetch_code = code.clone();
        let settled = stores::query_client::fetch_query(
            &key,
            QueryOptions {
                retry: RETRY_COUNT,
                ..QueryOptions::default()
            },
            move || {
                let rest = fetch_rest.clone();
                let code = fetch_code.clone();
                async move { rest.invite(&code).await }
            },
            cx,
        );
        cx.spawn(async move |root, cx| {
            settled.await;
            let _ = root.update(cx, |root, cx| {
                if root.pending_invite.as_deref() != Some(code.as_str()) {
                    return;
                }
                let state = stores::query_client::state(&key, cx);
                if state.error.is_some() && !state.has_data {
                    root.set_pending_invite(None);
                    return;
                }
                let space = stores::query_client::data::<Option<InviteDetails>>(&key, cx)
                    .and_then(|invite| invite.as_ref())
                    .filter(|invite| invite.invite_type != INVITE_TYPE_FRIEND)
                    .and_then(|invite| invite.space.as_ref())
                    .map(|space| JoiningSpace {
                        name: space.name.clone(),
                        icon_url: rest.invite_space_icon_url(space),
                    });
                joining_store::save(Some(Joining {
                    code,
                    space: space.clone(),
                }));
                root.set_joining_space(space, cx);
            });
        })
        .detach();
    }

    fn set_joining_space(&mut self, joining_space: Option<JoiningSpace>, cx: &mut Context<Self>) {
        self.joining_space = joining_space.clone();
        if let Screen::Login(login_view) = &self.screen {
            login_view.update(cx, |login_view, cx| {
                login_view.set_joining_space(joining_space, cx)
            });
        }
    }

    fn show_reset(&mut self, token: String, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.screen, Screen::UpdateRequired) {
            return;
        }
        let api_url = self.api_url.clone();
        let signed_in = matches!(self.screen, Screen::Chat(_));
        let view = cx.new(|cx| ResetView::new(api_url, token, signed_in, window, cx));
        let subscription = cx.subscribe(&view, |root, _view, _event: &PasswordChanged, cx| {
            root.close_reset(cx)
        });
        self.reset = Some((view, subscription));
        cx.notify();
    }

    fn close_reset(&mut self, cx: &mut Context<Self>) {
        self.reset = None;
        cx.notify();
    }

    fn navigate_path(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(code) = path
            .strip_prefix("/invite/")
            .and_then(|rest| rest.split(['/', '?', '#']).next())
            .filter(|code| !code.is_empty())
        {
            self.open_invite(code.to_owned(), cx);
            return;
        }
        if let Some(token) = mutualzz_client::auth::reset_token(&path) {
            self.show_reset(token, window, cx);
            return;
        }
        let Some(route) = mutualzz_client::navigation::AppRoute::parse(&path) else {
            return;
        };
        self.close_reset(cx);
        if let Screen::Chat(chat_view) = &self.screen {
            chat_view.update(cx, |chat_view, cx| chat_view.navigate(route, window, cx));
        }
    }

    fn with_chat(
        &mut self,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut ChatView, &mut Context<ChatView>),
    ) {
        if let Screen::Chat(chat_view) = &self.screen {
            chat_view.update(cx, action);
        }
    }

    fn handle_deep_link(&mut self, link: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.handled_deep_links.insert(link.clone()) {
            return;
        }
        match protocols::parse_deep_link(&link) {
            Some(DeepLink::Invite(code)) => match &self.screen {
                Screen::Chat(chat_view) => {
                    chat_view.update(cx, |chat_view, cx| {
                        chat_view.open_invite_from_link(code, cx)
                    });
                    self.close_reset(cx);
                }
                _ => self.open_invite(code, cx),
            },
            Some(DeepLink::DiscordCallback { code, state }) => {
                self.finish_discord_sign_in(code, state, window, cx)
            }
            Some(DeepLink::DiscordDenied { error, state }) => {
                if oauth_verifier_store::take(&state).is_none() {
                    return;
                }
                if error == "access_denied" {
                    components::toast::show_info(t("settings:discordAuth.cancelled"), cx);
                } else {
                    components::toast::show_error(t("settings:discordAuth.error"), cx);
                }
            }
            Some(DeepLink::ConnectionsCallback(callback)) => self.finish_connection(callback, cx),
            Some(DeepLink::Unsupported(_)) | None => eprintln!("unsupported deep link"),
        }
    }

    fn finish_discord_sign_in(
        &mut self,
        code: String,
        state: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(verifier) = oauth_verifier_store::take(&state) else {
            return;
        };
        let api_url = self.api_url.clone();
        let exchange_verifier = verifier.clone();
        let request = Tokio::spawn_result(cx, async move {
            mutualzz_client::auth::exchange_discord_code(
                &api_url,
                &code,
                &state,
                &exchange_verifier,
            )
            .await
        });
        cx.spawn_in(window, async move |root, cx| {
            let result = request.await;
            let _ = root.update_in(cx, |root, window, cx| match result {
                Ok(exchange) => root.apply_discord_exchange(exchange, verifier, window, cx),
                Err(error) => {
                    let key = if rest_message(&error).contains("already linked") {
                        "settings:discordAuth.alreadyLinked"
                    } else {
                        "settings:discordAuth.error"
                    };
                    components::toast::show_error(t(key), cx);
                }
            });
        })
        .detach();
    }

    fn apply_discord_exchange(
        &mut self,
        exchange: DiscordExchange,
        verifier: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match exchange {
            DiscordExchange::Token { token } => self.on_logged_in(token, window, cx),
            DiscordExchange::Pending { pending_id } => {
                self.show_register_discord(pending_id, verifier, window, cx)
            }
            DiscordExchange::Linked => self.with_chat(cx, |chat, cx| {
                chat.handle_discord_linked(cx);
            }),
            DiscordExchange::Import { guild_id } => self.with_chat(cx, |chat, cx| {
                chat.handle_discord_import_return(guild_id, cx);
            }),
            DiscordExchange::Error { error } => {
                let key = match error.as_str() {
                    "email_exists" => "settings:discordAuth.emailExists",
                    "import_no_guild" => "settings:discordAuth.importNoGuild",
                    _ => "settings:discordAuth.error",
                };
                components::toast::show_error(t(key), cx);
            }
        }
    }

    fn finish_connection(&mut self, callback: ConnectionCallback, cx: &mut Context<Self>) {
        let Some(verifier) = oauth_verifier_store::take(&callback.state) else {
            return;
        };
        let api_url = self.api_url.clone();
        let request = Tokio::spawn_result(cx, async move {
            mutualzz_client::auth::complete_connection(&api_url, &callback, &verifier).await
        });
        cx.spawn(async move |root, cx| {
            let result = request.await;
            let _ = root.update(cx, |root, cx| match result {
                Ok(()) => root.with_chat(cx, |chat, cx| {
                    chat.handle_connections_connected(cx);
                }),
                Err(error) => {
                    eprintln!("connection failed: {error:#}");
                    components::toast::show_error(t("settings:connections.connectError"), cx);
                }
            });
        })
        .detach();
    }

    fn on_chat_event(&mut self, event: &ChatEvent, window: &mut Window, cx: &mut Context<Self>) {
        let notice = match event {
            ChatEvent::GatewayOpened => {
                self.check_client_version(window, cx);
                return;
            }
            ChatEvent::LoggedOut => None,
            ChatEvent::SessionExpired => Some(SharedString::from(mutualzz_i18n::t(
                "common:errors.sessionExpired",
            ))),
        };
        token_storage::clear();
        main_process::windows::set_unload_guard(None, cx);
        stores::query_client::clear(cx);
        stores::message_store::clear(cx);
        stores::cosmetic_store::clear(cx);
        apply_user_theme(None, cx);
        let (screen, subscription) =
            Self::login_screen(&self.api_url, &self.cdn_url, notice, None, window, cx);
        self.screen = screen;
        self._screen_subscription = subscription;
        cx.notify();
    }
}

fn wallpaper_layers(url: SharedString, cx: &App) -> gpui::AnyElement {
    let theme = cx.theme();
    let settings = mutualzz_ui_core::wallpaper_settings(theme);
    div()
        .absolute()
        .inset_0()
        .flex()
        .child(
            gpui::img(url)
                .size_full()
                .object_fit(gpui::ObjectFit::Cover)
                .brightness(f32::from(settings.brightness) / 100.0)
                .saturate(f32::from(settings.saturation) / 100.0)
                .blur(px(f32::from(settings.blur))),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(mutualzz_ui_core::wallpaper_dim(theme)),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(mutualzz_ui_core::wallpaper_scrim(theme)),
        )
        .into_any_element()
}

impl Render for AppRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let icon_theme = components::logo::icon_theme(cx);
        let icon_key = (icon_theme.id.to_string(), icon_theme.colors.primary);
        if self.applied_icon.as_ref() != Some(&icon_key) {
            if let Some(icon) = utils::icons::adaptive_icon(&icon_key.0, icon_key.1.to_rgb()) {
                tray::update_icons(&icon, window, cx);
            }
            self.applied_icon = Some(icon_key);
        }
        let danger = cx.theme().colors.danger;
        if self.last_danger_color != Some(danger) {
            self.last_danger_color = Some(danger);
            let badge_color = mutualzz_ui_core::Hsva::from_hsla(danger).to_hex();
            cx.update_global::<stores::app_store::AppStore, _>(|store, _cx| {
                store.set_badge_color(&badge_color);
            });
        }
        let (screen, chat_view) = match &self.screen {
            Screen::Login(login_view) => (login_view.clone().into_any_element(), None),
            Screen::Register(register_view) => (register_view.clone().into_any_element(), None),
            Screen::RegisterDiscord(view) => (view.clone().into_any_element(), None),
            Screen::Chat(chat_view) => (
                chat_view.clone().into_any_element(),
                Some(chat_view.clone()),
            ),
            Screen::UpdateRequired => {
                let root = cx.weak_entity();
                let screen = routes::update_required::update_required_screen(
                    move |window, cx| {
                        let _ = root.update(cx, |root, cx| root.check_client_version(window, cx));
                    },
                    cx,
                );
                (screen.into_any_element(), None)
            }
        };
        let screen = match &self.reset {
            Some((reset_view, _subscription)) => reset_view.clone().into_any_element(),
            None => screen,
        };
        let on_leave = self.reset.is_some().then(|| {
            let root = cx.weak_entity();
            let leave: components::window_title_bar::TitleBarAction =
                std::rc::Rc::new(move |_window, cx| {
                    let _ = root.update(cx, |root, cx| root.close_reset(cx));
                });
            leave
        });
        if chat_view.is_some() && window.focused(cx).is_none() {
            cx.defer_in(window, |root, window, cx| {
                if window.focused(cx).is_none() {
                    window.focus(&root.focus_handle, cx);
                }
            });
        }
        let push_to_talk_chat = chat_view.clone();
        let theme = cx.theme();
        mutualzz_ui::surface(
            div()
                .size_full()
                .flex()
                .flex_col()
                .track_focus(&self.focus_handle)
                .when_some(push_to_talk_chat, |root, chat_view| {
                    let key_up_chat = chat_view.clone();
                    let modifiers_chat = chat_view.clone();
                    let escape_chat = chat_view.clone();
                    root.on_modifiers_changed(move |event, window, cx| {
                        modifiers_chat.update(cx, |chat, cx| {
                            chat.push_to_talk_modifiers_changed(event, window, cx)
                        });
                    })
                    .capture_key_down(move |event, window, cx| {
                        let handled = chat_view
                            .update(cx, |chat, cx| chat.push_to_talk_key_down(event, window, cx));
                        if handled {
                            cx.stop_propagation();
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.key == "escape" {
                            escape_chat
                                .update(cx, |chat, cx| chat.exit_call_fullscreen(window, cx));
                        }
                    })
                    .capture_key_up(move |event, _window, cx| {
                        key_up_chat.update(cx, |chat, cx| chat.push_to_talk_key_up(event, cx));
                    })
                })
                .on_action(mutualzz_ui::copy_selected_text)
                .font_family(contexts::app_theme::app_font_family(cx))
                .typography(TypographyLevel::BodyMd)
                .letter_spacing(px(0.0))
                .text_color(theme.typography.colors.primary),
            theme.colors.background.resolve().into(),
        )
        .child(
            gpui::canvas(
                |_bounds, _window, _cx| {},
                |_bounds, _state, window, cx| {
                    stores::zoom_store::listen_for_wheel(window);
                    stores::web_embed_store::begin_frame(window, cx)
                },
            )
            .absolute()
            .size_0(),
        )
        .children(contexts::app_theme::wallpaper_url(cx).map(|url| wallpaper_layers(url, cx)))
        .children(components::live_announcer::live_announcer(cx))
        .child(WindowTitleBar::new(chat_view).on_leave(on_leave))
        .child(self.editable_menu.clone())
        .child(self.link_modal.clone())
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(screen),
        )
        .child(
            gpui::canvas(
                |_bounds, _window, _cx| {},
                |_bounds, _state, _window, cx| stores::web_embed_store::end_frame(cx),
            )
            .absolute()
            .size_0(),
        )
    }
}

const DEVELOPMENT_GATEWAY_URL: &str = "ws://localhost:4000";
const DEVELOPMENT_API_URL: &str = "http://localhost:3000";
const DEVELOPMENT_CDN_URL: &str = "http://localhost:3001";
const USER_AGENT: &str = concat!("Mutualzz-Desktop/", env!("CARGO_PKG_VERSION"));

struct ServerUrls {
    gateway: String,
    api: String,
    cdn: String,
}

#[cfg(debug_assertions)]
fn server_urls() -> ServerUrls {
    let read = |variable: &str, fallback: &str| {
        std::env::var(variable).unwrap_or_else(|_| fallback.to_owned())
    };
    ServerUrls {
        gateway: read("GATEWAY_URL", DEVELOPMENT_GATEWAY_URL),
        api: read("API_URL", DEVELOPMENT_API_URL),
        cdn: read("CDN_URL", DEVELOPMENT_CDN_URL),
    }
}

#[cfg(not(debug_assertions))]
fn server_urls() -> ServerUrls {
    let baked = |url: Option<&str>, fallback: &str| {
        url.filter(|url| !url.is_empty())
            .unwrap_or(fallback)
            .to_owned()
    };
    ServerUrls {
        gateway: baked(option_env!("MUTUALZZ_GATEWAY_URL"), DEVELOPMENT_GATEWAY_URL),
        api: baked(option_env!("MUTUALZZ_API_URL"), DEVELOPMENT_API_URL),
        cdn: baked(option_env!("MUTUALZZ_CDN_URL"), DEVELOPMENT_CDN_URL),
    }
}

fn main() {
    let launched_by_updater = main_process::updater::take_launched_by_updater();
    #[cfg(not(any(windows, target_os = "macos")))]
    stores::web_embed_store::prepare_environment();
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    #[cfg(debug_assertions)]
    let _ = dotenvy::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/.env"));
    #[cfg(debug_assertions)]
    logger::install();

    if main_process::crash::is_crash_launch(std::env::args()) {
        main_process::crash::run_crash_screen();
        return;
    }
    main_process::crash::install_hook();

    if main_process::updater::should_hand_off_to_updater(launched_by_updater) {
        let links: Vec<String> = std::env::args()
            .filter(|argument| argument.starts_with("mutualzz://"))
            .collect();
        if main_process::updater::hand_off_to_updater(&links) {
            return;
        }
    }

    let ServerUrls {
        gateway: gateway_url,
        api: api_url,
        cdn: cdn_url,
    } = server_urls();

    let startup_deep_link = protocols::find_deep_link(std::env::args());
    let mut second_instances =
        match main_process::request_single_instance_lock(startup_deep_link.as_deref()) {
            InstanceLock::Primary(receiver) => receiver,
            InstanceLock::Secondary => {
                if main_process::updater::is_counted_launch(std::env::args()) {
                    main_process::updater::undo_launch_count();
                }
                return;
            }
        };

    main_process::runtime::take_handoff();
    windows::set_app_user_model_id();

    let http_client =
        ReqwestClient::user_agent(USER_AGENT).expect("failed to create HTTP client for images");

    let (opened_links_sender, mut opened_links) = tokio::sync::mpsc::unbounded_channel();
    let application = application()
        .with_assets(PhosphorAssets::with_fallback(assets::AppAssets))
        .with_http_client(Arc::new(http_client));
    application.on_open_urls(move |links| {
        if let Some(link) = protocols::find_deep_link(links) {
            let _ = opened_links_sender.send(link);
        }
    });
    application.on_reopen(main_process::windows::focus_main_window);
    application.run(move |cx: &mut App| {
        gpui_tokio::init(cx);
        main_process::rpc::init(cx);
        windows::init(cx);
        main_process::badge::init(cx);
        protocols::register_protocol_client();
        #[cfg(not(any(windows, target_os = "macos")))]
        main_process::app_menu_entry::add_appimage_to_menu();
        #[cfg(not(target_os = "macos"))]
        main_process::autostart::repair_autostart();
        fonts::load(cx);
        stores::account_settings_store::init(cx);
        stores::app_store::init(cx);
        i18n::init(cx);
        let spellcheck_enabled = cx
            .global::<stores::app_store::AppStore>()
            .spellcheck_enabled;
        main_process::spellcheck::init(spellcheck_enabled, cx);
        stores::channel_store::init(cx);
        stores::voice_store::init(cx);
        stores::game_store::init(cx);
        stores::query_client::init(cx);
        stores::post_store::init(cx);
        stores::cosmetic_store::init(cx);
        stores::message_store::init(cx);
        stores::profile_music_store::init(cx);
        stores::presence_refresh::init(cx);
        stores::custom_status_store::init(cx);
        stores::lyrics_store::init(cx);
        stores::navigation_store::init(cx);
        stores::network_store::init(cx);
        stores::space_store::init(cx);
        stores::recent_emoji_store::init(cx);
        stores::recent_color_store::init(cx);
        stores::draft_store::init(cx);
        stores::theme_creator_store::init(cx);
        stores::cosmetic_creator_store::init(cx);
        stores::gateway_requests::init(cx);
        stores::sound_store::init(cx);
        stores::zoom_store::init(cx);
        stores::updater_store::init(cx);
        let mut embed_events = stores::web_embed_store::init(cx);
        cx.spawn(async move |cx| {
            while let Some(event) = embed_events.recv().await {
                cx.update(|cx| match event {
                    stores::web_embed_store::EmbedEvent::OpenUrl(url) => cx.open_url(&url),
                    stores::web_embed_store::EmbedEvent::Loaded => cx.refresh_windows(),
                    stores::web_embed_store::EmbedEvent::Frame(key) => {
                        stores::web_embed_store::frame_ready(&key, cx)
                    }
                    stores::web_embed_store::EmbedEvent::Message { key, body } => {
                        stores::web_embed_store::push_message(key, body, cx);
                        cx.refresh_windows();
                    }
                });
            }
        })
        .detach();
        mutualzz_ui::init(cx);
        routes::login::bind_login_keys(cx);
        components::views::text_channel_view::bind_keys(cx);
        components::friends::add_friend_tab::bind_keys(cx);
        components::profile::editor::profile_editor_page::bind_keys(cx);
        components::theme_creator::bind_keys(cx);
        components::cosmetic_creator::bind_keys(cx);
        components::post::post_comments::bind_keys(cx);

        let bounds = Bounds::centered(None, size(px(1600.0), px(900.0)), cx);
        let min_size = size(px(1024.0), px(768.0));
        let main_window = cx
            .open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some(SharedString::from(t(
                            "settings:minecraftBridge.liveSourceApp",
                        ))),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(min_size),
                    app_id: windows::app_id(),
                    ..Default::default()
                },
                |window, cx| {
                    stores::zoom_store::apply_saved(window, cx);
                    windows::register_main_window(window, cx);
                    contexts::app_theme::follow_system_theme(window, cx);
                    cx.new(|cx| AppRoot::new(gateway_url, api_url, cdn_url, window, cx))
                },
            )
            .unwrap();
        tray::init(cx);
        main_process::updater::report_healthy_launch(cx);
        if let Some(link) = startup_deep_link {
            let _ = main_window.update(cx, |root, window, cx| {
                root.handle_deep_link(link, window, cx);
            });
        }
        cx.spawn(async move |cx| {
            while let Some(second_instance) = second_instances.recv().await {
                cx.update(|cx| {
                    windows::focus_main_window(cx);
                    if let Some(link) = second_instance.deep_link {
                        let _ = main_window.update(cx, |root, window, cx| {
                            root.handle_deep_link(link, window, cx);
                        });
                    }
                });
            }
        })
        .detach();
        cx.spawn(async move |cx| {
            while let Some(link) = opened_links.recv().await {
                cx.update(|cx| {
                    windows::focus_main_window(cx);
                    let _ = main_window.update(cx, |root, window, cx| {
                        root.handle_deep_link(link, window, cx);
                    });
                });
            }
        })
        .detach();
        cx.activate(true);
    });
}
