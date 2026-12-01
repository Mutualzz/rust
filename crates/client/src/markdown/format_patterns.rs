use std::ops::Range;
use std::sync::LazyLock;

use fancy_regex::Regex;

const WORD_CHARACTER: &str = r"[\p{L}\p{N}_]";
const INTRAWORD_UNDERSCORE: &str = r"(?<=[\p{L}\p{N}])_(?=[\p{L}\p{N}])";

pub struct FormatMatch {
    pub range: Range<usize>,
    pub content: Range<usize>,
}

fn create_pattern(open: &str, create_atom: impl Fn(&str) -> String, close: &str) -> Regex {
    let single_line = format!("(?:{})+?", create_atom(r"\n"));
    let multi_line = format!(r"(?!\s)(?:(?!\n\s*\n)(?:{}))+?(?<!\s)", create_atom(""));
    Regex::new(&format!("{open}({single_line}|{multi_line}){close}")).expect("valid format regex")
}

fn nested_pair(marker: &str, excluded: &str) -> String {
    let edge = format!("(?<!{marker}){marker}(?!{marker})");
    format!("{edge}[^{marker}{excluded}]+?{edge}")
}

pub static BOLD_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    create_pattern(
        r"\*\*",
        |excluded| format!(r"[^*{excluded}]|{}", nested_pair(r"\*", excluded)),
        r"\*\*",
    )
});
pub static ITALIC_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| create_pattern(r"\*", |excluded| format!("[^*{excluded}]"), r"\*"));
pub static UNDERLINE_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    create_pattern(
        "__",
        |excluded| {
            format!(
                "[^_{excluded}]|{INTRAWORD_UNDERSCORE}|{}",
                nested_pair("_", excluded)
            )
        },
        "__",
    )
});
pub static STRIKETHROUGH_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    create_pattern(
        "~~",
        |excluded| format!("[^~{excluded}]|(?<!~)~(?!~)"),
        "~~",
    )
});
pub static ITALIC_UNDERSCORE_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    create_pattern(
        &format!("(?<!{WORD_CHARACTER})_"),
        |excluded| format!("[^_{excluded}]|{INTRAWORD_UNDERSCORE}"),
        &format!("_(?!{WORD_CHARACTER})"),
    )
});

pub fn is_word_character(character: char) -> bool {
    character == '_' || character.is_alphabetic() || character.is_numeric()
}

pub fn format_matches(pattern: &Regex, text: &str) -> Vec<FormatMatch> {
    pattern
        .captures_iter(text)
        .map_while(Result::ok)
        .filter_map(|captures| {
            Some(FormatMatch {
                range: captures.get(0)?.range(),
                content: captures.get(1)?.range(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contents<'text>(pattern: &Regex, text: &'text str) -> Vec<&'text str> {
        format_matches(pattern, text)
            .into_iter()
            .map(|found| &text[found.content])
            .collect()
    }

    #[test]
    fn bold_allows_nested_italics_and_spans_lines() {
        assert_eq!(contents(&BOLD_PATTERN, "***both***"), vec!["both"]);
        assert_eq!(contents(&BOLD_PATTERN, "**a *b* c**"), vec!["a *b* c"]);
        assert_eq!(contents(&BOLD_PATTERN, "**a\nb**"), vec!["a\nb"]);
        assert!(contents(&BOLD_PATTERN, "**a\n\nb**").is_empty());
        assert!(contents(&BOLD_PATTERN, "** a\nb **").is_empty());
    }

    #[test]
    fn underscores_only_format_at_word_edges() {
        assert!(contents(&ITALIC_UNDERSCORE_PATTERN, "snake_case_name").is_empty());
        assert_eq!(
            contents(&ITALIC_UNDERSCORE_PATTERN, "_snake_case_ ok"),
            vec!["snake_case"]
        );
        assert_eq!(contents(&UNDERLINE_PATTERN, "__a_b__"), vec!["a_b"]);
        assert_eq!(contents(&STRIKETHROUGH_PATTERN, "~~a~b~~"), vec!["a~b"]);
    }
}
