use mutualzz_client::profile::space::{SpaceProfileMemberFields, merge_space_profile};
use mutualzz_i18n::t_count;
use mutualzz_protocol::{
    BadgeSettings, DisplayNameStyle, ProfileBlock, SpaceMember, SpaceMemberProfile,
    SpaceMemberProfileSnapshot, TypingEmojis, UserProfile,
};
use serde::Serialize;

use crate::components::profile::editor::utils::profile_editor::{
    ProfileDraft, ProfileMusicSaveFields, draft_from_profile, prepare_blocks_for_save,
    profile_music_save_fields,
};

pub const SPACE_NICKNAME_MAX_LENGTH: usize = 32;
pub const SPACE_BIO_MAX_LENGTH: usize = 190;
pub const SPACE_PRONOUNS_MAX_LENGTH: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceProfileSetting {
    Banner,
    Bio,
    Pronouns,
    NameStyle,
    TypingEmojis,
    Theme,
    Background,
    PageFont,
    Music,
    Badges,
    Layout,
}

pub const SPACE_PROFILE_SETTINGS: [SpaceProfileSetting; 11] = [
    SpaceProfileSetting::Banner,
    SpaceProfileSetting::Bio,
    SpaceProfileSetting::Pronouns,
    SpaceProfileSetting::NameStyle,
    SpaceProfileSetting::TypingEmojis,
    SpaceProfileSetting::Theme,
    SpaceProfileSetting::Background,
    SpaceProfileSetting::PageFont,
    SpaceProfileSetting::Music,
    SpaceProfileSetting::Badges,
    SpaceProfileSetting::Layout,
];

impl SpaceProfileSetting {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Banner => "settings:profile.spaceProfile.settings.banner",
            Self::Bio => "settings:profile.spaceProfile.settings.bio",
            Self::Pronouns => "settings:profile.spaceProfile.settings.pronouns",
            Self::NameStyle => "settings:profile.spaceProfile.settings.nameStyle",
            Self::TypingEmojis => "settings:profile.spaceProfile.settings.typingEmojis",
            Self::Theme => "settings:profile.spaceProfile.settings.theme",
            Self::Background => "settings:profile.spaceProfile.settings.background",
            Self::PageFont => "settings:profile.spaceProfile.settings.pageFont",
            Self::Music => "settings:profile.spaceProfile.settings.music",
            Self::Badges => "settings:profile.spaceProfile.settings.badges",
            Self::Layout => "settings:profile.spaceProfile.settings.layout",
        }
    }
}

fn music_fields(draft: &ProfileDraft) -> [&Option<String>; 5] {
    [
        &draft.profile_music_url,
        &draft.profile_music_track_id,
        &draft.profile_music_track_source,
        &draft.profile_music_title,
        &draft.profile_music_author_name,
    ]
}

pub fn is_space_setting_overridden(
    draft: &ProfileDraft,
    main_draft: &ProfileDraft,
    setting: SpaceProfileSetting,
) -> bool {
    match setting {
        SpaceProfileSetting::Banner => draft.banner != main_draft.banner,
        SpaceProfileSetting::Bio => draft.bio != main_draft.bio,
        SpaceProfileSetting::Pronouns => draft.pronouns != main_draft.pronouns,
        SpaceProfileSetting::NameStyle => draft.display_name_style != main_draft.display_name_style,
        SpaceProfileSetting::TypingEmojis => {
            draft.typing_emojis != main_draft.typing_emojis
                || draft.typing_emoji_animation != main_draft.typing_emoji_animation
                || draft.typing_text != main_draft.typing_text
        }
        SpaceProfileSetting::Theme => draft.theme != main_draft.theme,
        SpaceProfileSetting::Background => {
            draft.background_color != main_draft.background_color
                || draft.background_image != main_draft.background_image
                || draft.background_image_fit != main_draft.background_image_fit
        }
        SpaceProfileSetting::PageFont => draft.page_font_family != main_draft.page_font_family,
        SpaceProfileSetting::Music => music_fields(draft) != music_fields(main_draft),
        SpaceProfileSetting::Badges => draft.badge_settings != main_draft.badge_settings,
        SpaceProfileSetting::Layout => draft.blocks != main_draft.blocks,
    }
}

pub fn reset_space_setting(
    draft: &mut ProfileDraft,
    main_draft: &ProfileDraft,
    setting: SpaceProfileSetting,
) {
    match setting {
        SpaceProfileSetting::Banner => draft.banner = main_draft.banner.clone(),
        SpaceProfileSetting::Bio => draft.bio = main_draft.bio.clone(),
        SpaceProfileSetting::Pronouns => draft.pronouns = main_draft.pronouns.clone(),
        SpaceProfileSetting::NameStyle => {
            draft.display_name_style = main_draft.display_name_style.clone();
        }
        SpaceProfileSetting::TypingEmojis => {
            draft.typing_emojis = main_draft.typing_emojis.clone();
            draft.typing_emoji_animation = main_draft.typing_emoji_animation.clone();
            draft.typing_text = main_draft.typing_text.clone();
        }
        SpaceProfileSetting::Theme => draft.theme = main_draft.theme.clone(),
        SpaceProfileSetting::Background => {
            draft.background_color = main_draft.background_color.clone();
            draft.background_image = main_draft.background_image.clone();
            draft.background_image_fit = main_draft.background_image_fit.clone();
        }
        SpaceProfileSetting::PageFont => {
            draft.page_font_family = main_draft.page_font_family.clone();
        }
        SpaceProfileSetting::Music => {
            draft.profile_music_url = main_draft.profile_music_url.clone();
            draft.profile_music_track_id = main_draft.profile_music_track_id.clone();
            draft.profile_music_track_source = main_draft.profile_music_track_source.clone();
            draft.profile_music_title = main_draft.profile_music_title.clone();
            draft.profile_music_author_name = main_draft.profile_music_author_name.clone();
            draft.profile_music_track_selection = main_draft.profile_music_track_selection.clone();
        }
        SpaceProfileSetting::Badges => draft.badge_settings = main_draft.badge_settings.clone(),
        SpaceProfileSetting::Layout => draft.blocks = main_draft.blocks.clone(),
    }
}

pub fn space_draft(
    main_profile: &UserProfile,
    space_profile: Option<&SpaceMemberProfile>,
    member: Option<&SpaceMember>,
) -> ProfileDraft {
    let member_fields = member.map(SpaceProfileMemberFields::from_member);
    ProfileDraft {
        nickname: Some(
            member
                .and_then(|member| member.nickname.clone())
                .unwrap_or_default(),
        ),
        avatar: Some(member.and_then(|member| member.avatar.clone())),
        ..draft_from_profile(&merge_space_profile(
            main_profile,
            space_profile,
            member_fields.as_ref(),
        ))
    }
}

pub fn space_draft_from_snapshot(
    main_profile: &UserProfile,
    snapshot: &SpaceMemberProfileSnapshot,
) -> ProfileDraft {
    let member_fields = SpaceProfileMemberFields::from_snapshot(snapshot);
    ProfileDraft {
        nickname: Some(snapshot.nickname.clone().unwrap_or_default()),
        avatar: Some(snapshot.avatar.clone()),
        ..draft_from_profile(&merge_space_profile(
            main_profile,
            Some(&snapshot.profile),
            Some(&member_fields),
        ))
    }
}

pub fn validate_space_draft_for_save(draft: &ProfileDraft) -> Option<String> {
    if draft.bio.encode_utf16().count() > SPACE_BIO_MAX_LENGTH {
        return Some(t_count(
            "settings:profile.spaceProfile.bioTooLong",
            SPACE_BIO_MAX_LENGTH as i64,
            &[],
        ));
    }
    if draft.pronouns.encode_utf16().count() > SPACE_PRONOUNS_MAX_LENGTH {
        return Some(t_count(
            "settings:profile.spaceProfile.pronounsTooLong",
            SPACE_PRONOUNS_MAX_LENGTH as i64,
            &[],
        ));
    }
    None
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceProfileSavePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nickname: Option<Option<String>>,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub display_name_style: Option<DisplayNameStyle>,
    pub typing_emojis: Option<TypingEmojis>,
    pub typing_emoji_animation: Option<String>,
    pub typing_text: Option<String>,
    pub theme: Option<serde_json::Value>,
    pub background_color: Option<String>,
    pub background_image: Option<String>,
    pub background_image_fit: Option<String>,
    pub page_font_family: Option<String>,
    pub badge_settings: Option<BadgeSettings>,
    #[serde(flatten)]
    pub music: ProfileMusicSaveFields,
    pub blocks: Option<Vec<ProfileBlock>>,
}

fn trimmed_or_none(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub fn space_profile_save_payload(
    draft: &ProfileDraft,
    main_draft: &ProfileDraft,
    can_change_nickname: bool,
) -> SpaceProfileSavePayload {
    let overridden = |setting| is_space_setting_overridden(draft, main_draft, setting);
    let use_background = overridden(SpaceProfileSetting::Background);
    SpaceProfileSavePayload {
        nickname: can_change_nickname.then(|| draft.nickname.as_deref().and_then(trimmed_or_none)),
        avatar: draft.avatar.clone().flatten(),
        banner: overridden(SpaceProfileSetting::Banner)
            .then(|| draft.banner.clone())
            .flatten(),
        bio: overridden(SpaceProfileSetting::Bio)
            .then(|| trimmed_or_none(&draft.bio))
            .flatten(),
        pronouns: overridden(SpaceProfileSetting::Pronouns)
            .then(|| trimmed_or_none(&draft.pronouns))
            .flatten(),
        display_name_style: overridden(SpaceProfileSetting::NameStyle)
            .then(|| draft.display_name_style.clone())
            .flatten(),
        typing_emojis: overridden(SpaceProfileSetting::TypingEmojis)
            .then(|| draft.typing_emojis.clone())
            .flatten(),
        typing_emoji_animation: overridden(SpaceProfileSetting::TypingEmojis)
            .then(|| draft.typing_emoji_animation.clone())
            .flatten(),
        typing_text: overridden(SpaceProfileSetting::TypingEmojis)
            .then(|| draft.typing_text.clone())
            .flatten(),
        theme: overridden(SpaceProfileSetting::Theme)
            .then(|| draft.theme.clone())
            .flatten(),
        background_color: use_background
            .then(|| draft.background_color.clone())
            .flatten(),
        background_image: use_background
            .then(|| draft.background_image.clone())
            .flatten(),
        background_image_fit: use_background
            .then(|| draft.background_image_fit.clone())
            .flatten(),
        page_font_family: overridden(SpaceProfileSetting::PageFont)
            .then(|| draft.page_font_family.clone())
            .flatten(),
        badge_settings: overridden(SpaceProfileSetting::Badges)
            .then(|| draft.badge_settings.clone())
            .flatten(),
        music: if overridden(SpaceProfileSetting::Music) {
            profile_music_save_fields(draft)
        } else {
            ProfileMusicSaveFields::cleared()
        },
        blocks: overridden(SpaceProfileSetting::Layout)
            .then(|| prepare_blocks_for_save(&draft.blocks)),
    }
}

pub fn draft_display_name_override(draft: &ProfileDraft) -> Option<String> {
    draft.nickname.as_deref().and_then(trimmed_or_none)
}

pub fn draft_avatar_override(draft: &ProfileDraft) -> Option<Option<String>> {
    let avatar = draft.avatar.as_ref()?;
    Some(avatar.clone().filter(|avatar| !avatar.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main_profile() -> UserProfile {
        serde_json::from_value(serde_json::json!({
            "userId": "1",
            "bio": "main",
            "theme": { "id": "blue" },
            "blocks": [
                { "id": "a", "type": "text", "content": "x", "x": 0, "y": 0, "width": 30, "height": 10 }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn a_fresh_space_draft_customises_nothing() {
        let main = main_profile();
        let main_draft = draft_from_profile(&main);
        let draft = space_draft(&main, None, None);
        assert!(
            SPACE_PROFILE_SETTINGS
                .iter()
                .all(|setting| !is_space_setting_overridden(&draft, &main_draft, *setting))
        );
        assert_eq!(draft.nickname.as_deref(), Some(""));
        assert_eq!(draft.avatar, Some(None));
        let payload =
            serde_json::to_value(space_profile_save_payload(&draft, &main_draft, false)).unwrap();
        assert!(payload.get("nickname").is_none());
        assert_eq!(payload["theme"], serde_json::Value::Null);
        assert_eq!(payload["blocks"], serde_json::Value::Null);
        assert_eq!(payload["profileMusicUrl"], serde_json::Value::Null);
    }

    #[test]
    fn changed_settings_are_saved_and_reset_follows_main_again() {
        let main = main_profile();
        let main_draft = draft_from_profile(&main);
        let mut draft = space_draft(&main, None, None);
        draft.theme = Some(serde_json::json!({ "id": "green" }));
        draft.blocks.clear();
        draft.nickname = Some("  Nick ".to_owned());
        assert!(is_space_setting_overridden(
            &draft,
            &main_draft,
            SpaceProfileSetting::Theme
        ));
        let payload =
            serde_json::to_value(space_profile_save_payload(&draft, &main_draft, true)).unwrap();
        assert_eq!(payload["theme"]["id"], "green");
        assert_eq!(payload["blocks"], serde_json::json!([]));
        assert_eq!(payload["nickname"], "Nick");
        reset_space_setting(&mut draft, &main_draft, SpaceProfileSetting::Theme);
        assert!(!is_space_setting_overridden(
            &draft,
            &main_draft,
            SpaceProfileSetting::Theme
        ));
    }

    #[test]
    fn snapshots_restore_member_fields() {
        let snapshot: SpaceMemberProfileSnapshot = serde_json::from_value(serde_json::json!({
            "nickname": "Nick",
            "avatar": "abc",
            "bio": "space",
            "blocks": null
        }))
        .unwrap();
        let draft = space_draft_from_snapshot(&main_profile(), &snapshot);
        assert_eq!(draft.nickname.as_deref(), Some("Nick"));
        assert_eq!(draft.avatar, Some(Some("abc".to_owned())));
        assert_eq!(draft.bio, "space");
        assert_eq!(draft.blocks.len(), 1);
    }
}
