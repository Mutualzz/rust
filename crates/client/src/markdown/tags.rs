use std::sync::LazyLock;

use markdown_it::Node;
use markdown_it::parser::inline::Text;
use markdown_it::plugins::cmark::inline::newline::{Hardbreak, Softbreak};
use regex::Regex;

use super::color::resolve_markdown_text_color;
use super::nodes::{TagClose, TagOpen, text_node};

pub const TEXT_EFFECTS: [&str; 6] = ["glow", "neon", "shadow", "outline", "shimmer", "rainbow"];
pub const TEXT_ANIMATIONS: [&str; 5] = ["wave", "bounce", "shake", "jelly", "pulse"];

static COLOR_TAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)\[color=([^\]]+)\](.*?)\[/color\]").expect("valid regex"));
static EFFECT_TAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)\[effect=([^\]]+)\](.*?)\[/effect\]").expect("valid regex"));
static ANIM_TAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)\[anim=([^\]]+)\](.*?)\[/anim\]").expect("valid regex"));

pub struct TagDefinition {
    pub name: &'static str,
    pattern: &'static LazyLock<Regex>,
    pub resolve: fn(&str) -> Option<String>,
}

pub fn resolve_markdown_text_effect(input: &str) -> Option<String> {
    let value = input.trim().to_lowercase();
    TEXT_EFFECTS.contains(&value.as_str()).then_some(value)
}

pub fn resolve_markdown_text_animation(input: &str) -> Option<String> {
    let value = input.trim().to_lowercase();
    TEXT_ANIMATIONS.contains(&value.as_str()).then_some(value)
}

pub const COLOR_TAG: TagDefinition = TagDefinition {
    name: "color",
    pattern: &COLOR_TAG_RE,
    resolve: resolve_markdown_text_color,
};

pub const EFFECT_TAG: TagDefinition = TagDefinition {
    name: "effect",
    pattern: &EFFECT_TAG_RE,
    resolve: resolve_markdown_text_effect,
};

pub const ANIM_TAG: TagDefinition = TagDefinition {
    name: "anim",
    pattern: &ANIM_TAG_RE,
    resolve: resolve_markdown_text_animation,
};

#[derive(Clone, Copy)]
struct CharMap {
    token_index: usize,
    offset: usize,
}

struct TagMatch {
    start: usize,
    open_end: usize,
    close_start: usize,
    value: String,
}

fn is_break(node: &Node) -> bool {
    node.is::<Softbreak>() || node.is::<Hardbreak>()
}

fn build_search(children: &[Node]) -> (String, Vec<CharMap>) {
    let mut search = String::new();
    let mut map = Vec::new();
    for (token_index, child) in children.iter().enumerate() {
        if let Some(text) = child.cast::<Text>() {
            for offset in 0..text.content.len() {
                map.push(CharMap {
                    token_index,
                    offset,
                });
            }
            search.push_str(&text.content);
        } else if is_break(child) {
            map.push(CharMap {
                token_index,
                offset: 0,
            });
            search.push('\n');
        }
    }
    (search, map)
}

fn text_content(node: &Node) -> &str {
    node.cast::<Text>()
        .map(|text| text.content.as_str())
        .unwrap_or_default()
}

fn push_text(next: &mut Vec<Node>, content: &str) {
    if !content.is_empty() {
        next.push(text_node(content));
    }
}

pub fn process_tags(children: &mut Vec<Node>, definition: &TagDefinition) {
    let open_marker = format!("[{}=", definition.name);
    let close_marker_length = format!("[/{}]", definition.name).len();
    let (search, map) = build_search(children);
    if !search.to_lowercase().contains(&open_marker) {
        return;
    }

    let matches: Vec<TagMatch> = definition
        .pattern
        .captures_iter(&search)
        .filter_map(|captures| {
            let value = (definition.resolve)(captures.get(1)?.as_str())?;
            let whole = captures.get(0)?;
            let inner = captures.get(2)?;
            Some(TagMatch {
                start: whole.start(),
                open_end: inner.start(),
                close_start: inner.end(),
                value,
            })
        })
        .collect();
    if matches.is_empty() {
        return;
    }

    let mut old_children: Vec<Option<Node>> =
        std::mem::take(children).into_iter().map(Some).collect();
    let child_count = old_children.len();
    let mut take = |index: usize| -> Node {
        old_children[index]
            .take()
            .expect("each child is moved exactly once")
    };
    let mut next = Vec::with_capacity(child_count);
    let mut match_index = 0;
    let mut index = 0;
    while index < child_count {
        let Some(active) = matches.get(match_index) else {
            next.push(take(index));
            index += 1;
            continue;
        };
        let open_map = map[active.start];
        let close_map = map[active.close_start];
        if index != open_map.token_index {
            next.push(take(index));
            index += 1;
            continue;
        }

        let open_token = take(index);
        let open_content = text_content(&open_token);
        push_text(&mut next, &open_content[..open_map.offset]);
        next.push(Node::new(TagOpen {
            name: definition.name,
            value: active.value.clone(),
        }));
        let after_open_offset = map[active.open_end - 1].offset + 1;

        if open_map.token_index == close_map.token_index {
            push_text(
                &mut next,
                &open_content[after_open_offset..close_map.offset],
            );
            next.push(Node::new(TagClose {
                name: definition.name,
            }));
            push_text(
                &mut next,
                &open_content[close_map.offset + close_marker_length..],
            );
            index += 1;
            match_index += 1;
            continue;
        }

        push_text(&mut next, &open_content[after_open_offset..]);
        index += 1;
        while index < close_map.token_index {
            next.push(take(index));
            index += 1;
        }
        let close_token = take(index);
        if close_token.is::<Text>() {
            let close_content = text_content(&close_token);
            push_text(&mut next, &close_content[..close_map.offset]);
            next.push(Node::new(TagClose {
                name: definition.name,
            }));
            push_text(
                &mut next,
                &close_content[close_map.offset + close_marker_length..],
            );
        } else {
            next.push(Node::new(TagClose {
                name: definition.name,
            }));
            next.push(close_token);
        }
        index += 1;
        match_index += 1;
    }

    *children = next;
    process_tags(children, definition);
}
