use mutualzz_protocol::{
    EXPRESSION_TYPE_EMOJI, EXPRESSION_TYPE_SOUND, EXPRESSION_TYPE_STICKER, Expression,
};

pub const EMOJI_LIMIT: usize = 50;
pub const STICKER_LIMIT: usize = 50;
pub const SOUND_LIMIT: usize = 25;
pub const EXPRESSION_NAME_MAX_LENGTH: usize = 32;
pub const EXPRESSION_MIN_ZOOM: f64 = 0.5;
pub const EXPRESSION_MAX_ZOOM: f64 = 5.0;
pub const EXPRESSION_ZOOM_STEP: f64 = 0.1;
pub const EXPRESSION_ZOOM_SPEED: f64 = 0.1;
pub const EXPRESSION_CROP_SIZE: f64 = 256.0;

pub fn expression_limit(expression_type: u8) -> usize {
    match expression_type {
        EXPRESSION_TYPE_STICKER => STICKER_LIMIT,
        EXPRESSION_TYPE_SOUND => SOUND_LIMIT,
        _ => EMOJI_LIMIT,
    }
}

pub fn sanitize_emoji_name_input(value: &str) -> String {
    let mut collapsed = String::new();
    let mut in_separator_run = false;
    for character in value.to_lowercase().chars() {
        if character.is_whitespace() || character == '.' || character == '-' {
            if !in_separator_run {
                collapsed.push('_');
            }
            in_separator_run = true;
            continue;
        }
        in_separator_run = false;
        collapsed.push(character);
    }
    let allowed: String = collapsed
        .chars()
        .filter(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || *character == '_'
        })
        .collect();
    let mut deduplicated = String::new();
    for character in allowed.chars() {
        if character == '_' && deduplicated.ends_with('_') {
            continue;
        }
        deduplicated.push(character);
    }
    deduplicated.trim_start_matches('_').to_owned()
}

pub fn sanitize_emoji_name(value: &str) -> String {
    sanitize_emoji_name_input(value)
        .trim_end_matches('_')
        .to_owned()
}

fn unsafe_name_character(character: char) -> bool {
    matches!(character, '\u{0}'..='\u{1F}' | '\u{7F}' | '<' | '>' | '\\')
        || matches!(character, '\u{200B}'..='\u{200D}' | '\u{FEFF}')
}

pub fn sanitize_sticker_name_input(value: &str) -> String {
    let safe: String = value
        .chars()
        .filter(|character| !unsafe_name_character(*character))
        .collect();
    let mut collapsed = String::new();
    let mut in_whitespace = false;
    for character in safe.chars() {
        if character.is_whitespace() {
            if !in_whitespace {
                collapsed.push(' ');
            }
            in_whitespace = true;
            continue;
        }
        in_whitespace = false;
        collapsed.push(character);
    }
    collapsed.trim_start().to_owned()
}

pub fn sanitize_sticker_name(value: &str) -> String {
    sanitize_sticker_name_input(value).trim_end().to_owned()
}

pub fn sanitize_expression_name(value: &str, expression_type: u8) -> String {
    let typed = sanitize_expression_name_input(value, expression_type);
    if expression_type != EXPRESSION_TYPE_EMOJI {
        sanitize_sticker_name(&typed)
    } else {
        sanitize_emoji_name(&typed)
    }
}

pub fn sanitize_expression_name_input(value: &str, expression_type: u8) -> String {
    let sanitized = if expression_type != EXPRESSION_TYPE_EMOJI {
        sanitize_sticker_name_input(value)
    } else {
        sanitize_emoji_name_input(value)
    };
    let mut kept = String::new();
    let mut units = 0;
    for character in sanitized.chars() {
        units += character.len_utf16();
        if units > EXPRESSION_NAME_MAX_LENGTH {
            break;
        }
        kept.push(character);
    }
    kept
}

pub fn file_stem_name(filename: &str) -> &str {
    match filename.rfind('.') {
        Some(index) if index > 0 => &filename[..index],
        _ => filename,
    }
}

pub fn default_expression_name(filename: &str) -> &str {
    filename.split('.').next().unwrap_or_default()
}

pub fn own_expressions<'a>(
    expressions: &'a [Expression],
    user_id: Option<&'a str>,
    expression_type: u8,
) -> impl Iterator<Item = &'a Expression> + 'a {
    expressions.iter().filter(move |expression| {
        expression.expression_type == expression_type
            && expression.author_id.as_deref() == user_id
            && user_id.is_some()
            && expression.space_id.is_none()
    })
}

pub fn can_use_sticker(
    me_id: &str,
    sticker: &Expression,
    current_space: Option<(&str, u64)>,
) -> bool {
    if sticker.expression_type != mutualzz_protocol::EXPRESSION_TYPE_STICKER {
        return false;
    }
    if sticker.space_id.is_none() && sticker.author_id.as_deref() != Some(me_id) {
        return false;
    }
    let Some((space_id, permissions)) = current_space else {
        return true;
    };
    if sticker.space_id.as_deref() == Some(space_id) {
        return true;
    }
    crate::permissions::has_permission(
        permissions,
        crate::permissions::PERMISSION_USE_EXTERNAL_STICKERS,
    )
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum TopEmoji {
    Unicode { value: String },
    Expression { id: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
pub struct TopExpressions {
    #[serde(default)]
    pub emojis: Vec<TopEmoji>,
    #[serde(default)]
    pub stickers: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_expressions_decode_both_emoji_kinds() {
        let top: TopExpressions = serde_json::from_value(serde_json::json!({
            "emojis": [
                { "type": "unicode", "value": "🔥" },
                { "type": "expression", "id": "42" }
            ],
            "stickers": ["7"]
        }))
        .expect("decodes");
        assert_eq!(
            top.emojis,
            vec![
                TopEmoji::Unicode {
                    value: "🔥".to_owned()
                },
                TopEmoji::Expression {
                    id: "42".to_owned()
                }
            ]
        );
        assert_eq!(top.stickers, vec!["7".to_owned()]);
    }

    fn sticker(space_id: Option<&str>, author_id: &str) -> Expression {
        serde_json::from_value(serde_json::json!({
            "id": "1",
            "name": "wave",
            "type": mutualzz_protocol::EXPRESSION_TYPE_STICKER,
            "spaceId": space_id,
            "authorId": author_id,
            "assetHash": "hash",
            "animated": false,
        }))
        .unwrap()
    }

    #[test]
    fn stickers_follow_can_use_sticker() {
        let own = sticker(None, "me");
        let someone_elses = sticker(None, "other");
        let here = sticker(Some("10"), "other");
        let elsewhere = sticker(Some("20"), "other");
        assert!(can_use_sticker("me", &own, None));
        assert!(!can_use_sticker("me", &someone_elses, None));
        assert!(can_use_sticker("me", &elsewhere, None));
        assert!(can_use_sticker("me", &here, Some(("10", 0))));
        assert!(!can_use_sticker("me", &elsewhere, Some(("10", 0))));
        assert!(!can_use_sticker("me", &own, Some(("10", 0))));
        assert!(can_use_sticker(
            "me",
            &elsewhere,
            Some(("10", crate::permissions::PERMISSION_USE_EXTERNAL_STICKERS))
        ));
    }

    #[test]
    fn emoji_names_follow_the_validator() {
        assert_eq!(
            sanitize_emoji_name("My Cool-Emoji.png"),
            "my_cool_emoji_png"
        );
        assert_eq!(sanitize_emoji_name("__Hi!!  there__"), "hi_there");
        assert_eq!(sanitize_emoji_name("a "), "a");
        assert_eq!(sanitize_emoji_name("Ünïcode"), "ncode");
    }

    #[test]
    fn sticker_names_strip_unsafe_characters_and_collapse_spaces() {
        assert_eq!(
            sanitize_sticker_name("  My <Cool>\u{200B}  Sticker "),
            "My Cool Sticker"
        );
        assert_eq!(sanitize_sticker_name("a\\b\u{7}c"), "abc");
    }

    #[test]
    fn typing_keeps_a_trailing_space_or_underscore() {
        assert_eq!(sanitize_expression_name_input("my ", 1), "my ");
        assert_eq!(sanitize_expression_name_input("  my  cool", 1), "my cool");
        assert_eq!(sanitize_expression_name_input("my ", 0), "my_");
        assert_eq!(sanitize_expression_name_input("_my", 0), "my");
        assert_eq!(sanitize_expression_name("my ", 1), "my");
        assert_eq!(sanitize_expression_name("my_", 0), "my");
    }

    #[test]
    fn limits_are_per_type() {
        assert_eq!(expression_limit(0), EMOJI_LIMIT);
        assert_eq!(expression_limit(EXPRESSION_TYPE_STICKER), STICKER_LIMIT);
        assert_eq!(expression_limit(EXPRESSION_TYPE_SOUND), SOUND_LIMIT);
    }

    #[test]
    fn names_are_capped_at_32_characters() {
        let long = "a".repeat(40);
        assert_eq!(sanitize_expression_name(&long, 0).len(), 32);
    }

    #[test]
    fn default_name_is_the_part_before_the_first_dot() {
        assert_eq!(default_expression_name("party.parrot.gif"), "party");
        assert_eq!(default_expression_name("plain"), "plain");
    }
}
