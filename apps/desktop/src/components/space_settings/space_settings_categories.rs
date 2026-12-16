use gpui_phosphor::IconName;
use mutualzz_client::permissions::{
    PERMISSION_BAN_MEMBERS, PERMISSION_CREATE_EXPRESSIONS, PERMISSION_MANAGE_EXPRESSIONS,
    PERMISSION_MANAGE_ROLES, PERMISSION_MANAGE_SPACE, has_any_permission,
};

use crate::components::settings::types::{
    SettingsCategory, SettingsPage, SettingsSubcategory, without_empty_categories,
};

const ROLES_ICON_TURNS: f32 = 0.25;

pub fn space_settings_categories(permissions: u64, is_owner: bool) -> Vec<SettingsCategory> {
    let visible = |page: SettingsPage, needed: &[u64]| {
        has_any_permission(permissions, needed).then_some(page)
    };
    without_empty_categories(vec![
        SettingsCategory::new(
            "space",
            Some("space:nav.categories.space"),
            [
                visible(
                    SettingsPage::new("overview", "space:nav.pages.overview", IconName::Info),
                    &[PERMISSION_MANAGE_SPACE],
                ),
                visible(
                    SettingsPage::new("profile", "space:nav.pages.profile", IconName::PaintBrush),
                    &[PERMISSION_MANAGE_SPACE],
                ),
                visible(
                    SettingsPage::new("theme", "space:nav.pages.theme", IconName::Palette)
                        .description("space:theme.description"),
                    &[PERMISSION_MANAGE_SPACE],
                ),
                is_owner.then(|| {
                    SettingsPage::new("partner", "space:nav.pages.partner", IconName::Handshake)
                }),
                is_owner.then(|| {
                    SettingsPage::new("explore", "space:nav.pages.explore", IconName::Compass)
                }),
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
        SettingsCategory::new(
            "content",
            Some("space:nav.categories.content"),
            visible(
                SettingsPage::new(
                    "expressions",
                    "space:nav.pages.expressions",
                    IconName::Smiley,
                )
                .subcategories(vec![
                    SettingsSubcategory::new("emojis", "settings:expressions.emojis"),
                    SettingsSubcategory::new("stickers", "settings:expressions.stickers"),
                    SettingsSubcategory::new("sounds", "settings:expressions.sounds"),
                ]),
                &[PERMISSION_MANAGE_EXPRESSIONS, PERMISSION_CREATE_EXPRESSIONS],
            )
            .into_iter()
            .collect(),
        ),
        SettingsCategory::new(
            "people",
            Some("space:nav.categories.people"),
            [
                visible(
                    SettingsPage::new("roles", "space:nav.pages.roles", IconName::TreeStructure)
                        .icon_turns(ROLES_ICON_TURNS),
                    &[PERMISSION_MANAGE_ROLES],
                ),
                visible(
                    SettingsPage::new(
                        "invites",
                        "space:nav.pages.invites",
                        IconName::PaperPlaneTilt,
                    ),
                    &[PERMISSION_MANAGE_SPACE],
                ),
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
        SettingsCategory::new(
            "moderation",
            Some("space:nav.categories.moderation"),
            visible(
                SettingsPage::new("bans", "space:nav.pages.bans", IconName::Gavel)
                    .description("space:bans.description"),
                &[PERMISSION_BAN_MEMBERS],
            )
            .into_iter()
            .collect(),
        ),
        SettingsCategory::new(
            "integrations",
            Some("space:nav.categories.integrations"),
            visible(
                SettingsPage::new(
                    "minecraft-bridge",
                    "space:nav.pages.minecraftBridge",
                    IconName::Cube,
                )
                .description("settings:minecraftBridge.intro")
                .subcategories(vec![
                    SettingsSubcategory::new("servers", "settings:minecraftBridge.tabs.servers"),
                    SettingsSubcategory::new("players", "settings:minecraftBridge.tabs.players"),
                ]),
                &[PERMISSION_MANAGE_SPACE],
            )
            .into_iter()
            .collect(),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_follow_permissions_and_empty_categories_disappear() {
        assert!(space_settings_categories(0, false).is_empty());
        let ban_only = space_settings_categories(PERMISSION_BAN_MEMBERS, false);
        assert_eq!(ban_only.len(), 1);
        assert_eq!(ban_only[0].pages[0].id, "bans");
        let page_ids = |categories: Vec<SettingsCategory>| -> Vec<&'static str> {
            categories
                .iter()
                .flat_map(|category| category.pages.iter().map(|page| page.id))
                .collect()
        };
        assert_eq!(
            page_ids(space_settings_categories(PERMISSION_MANAGE_SPACE, false)),
            vec![
                "overview",
                "profile",
                "theme",
                "invites",
                "minecraft-bridge"
            ]
        );
        assert_eq!(
            page_ids(space_settings_categories(PERMISSION_MANAGE_SPACE, true)),
            vec![
                "overview",
                "profile",
                "theme",
                "partner",
                "explore",
                "invites",
                "minecraft-bridge"
            ]
        );
    }
}
