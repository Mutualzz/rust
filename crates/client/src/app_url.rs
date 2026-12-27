use std::sync::LazyLock;

use regex::Regex;

const APP_URL: &str = "https://mutualzz.com";

const SPACE_PATH: &str = r"spaces/([0-9]+)(?:/([0-9]+)(?:/([0-9]+))?)?";
const DM_PATH: &str = r"@me/([0-9]+)/([0-9]+)";
const POST_PATH: &str = r"feed/posts/([0-9]+)";
const CHANGELOG_PATH: &str = r"changelogs/([0-9]+)";
const EVENT_PATH: &str = r"events/([0-9]+)/([0-9]+)";
const PROFILE_PATH: &str = r"users/((?:[A-Za-z0-9._]|%[0-9A-Fa-f]{2})*(?:[A-Za-z0-9_]|%[0-9A-Fa-f]{2}))/?(?:\?spaceId=([0-9]{1,20}))?";

fn url_source(path: &str) -> String {
    format!(r"https://mutualzz\.com/{path}/?")
}

fn url_regex(path: &str) -> Regex {
    Regex::new(&format!("^{}$", url_source(path))).expect("valid app url regex")
}

static SPACE_URL_RE: LazyLock<Regex> = LazyLock::new(|| url_regex(SPACE_PATH));
static DM_URL_RE: LazyLock<Regex> = LazyLock::new(|| url_regex(DM_PATH));
static POST_URL_RE: LazyLock<Regex> = LazyLock::new(|| url_regex(POST_PATH));
static CHANGELOG_URL_RE: LazyLock<Regex> = LazyLock::new(|| url_regex(CHANGELOG_PATH));
static EVENT_URL_RE: LazyLock<Regex> = LazyLock::new(|| url_regex(EVENT_PATH));
static PROFILE_URL_RE: LazyLock<Regex> = LazyLock::new(|| url_regex(PROFILE_PATH));

pub fn app_url_source() -> String {
    let paths = [
        SPACE_PATH,
        DM_PATH,
        POST_PATH,
        CHANGELOG_PATH,
        EVENT_PATH,
        PROFILE_PATH,
    ]
    .map(without_groups)
    .join("|");
    url_source(&format!("(?:{paths})"))
}

fn without_groups(path: &str) -> String {
    let mut source = String::with_capacity(path.len() + 8);
    let mut characters = path.chars().peekable();
    while let Some(character) = characters.next() {
        source.push(character);
        if character == '(' && characters.peek() != Some(&'?') {
            source.push_str("?:");
        }
    }
    source
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedAppUrl {
    Channel {
        channel_id: String,
        message_id: Option<String>,
        is_dm: bool,
    },
    Space {
        space_id: String,
    },
    Post {
        post_id: String,
    },
    Changelog {
        changelog_id: String,
    },
    Event {
        space_id: String,
        event_id: String,
    },
    Profile {
        username: String,
        space_id: Option<String>,
    },
}

pub fn build_channel_url(space_id: &str, channel_id: &str) -> String {
    format!("{APP_URL}/spaces/{space_id}/{channel_id}")
}

pub fn build_message_url(space_id: Option<&str>, channel_id: &str, message_id: &str) -> String {
    match space_id {
        Some(space_id) => format!("{}/{message_id}", build_channel_url(space_id, channel_id)),
        None => format!("{APP_URL}/@me/{channel_id}/{message_id}"),
    }
}

pub fn build_space_url(space_id: &str) -> String {
    format!("{APP_URL}/spaces/{space_id}")
}

pub fn build_post_url(post_id: &str) -> String {
    format!("{APP_URL}/feed/posts/{post_id}")
}

pub fn build_changelog_url(changelog_id: &str) -> String {
    format!("{APP_URL}/changelogs/{changelog_id}")
}

pub fn build_space_event_url(space_id: &str, event_id: &str) -> String {
    format!("{APP_URL}/events/{space_id}/{event_id}")
}

pub fn build_profile_url(username: &str) -> String {
    let username = username.to_lowercase();
    let stem = username.trim_end_matches(['.', '_']);
    let suffix = username[stem.len()..]
        .replace('.', "%2E")
        .replace('_', "%5F");
    format!("{APP_URL}/users/{stem}{suffix}")
}

pub fn decode_username(encoded: &str) -> Option<String> {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            decoded.push(u8::from_str_radix(encoded.get(index + 1..index + 3)?, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    let username = String::from_utf8(decoded).ok()?;
    let is_valid = !username.is_empty()
        && username
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._".contains(character));
    is_valid.then_some(username)
}

pub fn parse_app_url(url: &str) -> Option<ParsedAppUrl> {
    let group = |captures: &regex::Captures, index: usize| {
        captures.get(index).map(|found| found.as_str().to_owned())
    };
    if let Some(captures) = SPACE_URL_RE.captures(url) {
        return Some(match group(&captures, 2) {
            Some(channel_id) => ParsedAppUrl::Channel {
                channel_id,
                message_id: group(&captures, 3),
                is_dm: false,
            },
            None => ParsedAppUrl::Space {
                space_id: group(&captures, 1)?,
            },
        });
    }
    if let Some(captures) = DM_URL_RE.captures(url) {
        return Some(ParsedAppUrl::Channel {
            channel_id: group(&captures, 1)?,
            message_id: group(&captures, 2),
            is_dm: true,
        });
    }
    if let Some(captures) = POST_URL_RE.captures(url) {
        return Some(ParsedAppUrl::Post {
            post_id: group(&captures, 1)?,
        });
    }
    if let Some(captures) = CHANGELOG_URL_RE.captures(url) {
        return Some(ParsedAppUrl::Changelog {
            changelog_id: group(&captures, 1)?,
        });
    }
    if let Some(captures) = EVENT_URL_RE.captures(url) {
        return Some(ParsedAppUrl::Event {
            space_id: group(&captures, 1)?,
            event_id: group(&captures, 2)?,
        });
    }
    let captures = PROFILE_URL_RE.captures(url)?;
    Some(ParsedAppUrl::Profile {
        username: decode_username(captures.get(1)?.as_str())?,
        space_id: group(&captures, 2),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_urls_parse_back() {
        assert_eq!(
            parse_app_url(&build_message_url(Some("1"), "2", "3")),
            Some(ParsedAppUrl::Channel {
                channel_id: "2".into(),
                message_id: Some("3".into()),
                is_dm: false
            })
        );
        assert_eq!(
            parse_app_url(&build_message_url(None, "2", "3")),
            Some(ParsedAppUrl::Channel {
                channel_id: "2".into(),
                message_id: Some("3".into()),
                is_dm: true
            })
        );
        assert_eq!(
            parse_app_url(&build_space_url("1")),
            Some(ParsedAppUrl::Space {
                space_id: "1".into()
            })
        );
        assert_eq!(
            parse_app_url(&build_post_url("9")),
            Some(ParsedAppUrl::Post {
                post_id: "9".into()
            })
        );
        assert_eq!(
            parse_app_url(&build_space_event_url("1", "2")),
            Some(ParsedAppUrl::Event {
                space_id: "1".into(),
                event_id: "2".into()
            })
        );
    }

    #[test]
    fn profile_urls_escape_trailing_dots_and_underscores() {
        let url = build_profile_url("Some.One_.");
        assert_eq!(url, "https://mutualzz.com/users/some.one%5F%2E");
        assert_eq!(
            parse_app_url(&url),
            Some(ParsedAppUrl::Profile {
                username: "some.one_.".into(),
                space_id: None
            })
        );
        assert_eq!(
            parse_app_url("https://mutualzz.com/users/someone?spaceId=12"),
            Some(ParsedAppUrl::Profile {
                username: "someone".into(),
                space_id: Some("12".into())
            })
        );
        assert_eq!(parse_app_url("https://mutualzz.com/users/%3Cx"), None);
        assert_eq!(parse_app_url("https://mutualzz.com/settings"), None);
        assert_eq!(parse_app_url("https://evil.com/spaces/1"), None);
    }
}
