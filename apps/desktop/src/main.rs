mod chat;
mod login;
mod message_pane;
mod token_store;

use gpui::{
    App, Bounds, Context, Entity, SharedString, Subscription, Window, WindowBounds, WindowOptions,
    prelude::*, px, size,
};
use gpui_platform::application;
use mutualzz_client::RestClient;

use crate::chat::{ChatEvent, ChatView};
use crate::login::{LoggedIn, LoginView};

const SESSION_EXPIRED_NOTICE: &str = "Your session has expired. Log in again.";

enum Screen {
    Login(Entity<LoginView>),
    Chat(Entity<ChatView>),
}

struct AppRoot {
    gateway_url: String,
    api_url: String,
    screen: Screen,
    _screen_subscription: Subscription,
}

impl AppRoot {
    fn new(
        gateway_url: String,
        api_url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let saved_session = token_store::load().and_then(|token| {
            RestClient::new(api_url.clone(), &token)
                .ok()
                .map(|rest| (token, rest))
        });

        let (screen, screen_subscription) = match saved_session {
            Some((token, rest)) => Self::chat_screen(&gateway_url, token, rest, window, cx),
            None => Self::login_screen(&api_url, None, window, cx),
        };

        Self {
            gateway_url,
            api_url,
            screen,
            _screen_subscription: screen_subscription,
        }
    }

    fn login_screen(
        api_url: &str,
        notice: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Screen, Subscription) {
        let login_view = cx.new(|cx| LoginView::new(api_url.to_owned(), notice, window, cx));
        let subscription = cx.subscribe_in(
            &login_view,
            window,
            |root, _login_view, event: &LoggedIn, window, cx| {
                root.on_logged_in(event.token.clone(), window, cx);
            },
        );
        (Screen::Login(login_view), subscription)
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
        let rest = match RestClient::new(self.api_url.clone(), &token) {
            Ok(rest) => rest,
            Err(error) => {
                eprintln!("failed to create REST client: {error:#}");
                return;
            }
        };
        token_store::save(&token);
        let (screen, subscription) = Self::chat_screen(&self.gateway_url, token, rest, window, cx);
        self.screen = screen;
        self._screen_subscription = subscription;
        cx.notify();
    }

    fn on_chat_event(&mut self, event: &ChatEvent, window: &mut Window, cx: &mut Context<Self>) {
        let notice = match event {
            ChatEvent::LoggedOut => None,
            ChatEvent::SessionExpired => Some(SharedString::from(SESSION_EXPIRED_NOTICE)),
        };
        token_store::clear();
        mutualzz_ui::set_theme(None, cx);
        let (screen, subscription) = Self::login_screen(&self.api_url, notice, window, cx);
        self.screen = screen;
        self._screen_subscription = subscription;
        cx.notify();
    }
}

impl Render for AppRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        match &self.screen {
            Screen::Login(login_view) => login_view.clone().into_any_element(),
            Screen::Chat(chat_view) => chat_view.clone().into_any_element(),
        }
    }
}

fn main() {
    let gateway_url =
        std::env::var("MUTUALZZ_GATEWAY_URL").unwrap_or_else(|_| "ws://localhost:4000".to_owned());
    let api_url =
        std::env::var("MUTUALZZ_API_URL").unwrap_or_else(|_| "http://localhost:3000".to_owned());

    application().run(move |cx: &mut App| {
        gpui_tokio::init(cx);
        mutualzz_ui::init(cx);
        login::bind_login_keys(cx);
        message_pane::bind_keys(cx);

        let bounds = Bounds::centered(None, size(px(1100.0), px(700.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| AppRoot::new(gateway_url, api_url, window, cx)),
        )
        .unwrap();
        cx.activate(true);
    });
}
