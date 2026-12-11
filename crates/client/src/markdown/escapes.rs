use std::ops::Range;

const ESCAPE_PLACEHOLDER: u8 = 0x01;
const ESCAPED_LINK_STARTS: [&str; 2] = ["https://", "http://"];

pub fn is_escapable_character(byte: u8) -> bool {
    byte.is_ascii_punctuation()
}

pub fn is_escaped_link_start(text: &str, index: usize) -> bool {
    text.get(index..).is_some_and(|rest| {
        ESCAPED_LINK_STARTS
            .iter()
            .any(|start| rest.starts_with(start))
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownTextScan {
    pub escapes: Vec<usize>,
    pub code_ranges: Vec<Range<usize>>,
}

fn backtick_run_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while bytes.get(end) == Some(&b'`') {
        end += 1;
    }
    end
}

fn find_closing_backticks(bytes: &[u8], from: usize, length: usize) -> Option<usize> {
    let mut index = from;
    while index < bytes.len() {
        if bytes[index] != b'`' {
            index += 1;
            continue;
        }
        let run_end = backtick_run_end(bytes, index);
        if run_end - index == length {
            return Some(index);
        }
        index = run_end;
    }
    None
}

pub fn scan_markdown_text(text: &str) -> MarkdownTextScan {
    let bytes = text.as_bytes();
    let mut scan = MarkdownTextScan::default();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\'
            && (bytes
                .get(index + 1)
                .is_some_and(|next| is_escapable_character(*next))
                || is_escaped_link_start(text, index + 1))
        {
            scan.escapes.push(index);
            index += 2;
            continue;
        }
        if byte == b'`' {
            let run_end = backtick_run_end(bytes, index);
            let Some(close_start) = find_closing_backticks(bytes, run_end, run_end - index) else {
                index = run_end;
                continue;
            };
            let end = close_start + (run_end - index);
            scan.code_ranges.push(index..end);
            index = end;
            continue;
        }
        index += 1;
    }
    scan
}

pub fn find_markdown_escapes(text: &str) -> Vec<usize> {
    scan_markdown_text(text).escapes
}

pub fn is_escaped_at(text: &str, index: usize) -> bool {
    index > 0 && find_markdown_escapes(text).contains(&(index - 1))
}

pub fn mask_markdown_escapes(text: &str) -> String {
    let escapes = find_markdown_escapes(text);
    if escapes.is_empty() {
        return text.to_owned();
    }
    let mut bytes = text.as_bytes().to_vec();
    for escape in escapes {
        bytes[escape] = ESCAPE_PLACEHOLDER;
        bytes[escape + 1] = ESCAPE_PLACEHOLDER;
    }
    String::from_utf8(bytes).unwrap_or_else(|_error| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_escapes_outside_code_only() {
        let text = r"\*a\* `\*code\*` \h \https://x.com \\";
        let scan = scan_markdown_text(text);
        assert_eq!(scan.escapes, [0, 3, 20, 35]);
        assert_eq!(scan.code_ranges, vec![Range { start: 6, end: 16 }]);
    }

    #[test]
    fn masking_keeps_byte_offsets() {
        let text = r"hi \<@1> ünï \:smile:";
        let masked = mask_markdown_escapes(text);
        assert_eq!(masked.len(), text.len());
        assert!(masked.contains("\u{1}\u{1}@1>"));
        assert!(masked.contains("\u{1}\u{1}smile:"));
        assert!(masked.contains("ünï"));
    }

    #[test]
    fn escaped_backslash_frees_the_next_character() {
        assert!(!is_escaped_at(r"\\*", 2));
        assert!(is_escaped_at(r"\*", 1));
        assert!(!is_escaped_at("`\\*`", 2));
    }

    #[test]
    fn composer_leaves_escaped_text_alone() {
        use crate::markdown::{
            composer_atoms, emoticon_conversion, input_leaves,
            tag_suggestions::tag_suggestion_query,
        };
        assert!(composer_atoms(r"\<@1> \:smile: \<#2> \https://mutualzz.com/x ").is_empty());
        assert_eq!(composer_atoms(r"\\<@1>").len(), 1);
        let leaves = input_leaves(
            r"\*a\* **b**",
            crate::markdown::highlight::CodeThemeType::Dark,
        );
        assert!(
            leaves
                .iter()
                .any(|span| span.range == (0..1) && span.leaf.is_marker)
        );
        assert!(!leaves.iter().any(|span| span.leaf.italic));
        assert!(leaves.iter().any(|span| span.leaf.bold));
        assert!(emoticon_conversion(r"\:)", r"\:) ", 4).is_none());
        assert!(crate::mentions::mention_query(r"\@ev", 4).is_none());
        assert!(crate::mentions::mention_query(r"\\@ev", 5).is_some());
        assert!(crate::emoji_autocomplete::shortcode_query(r"\:smi", 5).is_none());
        assert!(crate::channel_suggestions::channel_query(r"a \#gen", 7).is_none());
        assert!(tag_suggestion_query(r"\[col", 5).is_none());
    }
}
