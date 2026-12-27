use mutualzz_protocol::{SpaceMember, SpaceMemberProfile, SpaceMemberProfileSnapshot, UserProfile};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceProfileMemberFields {
    pub banner: Option<String>,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
}

impl SpaceProfileMemberFields {
    pub fn from_member(member: &SpaceMember) -> Self {
        Self {
            banner: member.banner.clone(),
            bio: member.bio.clone(),
            pronouns: member.pronouns.clone(),
        }
    }

    pub fn from_snapshot(snapshot: &SpaceMemberProfileSnapshot) -> Self {
        Self {
            banner: snapshot.banner.clone(),
            bio: snapshot.bio.clone(),
            pronouns: snapshot.pronouns.clone(),
        }
    }
}

fn is_filled(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

pub fn has_space_background_override(space_profile: &SpaceMemberProfile) -> bool {
    is_filled(space_profile.background_color.as_deref())
        || is_filled(space_profile.background_image.as_deref())
}

pub fn has_space_profile_overrides(
    space_profile: Option<&SpaceMemberProfile>,
    member_fields: Option<&SpaceProfileMemberFields>,
) -> bool {
    let member_overrides = member_fields.is_some_and(|fields| {
        is_filled(fields.banner.as_deref())
            || is_filled(fields.bio.as_deref())
            || is_filled(fields.pronouns.as_deref())
    });
    member_overrides
        || space_profile.is_some_and(|space_profile| {
            has_space_background_override(space_profile)
                || space_profile.page_font_family.is_some()
                || space_profile.theme.is_some()
                || space_profile.display_name_style.is_some()
                || space_profile.typing_emojis.is_some()
                || space_profile.badge_settings.is_some()
                || space_profile.profile_music.is_some()
                || space_profile.blocks.is_some()
        })
}

pub fn merge_space_profile(
    main_profile: &UserProfile,
    space_profile: Option<&SpaceMemberProfile>,
    member_fields: Option<&SpaceProfileMemberFields>,
) -> UserProfile {
    let space_background =
        space_profile.filter(|space_profile| has_space_background_override(space_profile));
    let (background_color, background_image, background_image_fit) = match space_background {
        Some(space_profile) => (
            space_profile.background_color.clone(),
            space_profile.background_image.clone(),
            space_profile.background_image_fit.clone(),
        ),
        None => (
            main_profile.background_color.clone(),
            main_profile.background_image.clone(),
            main_profile.background_image_fit.clone(),
        ),
    };
    let member_value = |pick: fn(&SpaceProfileMemberFields) -> &Option<String>| {
        member_fields.and_then(|fields| pick(fields).clone())
    };
    UserProfile {
        user_id: main_profile.user_id.clone(),
        configured: main_profile.configured
            || has_space_profile_overrides(space_profile, member_fields),
        background_color,
        background_image,
        background_image_fit,
        banner: member_value(|fields| &fields.banner).or_else(|| main_profile.banner.clone()),
        bio: member_value(|fields| &fields.bio).or_else(|| main_profile.bio.clone()),
        pronouns: member_value(|fields| &fields.pronouns).or_else(|| main_profile.pronouns.clone()),
        page_font_family: space_profile
            .and_then(|space_profile| space_profile.page_font_family.clone())
            .or_else(|| main_profile.page_font_family.clone()),
        theme: space_profile
            .and_then(|space_profile| space_profile.theme.clone())
            .or_else(|| main_profile.theme.clone()),
        display_name_style: space_profile
            .and_then(|space_profile| space_profile.display_name_style.clone())
            .or_else(|| main_profile.display_name_style.clone()),
        typing_emojis: space_profile
            .and_then(|space_profile| space_profile.typing_emojis.clone())
            .or_else(|| main_profile.typing_emojis.clone()),
        typing_emoji_animation: match space_profile {
            Some(space_profile) if space_profile.typing_emojis.is_some() => {
                space_profile.typing_emoji_animation.clone()
            }
            _ => main_profile.typing_emoji_animation.clone(),
        },
        typing_text: space_profile
            .and_then(|space_profile| space_profile.typing_text.clone())
            .or_else(|| main_profile.typing_text.clone()),
        badge_settings: space_profile
            .and_then(|space_profile| space_profile.badge_settings.clone())
            .or_else(|| main_profile.badge_settings.clone()),
        profile_music: space_profile
            .and_then(|space_profile| space_profile.profile_music.clone())
            .or_else(|| main_profile.profile_music.clone()),
        blocks: space_profile
            .and_then(|space_profile| space_profile.blocks.clone())
            .unwrap_or_else(|| main_profile.blocks.clone()),
        mobile_layout: match space_profile {
            Some(space_profile) if space_profile.blocks.is_some() => {
                Some(space_profile.mobile_layout.clone().unwrap_or_default())
            }
            _ => Some(main_profile.mobile_layout.clone().unwrap_or_default()),
        },
        updated_at: main_profile.updated_at.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main_profile() -> UserProfile {
        serde_json::from_value(serde_json::json!({
            "userId": "1",
            "configured": false,
            "backgroundColor": "#000000",
            "backgroundImageFit": "cover",
            "bio": "main bio",
            "pageFontFamily": "Rubik",
            "theme": { "id": "blue" },
            "blocks": [
                { "id": "a", "type": "text", "content": "x", "x": 0, "y": 0, "width": 30, "height": 10 }
            ]
        }))
        .unwrap()
    }

    fn space_profile(value: serde_json::Value) -> SpaceMemberProfile {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn untouched_settings_follow_the_main_profile() {
        let merged = merge_space_profile(
            &main_profile(),
            Some(&space_profile(
                serde_json::json!({ "spaceId": "7", "userId": "1" }),
            )),
            None,
        );
        assert!(!merged.configured);
        assert_eq!(merged.bio.as_deref(), Some("main bio"));
        assert_eq!(merged.theme, Some(serde_json::json!({ "id": "blue" })));
        assert_eq!(merged.background_color.as_deref(), Some("#000000"));
        assert_eq!(merged.blocks.len(), 1);
    }

    #[test]
    fn space_settings_replace_main_ones_and_background_moves_as_one_unit() {
        let space = space_profile(serde_json::json!({
            "spaceId": "7",
            "userId": "1",
            "backgroundImage": "abc",
            "theme": { "id": "green" },
            "blocks": []
        }));
        let fields = SpaceProfileMemberFields {
            bio: Some("space bio".to_owned()),
            ..SpaceProfileMemberFields::default()
        };
        let merged = merge_space_profile(&main_profile(), Some(&space), Some(&fields));
        assert!(merged.configured);
        assert_eq!(merged.bio.as_deref(), Some("space bio"));
        assert_eq!(merged.theme, Some(serde_json::json!({ "id": "green" })));
        assert_eq!(merged.background_image.as_deref(), Some("abc"));
        assert_eq!(merged.background_color, None);
        assert_eq!(merged.background_image_fit, None);
        assert!(merged.blocks.is_empty());
        assert_eq!(merged.page_font_family.as_deref(), Some("Rubik"));
    }

    #[test]
    fn null_blocks_mean_the_main_layout() {
        let space =
            space_profile(serde_json::json!({ "spaceId": "7", "userId": "1", "blocks": null }));
        assert_eq!(space.blocks, None);
        assert!(!has_space_profile_overrides(Some(&space), None));
        let empty_fields = SpaceProfileMemberFields {
            bio: Some(String::new()),
            ..SpaceProfileMemberFields::default()
        };
        assert!(!has_space_profile_overrides(None, Some(&empty_fields)));
    }
}
