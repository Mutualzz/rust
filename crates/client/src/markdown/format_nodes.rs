use std::ops::Range;

use fancy_regex::Regex;
use markdown_it::Node;
use markdown_it::parser::inline::Text;
use markdown_it::plugins::cmark::inline::backticks::CodeInline;
use markdown_it::plugins::cmark::inline::newline::{Hardbreak, Softbreak};

use super::format_patterns::{
    BOLD_PATTERN, ITALIC_PATTERN, ITALIC_UNDERSCORE_PATTERN, STRIKETHROUGH_PATTERN,
    UNDERLINE_PATTERN, format_matches,
};
use super::nodes::{FormatKind, FormatNode, PlainText, SpoilerNode, text_node};

const TOKEN_PLACEHOLDER: char = '\u{fffc}';

struct Piece {
    node: Option<Node>,
    range: Range<usize>,
}

fn slice_pieces(pieces: &mut [Piece], range: Range<usize>) -> Vec<Node> {
    pieces
        .iter_mut()
        .filter_map(|piece| {
            let start = range.start.max(piece.range.start);
            let end = range.end.min(piece.range.end);
            if start >= end {
                return None;
            }
            let text = piece.node.as_ref()?.cast::<Text>();
            match text {
                Some(text) => Some(text_node(
                    &text.content[start - piece.range.start..end - piece.range.start],
                )),
                None => piece.node.take(),
            }
        })
        .collect()
}

fn wrap_delimited(
    children: &mut Vec<Node>,
    pattern: &Regex,
    kind: FormatKind,
    process_children: fn(&mut Vec<Node>),
) {
    let mut virtual_text = String::new();
    let mut pieces = Vec::with_capacity(children.len());
    for node in children.iter() {
        let start = virtual_text.len();
        if let Some(text) = node.cast::<Text>() {
            virtual_text.push_str(&text.content);
        } else if node.is::<Softbreak>() || node.is::<Hardbreak>() {
            virtual_text.push('\n');
        } else {
            virtual_text.push(TOKEN_PLACEHOLDER);
        }
        pieces.push(Piece {
            node: None,
            range: start..virtual_text.len(),
        });
    }
    let matches = format_matches(pattern, &virtual_text);
    if matches.is_empty() {
        return;
    }
    for (piece, node) in pieces.iter_mut().zip(std::mem::take(children)) {
        piece.node = Some(node);
    }

    let mut last_index = 0;
    for found in matches {
        children.extend(slice_pieces(&mut pieces, last_index..found.range.start));
        let mut format = Node::new(FormatNode { kind });
        format.children = slice_pieces(&mut pieces, found.content);
        process_children(&mut format.children);
        children.push(format);
        last_index = found.range.end;
    }
    children.extend(slice_pieces(&mut pieces, last_index..virtual_text.len()));
}

pub fn process_nested(children: &mut Vec<Node>, process: fn(&mut Vec<Node>)) {
    for child in children.iter_mut() {
        if child.is::<FormatNode>() {
            process_nested(&mut child.children, process);
        }
    }
    process(children);
}

pub fn process_underline(children: &mut Vec<Node>) {
    wrap_delimited(
        children,
        &UNDERLINE_PATTERN,
        FormatKind::Underline,
        process_underline,
    );
}

pub fn process_emphasis(children: &mut Vec<Node>) {
    wrap_delimited(
        children,
        &BOLD_PATTERN,
        FormatKind::Strong,
        process_emphasis,
    );
    wrap_delimited(
        children,
        &ITALIC_PATTERN,
        FormatKind::Emphasis,
        process_emphasis,
    );
    wrap_delimited(
        children,
        &ITALIC_UNDERSCORE_PATTERN,
        FormatKind::Emphasis,
        process_emphasis,
    );
}

pub fn process_strikethrough(children: &mut Vec<Node>) {
    wrap_delimited(
        children,
        &STRIKETHROUGH_PATTERN,
        FormatKind::Strikethrough,
        process_strikethrough,
    );
}

pub fn protect_from_typographer(children: &mut [Node], is_nested: bool) {
    for child in children {
        if child.is::<CodeInline>() {
            continue;
        }
        if is_nested && let Some(text) = child.cast::<Text>() {
            *child = Node::new(PlainText {
                content: text.content.clone(),
            });
            continue;
        }
        let is_nested = is_nested || child.is::<FormatNode>() || child.is::<SpoilerNode>();
        protect_from_typographer(&mut child.children, is_nested);
    }
}
