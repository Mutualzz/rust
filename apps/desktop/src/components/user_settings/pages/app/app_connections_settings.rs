use mutualzz_i18n::t;
use std::rc::Rc;

use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::settings::connections::{
    CONNECTIONS_RETURN_TO, ConnectionProvider, ConnectionsHealth, FALLBACK_CONNECTION_PROVIDERS,
    ProviderConnection, connection_error_message, fallback_connections,
};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, DividerProps, PaperProps, PaperVariant, StyledTypography,
    Surface, divider,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::modals::disconnect_connection_confirm::{
    DisconnectConnectionConfirmProps, disconnect_connection_confirm,
};
use crate::components::paper::{self, paper};
use crate::components::user_settings::settings_field::{ToggleRowProps, settings_toggle_row_with};
use crate::components::user_settings::{SettingsToast, ToastHandler};
use crate::stores::query_client;

const TITLE_SIZE: f32 = 20.0;
const DIVIDER_OPACITY: f32 = 0.5;
const CARD_RADIUS: f32 = 10.0;
const PROVIDER_ICON_SIZE: f32 = 28.0;
const SKELETON_OPACITY: f32 = 0.45;
const SKELETON_MIN_HEIGHT: f32 = 72.0;

pub const USER_CONNECTIONS_QUERY_KEY: &[&str] = &["user-connections"];
const CONNECTIONS_HEALTH_QUERY_KEY: &[&str] = &["connections-health"];
const CONNECTIONS_STALE_TIME: Duration = Duration::from_secs(30);
const HEALTH_STALE_TIME: Duration = Duration::from_secs(120);

fn connections_key() -> QueryKey {
    QueryKey::new(USER_CONNECTIONS_QUERY_KEY.iter().copied())
}

fn health_key() -> QueryKey {
    QueryKey::new(CONNECTIONS_HEALTH_QUERY_KEY.iter().copied())
}

pub type DiscordUnlinked = Rc<dyn Fn(&mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum DisconnectTarget {
    Discord,
    Provider(ConnectionProvider),
}

pub struct ConnectionsState {
    rest: RestClient,
    toast: ToastHandler,
    connecting: Option<ConnectionProvider>,
    disconnecting: Option<ConnectionProvider>,
    sharing: bool,
    confirm: Option<DisconnectTarget>,
    confirm_pending: bool,
}

impl ConnectionsState {
    fn new(rest: RestClient, toast: ToastHandler, cx: &mut Context<Self>) -> Self {
        let mut state = Self {
            rest,
            toast,
            connecting: None,
            disconnecting: None,
            sharing: false,
            confirm: None,
            confirm_pending: false,
        };
        state.fetch_providers(cx);
        state.fetch_health(cx);
        state
    }

    fn fetch_providers(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        query_client::ensure(
            &connections_key(),
            QueryOptions::stale_after(CONNECTIONS_STALE_TIME),
            move || {
                let rest = rest.clone();
                async move { rest.connections().await }
            },
            cx,
        );
    }

    fn fetch_health(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        query_client::ensure(
            &health_key(),
            QueryOptions::stale_after(HEALTH_STALE_TIME),
            move || {
                let rest = rest.clone();
                async move { rest.connections_health().await }
            },
            cx,
        );
    }

    fn connect(&mut self, provider: ConnectionProvider, cx: &mut Context<Self>) {
        self.connecting = Some(provider);
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.connection_oauth_url(provider, CONNECTIONS_RETURN_TO)
                .await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.connecting = None;
                match result {
                    Ok(url) => cx.open_url(&url),
                    Err(error) => {
                        let message = error.to_string();
                        let toast = state.toast.clone();
                        toast(
                            SettingsToast::Error(connection_error_message(
                                Some(&message),
                                &t("settings:connections.connectError"),
                            )),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn share(
        &mut self,
        provider: ConnectionProvider,
        share_on_profile: bool,
        cx: &mut Context<Self>,
    ) {
        self.sharing = true;
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.share_connection(provider, share_on_profile).await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.sharing = false;
                if result.is_ok() {
                    query_client::invalidate(USER_CONNECTIONS_QUERY_KEY, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn link_discord(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move { rest.discord_link_url().await });
        cx.spawn(async move |_state, cx| {
            if let Ok(url) = request.await {
                cx.update(|cx| cx.open_url(&url));
            }
        })
        .detach();
    }

    fn confirm_disconnect(&mut self, on_discord_unlinked: DiscordUnlinked, cx: &mut Context<Self>) {
        let Some(target) = self.confirm else {
            return;
        };
        self.confirm_pending = true;
        if let DisconnectTarget::Provider(provider) = target {
            self.disconnecting = Some(provider);
        }
        cx.notify();
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            match target {
                DisconnectTarget::Discord => rest.unlink_discord().await,
                DisconnectTarget::Provider(provider) => rest.disconnect_connection(provider).await,
            }
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.confirm_pending = false;
                state.disconnecting = None;
                if result.is_ok() {
                    state.confirm = None;
                    match target {
                        DisconnectTarget::Discord => on_discord_unlinked(cx),
                        DisconnectTarget::Provider(_) => {
                            query_client::invalidate(USER_CONNECTIONS_QUERY_KEY, cx)
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn provider_icon(provider: ConnectionProvider) -> Icon {
    Icon::new(match provider {
        ConnectionProvider::Github => IconName::GithubLogo,
        ConnectionProvider::Twitch => IconName::TwitchLogo,
        ConnectionProvider::Steam => IconName::SteamLogo,
    })
    .weight(Weight::Fill)
    .size(px(PROVIDER_ICON_SIZE))
}

fn card(cx: &App) -> Surface {
    paper(
        PaperProps {
            variant: PaperVariant::Outlined,
            ..paper::default_props()
        },
        cx,
    )
    .rounded(px(CARD_RADIUS))
    .py(theme_spacing(2.5))
    .px(theme_spacing(4.0))
}

fn identity(icon: Icon, name: SharedString, status: SharedString, cx: &App) -> gpui::Div {
    let muted = cx.theme().typography.colors.muted;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(theme_spacing(2.0))
        .min_w_0()
        .child(icon)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .min_w_0()
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .child(name),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(muted)
                        .child(status),
                ),
        )
}

fn provider_text(provider: ConnectionProvider, field: &str) -> String {
    t(&format!(
        "settings:connections.{}.{field}",
        provider.as_str()
    ))
}

fn connection_status(connection: &ProviderConnection) -> SharedString {
    if connection.connected {
        match connection.display_name.as_deref() {
            Some(name) if !name.is_empty() => name.to_owned().into(),
            _ => provider_text(connection.provider, "connected").into(),
        }
    } else if connection.available {
        provider_text(connection.provider, "disconnected").into()
    } else {
        t("settings:connections.notConfigured").into()
    }
}

fn provider_card(
    state: &Entity<ConnectionsState>,
    connection: ProviderConnection,
    connecting: Option<ConnectionProvider>,
    disconnecting: Option<ConnectionProvider>,
    sharing: bool,
    cx: &App,
) -> AnyElement {
    let provider = connection.provider;
    let muted = cx.theme().typography.colors.muted;
    let danger = cx.theme().colors.danger;
    let id = provider.as_str();
    let connect_state = state.clone();
    let action: AnyElement = if connection.connected {
        let disconnect_state = state.clone();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .children(connection.external_url.clone().map(|url| {
                Button::new(
                    SharedString::from(format!("connection-open-{id}")),
                    t("settings:connections.openProfile"),
                    ButtonProps {
                        variant: Variant::Plain,
                        size: SizeValue::Size(Size::Sm),
                        ..button::default_props()
                    },
                )
                .start_decorator(Icon::new(IconName::ArrowSquareOut))
                .on_click(move |_event, _window, cx| cx.open_url(&url))
            }))
            .child(
                Button::new(
                    SharedString::from(format!("connection-disconnect-{id}")),
                    provider_text(provider, "disconnect"),
                    ButtonProps {
                        variant: Variant::Outlined,
                        color: Color::Danger.into(),
                        disabled: disconnecting == Some(provider),
                        ..button::default_props()
                    },
                )
                .on_click(move |_event, _window, cx| {
                    disconnect_state.update(cx, |state, cx| {
                        state.confirm = Some(DisconnectTarget::Provider(provider));
                        cx.notify();
                    });
                }),
            )
            .into_any_element()
    } else if connection.available {
        Button::new(
            SharedString::from(format!("connection-connect-{id}")),
            provider_text(provider, "connect"),
            ButtonProps {
                variant: Variant::Solid,
                disabled: connecting == Some(provider),
                ..button::default_props()
            },
        )
        .on_click(move |_event, _window, cx| {
            connect_state.update(cx, |state, cx| state.connect(provider, cx));
        })
        .into_any_element()
    } else {
        div()
            .typography(TypographyLevel::BodySm)
            .text_color(muted)
            .child(t("settings:connections.unavailable"))
            .into_any_element()
    };
    let expired = connection.connected && connection.expired == Some(true);
    let reconnect_state = state.clone();
    let share_state = state.clone();
    card(cx)
        .flex_col()
        .gap(theme_spacing(2.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(identity(
                    provider_icon(provider),
                    provider_text(provider, "name").into(),
                    connection_status(&connection),
                    cx,
                ))
                .child(action),
        )
        .when(expired, |card| {
            card.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(theme_spacing(2.0))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(danger)
                            .child(t("settings:connections.expired")),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("connection-reconnect-{id}")),
                            t("settings:connections.reconnect"),
                            ButtonProps {
                                variant: Variant::Solid,
                                size: SizeValue::Size(Size::Sm),
                                disabled: connecting == Some(provider),
                                ..button::default_props()
                            },
                        )
                        .on_click(move |_event, _window, cx| {
                            reconnect_state.update(cx, |state, cx| state.connect(provider, cx));
                        }),
                    ),
            )
        })
        .when(connection.connected, |card| {
            card.child(settings_toggle_row_with(
                SharedString::from(format!("connection-share-{id}")),
                ToggleRowProps {
                    title: t("settings:connections.showOnProfile").into(),
                    description: Some(t("settings:connections.showOnProfileDescription").into()),
                    checked: connection.share_on_profile,
                    disabled: sharing,
                    before_switch: None,
                    description_danger: None,
                },
                move |checked, _window, cx| {
                    share_state.update(cx, |state, cx| state.share(provider, checked, cx));
                },
                cx,
            ))
        })
        .into_any_element()
}

fn skeleton_card(provider: ConnectionProvider, cx: &App) -> AnyElement {
    card(cx)
        .flex_col()
        .gap(theme_spacing(2.0))
        .opacity(SKELETON_OPACITY)
        .min_h(px(SKELETON_MIN_HEIGHT))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(2.0))
                .child(provider_icon(provider))
                .child(
                    div()
                        .typography(TypographyLevel::BodyMd)
                        .font_weight(FontWeight::BOLD)
                        .child(provider_text(provider, "name")),
                ),
        )
        .into_any_element()
}

pub struct ConnectionsProps {
    pub rest: RestClient,
    pub toast: ToastHandler,
    pub discord_linked: bool,
    pub on_discord_unlinked: DiscordUnlinked,
}

pub fn app_connections_settings(
    props: ConnectionsProps,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ConnectionsProps {
        rest,
        toast,
        discord_linked,
        on_discord_unlinked,
    } = props;
    let state = window.use_keyed_state("connections-state", cx, move |_window, cx| {
        ConnectionsState::new(rest, toast, cx)
    });
    let snapshot = state.read(cx);
    let connecting = snapshot.connecting;
    let disconnecting = snapshot.disconnecting;
    let sharing = snapshot.sharing;
    let confirm = snapshot.confirm;
    let confirm_pending = snapshot.confirm_pending;
    let providers = query_client::data::<Vec<ProviderConnection>>(&connections_key(), cx)
        .cloned()
        .or_else(|| {
            query_client::state(&connections_key(), cx)
                .is_error()
                .then(|| {
                    fallback_connections(query_client::data::<ConnectionsHealth>(&health_key(), cx))
                })
        });

    let link_state = state.clone();
    let unlink_state = state.clone();
    let discord_action = if discord_linked {
        Button::new(
            "connection-discord-unlink",
            t("settings:discord.unlinkDiscord"),
            ButtonProps {
                variant: Variant::Outlined,
                color: Color::Danger.into(),
                ..button::default_props()
            },
        )
        .on_click(move |_event, _window, cx| {
            unlink_state.update(cx, |state, cx| {
                state.confirm = Some(DisconnectTarget::Discord);
                cx.notify();
            });
        })
    } else {
        Button::new(
            "connection-discord-link",
            t("settings:discord.linkDiscord"),
            ButtonProps {
                variant: Variant::Solid,
                ..button::default_props()
            },
        )
        .on_click(move |_event, _window, cx| {
            link_state.update(cx, |state, cx| state.link_discord(cx));
        })
    };
    let discord_card = card(cx)
        .flex_row()
        .items_center()
        .justify_between()
        .child(identity(
            Icon::new(IconName::DiscordLogo)
                .weight(Weight::Fill)
                .size(px(PROVIDER_ICON_SIZE)),
            t("settings:minecraftBridge.liveSourceDiscord").into(),
            if discord_linked {
                t("settings:connections.discord.linked").into()
            } else {
                t("settings:connections.discord.unlinked").into()
            },
            cx,
        ))
        .child(discord_action);

    let provider_cards: Vec<AnyElement> = match providers {
        None => FALLBACK_CONNECTION_PROVIDERS
            .into_iter()
            .map(|provider| skeleton_card(provider, cx))
            .collect(),
        Some(providers) => providers
            .into_iter()
            .map(|connection| {
                provider_card(&state, connection, connecting, disconnecting, sharing, cx)
            })
            .collect(),
    };

    let confirm_modal = confirm.map(|target| {
        let name: SharedString = match target {
            DisconnectTarget::Discord => t("settings:minecraftBridge.liveSourceDiscord").into(),
            DisconnectTarget::Provider(provider) => provider_text(provider, "name").into(),
        };
        let close_state = state.clone();
        let confirm_state = state.clone();
        disconnect_connection_confirm(
            DisconnectConnectionConfirmProps {
                name,
                pending: confirm_pending,
                on_close: Rc::new(move |_window, cx| {
                    close_state.update(cx, |state, cx| {
                        state.confirm = None;
                        cx.notify();
                    });
                }),
                on_confirm: Rc::new(move |_window, cx| {
                    let on_discord_unlinked = on_discord_unlinked.clone();
                    confirm_state.update(cx, |state, cx| {
                        state.confirm_disconnect(on_discord_unlinked, cx);
                    });
                }),
            },
            window,
            cx,
        )
    });

    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(7.5))
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(5.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .child(
                    div()
                        .text_size(px(TITLE_SIZE))
                        .child(t("settings:connections.title")),
                )
                .child(divider(DividerProps::default(), cx).opacity(DIVIDER_OPACITY))
                .child(discord_card)
                .children(provider_cards),
        )
        .children(confirm_modal)
        .into_any_element()
}
