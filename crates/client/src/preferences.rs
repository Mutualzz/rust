use mutualzz_protocol::{
    MessagePreferencesPatch, NotificationPreferencesPatch, PrivacyPreferencesPatch,
};

pub const CHAT_FONT_SCALE_MIN: f32 = 0.75;
pub const CHAT_FONT_SCALE_MAX: f32 = 1.5;
pub const CHAT_FONT_SCALE_STEP: f32 = 0.05;
pub const MESSAGE_DISPLAY_OPTIONS: [(&str, &str); 2] = [
    ("default", "settings:textAndChat.messageDisplayDefault"),
    ("compact", "settings:textAndChat.messageDisplayCompact"),
];
pub const TIMESTAMP_FORMAT_OPTIONS: [(&str, &str); 2] = [
    ("relative", "settings:textAndChat.timestampRelative"),
    ("absolute", "settings:textAndChat.timestampAbsolute"),
];
pub const QUICK_REACTION_SLOTS: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct MessagePreferences {
    pub message_display: String,
    pub chat_font_scale: f32,
    pub timestamp_format: String,
    pub show_role_colors_in_messages: bool,
    pub show_role_icons: bool,
    pub show_typing_indicators: bool,
    pub show_custom_typing_emojis: bool,
    pub send_typing_indicators: bool,
    pub show_link_embeds: bool,
    pub gif_autoplay: bool,
    pub reveal_all_spoilers: bool,
    pub quick_reaction_emojis: Vec<String>,
    pub favorite_emojis: Vec<String>,
    pub favorite_gifs: Vec<String>,
    pub favorite_stickers: Vec<String>,
    pub favorite_sounds: Vec<String>,
    pub show_emoji_picker: bool,
    pub show_gif_picker: bool,
    pub show_sticker_picker: bool,
    pub show_markdown_toolbar: bool,
    pub reply_with_mention: bool,
}

impl Default for MessagePreferences {
    fn default() -> Self {
        Self {
            message_display: "default".to_owned(),
            chat_font_scale: 1.0,
            timestamp_format: "relative".to_owned(),
            show_role_colors_in_messages: false,
            show_role_icons: true,
            show_typing_indicators: true,
            show_custom_typing_emojis: true,
            send_typing_indicators: true,
            show_link_embeds: true,
            gif_autoplay: true,
            reveal_all_spoilers: false,
            quick_reaction_emojis: Vec::new(),
            favorite_emojis: Vec::new(),
            favorite_gifs: Vec::new(),
            favorite_stickers: Vec::new(),
            favorite_sounds: Vec::new(),
            show_emoji_picker: true,
            show_gif_picker: true,
            show_sticker_picker: true,
            show_markdown_toolbar: true,
            reply_with_mention: true,
        }
    }
}

impl MessagePreferences {
    pub fn apply(&mut self, patch: &MessagePreferencesPatch) {
        let MessagePreferencesPatch {
            message_display,
            chat_font_scale,
            timestamp_format,
            show_role_colors_in_messages,
            show_role_icons,
            show_typing_indicators,
            show_custom_typing_emojis,
            send_typing_indicators,
            show_link_embeds,
            gif_autoplay,
            reveal_all_spoilers,
            quick_reaction_emojis,
            favorite_emojis,
            favorite_gifs,
            favorite_stickers,
            favorite_sounds,
            show_emoji_picker,
            show_gif_picker,
            show_sticker_picker,
            show_markdown_toolbar,
            reply_with_mention,
        } = patch.clone();
        if let Some(value) = message_display {
            self.message_display = value;
        }
        if let Some(value) = chat_font_scale {
            self.chat_font_scale = value;
        }
        if let Some(value) = timestamp_format {
            self.timestamp_format = value;
        }
        if let Some(value) = quick_reaction_emojis {
            self.quick_reaction_emojis = value;
        }
        if let Some(value) = favorite_emojis {
            self.favorite_emojis = value;
        }
        if let Some(value) = favorite_gifs {
            self.favorite_gifs = value;
        }
        if let Some(value) = favorite_stickers {
            self.favorite_stickers = value;
        }
        if let Some(value) = favorite_sounds {
            self.favorite_sounds = value;
        }
        let flags = [
            (
                &mut self.show_role_colors_in_messages,
                show_role_colors_in_messages,
            ),
            (&mut self.show_role_icons, show_role_icons),
            (&mut self.show_typing_indicators, show_typing_indicators),
            (
                &mut self.show_custom_typing_emojis,
                show_custom_typing_emojis,
            ),
            (&mut self.send_typing_indicators, send_typing_indicators),
            (&mut self.show_link_embeds, show_link_embeds),
            (&mut self.gif_autoplay, gif_autoplay),
            (&mut self.reveal_all_spoilers, reveal_all_spoilers),
            (&mut self.show_emoji_picker, show_emoji_picker),
            (&mut self.show_gif_picker, show_gif_picker),
            (&mut self.show_sticker_picker, show_sticker_picker),
            (&mut self.show_markdown_toolbar, show_markdown_toolbar),
            (&mut self.reply_with_mention, reply_with_mention),
        ];
        for (field, value) in flags {
            if let Some(value) = value {
                *field = value;
            }
        }
    }

    pub fn is_compact(&self) -> bool {
        self.message_display == "compact"
    }

    pub fn uses_absolute_timestamps(&self) -> bool {
        self.timestamp_format == "absolute"
    }
}

pub const IDLE_THRESHOLD_MINUTES: [u64; 5] = [1, 5, 10, 15, 30];
pub const DEFAULT_IDLE_THRESHOLD_MINUTES: u64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotificationPreferences {
    pub push_enabled: bool,
    pub push_direct_messages: bool,
    pub push_mentions: bool,
    pub share_activity: bool,
    pub share_recent_activity: bool,
}

impl Default for NotificationPreferences {
    fn default() -> Self {
        Self {
            push_enabled: true,
            push_direct_messages: true,
            push_mentions: true,
            share_activity: true,
            share_recent_activity: true,
        }
    }
}

impl NotificationPreferences {
    pub fn apply(&mut self, patch: &NotificationPreferencesPatch) {
        let fields = [
            (&mut self.push_enabled, patch.push_enabled),
            (&mut self.push_direct_messages, patch.push_direct_messages),
            (&mut self.push_mentions, patch.push_mentions),
            (&mut self.share_activity, patch.share_activity),
            (&mut self.share_recent_activity, patch.share_recent_activity),
        ];
        for (field, value) in fields {
            if let Some(value) = value {
                *field = value;
            }
        }
    }
}

pub const PRIVACY_OPTIONS: [(&str, &str); 3] = [
    ("everyone", "settings:privacy.privacyEveryone"),
    ("friends", "settings:privacy.privacyFriends"),
    ("nobody", "settings:privacy.privacyNobody"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyPreferences {
    pub who_can_dm: String,
    pub profile_visibility: String,
    pub convert_emoticons: bool,
    pub share_space_insights: bool,
}

impl Default for PrivacyPreferences {
    fn default() -> Self {
        Self {
            who_can_dm: "everyone".to_owned(),
            profile_visibility: "everyone".to_owned(),
            convert_emoticons: true,
            share_space_insights: true,
        }
    }
}

impl PrivacyPreferences {
    pub fn apply(&mut self, patch: &PrivacyPreferencesPatch) {
        if let Some(value) = &patch.who_can_dm {
            self.who_can_dm = value.clone();
        }
        if let Some(value) = &patch.profile_visibility {
            self.profile_visibility = value.clone();
        }
        if let Some(value) = patch.convert_emoticons {
            self.convert_emoticons = value;
        }
        if let Some(value) = patch.share_space_insights {
            self.share_space_insights = value;
        }
    }
}

pub fn favorite_emoji_key(unified: &str, skin_tone: Option<&str>) -> String {
    if unified.starts_with("custom:") {
        unified.to_owned()
    } else {
        format!("{unified}:{}", skin_tone.unwrap_or_default())
    }
}

pub fn toggle_favorite(favorites: &[String], key: &str) -> Vec<String> {
    match favorites.iter().position(|favorite| favorite == key) {
        Some(index) => favorites
            .iter()
            .enumerate()
            .filter(|(position, _)| *position != index)
            .map(|(_, favorite)| favorite.clone())
            .collect(),
        None => favorites
            .iter()
            .cloned()
            .chain(std::iter::once(key.to_owned()))
            .collect(),
    }
}

pub fn normalize_favorite_emoji_key(key: &str) -> String {
    if key.starts_with("custom:") {
        key.to_owned()
    } else {
        key.to_uppercase().replace("-FE0F", "")
    }
}

fn favorite_emoji_position(favorites: &[String], key: &str) -> Option<usize> {
    let wanted = normalize_favorite_emoji_key(key);
    favorites
        .iter()
        .position(|favorite| normalize_favorite_emoji_key(favorite) == wanted)
}

pub fn is_favorite_emoji(favorites: &[String], key: &str) -> bool {
    favorite_emoji_position(favorites, key).is_some()
}

pub fn toggle_favorite_emoji(favorites: &[String], key: &str) -> Vec<String> {
    match favorite_emoji_position(favorites, key) {
        Some(index) => favorites
            .iter()
            .enumerate()
            .filter(|(position, _)| *position != index)
            .map(|(_, favorite)| favorite.clone())
            .collect(),
        None => favorites
            .iter()
            .cloned()
            .chain(std::iter::once(key.to_owned()))
            .collect(),
    }
}

pub fn parse_favorite_emoji_key(key: &str) -> Option<(&str, Option<&str>)> {
    if key.starts_with("custom:") {
        return None;
    }
    let (unified, tone) = key.split_once(':').unwrap_or((key, ""));
    Some((unified, (!tone.is_empty()).then_some(tone)))
}

pub fn toggle_favorite_gif(favorites: &[String], entry: &str) -> Vec<String> {
    let url = entry.split('|').next().unwrap_or(entry);
    match favorites
        .iter()
        .position(|favorite| favorite.split('|').next() == Some(url))
    {
        Some(index) => favorites
            .iter()
            .enumerate()
            .filter(|(position, _)| *position != index)
            .map(|(_, favorite)| favorite.clone())
            .collect(),
        None => favorites
            .iter()
            .cloned()
            .chain(std::iter::once(entry.to_owned()))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorite_emoji_keys_match_electron() {
        assert_eq!(favorite_emoji_key("1F44F", None), "1F44F:");
        assert_eq!(favorite_emoji_key("1F44F", Some("1F3FB")), "1F44F:1F3FB");
        assert_eq!(favorite_emoji_key("custom:9", Some("1F3FB")), "custom:9");
        assert_eq!(parse_favorite_emoji_key("1F44F:"), Some(("1F44F", None)));
        assert_eq!(
            parse_favorite_emoji_key("1F44F:1F3FB"),
            Some(("1F44F", Some("1F3FB")))
        );
        assert_eq!(parse_favorite_emoji_key("custom:9"), None);
        let added = toggle_favorite(&[], "a");
        assert_eq!(added, vec!["a".to_owned()]);
        assert!(toggle_favorite(&added, "a").is_empty());
    }

    #[test]
    fn favorite_emojis_match_with_or_without_variation_selectors() {
        let from_mobile = vec!["2764:".to_owned(), "custom:9".to_owned()];
        assert!(is_favorite_emoji(&from_mobile, "2764-FE0F:"));
        assert!(is_favorite_emoji(&from_mobile, "custom:9"));
        assert!(!is_favorite_emoji(&from_mobile, "2764-FE0F:1F3FB"));
        assert_eq!(
            toggle_favorite_emoji(&from_mobile, "2764-FE0F:"),
            vec!["custom:9".to_owned()]
        );
        assert_eq!(
            toggle_favorite_emoji(&["custom:9".to_owned()], "1F44F:"),
            vec!["custom:9".to_owned(), "1F44F:".to_owned()]
        );
    }

    #[test]
    fn invite_type_accepts_numbers_and_numeric_strings() {
        let numeric: mutualzz_protocol::InviteDetails =
            serde_json::from_value(serde_json::json!({ "type": 1, "code": "a" })).unwrap();
        let text: mutualzz_protocol::InviteDetails =
            serde_json::from_value(serde_json::json!({ "type": "0", "code": "b" })).unwrap();
        assert_eq!(numeric.invite_type, 1);
        assert_eq!(text.invite_type, 0);
    }

    #[test]
    fn favorite_gifs_toggle_by_url_before_the_preview() {
        let added = toggle_favorite_gif(&[], "https://g/1|https://p/1");
        assert_eq!(added, vec!["https://g/1|https://p/1".to_owned()]);
        assert!(toggle_favorite_gif(&added, "https://g/1|https://p/other").is_empty());
    }

    #[test]
    fn patch_only_overrides_present_fields() {
        let mut preferences = MessagePreferences::default();
        preferences.apply(&MessagePreferencesPatch {
            reveal_all_spoilers: Some(true),
            quick_reaction_emojis: Some(vec!["1F44D:".to_owned()]),
            ..MessagePreferencesPatch::default()
        });
        assert!(preferences.reveal_all_spoilers);
        assert!(preferences.show_emoji_picker);
        assert_eq!(preferences.quick_reaction_emojis, vec!["1F44D:".to_owned()]);
    }

    #[test]
    fn settings_payload_reads_flattened_preferences() {
        let settings: mutualzz_protocol::UserSettings = serde_json::from_value(serde_json::json!({
            "timestampFormat": "absolute",
            "chatFontScale": 1.25,
            "preferEmbossed": true
        }))
        .unwrap();
        assert_eq!(
            settings.message_preferences.timestamp_format.as_deref(),
            Some("absolute")
        );
        assert_eq!(settings.message_preferences.chat_font_scale, Some(1.25));
        assert_eq!(settings.prefer_embossed, Some(true));
    }
}
