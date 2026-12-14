use mutualzz_client::auth::ConnectionCallback;
use url::Url;

pub const SCHEME: &str = "mutualzz";
#[cfg(not(any(windows, target_os = "macos")))]
const SCHEME_HANDLER_FILE: &str = "mutualzz-url-handler.desktop";
const REGISTER_IN_DEV_VARIABLE: &str = "MUTUALZZ_REGISTER_PROTOCOL";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeepLink {
    Invite(String),
    DiscordCallback { code: String, state: String },
    DiscordDenied { error: String, state: String },
    ConnectionsCallback(ConnectionCallback),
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
        "auth" if trimmed_path(&url) == "discord" => {
            let Some(state) = query_value(&url, "state") else {
                return unsupported();
            };
            match (query_value(&url, "error"), query_value(&url, "code")) {
                (Some(error), _) => Some(DeepLink::DiscordDenied { error, state }),
                (None, Some(code)) => Some(DeepLink::DiscordCallback { code, state }),
                (None, None) => unsupported(),
            }
        }
        "connections" => match query_value(&url, "state") {
            Some(state) => Some(DeepLink::ConnectionsCallback(ConnectionCallback {
                state,
                code: query_value(&url, "code"),
                iss: query_value(&url, "iss"),
                openid: url
                    .query_pairs()
                    .filter(|(name, _value)| name.starts_with("openid."))
                    .map(|(name, value)| (name.into_owned(), value.into_owned()))
                    .collect(),
            })),
            None => unsupported(),
        },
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

#[cfg(not(any(windows, target_os = "macos")))]
pub fn register_protocol_client() {
    if !should_register() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("protocol-registration".to_owned())
        .spawn(|| {
            if let Err(error) = register_scheme_handler() {
                eprintln!("failed to register the {SCHEME}:// protocol: {error}");
            }
        });
}

#[cfg(not(any(windows, target_os = "macos")))]
fn register_scheme_handler() -> std::io::Result<()> {
    use crate::main_process::desktop_entry::{DesktopEntry, app_executable};

    let Some(applications) = dirs::data_dir().map(|directory| directory.join("applications"))
    else {
        return Ok(());
    };
    let executable = app_executable()?;
    let mime_type = format!("x-scheme-handler/{SCHEME}");
    DesktopEntry {
        name: "Mutualzz",
        executable: &executable,
        argument: Some("%u"),
        extra_lines: &["NoDisplay=true", &format!("MimeType={mime_type};")],
    }
    .write(&applications.join(SCHEME_HANDLER_FILE))?;
    let status = std::process::Command::new("xdg-mime")
        .args(["default", SCHEME_HANDLER_FILE, &mime_type])
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("xdg-mime {status}")))
    }
}

#[cfg(target_os = "macos")]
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
            parse_deep_link("mutualzz://auth/discord?code=abc&state=app-1"),
            Some(DeepLink::DiscordCallback {
                code: "abc".to_owned(),
                state: "app-1".to_owned()
            })
        );
        assert_eq!(
            parse_deep_link("mutualzz://auth/discord?error=access_denied&state=app-1"),
            Some(DeepLink::DiscordDenied {
                error: "access_denied".to_owned(),
                state: "app-1".to_owned()
            })
        );
        assert_eq!(
            parse_deep_link("mutualzz://connections/callback?code=abc&state=app-1"),
            Some(DeepLink::ConnectionsCallback(ConnectionCallback {
                state: "app-1".to_owned(),
                code: Some("abc".to_owned()),
                ..ConnectionCallback::default()
            }))
        );
    }

    #[test]
    fn steam_parameters_are_decoded_once() {
        let Some(DeepLink::ConnectionsCallback(callback)) = parse_deep_link(
            "mutualzz://connections/callback?provider=steam&state=app-1&openid.sig=a%2Bb%3D&openid.claimed_id=https%3A%2F%2Fsteamcommunity.com%2Fopenid%2Fid%2F1",
        ) else {
            panic!("expected a connections callback");
        };
        assert_eq!(callback.openid["openid.sig"], "a+b=");
        assert_eq!(
            callback.openid["openid.claimed_id"],
            "https://steamcommunity.com/openid/id/1"
        );
        assert_eq!(callback.openid.len(), 2);
    }

    #[test]
    fn links_never_carry_a_session() {
        for link in [
            "mutualzz://auth?token=other",
            "mutualzz://auth/discord?token=secret",
            "mutualzz://auth/discord?pending=abc",
            "mutualzz://auth/discord?linked=1",
            "mutualzz://connections/connected",
        ] {
            assert_eq!(
                parse_deep_link(link),
                Some(DeepLink::Unsupported(link.to_owned()))
            );
        }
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
