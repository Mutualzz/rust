use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::input_code_blocks::is_line_inside_code_block;

pub const MARKDOWN_TAG_NAMES: [&str; 2] = ["color", "effect"];

static TAG_QUERY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\[([a-z]*)(?:=([^\]\s]*))?$").expect("valid regex"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagSuggestionStage {
    Name,
    Value { tag_name: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagSuggestionQuery {
    pub range: Range<usize>,
    pub stage: TagSuggestionStage,
    pub query: String,
}

pub fn tag_suggestion_query(text: &str, cursor: usize) -> Option<TagSuggestionQuery> {
    let cursor = cursor.min(text.len());
    if !text.is_char_boundary(cursor) || is_line_inside_code_block(text, cursor) {
        return None;
    }
    let captures = TAG_QUERY_RE.captures(&text[..cursor])?;
    let whole = captures.get(0)?;
    let name = captures.get(1)?.as_str().to_ascii_lowercase();
    let range = whole.start()..cursor;

    let Some(value) = captures.get(2) else {
        return Some(TagSuggestionQuery {
            range,
            stage: TagSuggestionStage::Name,
            query: name,
        });
    };

    let tag_name = MARKDOWN_TAG_NAMES
        .into_iter()
        .find(|candidate| *candidate == name)?;
    Some(TagSuggestionQuery {
        range,
        stage: TagSuggestionStage::Value { tag_name },
        query: value.as_str().to_ascii_lowercase(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracket_starts_a_name_query() {
        assert_eq!(
            tag_suggestion_query("hi [co", 6),
            Some(TagSuggestionQuery {
                range: 3..6,
                stage: TagSuggestionStage::Name,
                query: "co".into(),
            })
        );
        assert_eq!(
            tag_suggestion_query("[", 1).map(|query| query.query),
            Some(String::new())
        );
    }

    #[test]
    fn equals_sign_switches_to_values() {
        assert_eq!(
            tag_suggestion_query("[Effect=Ra", 10),
            Some(TagSuggestionQuery {
                range: 0..10,
                stage: TagSuggestionStage::Value { tag_name: "effect" },
                query: "ra".into(),
            })
        );
        assert_eq!(tag_suggestion_query("[size=", 6), None);
    }

    #[test]
    fn closed_tags_and_code_blocks_do_not_suggest() {
        assert_eq!(tag_suggestion_query("[color=red]", 11), None);
        assert_eq!(tag_suggestion_query("[/col", 5), None);
        assert_eq!(tag_suggestion_query("```\n[co", 7), None);
    }
}
