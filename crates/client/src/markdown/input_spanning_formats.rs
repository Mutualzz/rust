use std::ops::Range;
use std::sync::LazyLock;

use fancy_regex::Regex as FancyRegex;
use regex::Regex;

use super::format_patterns::{
    BOLD_PATTERN, ITALIC_PATTERN, ITALIC_UNDERSCORE_PATTERN, STRIKETHROUGH_PATTERN,
    UNDERLINE_PATTERN, format_matches,
};
use super::input_blocks::{InputBlockKind, input_blocks};
use super::input_decorations::TokenType;
use super::plugins::URL_RE;

const PLACEHOLDER: u8 = 1;

static INLINE_CODE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("`[^`]+`").expect("valid regex"));
static BLOCK_START_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:(?:[-*+]|\d+[.)]|-#)\s|$)").expect("valid regex"));

static FORMATS: [(&LazyLock<FancyRegex>, TokenType); 5] = [
    (&UNDERLINE_PATTERN, TokenType::Underline),
    (&BOLD_PATTERN, TokenType::Bold),
    (&ITALIC_PATTERN, TokenType::Italic),
    (&ITALIC_UNDERSCORE_PATTERN, TokenType::Italic),
    (&STRIKETHROUGH_PATTERN, TokenType::Strikethrough),
];

pub struct SpanningFormat {
    pub token: TokenType,
    pub open: Range<usize>,
    pub content: Range<usize>,
    pub close: Range<usize>,
}

fn mask(text: &mut [u8], range: Range<usize>) {
    for byte in &mut text[range] {
        if *byte != b'\n' {
            *byte = PLACEHOLDER;
        }
    }
}

fn masked_string(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_default()
}

fn collect_groups(text: &str, atoms: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut groups: Vec<Range<usize>> = Vec::new();
    let mut is_open = false;
    for block in input_blocks(text) {
        if matches!(block.kind, InputBlockKind::Code(_)) {
            is_open = false;
            continue;
        }
        let is_line = block.kind == InputBlockKind::Line;
        let starts_with_atom = atoms.iter().any(|atom| atom.start == block.range.start);
        let starts_block =
            !is_line || (!starts_with_atom && BLOCK_START_RE.is_match(&text[block.range.clone()]));
        match groups.last_mut() {
            Some(group) if is_open && !starts_block => group.end = block.range.end,
            _ => groups.push(block.range),
        }
        is_open = is_line;
    }
    groups
}

pub fn spanning_formats(
    text: &str,
    atoms: &[Range<usize>],
    segments: &[Range<usize>],
) -> Vec<SpanningFormat> {
    let mut formats = Vec::new();
    let segment_of = |index: usize| segments.iter().position(|segment| segment.contains(&index));
    for group in collect_groups(text, atoms) {
        let group_text = &text[group.clone()];
        let mut masked = group_text.as_bytes().to_vec();
        for atom in atoms
            .iter()
            .filter(|atom| group.start <= atom.start && atom.end <= group.end)
        {
            mask(
                &mut masked,
                atom.start - group.start..atom.end - group.start,
            );
        }
        let without_atoms = masked_string(&masked);
        for code in INLINE_CODE_RE.find_iter(&without_atoms) {
            mask(&mut masked, code.range());
        }
        let without_code = masked_string(&masked);
        for url in URL_RE.find_iter(&without_code) {
            let content = url.as_str().trim_end_matches(['*', '_', '~', '|']);
            mask(&mut masked, url.start()..url.start() + content.len());
        }
        for (pattern, token) in &FORMATS {
            for found in format_matches(pattern, &masked_string(&masked)) {
                let open = found.range.start..found.content.start;
                let close = found.content.end..found.range.end;
                mask(&mut masked, open.clone());
                mask(&mut masked, close.clone());
                let shift =
                    |range: Range<usize>| range.start + group.start..range.end + group.start;
                let (open, close) = (shift(open), shift(close));
                let (Some(open_segment), Some(close_segment)) =
                    (segment_of(open.start), segment_of(close.start))
                else {
                    continue;
                };
                if open_segment == close_segment {
                    continue;
                }
                formats.push(SpanningFormat {
                    token: *token,
                    content: open.end..close.start,
                    open,
                    close,
                });
            }
        }
    }
    formats
}
