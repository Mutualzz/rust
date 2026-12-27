use mutualzz_i18n::{t, t_count};
use std::collections::HashMap;

use mutualzz_client::profile::music::{MusicTrack, ProfileMusic};
use mutualzz_protocol::{
    BadgeSettings, DisplayNameStyle, ProfileBlock, ProfileBlockContent, ProfileMobileLayoutEntry,
    TypingEmojis, UserProfile,
};
use mutualzz_ui_core::profile_canvas::{BlockRect, ProfileBlockKind, clamp_block};
use serde::Serialize;

const BIO_MAX_LENGTH: usize = 512;
const PRONOUNS_MAX_LENGTH: usize = 32;
const DEFAULT_TRACK_SOURCE: &str = "itunes";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProfileDraft {
    pub bio: String,
    pub pronouns: String,
    pub banner: Option<String>,
    pub background_color: Option<String>,
    pub background_image: Option<String>,
    pub background_image_fit: Option<String>,
    pub page_font_family: Option<String>,
    pub theme: Option<serde_json::Value>,
    pub display_name_style: Option<DisplayNameStyle>,
    pub typing_emojis: Option<TypingEmojis>,
    pub typing_emoji_animation: Option<String>,
    pub typing_text: Option<String>,
    pub badge_settings: Option<BadgeSettings>,
    pub profile_music_url: Option<String>,
    pub profile_music_track_id: Option<String>,
    pub profile_music_track_source: Option<String>,
    pub profile_music_track_selection: Option<MusicTrack>,
    pub profile_music_title: Option<String>,
    pub profile_music_author_name: Option<String>,
    pub blocks: Vec<ProfileBlock>,
    pub mobile_layout: Vec<ProfileMobileLayoutEntry>,
    pub nickname: Option<String>,
    pub avatar: Option<Option<String>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSavePayload {
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub banner: Option<String>,
    pub background_color: Option<String>,
    pub background_image: Option<String>,
    pub background_image_fit: Option<String>,
    pub page_font_family: Option<String>,
    pub theme: Option<serde_json::Value>,
    pub display_name_style: Option<DisplayNameStyle>,
    pub typing_emojis: Option<TypingEmojis>,
    pub typing_emoji_animation: Option<String>,
    pub typing_text: Option<String>,
    pub badge_settings: Option<BadgeSettings>,
    pub profile_music_url: Option<String>,
    pub profile_music_track_id: Option<String>,
    pub profile_music_track_source: Option<String>,
    pub profile_music_title: Option<String>,
    pub profile_music_author_name: Option<String>,
    pub blocks: Vec<ProfileBlock>,
    pub mobile_layout: Vec<ProfileMobileLayoutEntry>,
}

fn block_kind(block: &ProfileBlock) -> Option<ProfileBlockKind> {
    ProfileBlockKind::from_type_name(block.content.type_name())
}

pub fn normalize_profile_block(mut block: ProfileBlock) -> ProfileBlock {
    if let Some(kind) = block_kind(&block) {
        let clamped = clamp_block(
            kind,
            BlockRect {
                x: block.x,
                y: block.y,
                width: block.width,
                height: block.height,
            },
        );
        block.x = clamped.x;
        block.y = clamped.y;
        block.width = clamped.width;
        block.height = clamped.height;
    }
    block
}

fn migrate_legacy_hidden_block(mut block: ProfileBlock) -> ProfileBlock {
    if block.hidden == Some(true) {
        block.hidden = None;
        block.visibility = Some("nobody".to_owned());
    }
    block
}

pub fn remove_single_member_groups(mut blocks: Vec<ProfileBlock>) -> Vec<ProfileBlock> {
    let mut sizes: HashMap<String, usize> = HashMap::new();
    for group_id in blocks.iter().filter_map(|block| block.group_id.clone()) {
        *sizes.entry(group_id).or_default() += 1;
    }
    for block in &mut blocks {
        if block
            .group_id
            .as_ref()
            .is_some_and(|group_id| sizes.get(group_id).copied().unwrap_or(0) < 2)
        {
            block.group_id = None;
        }
    }
    blocks
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value.filter(|value| !value.is_empty()).map(str::to_owned)
}

pub fn draft_from_profile(profile: &UserProfile) -> ProfileDraft {
    let music = profile.profile_music.as_ref().and_then(ProfileMusic::parse);
    let track_id = music.as_ref().and_then(|music| {
        music
            .music_track
            .as_ref()
            .map(|track| track.id.clone())
            .or_else(|| {
                music
                    .spotify
                    .as_ref()
                    .filter(|spotify| spotify.spotify_type == "track")
                    .map(|spotify| spotify.id.clone())
            })
    });
    let track_source = music
        .as_ref()
        .and_then(|music| music.music_track.as_ref())
        .map(|track| track.source.clone());
    let resolved_source = track_id.as_ref().map(|_| {
        track_source
            .clone()
            .unwrap_or_else(|| DEFAULT_TRACK_SOURCE.to_owned())
    });
    let selection = track_id
        .as_ref()
        .zip(music.as_ref())
        .map(|(id, music)| MusicTrack {
            source: track_source
                .clone()
                .unwrap_or_else(|| DEFAULT_TRACK_SOURCE.to_owned()),
            id: id.clone(),
            name: Some(
                music
                    .title
                    .clone()
                    .unwrap_or_else(|| t("settings:profile.inspector.profileMusic")),
            ),
            artists: Some(music.author_name.clone().unwrap_or_default()),
            image: music.image.clone(),
            preview_url: music.preview_url.clone(),
            track_url: Some(music.url.clone()),
            album: None,
        });
    let uploaded = music.as_ref().filter(|music| music.audio_hash.is_some());
    let music_url = music.as_ref().and_then(|music| {
        music.audio_hash.clone().or_else(|| {
            (music.music_track.is_none() && music.spotify.is_none()).then(|| music.url.clone())
        })
    });
    let mobile_layout = profile.mobile_layout.clone().unwrap_or_default();
    ProfileDraft {
        bio: profile.bio.clone().unwrap_or_default(),
        pronouns: profile.pronouns.clone().unwrap_or_default(),
        banner: profile.banner.clone(),
        background_color: profile.background_color.clone(),
        background_image: profile.background_image.clone(),
        background_image_fit: profile.background_image_fit.clone(),
        page_font_family: profile.page_font_family.clone(),
        theme: profile.theme.clone(),
        display_name_style: profile.display_name_style.clone(),
        typing_emojis: profile.typing_emojis.clone(),
        typing_emoji_animation: profile.typing_emoji_animation.clone(),
        typing_text: profile.typing_text.clone(),
        badge_settings: profile.badge_settings.clone(),
        profile_music_url: music_url,
        profile_music_track_id: track_id,
        profile_music_track_source: resolved_source,
        profile_music_track_selection: selection,
        profile_music_title: uploaded.and_then(|music| music.title.clone()),
        profile_music_author_name: uploaded.and_then(|music| music.author_name.clone()),
        blocks: profile
            .blocks
            .clone()
            .into_iter()
            .filter(|block| {
                !matches!(&block.content, ProfileBlockContent::Embed { kind, .. } if kind.is_empty())
            })
            .map(normalize_profile_block)
            .map(migrate_legacy_hidden_block)
            .collect(),
        mobile_layout,
        nickname: None,
        avatar: None,
    }
}

pub fn empty_draft() -> ProfileDraft {
    ProfileDraft::default()
}

const PROFILE_EMBED_KINDS: [&str; 8] = [
    "youtube",
    "spotify",
    "appleMusic",
    "soundcloud",
    "twitch",
    "github",
    "steam",
    "minecraft",
];
const PROFILE_EMBED_URL_MAX_LENGTH: usize = 2048;

fn is_saveable_embed(kind: &str, url: Option<&str>) -> bool {
    PROFILE_EMBED_KINDS.contains(&kind)
        && url.is_some_and(|url| {
            url.encode_utf16().count() <= PROFILE_EMBED_URL_MAX_LENGTH
                && url::Url::parse(url).is_ok_and(|parsed| parsed.scheme() == "https")
        })
}

pub fn prepare_blocks_for_save(blocks: &[ProfileBlock]) -> Vec<ProfileBlock> {
    remove_single_member_groups(
        blocks
            .iter()
            .cloned()
            .map(normalize_profile_block)
            .filter(|block| match &block.content {
                ProfileBlockContent::Embed { kind, url } => is_saveable_embed(kind, url.as_deref()),
                ProfileBlockContent::Image { src, .. } => !src.trim().is_empty(),
                ProfileBlockContent::Sticker { expression_id } => !expression_id.trim().is_empty(),
                ProfileBlockContent::Links { links } => {
                    !links.iter().all(|link| link.url.trim().is_empty())
                }
                _ => true,
            })
            .collect(),
    )
}

pub fn api_error_message(error: &anyhow::Error, fallback: &str) -> String {
    if let Some(rest_error) = mutualzz_client::rest_error(error) {
        if let Some(first) = rest_error
            .errors
            .first()
            .filter(|field| !field.message.is_empty())
        {
            return first.message.clone();
        }
        if !rest_error.message.trim().is_empty() {
            return rest_error.message.clone();
        }
        return fallback.to_owned();
    }
    let message = error.to_string();
    if message.trim().is_empty() {
        fallback.to_owned()
    } else {
        message
    }
}

pub fn validate_draft_for_save(draft: &ProfileDraft) -> Option<String> {
    let count = |predicate: &dyn Fn(&ProfileBlockContent) -> bool| {
        draft
            .blocks
            .iter()
            .filter(|block| predicate(&block.content))
            .count()
    };
    let empty_images = count(
        &|content| matches!(content, ProfileBlockContent::Image { src, .. } if src.trim().is_empty()),
    );
    let empty_stickers = count(
        &|content| matches!(content, ProfileBlockContent::Sticker { expression_id } if expression_id.trim().is_empty()),
    );
    let empty_links = count(&|content| {
        matches!(content, ProfileBlockContent::Links { links } if links
            .iter()
            .all(|link| link.url.trim().is_empty() || link.label.trim().is_empty()))
    });
    if empty_images > 0 {
        return Some(t_count(
            "settings:profile.inspector.validation.emptyImages",
            empty_images as i64,
            &[],
        ));
    }
    if empty_stickers > 0 {
        return Some(t_count(
            "settings:profile.inspector.validation.emptyStickers",
            empty_stickers as i64,
            &[],
        ));
    }
    if empty_links > 0 {
        return Some(t_count(
            "settings:profile.inspector.validation.emptyLinks",
            empty_links as i64,
            &[],
        ));
    }
    if draft.bio.encode_utf16().count() > BIO_MAX_LENGTH {
        return Some(t("settings:profile.inspector.validation.bioTooLong").to_owned());
    }
    if draft.pronouns.encode_utf16().count() > PRONOUNS_MAX_LENGTH {
        return Some(t("settings:profile.inspector.validation.pronounsTooLong").to_owned());
    }
    None
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMusicSaveFields {
    pub profile_music_url: Option<String>,
    pub profile_music_track_id: Option<String>,
    pub profile_music_track_source: Option<String>,
    pub profile_music_title: Option<String>,
    pub profile_music_author_name: Option<String>,
}

impl ProfileMusicSaveFields {
    pub fn cleared() -> Self {
        Self {
            profile_music_url: None,
            profile_music_track_id: None,
            profile_music_track_source: None,
            profile_music_title: None,
            profile_music_author_name: None,
        }
    }
}

pub fn profile_music_save_fields(draft: &ProfileDraft) -> ProfileMusicSaveFields {
    let has_track = draft.profile_music_track_id.is_some();
    ProfileMusicSaveFields {
        profile_music_url: (!has_track)
            .then(|| draft.profile_music_url.clone())
            .flatten(),
        profile_music_track_id: draft.profile_music_track_id.clone(),
        profile_music_track_source: has_track
            .then(|| draft.profile_music_track_source.clone())
            .flatten(),
        profile_music_title: (!has_track)
            .then(|| draft.profile_music_title.clone())
            .flatten(),
        profile_music_author_name: (!has_track)
            .then(|| draft.profile_music_author_name.clone())
            .flatten(),
    }
}

pub fn save_payload(draft: &ProfileDraft) -> ProfileSavePayload {
    let music = profile_music_save_fields(draft);
    let trimmed = |value: &str| non_empty(Some(value.trim()));
    ProfileSavePayload {
        bio: trimmed(&draft.bio),
        pronouns: trimmed(&draft.pronouns),
        banner: draft.banner.clone(),
        background_color: draft.background_color.clone(),
        background_image: draft.background_image.clone(),
        background_image_fit: draft.background_image_fit.clone(),
        page_font_family: draft.page_font_family.clone(),
        theme: draft.theme.clone(),
        display_name_style: draft.display_name_style.clone(),
        typing_emojis: draft.typing_emojis.clone(),
        typing_emoji_animation: draft.typing_emoji_animation.clone(),
        typing_text: draft.typing_text.clone(),
        badge_settings: draft.badge_settings.clone(),
        profile_music_url: music.profile_music_url,
        profile_music_track_id: music.profile_music_track_id,
        profile_music_track_source: music.profile_music_track_source,
        profile_music_title: music.profile_music_title,
        profile_music_author_name: music.profile_music_author_name,
        blocks: prepare_blocks_for_save(&draft.blocks),
        mobile_layout: draft.mobile_layout.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(value: serde_json::Value) -> UserProfile {
        serde_json::from_value(value).unwrap()
    }

    fn block(value: serde_json::Value) -> ProfileBlock {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn drafts_migrate_hidden_blocks_and_keep_uploaded_music_titles() {
        let source = profile(serde_json::json!({
            "userId": "1",
            "bio": "hi",
            "profileMusic": { "url": "abc", "audioHash": "abc", "title": "Song" },
            "blocks": [
                { "id": "a", "type": "text", "content": "x", "x": 0, "y": 0, "width": 30, "height": 10, "hidden": true },
                { "id": "b", "type": "embed", "x": 0, "y": 0, "width": 30, "height": 20 }
            ]
        }));
        let draft = draft_from_profile(&source);
        assert_eq!(draft.bio, "hi");
        assert_eq!(draft.profile_music_url.as_deref(), Some("abc"));
        assert_eq!(draft.profile_music_title.as_deref(), Some("Song"));
        assert_eq!(draft.blocks.len(), 1);
        assert_eq!(draft.blocks[0].hidden, None);
        assert_eq!(draft.blocks[0].visibility.as_deref(), Some("nobody"));
    }

    #[test]
    fn saving_drops_empty_blocks_and_single_member_groups() {
        let blocks = vec![
            block(
                serde_json::json!({ "id": "a", "type": "image", "src": "", "x": 0, "y": 0, "width": 20, "height": 20 }),
            ),
            block(
                serde_json::json!({ "id": "b", "type": "text", "content": "x", "x": 0, "y": 0, "width": 30, "height": 10, "groupId": "g" }),
            ),
            block(
                serde_json::json!({ "id": "c", "type": "embed", "kind": "youtube", "x": 0, "y": 0, "width": 30, "height": 20 }),
            ),
        ];
        let saved = prepare_blocks_for_save(&blocks);
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].id, "b");
        assert_eq!(saved[0].group_id, None);
    }

    #[test]
    fn complete_embeds_survive_the_save() {
        let embed = |kind: &str, url: &str| {
            block(
                serde_json::json!({ "id": "e", "type": "embed", "kind": kind, "url": url, "x": 0, "y": 0, "width": 30, "height": 20 }),
            )
        };
        assert_eq!(
            prepare_blocks_for_save(&[embed("youtube", "https://youtu.be/abc")]).len(),
            1
        );
        assert!(prepare_blocks_for_save(&[embed("youtube", "http://youtu.be/abc")]).is_empty());
        assert!(prepare_blocks_for_save(&[embed("myspace", "https://example.com")]).is_empty());
        assert!(prepare_blocks_for_save(&[embed("youtube", "not a url")]).is_empty());
    }

    #[test]
    fn validation_matches_the_electron_messages() {
        let mut draft = empty_draft();
        draft.blocks.push(block(serde_json::json!({ "id": "a", "type": "image", "src": " ", "x": 0, "y": 0, "width": 20, "height": 20 })));
        assert_eq!(
            validate_draft_for_save(&draft).as_deref(),
            Some("Remove or upload images for 1 image block before saving")
        );
        draft.blocks.clear();
        draft.pronouns = "x".repeat(33);
        assert_eq!(
            validate_draft_for_save(&draft).as_deref(),
            Some("Pronouns must be at most 32 characters")
        );
    }

    #[test]
    fn save_payload_keeps_mobile_layout_and_clears_music_fields_for_tracks() {
        let source = profile(serde_json::json!({
            "userId": "1",
            "blocks": [{ "id": "m", "type": "text", "content": "hi", "x": 0, "y": 0, "width": 30, "height": 10 }],
            "mobileLayout": [{ "id": "m", "size": "s", "order": 0 }],
        }));
        let mut draft = draft_from_profile(&source);
        draft.profile_music_track_id = Some("42".to_owned());
        draft.profile_music_track_source = Some("itunes".to_owned());
        draft.profile_music_url = Some("https://example.com".to_owned());
        draft.bio = "  ".to_owned();
        let payload = serde_json::to_value(save_payload(&draft)).unwrap();
        assert!(payload.get("mobileBlocks").is_none());
        assert_eq!(payload["blocks"][0]["id"], "m");
        assert_eq!(
            payload["mobileLayout"],
            serde_json::json!([{ "id": "m", "size": "s", "order": 0 }])
        );
        assert_eq!(payload["profileMusicUrl"], serde_json::Value::Null);
        assert_eq!(payload["profileMusicTrackSource"], "itunes");
        assert_eq!(payload["bio"], serde_json::Value::Null);
    }
}

#[derive(Default)]
struct ProfilePreviewDraft {
    user_id: Option<String>,
    space_id: Option<String>,
    draft: Option<ProfileDraft>,
}

impl gpui::Global for ProfilePreviewDraft {}

pub fn set_preview_draft(
    user_id: &str,
    draft: ProfileDraft,
    space_id: Option<&str>,
    cx: &mut gpui::App,
) {
    cx.set_global(ProfilePreviewDraft {
        user_id: Some(user_id.to_owned()),
        space_id: space_id.map(str::to_owned),
        draft: Some(draft),
    });
}

pub fn preview_draft(
    user_id: &str,
    space_id: Option<&str>,
    cx: &gpui::App,
) -> Option<ProfileDraft> {
    let preview = cx.try_global::<ProfilePreviewDraft>()?;
    if preview.user_id.as_deref() != Some(user_id) || preview.space_id.as_deref() != space_id {
        return None;
    }
    preview.draft.clone()
}

pub fn preview_space_id(user_id: &str, cx: &gpui::App) -> Option<String> {
    let preview = cx.try_global::<ProfilePreviewDraft>()?;
    if preview.user_id.as_deref() != Some(user_id) || preview.draft.is_none() {
        return None;
    }
    preview.space_id.clone()
}

pub fn clear_preview_draft(cx: &mut gpui::App) {
    if cx.has_global::<ProfilePreviewDraft>() {
        cx.set_global(ProfilePreviewDraft::default());
    }
}

pub fn has_profile_draft_content(draft: &ProfileDraft) -> bool {
    !draft.blocks.is_empty()
        || !draft.bio.trim().is_empty()
        || !draft.pronouns.trim().is_empty()
        || draft.banner.is_some()
        || draft.background_color.is_some()
        || draft.background_image.is_some()
        || draft.theme.is_some()
        || draft.display_name_style.is_some()
        || draft.profile_music_url.is_some()
        || draft.profile_music_track_id.is_some()
}

pub fn apply_preview_draft(profile: &UserProfile, draft: &ProfileDraft) -> UserProfile {
    UserProfile {
        configured: profile.configured || has_profile_draft_content(draft),
        background_color: draft.background_color.clone(),
        background_image: draft.background_image.clone(),
        background_image_fit: draft.background_image_fit.clone(),
        page_font_family: draft.page_font_family.clone(),
        theme: draft.theme.clone(),
        display_name_style: draft.display_name_style.clone(),
        badge_settings: draft.badge_settings.clone(),
        bio: Some(draft.bio.clone()),
        banner: draft.banner.clone(),
        blocks: draft.blocks.clone(),
        ..profile.clone()
    }
}
