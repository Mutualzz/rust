use gpui_phosphor::IconName;
use mutualzz_client::permissions::{
    PERMISSION_BAN_MEMBERS, PERMISSION_BAN_MINECRAFT_PLAYERS, PERMISSION_CREATE_EXPRESSIONS,
    PERMISSION_MANAGE_EXPRESSIONS, PERMISSION_MANAGE_MINECRAFT_BRIDGE, PERMISSION_MANAGE_ROLES,
    PERMISSION_MANAGE_SPACE, PERMISSION_VIEW_AUDIT_LOG, PERMISSION_VIEW_SPACE_INSIGHTS,
    has_any_permission, has_permission,
};

use crate::components::settings::types::{
    SettingsCategory, SettingsPage, SettingsSubcategory, without_empty_categories,
};

const ROLES_ICON_TURNS: f32 = 0.25;

pub fn space_settings_categories(permissions: u64, is_owner: bool) -> Vec<SettingsCategory> {
    let visible = |page: SettingsPage, needed: &[u64]| {
        has_any_permission(permissions, needed).then_some(page)
    };
    let bridge_tabs: Vec<SettingsSubcategory> = [
        (
            SettingsSubcategory::new("servers", "settings:minecraftBridge.tabs.servers"),
            &[PERMISSION_MANAGE_SPACE, PERMISSION_MANAGE_MINECRAFT_BRIDGE][..],
        ),
        (
            SettingsSubcategory::new("players", "settings:minecraftBridge.tabs.players"),
            &[
                PERMISSION_MANAGE_SPACE,
                PERMISSION_MANAGE_MINECRAFT_BRIDGE,
                PERMISSION_BAN_MINECRAFT_PLAYERS,
            ][..],
        ),
    ]
    .into_iter()
    .filter(|(_tab, needed)| has_any_permission(permissions, needed))
    .map(|(tab, _needed)| tab)
    .collect();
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
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
        SettingsCategory::new(
            "community",
            Some("space:nav.categories.community"),
            [
                visible(
                    SettingsPage::new(
                        "community",
                        "space:nav.pages.communityOverview",
                        IconName::UsersThree,
                    ),
                    &[PERMISSION_MANAGE_SPACE],
                ),
                is_owner.then(|| {
                    SettingsPage::new("explore", "space:nav.pages.discovery", IconName::Compass)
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
                has_permission(
                    permissions,
                    PERMISSION_MANAGE_SPACE | PERMISSION_MANAGE_ROLES,
                )
                .then(|| {
                    SettingsPage::new(
                        "onboarding",
                        "space:nav.pages.onboarding",
                        IconName::Signpost,
                    )
                }),
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
        SettingsCategory::new(
            "moderation",
            Some("space:nav.categories.moderation"),
            visible(
                SettingsPage::new("safety", "space:nav.pages.safety", IconName::ShieldCheck)
                    .description("space:safety.description"),
                &[PERMISSION_MANAGE_SPACE],
            )
            .into_iter()
            .chain(visible(
                SettingsPage::new("automod", "space:nav.pages.automod", IconName::Robot)
                    .description("space:automod.description"),
                &[PERMISSION_MANAGE_SPACE],
            ))
            .chain(visible(
                SettingsPage::new("bans", "space:nav.pages.bans", IconName::Gavel)
                    .description("space:bans.description"),
                &[PERMISSION_BAN_MEMBERS],
            ))
            .chain(visible(
                SettingsPage::new(
                    "audit-log",
                    "space:nav.pages.auditLog",
                    IconName::ClipboardText,
                )
                .description("space:auditLog.description"),
                &[PERMISSION_VIEW_AUDIT_LOG],
            ))
            .chain(visible(
                SettingsPage::new("insights", "space:nav.pages.insights", IconName::ChartLine)
                    .description("space:insights.description"),
                &[PERMISSION_VIEW_SPACE_INSIGHTS],
            ))
            .collect(),
        ),
        SettingsCategory::new(
            "integrations",
            Some("space:nav.categories.integrations"),
            (!bridge_tabs.is_empty())
                .then(|| {
                    SettingsPage::new(
                        "minecraft-bridge",
                        "space:nav.pages.minecraftBridge",
                        IconName::Cube,
                    )
                    .description("settings:minecraftBridge.intro")
                    .subcategories(bridge_tabs)
                })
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
        let bridge_tab_ids = |permissions: u64| -> Vec<&'static str> {
            space_settings_categories(permissions, false)
                .iter()
                .flat_map(|category| &category.pages)
                .filter(|page| page.id == "minecraft-bridge")
                .flat_map(|page| page.subcategories.iter().map(|tab| tab.id))
                .collect()
        };
        assert_eq!(
            bridge_tab_ids(PERMISSION_MANAGE_MINECRAFT_BRIDGE),
            vec!["servers", "players"]
        );
        assert_eq!(
            bridge_tab_ids(PERMISSION_BAN_MINECRAFT_PLAYERS),
            vec!["players"]
        );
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
                "community",
                "invites",
                "safety",
                "automod",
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
                "community",
                "explore",
                "invites",
                "safety",
                "automod",
                "minecraft-bridge"
            ]
        );
        let has_onboarding = |permissions: u64| {
            page_ids(space_settings_categories(permissions, false)).contains(&"onboarding")
        };
        assert!(!has_onboarding(PERMISSION_MANAGE_ROLES));
        assert!(has_onboarding(
            PERMISSION_MANAGE_SPACE | PERMISSION_MANAGE_ROLES
        ));
    }
}
