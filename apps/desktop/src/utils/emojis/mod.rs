pub mod emoji_picker_data;
pub mod emoji_sprite;

use emoji_picker_data::{PICKER_CATEGORIES, PickerEmoji};
use mutualzz_client::markdown::{emoji_for_shortcode, emoji_for_unicode};

const SEARCH_LIMIT: usize = 60;

pub fn all_emojis() -> impl Iterator<Item = &'static PickerEmoji> {
    PICKER_CATEGORIES
        .iter()
        .flat_map(|category| category.emojis.iter())
}

pub fn search_emojis(query: &str) -> Vec<&'static PickerEmoji> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    all_emojis()
        .filter(|emoji| emoji.name.contains(&query) || emoji.short_name.contains(&query))
        .take(SEARCH_LIMIT)
        .collect()
}

pub fn find_emoji(unified: &str) -> Option<&'static PickerEmoji> {
    all_emojis().find(|emoji| emoji.unified == unified)
}

fn normalize_unified(unified: &str) -> String {
    unified.to_uppercase().replace("-FE0F", "")
}

pub fn find_emoji_by_native(native: &str) -> Option<(&'static PickerEmoji, Option<&'static str>)> {
    let unified = native
        .chars()
        .map(|character| format!("{:04X}", u32::from(character)))
        .collect::<Vec<_>>()
        .join("-");
    find_emoji_by_unified(&unified)
}

pub fn find_emoji_by_unified(
    unified: &str,
) -> Option<(&'static PickerEmoji, Option<&'static str>)> {
    let wanted = normalize_unified(unified);
    all_emojis().find_map(|emoji| {
        if normalize_unified(emoji.unified) == wanted {
            return Some((emoji, None));
        }
        emoji
            .skin_variations
            .iter()
            .find(|variation| normalize_unified(variation.unified) == wanted)
            .map(|variation| (emoji, Some(variation.tone)))
    })
}

pub fn sheet_position(emoji: &PickerEmoji, skin_tone: Option<&str>) -> (u16, u16) {
    skin_tone
        .and_then(|tone| {
            emoji
                .skin_variations
                .iter()
                .find(|variation| variation.tone == tone)
        })
        .map(|variation| (variation.sheet_x, variation.sheet_y))
        .unwrap_or((emoji.sheet_x, emoji.sheet_y))
}

pub fn unified_for(emoji: &PickerEmoji, skin_tone: Option<&str>) -> &'static str {
    skin_tone
        .and_then(|tone| {
            emoji
                .skin_variations
                .iter()
                .find(|variation| variation.tone == tone)
        })
        .map(|variation| variation.unified)
        .unwrap_or(emoji.unified)
}

pub fn unified_to_emoji(unified: &str) -> String {
    unified
        .split('-')
        .filter_map(|code_point| u32::from_str_radix(code_point, 16).ok())
        .filter_map(char::from_u32)
        .collect()
}

pub fn composer_shortcode(emoji: &PickerEmoji, skin_tone: Option<&str>) -> Option<String> {
    let base = emoji_for_shortcode(emoji.short_name)?;
    let chosen = skin_tone
        .filter(|_| !emoji.skin_variations.is_empty())
        .and_then(|tone| {
            let variant = unified_to_emoji(unified_for(emoji, Some(tone)));
            emoji_for_unicode(&variant)
                .or_else(|| emoji_for_unicode(&variant.replace('\u{fe0f}', "")))
        })
        .unwrap_or(base);
    Some(format!(
        ":{}:",
        chosen.name.trim_matches(':').to_lowercase()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_and_skin_tones_match_electron_data() {
        let clap = find_emoji("1F44F").expect("clap exists");
        assert_eq!(sheet_position(clap, None), (13, 11));
        assert_eq!(sheet_position(clap, Some("1F3FF")), (13, 16));
        assert_eq!(unified_to_emoji(unified_for(clap, Some("1F3FB"))), "👏🏻");
        assert!(
            search_emojis("clap")
                .iter()
                .any(|emoji| emoji.unified == "1F44F")
        );
        assert!(search_emojis("  ").is_empty());
    }

    #[test]
    fn native_emojis_resolve_with_or_without_variation_selectors() {
        let (heart, tone) = find_emoji_by_native("❤️").expect("heart exists");
        assert_eq!(heart.unified, "2764-FE0F");
        assert_eq!(tone, None);
        let (plain_heart, _tone) = find_emoji_by_native("\u{2764}").expect("plain heart exists");
        assert_eq!(plain_heart.unified, "2764-FE0F");
        let (clap, tone) = find_emoji_by_native("👏🏽").expect("toned clap exists");
        assert_eq!(clap.unified, "1F44F");
        assert_eq!(tone, Some("1F3FD"));
        assert!(find_emoji_by_native("a").is_none());
        let (heart_by_code, _tone) = find_emoji_by_unified("2764").expect("heart by code");
        assert_eq!(heart_by_code.unified, "2764-FE0F");
    }

    #[test]
    fn composer_inserts_emojibase_shortcodes() {
        let clap = find_emoji("1F44F").expect("clap exists");
        assert_eq!(composer_shortcode(clap, None).as_deref(), Some(":clap:"));
        let toned = composer_shortcode(clap, Some("1F3FB")).expect("skin tone exists");
        assert_ne!(toned, ":clap:");
    }
}
