use markdown_it::{Node, NodeValue};
use regex::{Captures, Regex};

use markdown_it::parser::inline::Text;

use super::timestamp::ParsedTimestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatKind {
    Strong,
    Emphasis,
    Underline,
    Strikethrough,
}

#[derive(Debug)]
pub struct FormatNode {
    pub kind: FormatKind,
}
impl NodeValue for FormatNode {}

#[derive(Debug)]
pub struct PlainText {
    pub content: String,
}
impl NodeValue for PlainText {}

#[derive(Debug)]
pub struct ChannelLinkNode {
    pub id: String,
}
impl NodeValue for ChannelLinkNode {}

#[derive(Debug)]
pub struct TimestampNode {
    pub timestamp: ParsedTimestamp,
}
impl NodeValue for TimestampNode {}

#[derive(Debug)]
pub struct MentionNode {
    pub mention_type: &'static str,
    pub id: String,
}
impl NodeValue for MentionNode {}

#[derive(Debug)]
pub struct BareLink {
    pub href: String,
    pub escaped: bool,
}
impl NodeValue for BareLink {}

#[derive(Debug)]
pub struct EmojiNode {
    pub unicode: String,
    pub name: String,
    pub url: String,
}
impl NodeValue for EmojiNode {}

#[derive(Debug)]
pub struct CustomEmojiNode {
    pub raw: String,
}
impl NodeValue for CustomEmojiNode {}

#[derive(Debug)]
pub struct SpoilerNode;
impl NodeValue for SpoilerNode {}

#[derive(Debug)]
pub struct TagOpen {
    pub name: &'static str,
    pub value: String,
}
impl NodeValue for TagOpen {}

#[derive(Debug)]
pub struct TagClose {
    pub name: &'static str,
}
impl NodeValue for TagClose {}

pub fn text_node(content: &str) -> Node {
    Node::new(Text {
        content: content.to_owned(),
    })
}

pub fn split_text_nodes(
    children: &mut Vec<Node>,
    pattern: &Regex,
    only_when_replaced: bool,
    make_node: impl Fn(&Captures, &str) -> Option<Vec<Node>>,
) {
    let mut index = 0;
    while index < children.len() {
        let Some(text) = children[index].cast::<Text>() else {
            index += 1;
            continue;
        };
        let content = text.content.clone();
        let mut replacement = Vec::new();
        let mut last_index = 0;
        let mut replaced = false;
        for captures in pattern.captures_iter(&content) {
            let whole = captures.get(0).expect("match has a whole group");
            let Some(nodes) = make_node(&captures, &content) else {
                continue;
            };
            if whole.start() > last_index {
                replacement.push(text_node(&content[last_index..whole.start()]));
            }
            replacement.extend(nodes);
            last_index = whole.end();
            replaced = true;
        }
        if last_index < content.len() {
            replacement.push(text_node(&content[last_index..]));
        }
        if replacement.is_empty() || (only_when_replaced && !replaced) {
            index += 1;
            continue;
        }
        let length = replacement.len();
        children.splice(index..=index, replacement);
        index += length;
    }
}
