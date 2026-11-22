use serde::{Deserialize, Serialize};

pub const CONNECTIONS_RETURN_TO: &str = "mutualzz://connections/connected";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionProvider {
    Github,
    Twitch,
    Steam,
}

pub const FALLBACK_CONNECTION_PROVIDERS: [ConnectionProvider; 3] = [
    ConnectionProvider::Github,
    ConnectionProvider::Twitch,
    ConnectionProvider::Steam,
];

impl ConnectionProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Twitch => "twitch",
            Self::Steam => "steam",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Github => "GitHub",
            Self::Twitch => "Twitch",
            Self::Steam => "Steam",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConnection {
    pub provider: ConnectionProvider,
    pub available: bool,
    pub connected: bool,
    pub display_name: Option<String>,
    pub external_url: Option<String>,
    pub share_on_profile: bool,
    #[serde(default)]
    pub expired: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct ConnectionsHealth {
    #[serde(default)]
    pub github: bool,
    #[serde(default)]
    pub twitch: bool,
    #[serde(default)]
    pub steam: bool,
}

impl ConnectionsHealth {
    pub fn available(&self, provider: ConnectionProvider) -> bool {
        match provider {
            ConnectionProvider::Github => self.github,
            ConnectionProvider::Twitch => self.twitch,
            ConnectionProvider::Steam => self.steam,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UserConnections {
    pub providers: Vec<ProviderConnection>,
}

pub fn fallback_connections(health: Option<&ConnectionsHealth>) -> Vec<ProviderConnection> {
    FALLBACK_CONNECTION_PROVIDERS
        .into_iter()
        .map(|provider| ProviderConnection {
            provider,
            available: health.is_some_and(|health| health.available(provider)),
            connected: false,
            display_name: None,
            external_url: None,
            share_on_profile: true,
            expired: Some(false),
        })
        .collect()
}

pub fn connection_error_message(message: Option<&str>, fallback: &str) -> String {
    let lowered = message.unwrap_or_default().to_lowercase();
    if lowered.contains("steam") && lowered.contains("openid") {
        return "Steam sign-in failed. Try again from Connections settings.".to_owned();
    }
    if lowered.contains("twitch") && lowered.contains("redirect") {
        return "Twitch rejected the redirect URL. Check CONNECTIONS_REDIRECT_URI uses http://localhost."
            .to_owned();
    }
    if lowered.contains("revoked")
        || lowered.contains("invalid_grant")
        || lowered.contains("auth expired")
    {
        return "That account access was revoked. Reconnect to continue.".to_owned();
    }
    match message {
        Some(message) if !message.is_empty() => message.to_owned(),
        _ => fallback.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_providers_response() {
        let connections: UserConnections = serde_json::from_str(
            r#"{"providers":[{"provider":"github","available":true,"connected":true,"displayName":"octocat","externalUrl":"https://github.com/octocat","shareOnProfile":false}]}"#,
        )
        .unwrap();
        let github = &connections.providers[0];
        assert_eq!(github.provider, ConnectionProvider::Github);
        assert_eq!(github.display_name.as_deref(), Some("octocat"));
        assert!(!github.share_on_profile);
        assert_eq!(github.expired, None);
    }

    #[test]
    fn fallback_uses_health_for_availability() {
        let health = ConnectionsHealth {
            github: true,
            twitch: false,
            steam: true,
        };
        let fallback = fallback_connections(Some(&health));
        let available: Vec<bool> = fallback
            .iter()
            .map(|connection| connection.available)
            .collect();
        assert_eq!(available, vec![true, false, true]);
        assert!(
            fallback_connections(None)
                .iter()
                .all(|connection| !connection.available)
        );
    }

    #[test]
    fn error_messages_match_the_client_helper() {
        assert_eq!(
            connection_error_message(Some("Steam OpenID check failed"), "fallback"),
            "Steam sign-in failed. Try again from Connections settings."
        );
        assert_eq!(
            connection_error_message(Some("invalid_grant"), "fallback"),
            "That account access was revoked. Reconnect to continue."
        );
        assert_eq!(connection_error_message(Some("Nope"), "fallback"), "Nope");
        assert_eq!(connection_error_message(Some(""), "fallback"), "fallback");
        assert_eq!(connection_error_message(None, "fallback"), "fallback");
    }
}
