mod chat;
mod login;
mod text_input;

use gpui::{
    App, Bounds, Context, Entity, Subscription, Window, WindowBounds, WindowOptions, prelude::*,
    px, size,
};
use gpui_platform::application;
use mutualzz_client::RestClient;

use crate::chat::ChatView;
use crate::login::{LoggedIn, LoginView};

enum Screen {
    Login(Entity<LoginView>),
    Chat(Entity<ChatView>),
}

struct AppRoot {
    gateway_url: String,
    api_url: String,
    screen: Screen,
    _login_subscription: Option<Subscription>,
}

impl AppRoot {
    fn new(
        gateway_url: String,
        api_url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let login_view = cx.new(|cx| LoginView::new(api_url.clone(), window, cx));
        let login_subscription =
            cx.subscribe(&login_view, |root, _login_view, event: &LoggedIn, cx| {
                root.show_chat(event.token.clone(), cx);
            });

        Self {
            gateway_url,
            api_url,
            screen: Screen::Login(login_view),
            _login_subscription: Some(login_subscription),
        }
    }

    fn show_chat(&mut self, token: String, cx: &mut Context<Self>) {
        let rest = match RestClient::new(self.api_url.clone(), &token) {
            Ok(rest) => rest,
            Err(error) => {
                eprintln!("failed to create REST client: {error:#}");
                return;
            }
        };
        let gateway_url = self.gateway_url.clone();
        self.screen = Screen::Chat(cx.new(|cx| ChatView::new(gateway_url, token, rest, cx)));
        self._login_subscription = None;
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
        text_input::bind_text_input_keys(cx);
        login::bind_login_keys(cx);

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
