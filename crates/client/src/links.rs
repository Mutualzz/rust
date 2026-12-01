use url::Url;

const INTERNAL_HOST: &str = "mutualzz.com";
const SPOTIFY_HOST: &str = "open.spotify.com";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkAction {
    Navigate(String),
    Open(String),
    WarnUnsafe(String),
    Warn(String),
    Invalid,
}

pub fn to_spotify_uri(url: &Url) -> Option<String> {
    if url.host_str() != Some(SPOTIFY_HOST) {
        return None;
    }
    let mut parts = url.path().split('/').filter(|part| !part.is_empty());
    let (kind, id) = (parts.next()?, parts.next()?);
    Some(format!("spotify:{kind}:{id}"))
}

pub fn external_target(url: &Url) -> String {
    to_spotify_uri(url).unwrap_or_else(|| url.to_string())
}

pub fn classify_link(href: &str, skip_warning: bool) -> LinkAction {
    let Ok(url) = Url::parse(href) else {
        return LinkAction::Invalid;
    };
    let hostname = url.host_str().unwrap_or_default();
    let is_internal = hostname == INTERNAL_HOST;
    if is_internal {
        let mut path = url.path().to_owned();
        if let Some(query) = url.query() {
            path.push('?');
            path.push_str(query);
        }
        if let Some(fragment) = url.fragment() {
            path.push('#');
            path.push_str(fragment);
        }
        return LinkAction::Navigate(path);
    }
    let host = match url.port() {
        Some(port) => format!("{hostname}:{port}"),
        None => hostname.to_owned(),
    };
    let is_unsafe = url.scheme() == "http" || host.starts_with("localhost");
    let is_subdomain = hostname
        .strip_suffix(INTERNAL_HOST)
        .is_some_and(|prefix| prefix.ends_with('.'));
    let is_safe = is_subdomain && url.scheme() == "https";
    if skip_warning || is_safe {
        return LinkAction::Open(url.to_string());
    }
    if is_unsafe {
        return LinkAction::WarnUnsafe(url.to_string());
    }
    LinkAction::Warn(url.to_string())
}

const INVITE_CODE_MIN_LENGTH: usize = 3;

fn is_invite_code(code: &str) -> bool {
    code.len() >= INVITE_CODE_MIN_LENGTH
        && code.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        })
}

pub fn is_only_invite_url(content: &str) -> bool {
    let lowered = content.trim().to_ascii_lowercase();
    let original = content.trim();
    if let Some(code_start) = lowered.strip_prefix("mutualzz://invite/") {
        return is_invite_code(&original[original.len() - code_start.len()..]);
    }
    let mut rest = lowered.as_str();
    for scheme in ["https://", "http://"] {
        if let Some(stripped) = rest.strip_prefix(scheme) {
            rest = stripped;
            break;
        }
    }
    rest = rest.strip_prefix("www.").unwrap_or(rest);
    let after_host = if let Some(stripped) = rest.strip_prefix("mutualzz.com") {
        stripped
    } else if let Some(stripped) = rest.strip_prefix("localhost:") {
        let port_length = stripped.chars().take_while(char::is_ascii_digit).count();
        if port_length == 0 {
            return false;
        }
        &stripped[port_length..]
    } else {
        return false;
    };
    let Some(code) = after_host.strip_prefix("/invite/") else {
        return false;
    };
    is_invite_code(&original[original.len() - code.len()..])
}

pub fn parse_invite_code(input: &str) -> Option<String> {
    let mut rest = input;
    for scheme in ["https://", "http://"] {
        if let Some(stripped) = rest.strip_prefix(scheme) {
            rest = stripped;
            break;
        }
    }
    rest = rest.strip_prefix("www.").unwrap_or(rest);
    let code = match rest.strip_prefix("mutualzz.com/invite/") {
        Some(code) => code,
        None if rest.len() == input.len() => input,
        None => return None,
    };
    is_invite_code(code).then(|| code.to_owned())
}

pub fn should_hide_invite_url_content(content: Option<&str>, coded_link_count: usize) -> bool {
    match content {
        Some(content) if !content.is_empty() && coded_link_count > 0 => is_only_invite_url(content),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn invite_codes_parse_like_the_join_form() {
        assert_eq!(
            super::parse_invite_code("fJ2XlEuD").as_deref(),
            Some("fJ2XlEuD")
        );
        assert_eq!(
            super::parse_invite_code("https://mutualzz.com/invite/fJ2XlEuD").as_deref(),
            Some("fJ2XlEuD")
        );
        assert_eq!(
            super::parse_invite_code("www.mutualzz.com/invite/abc_def-12").as_deref(),
            Some("abc_def-12")
        );
        assert_eq!(super::parse_invite_code("ab"), None);
        assert_eq!(
            super::parse_invite_code("https://example.com/invite/fJ2XlEuD"),
            None
        );
        assert_eq!(super::parse_invite_code("fJ2X lEuD"), None);
    }

    #[test]
    fn invite_only_messages_hide_like_electron() {
        assert!(super::is_only_invite_url(
            " https://mutualzz.com/invite/AbCdEf12 "
        ));
        assert!(super::is_only_invite_url(
            "www.mutualzz.com/invite/abcdefgh"
        ));
        assert!(super::is_only_invite_url(
            "http://localhost:5173/invite/abc_def-1"
        ));
        assert!(super::is_only_invite_url("MUTUALZZ://invite/abcdefgh"));
        assert!(!super::is_only_invite_url("https://mutualzz.com/invite/ab"));
        assert!(!super::is_only_invite_url(
            "join https://mutualzz.com/invite/abcdefgh"
        ));
        assert!(!super::should_hide_invite_url_content(
            Some("https://mutualzz.com/invite/abcdefgh"),
            0
        ));
        assert!(super::should_hide_invite_url_content(
            Some("https://mutualzz.com/invite/abcdefgh"),
            1
        ));
    }

    use super::*;

    #[test]
    fn classifies_like_the_electron_link() {
        assert_eq!(
            classify_link("https://mutualzz.com/invite/abc?x=1#top", false),
            LinkAction::Navigate("/invite/abc?x=1#top".to_owned())
        );
        assert_eq!(
            classify_link("https://status.mutualzz.com/", false),
            LinkAction::Open("https://status.mutualzz.com/".to_owned())
        );
        assert_eq!(
            classify_link("http://example.com/", false),
            LinkAction::WarnUnsafe("http://example.com/".to_owned())
        );
        assert_eq!(
            classify_link("https://example.com/", false),
            LinkAction::Warn("https://example.com/".to_owned())
        );
        assert_eq!(
            classify_link("http://example.com/", true),
            LinkAction::Open("http://example.com/".to_owned())
        );
        assert_eq!(classify_link("not a url", false), LinkAction::Invalid);
        let spotify = Url::parse("https://open.spotify.com/track/123?si=x").unwrap();
        assert_eq!(external_target(&spotify), "spotify:track:123");
    }
}
