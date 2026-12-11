use std::sync::LazyLock;

use fancy_regex::Regex as FancyRegex;
use regex::{Captures, Regex};

use crate::ClientState;
use crate::markdown::{
    BOLD_PATTERN, CHANNEL_LINK_RE, ITALIC_PATTERN, ITALIC_UNDERSCORE_PATTERN,
    STRIKETHROUGH_PATTERN, TIMESTAMP_RE, UNDERLINE_PATTERN, URL_RE, parse_timestamp,
    strip_markdown_suffix,
};
use crate::timestamp_text::timestamp_label;

const SPOILER_REPLACEMENT: &str = "******";
const PROTECTED_START: char = '\u{e000}';
const PROTECTED_END: char = '\u{e001}';

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid preview regex")
}

static CODE_BLOCK_RE: LazyLock<Regex> = LazyLock::new(|| regex(r"```[^\n`]*\n?((?s:.)*?)```"));
static INLINE_CODE_RE: LazyLock<Regex> = LazyLock::new(|| regex(r"`([^`\n]+)`"));
static SPOILER_RE: LazyLock<Regex> = LazyLock::new(|| regex(r"\|\|(?s:.)+?\|\|"));
static NAMED_LINK_RE: LazyLock<Regex> = LazyLock::new(|| regex(r"\[([^\]\n]+)\]\((?:[^()\s]+)\)"));
static TAG_RES: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    ["anim", "effect", "color"]
        .map(|name| regex(&format!(r"(?i)\[{name}=[^\]\n]+\]((?s:.)*?)\[/{name}\]")))
});
static QUOTE_RE: LazyLock<Regex> = LazyLock::new(|| regex(r"(?m)^[ \t]*(?:>[ \t]?)+"));
static BLOCK_MARKER_RE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?m)^[ \t]*(?:#{1,3}|-#)[ \t]+(\S)"));
static CUSTOM_EMOJI_RE: LazyLock<Regex> = LazyLock::new(|| regex(r"<a?:([^:>]+):\d+>"));
static SHORTCODE_RE: LazyLock<Regex> = LazyLock::new(|| regex(r":[A-Za-z0-9_+-]+:"));
static PROTECTED_RE: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!("{PROTECTED_START}([0-9]+){PROTECTED_END}")));

#[derive(Default)]
pub struct ProtectedTexts(Vec<String>);

impl ProtectedTexts {
    pub fn protect(&mut self, text: impl Into<String>) -> String {
        self.0.push(text.into());
        format!("{PROTECTED_START}{}{PROTECTED_END}", self.0.len() - 1)
    }

    fn restore(&self, text: &str) -> String {
        PROTECTED_RE
            .replace_all(text, |captures: &Captures| {
                captures[1]
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| self.0.get(index))
                    .map(|protected| self.restore(protected))
                    .unwrap_or_default()
            })
            .into_owned()
    }
}

fn strip_format(pattern: &FancyRegex, text: String) -> String {
    pattern
        .try_replacen(&text, 0, "$1")
        .map(|replaced| replaced.into_owned())
        .unwrap_or(text)
}

pub fn strip_markdown(
    content: &str,
    replace_tokens: impl FnOnce(&str, &mut ProtectedTexts) -> String,
) -> String {
    let content: String = content
        .chars()
        .filter(|character| ![PROTECTED_START, PROTECTED_END].contains(character))
        .collect();
    let mut protected = ProtectedTexts::default();
    let text = CODE_BLOCK_RE.replace_all(&content, |captures: &Captures| {
        protected.protect(captures[1].trim())
    });
    let text =
        INLINE_CODE_RE.replace_all(&text, |captures: &Captures| protected.protect(&captures[1]));
    let text = SPOILER_RE.replace_all(&text, SPOILER_REPLACEMENT);
    let text = NAMED_LINK_RE.replace_all(&text, "$1").into_owned();
    let text = URL_RE
        .replace_all(&text, |captures: &Captures| {
            let Some(found) = captures.get(0) else {
                return String::new();
            };
            let raw_url = found.as_str();
            let url = strip_markdown_suffix(raw_url, &text[..found.start()]);
            format!("{}{}", protected.protect(url), &raw_url[url.len()..])
        })
        .into_owned();

    let mut text = replace_tokens(&text, &mut protected);
    for tag in TAG_RES.iter() {
        text = tag.replace_all(&text, "$1").into_owned();
    }
    let text = QUOTE_RE.replace_all(&text, "");
    let text = BLOCK_MARKER_RE.replace_all(&text, "$1");
    let text = CUSTOM_EMOJI_RE.replace_all(&text, |captures: &Captures| {
        protected.protect(format!(":{}:", &captures[1]))
    });
    let mut text = SHORTCODE_RE
        .replace_all(&text, |captures: &Captures| protected.protect(&captures[0]))
        .into_owned();
    for pattern in [
        &UNDERLINE_PATTERN,
        &BOLD_PATTERN,
        &ITALIC_PATTERN,
        &ITALIC_UNDERSCORE_PATTERN,
        &STRIKETHROUGH_PATTERN,
    ] {
        text = strip_format(pattern, text);
    }
    protected.restore(&text)
}

fn channel_label(state: &ClientState, channel_id: &str) -> String {
    let name = state
        .channels
        .get(channel_id)
        .filter(|channel| channel.space_id.is_some() && state.can_view_channel(channel_id))
        .and_then(|channel| channel.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| mutualzz_i18n::t("chat:mentions.channelNoAccess"));
    format!("#{name}")
}

pub fn plain_message_preview(content: &str, state: &ClientState) -> String {
    strip_markdown(content, |text, protected| {
        let text = CHANNEL_LINK_RE.replace_all(text, |captures: &Captures| {
            protected.protect(channel_label(state, &captures[1]))
        });
        TIMESTAMP_RE
            .replace_all(&text, |captures: &Captures| {
                let raw = &captures[0];
                protected.protect(match parse_timestamp(raw) {
                    Some(timestamp) => timestamp_label(timestamp),
                    None => raw.to_owned(),
                })
            })
            .into_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(content: &str) -> String {
        strip_markdown(content, |text, _protected| text.to_owned())
    }

    #[test]
    fn markdown_is_removed_but_code_urls_and_emoji_stay() {
        assert_eq!(plain("**bold** _it_ __u__ ~~s~~"), "bold it u s");
        assert_eq!(plain("`**raw**` ||secret||"), "**raw** ******");
        assert_eq!(plain("> # Title\n-# small"), "Title\nsmall");
        assert_eq!(
            plain("[site](https://a.com) **https://a.com/a_b_c**"),
            "site https://a.com/a_b_c"
        );
        assert_eq!(
            plain("<a:party_time:12> :smile_cat:"),
            ":party_time: :smile_cat:"
        );
        assert_eq!(
            plain("[color=red]hot[/color] snake_case_name"),
            "hot snake_case_name"
        );
        assert_eq!(plain("[anim=wave]hi[/anim]"), "hi");
    }

    #[test]
    fn channels_without_access_hide_their_name() {
        let preview = plain_message_preview("see <#1>", &ClientState::default());
        assert!(preview.starts_with("see #") && !preview.contains('1'));
    }
}
