use std::ops::Range;

use super::input_code_blocks::{InputCodeLineKind, input_code_line_kinds};

const QUOTE_PREFIX: &str = "> ";
const MAX_HEADING_LEVEL: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputBlockKind {
    Line,
    Heading(u8),
    Quote,
    Code(InputCodeLineKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputBlock {
    pub kind: InputBlockKind,
    pub range: Range<usize>,
    pub hidden_prefix: Option<Range<usize>>,
    pub marker: Option<Range<usize>>,
}

fn heading_prefix(line: &str) -> Option<(u8, usize)> {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    (1..=MAX_HEADING_LEVEL)
        .contains(&hashes)
        .then_some(())
        .filter(|()| line[hashes..].starts_with(' '))
        .map(|()| (hashes as u8, hashes + 1))
}

pub fn input_blocks(text: &str) -> Vec<InputBlock> {
    let code_kinds = input_code_line_kinds(text);
    let mut blocks = Vec::new();
    let mut line_start = 0;
    for (line_index, line) in text.split('\n').enumerate() {
        let range = line_start..line_start + line.len();
        line_start = range.end + 1;
        if let Some(code_kind) = code_kinds.get(line_index).copied().flatten() {
            blocks.push(InputBlock {
                kind: InputBlockKind::Code(code_kind),
                range,
                hidden_prefix: None,
                marker: None,
            });
            continue;
        }
        if let Some((level, prefix_length)) = heading_prefix(line) {
            blocks.push(InputBlock {
                kind: InputBlockKind::Heading(level),
                hidden_prefix: None,
                marker: Some(range.start..range.start + prefix_length),
                range,
            });
            continue;
        }
        if line.starts_with(QUOTE_PREFIX) {
            blocks.push(InputBlock {
                kind: InputBlockKind::Quote,
                hidden_prefix: Some(range.start..range.start + QUOTE_PREFIX.len()),
                marker: None,
                range,
            });
            continue;
        }
        blocks.push(InputBlock {
            kind: InputBlockKind::Line,
            range,
            hidden_prefix: None,
            marker: None,
        });
    }
    blocks
}

fn small_text_marker(line: &str) -> Option<usize> {
    let rest = line.trim_start().strip_prefix("-#")?;
    let content = rest.trim_start();
    (content.len() < rest.len()).then(|| line.len() - content.len())
}

pub fn input_small_texts(text: &str) -> Vec<(Range<usize>, Range<usize>)> {
    input_blocks(text)
        .into_iter()
        .filter_map(|block| {
            let start = match block.kind {
                InputBlockKind::Line => block.range.start,
                InputBlockKind::Quote => block.hidden_prefix?.end,
                InputBlockKind::Heading(_) | InputBlockKind::Code(_) => return None,
            };
            let marker_length = small_text_marker(&text[start..block.range.end])?;
            Some((start..block.range.end, start..start + marker_length))
        })
        .collect()
}

pub fn input_block_prefixes(text: &str) -> Vec<Range<usize>> {
    input_blocks(text)
        .into_iter()
        .filter_map(|block| block.hidden_prefix)
        .collect()
}

pub fn is_input_block_prefix(source: &str) -> bool {
    source == QUOTE_PREFIX
}

pub fn input_block_markers(text: &str) -> Vec<Range<usize>> {
    input_blocks(text)
        .into_iter()
        .filter_map(|block| block.marker)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_quotes_and_code_lines_are_classified() {
        let text = "# Title\n> quote\n```\n# not a heading\n```\n#### four\n>no space";
        let kinds: Vec<InputBlockKind> = input_blocks(text)
            .into_iter()
            .map(|block| block.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                InputBlockKind::Heading(1),
                InputBlockKind::Quote,
                InputBlockKind::Code(InputCodeLineKind::FenceOpen),
                InputBlockKind::Code(InputCodeLineKind::Code),
                InputBlockKind::Code(InputCodeLineKind::FenceClose),
                InputBlockKind::Line,
                InputBlockKind::Line,
            ]
        );
    }

    #[test]
    fn prefixes_cover_the_hidden_syntax() {
        let text = "### Small\n> said";
        assert_eq!(input_block_prefixes(text), vec![10..12]);
        assert_eq!(input_block_markers(text), vec![0..4]);
        assert!(!is_input_block_prefix("## "));
        assert!(is_input_block_prefix("> "));
    }
}
