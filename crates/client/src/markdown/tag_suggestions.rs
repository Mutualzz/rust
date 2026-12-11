use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::input_code_blocks::is_line_inside_code_block;

pub const MARKDOWN_TAG_NAMES: [&str; 3] = ["color", "effect", "anim"];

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

static TAG_REST_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([^\]\s\[]*)\]").expect("valid regex"));

fn is_completed_tag(text_after: &str, value: Option<&str>) -> bool {
    let Some(rest) = TAG_REST_RE.captures(text_after) else {
        return false;
    };
    let rest_length = rest.get(1).map_or(0, |found| found.len());
    value.is_none_or(|value| value.len() + rest_length > 0)
}

pub fn tag_suggestion_query(text: &str, cursor: usize) -> Option<TagSuggestionQuery> {
    let cursor = cursor.min(text.len());
    if !text.is_char_boundary(cursor) || is_line_inside_code_block(text, cursor) {
        return None;
    }
    let masked = super::escapes::mask_markdown_escapes(text);
    let captures = TAG_QUERY_RE.captures(&masked[..cursor])?;
    let whole = captures.get(0)?;
    let name = captures.get(1)?.as_str().to_ascii_lowercase();
    let range = whole.start()..cursor;
    let value_text = captures.get(2).map(|found| found.as_str());
    if is_completed_tag(&text[cursor..], value_text) {
        return None;
    }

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

    #[test]
    fn editing_a_completed_tag_does_not_suggest() {
        let text = "[color=red]hi[/color]";
        assert_eq!(tag_suggestion_query(text, 9), None);
        assert_eq!(tag_suggestion_query(text, 3), None);
        assert_eq!(tag_suggestion_query(text, 1), None);
        assert_eq!(
            tag_suggestion_query("[color=]hi[/color]", 7).map(|query| query.query),
            Some(String::new())
        );
        assert_eq!(
            tag_suggestion_query("[co hi]", 3).map(|query| query.query),
            Some("co".into())
        );
    }
}
