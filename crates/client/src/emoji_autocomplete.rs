use std::collections::HashMap;
use std::ops::Range;

use mutualzz_protocol::{EXPRESSION_TYPE_EMOJI, Expression};

use crate::markdown::composer_atoms;
use crate::markdown::default_emojis_in_order;

pub const MIN_QUERY_LENGTH: usize = 2;
const MAX_CUSTOM: usize = 7;
const MAX_STANDARD: usize = 7;
const MAX_TOTAL: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcodeQuery {
    pub range: Range<usize>,
    pub query: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmojiSuggestion {
    Standard {
        key: String,
        label: String,
        hexcode: &'static str,
        insert_name: String,
    },
    Custom {
        key: String,
        label: String,
        expression: Expression,
    },
}

impl EmojiSuggestion {
    pub fn key(&self) -> &str {
        match self {
            EmojiSuggestion::Standard { key, .. } | EmojiSuggestion::Custom { key, .. } => key,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            EmojiSuggestion::Standard { label, .. } | EmojiSuggestion::Custom { label, .. } => {
                label
            }
        }
    }

    pub fn insert_text(&self) -> String {
        match self {
            EmojiSuggestion::Standard { insert_name, .. } => format!(":{insert_name}: "),
            EmojiSuggestion::Custom { expression, .. } => {
                if expression.animated {
                    format!("<a:{}:{}> ", expression.name, expression.id)
                } else {
                    format!("<:{}:{}> ", expression.name, expression.id)
                }
            }
        }
    }
}

pub fn shortcode_query(text: &str, cursor: usize) -> Option<ShortcodeQuery> {
    let before = text.get(..cursor)?;
    let colon = before.rfind(':')?;
    let query = &before[colon + 1..];
    if query.is_empty()
        || query.chars().any(char::is_whitespace)
        || crate::markdown::is_escaped_at(text, colon)
    {
        return None;
    }
    if composer_atoms(text)
        .iter()
        .any(|atom| atom.range.contains(&colon))
    {
        return None;
    }
    Some(ShortcodeQuery {
        range: colon..cursor,
        query: query.to_owned(),
    })
}

pub struct EmojiUsage<'a> {
    pub current_user_id: &'a str,
    pub current_space_id: Option<&'a str>,
    pub can_use_external: bool,
    pub joined_space_ids: &'a [String],
}

pub fn can_use_custom_emoji(emoji: &Expression, usage: &EmojiUsage) -> bool {
    if emoji.expression_type != EXPRESSION_TYPE_EMOJI {
        return false;
    }
    let authored = emoji.author_id.as_deref() == Some(usage.current_user_id);
    if emoji.space_id.is_none() && !authored {
        return false;
    }
    let Some(current_space_id) = usage.current_space_id else {
        return match emoji.space_id.as_deref() {
            None => authored,
            Some(space_id) => usage
                .joined_space_ids
                .iter()
                .any(|joined| joined == space_id),
        };
    };
    if emoji.space_id.as_deref() == Some(current_space_id) {
        return true;
    }
    usage.can_use_external
}

fn deduplicated_labels(expressions: &[&Expression]) -> HashMap<String, String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for expression in expressions {
        *counts
            .entry(expression.name.trim().to_lowercase())
            .or_default() += 1;
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut labels = HashMap::new();
    for expression in expressions {
        let key = expression.name.trim().to_lowercase();
        let label = if counts.get(&key).copied().unwrap_or_default() == 1 {
            expression.name.clone()
        } else {
            let index = seen.entry(key).or_default();
            let label = if *index == 0 {
                expression.name.clone()
            } else {
                format!("{}_{}", expression.name, index)
            };
            *index += 1;
            label
        };
        labels.insert(expression.id.clone(), label);
    }
    labels
}

pub fn emoji_suggestions(query: &str, usable_custom: &[&Expression]) -> Vec<EmojiSuggestion> {
    if query.chars().count() < MIN_QUERY_LENGTH {
        return Vec::new();
    }
    let lower_query = query.to_lowercase();
    let labels = deduplicated_labels(usable_custom);
    let mut custom = Vec::new();
    let mut seen_ids: Vec<&str> = Vec::new();
    for expression in usable_custom {
        if custom.len() >= MAX_CUSTOM {
            break;
        }
        if seen_ids.contains(&expression.id.as_str()) {
            continue;
        }
        let display = labels
            .get(&expression.id)
            .cloned()
            .unwrap_or_else(|| expression.name.clone());
        if !expression.name.to_lowercase().contains(&lower_query)
            && !display.to_lowercase().contains(&lower_query)
        {
            continue;
        }
        seen_ids.push(&expression.id);
        custom.push(EmojiSuggestion::Custom {
            key: format!("custom-{}", expression.id),
            label: format!(":{display}:"),
            expression: (*expression).clone(),
        });
    }
    let mut standard: Vec<(bool, EmojiSuggestion)> = Vec::new();
    for emoji in default_emojis_in_order() {
        if standard.len() >= MAX_STANDARD {
            break;
        }
        let Some(matched) = emoji
            .shortcodes
            .iter()
            .find(|shortcode| shortcode.contains(lower_query.as_str()))
        else {
            continue;
        };
        standard.push((
            matched.starts_with(lower_query.as_str()),
            EmojiSuggestion::Standard {
                key: format!("standard-{}-{matched}", emoji.hexcode),
                label: format!(":{matched}:"),
                hexcode: emoji.hexcode,
                insert_name: emoji
                    .shortcodes
                    .first()
                    .map_or_else(|| emoji.unicode.to_owned(), |first| (*first).to_owned()),
            },
        ));
    }
    standard.sort_by_key(|(prefix, _suggestion)| !*prefix);
    custom
        .into_iter()
        .chain(standard.into_iter().map(|(_prefix, suggestion)| suggestion))
        .take(MAX_TOTAL)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expression(id: &str, name: &str, space_id: Option<&str>, author_id: &str) -> Expression {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "type": 0,
            "name": name,
            "assetHash": "hash",
            "authorId": author_id,
            "spaceId": space_id,
            "animated": false,
        }))
        .expect("expression")
    }

    #[test]
    fn query_starts_at_the_last_colon_and_skips_atoms() {
        assert_eq!(
            shortcode_query("hello :sm", 9),
            Some(ShortcodeQuery {
                range: 6..9,
                query: "sm".to_owned()
            })
        );
        assert_eq!(shortcode_query("hello :sm ile", 13), None);
        assert_eq!(shortcode_query("hello :", 7), None);
        assert_eq!(shortcode_query(":smile:ab", 9), None);
    }

    #[test]
    fn suggestions_put_custom_first_then_prefix_matches() {
        let party = expression("1", "party", None, "me");
        let suggestions = emoji_suggestions("pa", &[&party]);
        assert!(matches!(
            suggestions.first(),
            Some(EmojiSuggestion::Custom { .. })
        ));
        assert!(suggestions.len() <= MAX_TOTAL);
        let standard: Vec<&str> = suggestions
            .iter()
            .filter_map(|suggestion| match suggestion {
                EmojiSuggestion::Standard { label, .. } => Some(label.as_str()),
                EmojiSuggestion::Custom { .. } => None,
            })
            .collect();
        let first_non_prefix = standard.iter().position(|label| !label.starts_with(":pa"));
        if let Some(index) = first_non_prefix {
            assert!(
                standard[index..]
                    .iter()
                    .all(|label| !label.starts_with(":pa"))
            );
        }
        assert!(emoji_suggestions("p", &[&party]).is_empty());
    }

    #[test]
    fn duplicate_custom_names_get_numbered_labels() {
        let first = expression("1", "cat", Some("10"), "a");
        let second = expression("2", "Cat", Some("11"), "b");
        let suggestions = emoji_suggestions("cat", &[&first, &second]);
        let labels: Vec<&str> = suggestions
            .iter()
            .take(2)
            .map(EmojiSuggestion::label)
            .collect();
        assert_eq!(labels, vec![":cat:", ":Cat_1:"]);
        assert_eq!(suggestions[1].insert_text(), "<:Cat:2> ");
    }

    #[test]
    fn custom_emoji_usage_follows_space_and_ownership_rules() {
        let joined = vec!["10".to_owned()];
        let personal = expression("1", "mine", None, "me");
        let other_personal = expression("2", "theirs", None, "someone");
        let space = expression("3", "space", Some("10"), "someone");
        let foreign = expression("4", "foreign", Some("99"), "someone");
        let outside = EmojiUsage {
            current_user_id: "me",
            current_space_id: None,
            can_use_external: false,
            joined_space_ids: &joined,
        };
        assert!(can_use_custom_emoji(&personal, &outside));
        assert!(!can_use_custom_emoji(&other_personal, &outside));
        assert!(can_use_custom_emoji(&space, &outside));
        assert!(!can_use_custom_emoji(&foreign, &outside));
        let inside = EmojiUsage {
            current_space_id: Some("10"),
            ..outside
        };
        assert!(can_use_custom_emoji(&space, &inside));
        assert!(!can_use_custom_emoji(&foreign, &inside));
        assert!(!can_use_custom_emoji(&personal, &inside));
        let external = EmojiUsage {
            can_use_external: true,
            ..inside
        };
        assert!(can_use_custom_emoji(&foreign, &external));
    }
}
