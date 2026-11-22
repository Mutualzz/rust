use url::Url;

pub const SCHEME: &str = "mutualzz";
const REGISTER_IN_DEV_VARIABLE: &str = "MUTUALZZ_REGISTER_PROTOCOL";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLink {
    Invite(String),
    AuthToken(String),
    DiscordLinked,
    DiscordPending(String),
    DiscordAuthError,
    DiscordImport(String),
    ConnectionsConnected,
    Unsupported(String),
}

pub fn find_deep_link(arguments: impl IntoIterator<Item = String>) -> Option<String> {
    let prefix = format!("{SCHEME}://");
    arguments
        .into_iter()
        .find(|argument| argument.starts_with(&prefix))
}

fn trimmed_path(url: &Url) -> String {
    url.path().trim_start_matches('/').to_owned()
}

fn query_value(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find(|(name, _value)| name == key)
        .map(|(_name, value)| value.into_owned())
}

pub fn parse_deep_link(link: &str) -> Option<DeepLink> {
    let url = Url::parse(link).ok()?;
    let unsupported = || Some(DeepLink::Unsupported(link.to_owned()));
    match url.host_str()? {
        "invite" => Some(DeepLink::Invite(trimmed_path(&url))),
        "auth" => {
            if let Some(token) = query_value(&url, "token") {
                return Some(DeepLink::AuthToken(token));
            }
            if trimmed_path(&url) != "discord" {
                return unsupported();
            }
            if let Some(pending_id) = query_value(&url, "pending") {
                Some(DeepLink::DiscordPending(pending_id))
            } else if query_value(&url, "linked").is_some() {
                Some(DeepLink::DiscordLinked)
            } else if let Some(guild_id) = query_value(&url, "import") {
                Some(DeepLink::DiscordImport(guild_id))
            } else if query_value(&url, "error").is_some() {
                Some(DeepLink::DiscordAuthError)
            } else {
                unsupported()
            }
        }
        "connections" => Some(DeepLink::ConnectionsConnected),
        _ => unsupported(),
    }
}

fn should_register() -> bool {
    !cfg!(debug_assertions) || std::env::var_os(REGISTER_IN_DEV_VARIABLE).is_some()
}

#[cfg(windows)]
pub fn register_protocol_client() {
    use crate::main_process::registry;
    if !should_register() {
        return;
    }
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let root = format!("Software\\Classes\\{SCHEME}");
    let command = format!("\"{}\" \"%1\"", executable.display());
    let registered = registry::set_string(&root, None, &format!("URL:{SCHEME}"))
        && registry::set_string(&root, Some("URL Protocol"), "")
        && registry::set_string(&format!("{root}\\shell\\open\\command"), None, &command);
    if !registered {
        eprintln!("failed to register the {SCHEME}:// protocol");
    }
}

#[cfg(not(windows))]
pub fn register_protocol_client() {
    let _ = should_register();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_and_auth_links_parse_like_electron() {
        assert_eq!(
            parse_deep_link("mutualzz://invite/abc123"),
            Some(DeepLink::Invite("abc123".to_owned()))
        );
        assert_eq!(
            parse_deep_link("mutualzz://auth/discord?token=secret"),
            Some(DeepLink::AuthToken("secret".to_owned()))
        );
        assert_eq!(
            parse_deep_link("mutualzz://auth?token=other"),
            Some(DeepLink::AuthToken("other".to_owned()))
        );
        assert_eq!(
            parse_deep_link("mutualzz://connections/connected"),
            Some(DeepLink::ConnectionsConnected)
        );
        assert_eq!(
            parse_deep_link("mutualzz://auth/discord?linked=1"),
            Some(DeepLink::DiscordLinked)
        );
        assert_eq!(
            parse_deep_link("mutualzz://auth/discord?error=cancelled"),
            Some(DeepLink::DiscordAuthError)
        );
        assert_eq!(
            parse_deep_link("mutualzz://auth/discord?import=42"),
            Some(DeepLink::DiscordImport("42".to_owned()))
        );
        assert_eq!(
            parse_deep_link("mutualzz://auth/discord?pending=abc"),
            Some(DeepLink::DiscordPending("abc".to_owned()))
        );
    }

    #[test]
    fn deep_link_is_found_among_arguments() {
        let arguments = ["app.exe".to_owned(), "mutualzz://invite/x".to_owned()];
        assert_eq!(
            find_deep_link(arguments),
            Some("mutualzz://invite/x".to_owned())
        );
    }
}
