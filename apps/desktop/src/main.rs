mod assets;
mod components;
mod contexts;
mod fonts;
mod i18n;
mod main_process;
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
use mutualzz_client::RestClient;
use mutualzz_i18n::t;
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
use crate::routes::login::{LoginEvent, LoginView, auth_toast_host};
use crate::routes::register::{RegisterEvent, RegisterView};
use crate::routes::register_discord::{DiscordRegistered, RegisterDiscordView};
use crate::storages::token_storage;

enum Screen {
    Login(Entity<LoginView>),
    Register(Entity<RegisterView>),
    RegisterDiscord(Entity<RegisterDiscordView>),
    Chat(Entity<ChatView>),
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
        let saved_session = token_storage::load().and_then(|token| {
            RestClient::new(api_url.clone(), cdn_url.clone(), &token)
                .ok()
                .map(|rest| (token, rest))
        });

        let (screen, screen_subscription) = match saved_session {
            Some((token, rest)) => Self::chat_screen(&gateway_url, token, rest, window, cx),
            None => Self::login_screen(&api_url, &cdn_url, None, window, cx),
        };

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
        Self {
            focus_handle,
            editable_menu,
            link_modal,
            gateway_url,
            api_url,
            cdn_url,
            screen,
            handled_deep_links: HashSet::new(),
            pending_invite: None,
            last_danger_color: None,
            applied_icon: None,
            _screen_subscription: screen_subscription,
        }
    }

    fn login_screen(
        api_url: &str,
        cdn_url: &str,
        notice: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Screen, Subscription) {
        let toast_host = auth_toast_host(api_url, cdn_url, cx);
        let login_view =
            cx.new(|cx| LoginView::new(api_url.to_owned(), toast_host, notice, window, cx));
        let subscription = cx.subscribe_in(
            &login_view,
            window,
            |root, _login_view, event: &LoginEvent, window, cx| match event {
                LoginEvent::LoggedIn(token) => root.on_logged_in(token.clone(), window, cx),
                LoginEvent::OpenRegister => root.show_register(window, cx),
            },
        );
        (Screen::Login(login_view), subscription)
    }

    fn show_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (screen, subscription) =
            Self::login_screen(&self.api_url, &self.cdn_url, None, window, cx);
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.screen, Screen::Chat(_)) {
            return;
        }
        let toast_host = auth_toast_host(&self.api_url, &self.cdn_url, cx);
        let api_url = self.api_url.clone();
        let view = cx.new(|cx| RegisterDiscordView::new(api_url, pending_id, toast_host, cx));
        self._screen_subscription = cx.subscribe_in(
            &view,
            window,
            |root, _view, event: &DiscordRegistered, window, cx| {
                root.on_logged_in(event.0.clone(), window, cx);
            },
        );
        self.screen = Screen::RegisterDiscord(view);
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
        let (screen, subscription) = Self::chat_screen(&self.gateway_url, token, rest, window, cx);
        self.screen = screen;
        self._screen_subscription = subscription;
        if let Some(code) = self.pending_invite.take() {
            self.open_invite(code, cx);
        }
        cx.notify();
    }

    fn open_invite(&mut self, code: String, cx: &mut Context<Self>) {
        match &self.screen {
            Screen::Chat(chat_view) => {
                chat_view.update(cx, |chat_view, cx| chat_view.open_invite(code, cx));
            }
            Screen::Login(_) | Screen::Register(_) | Screen::RegisterDiscord(_) => {
                self.pending_invite = Some(code)
            }
        }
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
        let Some(route) = mutualzz_client::navigation::AppRoute::parse(&path) else {
            return;
        };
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
            Some(DeepLink::Invite(code)) => self.open_invite(code, cx),
            Some(DeepLink::AuthToken(token)) => self.on_logged_in(token, window, cx),
            Some(DeepLink::ConnectionsConnected) => self.with_chat(cx, |chat, cx| {
                chat.handle_connections_connected(cx);
            }),
            Some(DeepLink::DiscordLinked) => self.with_chat(cx, |chat, cx| {
                chat.handle_discord_linked(cx);
            }),
            Some(DeepLink::DiscordImport(guild_id)) => self.with_chat(cx, |chat, cx| {
                chat.handle_discord_import_return(guild_id, cx);
            }),
            Some(DeepLink::DiscordPending(pending_id)) => {
                self.show_register_discord(pending_id, window, cx)
            }
            Some(DeepLink::DiscordAuthError) => {
                if matches!(self.screen, Screen::Chat(_)) {
                    self.with_chat(cx, |chat, cx| chat.handle_discord_auth_error(cx));
                } else {
                    components::toast::show_error(t("settings:discordAuth.error"), cx);
                }
            }
            Some(DeepLink::Unsupported(link)) => eprintln!("deep link not supported yet: {link}"),
            None => eprintln!("failed to handle deep link: {link}"),
        }
    }

    fn on_chat_event(&mut self, event: &ChatEvent, window: &mut Window, cx: &mut Context<Self>) {
        let notice = match event {
            ChatEvent::LoggedOut => None,
            ChatEvent::SessionExpired => Some(SharedString::from(mutualzz_i18n::t(
                "common:errors.sessionExpired",
            ))),
        };
        token_storage::clear();
        stores::query_client::clear(cx);
        stores::message_store::clear(cx);
        apply_user_theme(None, cx);
        let (screen, subscription) =
            Self::login_screen(&self.api_url, &self.cdn_url, notice, window, cx);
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
        };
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
        .child(WindowTitleBar::new(chat_view))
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

fn main() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let _ = dotenvy::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/.env"));

    let gateway_url =
        std::env::var("GATEWAY_URL").unwrap_or_else(|_| "ws://localhost:4000".to_owned());
    let api_url = std::env::var("API_URL").unwrap_or_else(|_| "http://localhost:3000".to_owned());
    let cdn_url = std::env::var("CDN_URL").unwrap_or_else(|_| "http://localhost:3001".to_owned());

    let startup_deep_link = protocols::find_deep_link(std::env::args());
    let mut second_instances =
        match main_process::request_single_instance_lock(startup_deep_link.as_deref()) {
            InstanceLock::Primary(receiver) => receiver,
            InstanceLock::Secondary => return,
        };

    let http_client = ReqwestClient::user_agent("MutualzzDesktop/0.1")
        .expect("failed to create HTTP client for images");

    application()
        .with_assets(PhosphorAssets::with_fallback(assets::AppAssets))
        .with_http_client(Arc::new(http_client))
        .run(move |cx: &mut App| {
            gpui_tokio::init(cx);
            main_process::rpc::init(cx);
            windows::init(cx);
            main_process::badge::init(cx);
            protocols::register_protocol_client();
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
            stores::message_store::init(cx);
            stores::profile_music_store::init(cx);
            stores::presence_refresh::init(cx);
            stores::custom_status_store::init(cx);
            stores::lyrics_store::init(cx);
            stores::navigation_store::init(cx);
            stores::network_store::init(cx);
            stores::space_store::init(cx);
            stores::recent_emoji_store::init(cx);
            stores::draft_store::init(cx);
            stores::theme_creator_store::init(cx);
            stores::gateway_requests::init(cx);
            stores::sound_store::init(cx);
            stores::zoom_store::init(cx);
            let mut embed_events = stores::web_embed_store::init(cx);
            cx.spawn(async move |cx| {
                while let Some(event) = embed_events.recv().await {
                    cx.update(|cx| match event {
                        stores::web_embed_store::EmbedEvent::OpenUrl(url) => cx.open_url(&url),
                        stores::web_embed_store::EmbedEvent::Loaded => cx.refresh_windows(),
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
                        ..Default::default()
                    },
                    |window, cx| {
                        stores::zoom_store::apply_saved(window, cx);
                        windows::register_main_window(window, cx);
                        cx.new(|cx| AppRoot::new(gateway_url, api_url, cdn_url, window, cx))
                    },
                )
                .unwrap();
            tray::init(cx);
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
            cx.activate(true);
        });
}
