use std::sync::LazyLock;

use markdown_it::Node;
use markdown_it::parser::inline::Text;
use regex::Regex;

use super::emoji_data::emoji_for_shortcode;
use super::nodes::{
    BareLink, CustomEmojiNode, EmojiNode, EmphasisText, MentionNode, SpoilerNode,
    StrikethroughText, StrongText, UnderlineText, split_text_nodes, text_node,
};

static CUSTOM_EMOJI_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<a?:[^:]+:\d+>").expect("valid regex"));
static URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"https://[A-Za-z0-9\-._~:/?#\[\]@!$&'()*+,;=%]+").expect("valid regex")
});
static UNDERLINE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"__([^_]+?)__").expect("valid regex"));
static BOLD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\*\*([^*]+?)\*\*").expect("valid regex"));
static ITALIC_STAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\*([^*]+?)\*").expect("valid regex"));
static ITALIC_UNDERSCORE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"_([^_]+?)_").expect("valid regex"));
static STRIKETHROUGH_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"~~([^~]+?)~~").expect("valid regex"));
static MENTION_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<@!?(\d+)>|<@&(\d+)>|@everyone|@here").expect("valid regex"));

static SHORTCODE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r":[\d+_a-z-]+:").expect("valid regex"));
static UNICODE_EMOJI_BETWEEN_COLONS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r":((?:\p{Extended_Pictographic}|\x{200d}|\x{fe0f})+):").expect("valid regex")
});
static REPEATED_SHORTCODE_COLONS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r":{2,}([a-zA-Z0-9_+-]+):{2,}").expect("valid regex"));

pub const TWEMOJI_URL: &str = "https://cdnjs.cloudflare.com/ajax/libs/twemoji/16.0.1/svg";
const SPOILER_MARKER: &str = "||";
const LINK_SUFFIX_CHARACTERS: [char; 4] = ['*', '_', '~', '|'];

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
        for whole in SHORTCODE_RE.find_iter(&content) {
            if whole.start() > 0 && content.as_bytes()[whole.start() - 1] == b'<' {
                continue;
            }
            let name = &content[whole.start() + 1..whole.end() - 1];
            let Some(emoji) = emoji_for_shortcode(name) else {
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
    split_text_nodes(children, &CUSTOM_EMOJI_RE, true, |captures| {
        Some(vec![Node::new(CustomEmojiNode {
            raw: group(captures, 0),
        })])
    });
}

pub fn strip_markdown_suffix(url: &str) -> &str {
    url.trim_end_matches(LINK_SUFFIX_CHARACTERS)
}

pub fn process_links(children: &mut Vec<Node>) {
    split_text_nodes(children, &URL_RE, true, |captures| {
        let raw_url = captures.get(0)?.as_str();
        let url = strip_markdown_suffix(raw_url);
        let mut nodes = vec![Node::new(BareLink {
            href: url.to_owned(),
        })];
        let suffix = &raw_url[url.len()..];
        if !suffix.is_empty() {
            nodes.push(text_node(suffix));
        }
        Some(nodes)
    });
}

pub fn process_underline(children: &mut Vec<Node>) {
    split_text_nodes(children, &UNDERLINE_RE, false, |captures| {
        Some(vec![Node::new(UnderlineText {
            content: group(captures, 1),
        })])
    });
}

pub fn process_emphasis(children: &mut Vec<Node>) {
    split_text_nodes(children, &BOLD_RE, false, |captures| {
        Some(vec![Node::new(StrongText {
            content: group(captures, 1),
        })])
    });
    split_text_nodes(children, &ITALIC_STAR_RE, false, |captures| {
        Some(vec![Node::new(EmphasisText {
            content: group(captures, 1),
        })])
    });
    split_text_nodes(children, &ITALIC_UNDERSCORE_RE, false, |captures| {
        Some(vec![Node::new(EmphasisText {
            content: group(captures, 1),
        })])
    });
}

pub fn process_strikethrough(children: &mut Vec<Node>) {
    split_text_nodes(children, &STRIKETHROUGH_RE, false, |captures| {
        Some(vec![Node::new(StrikethroughText {
            content: group(captures, 1),
        })])
    });
}

pub fn process_mentions(children: &mut Vec<Node>) {
    split_text_nodes(children, &MENTION_RE, false, |captures| {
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
