use std::sync::LazyLock;

use markdown_it::Node;
use markdown_it::parser::inline::{Text, TextSpecial};
use regex::Regex;

use super::emoji_data::{DefaultEmoji, emoji_for_shortcode, emoji_for_unicode};
use super::nodes::{
    BareLink, ChannelLinkNode, CustomEmojiNode, EmojiNode, MentionNode, SpoilerNode, TimestampNode,
    split_text_nodes, text_node,
};
use super::timestamp::{TIMESTAMP_RE, parse_timestamp};

static CUSTOM_EMOJI_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<a?:[^:]+:\d+>").expect("valid regex"));
pub static URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"https://[A-Za-z0-9\-._~:/?#\[\]@!$&'()*+,;=%]+").expect("valid regex")
});
pub static CHANNEL_LINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<#([0-9]+)>").expect("valid regex"));
static OPEN_UNDERSCORE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[^A-Za-z0-9])_").expect("valid regex"));
static MENTION_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<@!?(\d+)>|<@&(\d+)>|@everyone|@here").expect("valid regex"));

static SHORTCODE_OR_UNICODE_EMOJI_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r":[\d+_a-z-]+:",
        r"|[0-9#*]\x{fe0f}?\x{20e3}",
        r"|[\x{1f1e6}-\x{1f1ff}]{2}",
        r"|\p{Extended_Pictographic}[\x{fe0f}\p{Emoji_Modifier}\x{e0020}-\x{e007f}]*",
        r"(?:\x{200d}\p{Extended_Pictographic}[\x{fe0f}\p{Emoji_Modifier}]*)*",
    ))
    .expect("valid regex")
});
static UNICODE_EMOJI_BETWEEN_COLONS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r":((?:\p{Extended_Pictographic}|\x{200d}|\x{fe0f})+):").expect("valid regex")
});
static REPEATED_SHORTCODE_COLONS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r":{2,}([a-zA-Z0-9_+-]+):{2,}").expect("valid regex"));

pub const TWEMOJI_URL: &str = "https://cdnjs.cloudflare.com/ajax/libs/twemoji/16.0.1/svg";
const SPOILER_MARKER: &str = "||";

fn group(captures: &regex::Captures, index: usize) -> String {
    captures
        .get(index)
        .map(|value| value.as_str().to_owned())
        .unwrap_or_default()
}

fn normalize_unicode_emoji_colons(content: &str) -> String {
    let without_unicode_colons = UNICODE_EMOJI_BETWEEN_COLONS_RE.replace_all(content, "$1");
    REPEATED_SHORTCODE_COLONS_RE
        .replace_all(&without_unicode_colons, |captures: &regex::Captures| {
            let shortcode = &captures[1];
            if emoji_for_shortcode(&shortcode.to_lowercase()).is_some() {
                format!(":{shortcode}:")
            } else {
                captures[0].to_owned()
            }
        })
        .into_owned()
}

fn find_emoji(matched: &str) -> Option<DefaultEmoji> {
    if let Some(name) = matched
        .strip_prefix(':')
        .and_then(|rest| rest.strip_suffix(':'))
        .filter(|name| !name.is_empty())
    {
        return emoji_for_shortcode(name);
    }
    emoji_for_unicode(matched)
        .or_else(|| emoji_for_unicode(&matched.replace('\u{fe0f}', "")))
        .or_else(|| emoji_for_unicode(&format!("{matched}\u{fe0f}")))
}

pub fn process_emoji(children: &mut Vec<Node>) {
    let mut index = 0;
    while index < children.len() {
        let Some(text) = children[index].cast_mut::<Text>() else {
            index += 1;
            continue;
        };
        let content = normalize_unicode_emoji_colons(&text.content);
        let mut nodes = Vec::new();
        let mut last_index = 0;
        let mut found_emoji = false;
        for whole in SHORTCODE_OR_UNICODE_EMOJI_RE.find_iter(&content) {
            if whole.as_str().starts_with(':')
                && whole.start() > 0
                && content.as_bytes()[whole.start() - 1] == b'<'
            {
                continue;
            }
            let Some(emoji) = find_emoji(whole.as_str()) else {
                continue;
            };
            if last_index < whole.start() {
                nodes.push(text_node(&content[last_index..whole.start()]));
            }
            nodes.push(Node::new(EmojiNode {
                unicode: emoji.unicode.to_owned(),
                name: emoji.name.to_owned(),
                url: format!("{TWEMOJI_URL}/{}.svg", emoji.hexcode),
            }));
            last_index = whole.end();
            found_emoji = true;
        }
        if !found_emoji {
            if content != text.content {
                text.content = content;
            }
            index += 1;
            continue;
        }
        if last_index < content.len() {
            nodes.push(text_node(&content[last_index..]));
        }
        let length = nodes.len();
        children.splice(index..=index, nodes);
        index += length;
    }
}

pub fn process_custom_emoji(children: &mut Vec<Node>) {
    split_text_nodes(children, &CUSTOM_EMOJI_RE, true, |captures, _content| {
        Some(vec![Node::new(CustomEmojiNode {
            raw: group(captures, 0),
        })])
    });
}

pub fn strip_markdown_suffix<'url>(url: &'url str, text_before: &str) -> &'url str {
    if OPEN_UNDERSCORE_RE.is_match(text_before) {
        url.trim_end_matches(['*', '_', '~', '|'])
    } else {
        url.trim_end_matches(['*', '~', '|'])
    }
}

static ESCAPED_LINK_REST_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^ttps?://").expect("valid regex"));

fn merge_escaped_link_starts(children: &mut Vec<Node>) {
    let mut index = 0;
    while index + 1 < children.len() {
        let is_escaped_start = children[index]
            .cast::<TextSpecial>()
            .is_some_and(|special| special.markup == "\\h");
        let rest = children[index + 1]
            .cast::<Text>()
            .filter(|text| ESCAPED_LINK_REST_RE.is_match(&text.content))
            .map(|text| text.content.clone());
        let (true, Some(rest)) = (is_escaped_start, rest) else {
            index += 1;
            continue;
        };
        let content = format!("h{rest}");
        let mut replacement = Vec::new();
        match URL_RE.find(&content).filter(|found| found.start() == 0) {
            Some(found) => {
                let url = strip_markdown_suffix(found.as_str(), "");
                replacement.push(Node::new(BareLink {
                    href: url.to_owned(),
                    escaped: true,
                }));
                if url.len() < content.len() {
                    replacement.push(text_node(&content[url.len()..]));
                }
            }
            None => replacement.push(text_node(&content)),
        }
        let length = replacement.len();
        children.splice(index..=index + 1, replacement);
        index += length;
    }
}

pub fn process_links(children: &mut Vec<Node>) {
    merge_escaped_link_starts(children);
    split_text_nodes(children, &URL_RE, true, |captures, content| {
        let found = captures.get(0)?;
        let raw_url = found.as_str();
        let url = strip_markdown_suffix(raw_url, &content[..found.start()]);
        let mut nodes = vec![Node::new(BareLink {
            href: url.to_owned(),
            escaped: false,
        })];
        let suffix = &raw_url[url.len()..];
        if !suffix.is_empty() {
            nodes.push(text_node(suffix));
        }
        Some(nodes)
    });
}

pub fn process_timestamps(children: &mut Vec<Node>) {
    split_text_nodes(children, &TIMESTAMP_RE, true, |captures, _content| {
        let timestamp = parse_timestamp(captures.get(0)?.as_str())?;
        Some(vec![Node::new(TimestampNode { timestamp })])
    });
}

pub fn process_channel_links(children: &mut Vec<Node>) {
    split_text_nodes(children, &CHANNEL_LINK_RE, true, |captures, _content| {
        Some(vec![Node::new(ChannelLinkNode {
            id: group(captures, 1),
        })])
    });
}

pub fn process_mentions(children: &mut Vec<Node>) {
    split_text_nodes(children, &MENTION_RE, false, |captures, _content| {
        let whole = captures.get(0)?.as_str();
        let (mention_type, id) = if let Some(user) = captures.get(1) {
            ("user", user.as_str().to_owned())
        } else if let Some(role) = captures.get(2) {
            ("role", role.as_str().to_owned())
        } else if whole == "@everyone" {
            ("everyone", "everyone".to_owned())
        } else {
            ("here", "here".to_owned())
        };
        Some(vec![Node::new(MentionNode { mention_type, id })])
    });
}

pub fn process_spoilers(children: &mut Vec<Node>) {
    let mut next = Vec::with_capacity(children.len());
    let mut inside_spoiler = false;
    let mut spoiler_children: Vec<Node> = Vec::new();
    let close_spoiler = |spoiler_children: &mut Vec<Node>, next: &mut Vec<Node>| {
        let mut spoiler = Node::new(SpoilerNode);
        spoiler.children = std::mem::take(spoiler_children);
        next.push(spoiler);
    };

    for child in std::mem::take(children) {
        let text = child
            .cast::<Text>()
            .filter(|text| text.content.contains(SPOILER_MARKER))
            .map(|text| text.content.clone());
        let Some(content) = text else {
            if inside_spoiler {
                spoiler_children.push(child);
            } else {
                next.push(child);
            }
            continue;
        };
        for (part_index, part) in content.split(SPOILER_MARKER).enumerate() {
            if part_index > 0 {
                if inside_spoiler {
                    close_spoiler(&mut spoiler_children, &mut next);
                }
                inside_spoiler = !inside_spoiler;
            }
            if !part.is_empty() {
                if inside_spoiler {
                    spoiler_children.push(text_node(part));
                } else {
                    next.push(text_node(part));
                }
            }
        }
    }
    if inside_spoiler && !spoiler_children.is_empty() {
        close_spoiler(&mut spoiler_children, &mut next);
    }
    *children = next;
}
