use gpui_phosphor::IconName;

use crate::components::settings::types::{
    SettingsAliases, SettingsCategory, SettingsPage, SettingsSubcategory,
};

pub const USER_SETTINGS_ALIASES: SettingsAliases = &[
    ("my-account", "account"),
    ("sessions", "security/sessions"),
    ("voice_and_video", "voice"),
    ("text_and_chat", "messages"),
    ("composer", "messages/composer"),
    ("layout", "appearance/layout"),
    ("language", "accessibility"),
    ("keybinds", "desktop/keybinds"),
    ("discord-import", "connections/discord-import"),
    ("registered-games", "games"),
];

pub fn user_settings_categories() -> Vec<SettingsCategory> {
    vec![
        SettingsCategory::new(
            "identity",
            Some("settings:nav.identity"),
            vec![
                SettingsPage::new(
                    "profile",
                    "settings:pages.profile",
                    IconName::IdentificationCard,
                )
                .stacked()
                .subcategories(vec![
                    SettingsSubcategory::new("avatar", "settings:nav.avatar"),
                    SettingsSubcategory::new("page", "settings:profile.profilePage"),
                    SettingsSubcategory::new(
                        "cosmetics",
                        "settings:profile.inspector.appearance.cosmetics",
                    )
                    .description("settings:profile.inspector.appearance.cosmeticsHint"),
                    SettingsSubcategory::new("spaces", "space:spaceProfile.settingsTitle")
                        .description("space:spaceProfile.description"),
                ]),
                SettingsPage::new(
                    "expressions",
                    "settings:pages.expressions",
                    IconName::Smiley,
                )
                .subcategories(vec![
                    SettingsSubcategory::new("emojis", "settings:expressions.emojis"),
                    SettingsSubcategory::new("stickers", "settings:expressions.stickers"),
                    SettingsSubcategory::new("sounds", "settings:expressions.sounds"),
                ]),
            ],
        ),
        SettingsCategory::new(
            "account",
            Some("settings:nav.account"),
            vec![
                SettingsPage::new("account", "settings:pages.myAccount", IconName::UserGear),
                SettingsPage::new("security", "settings:nav.security", IconName::Lock)
                    .stacked()
                    .subcategories(vec![
                        SettingsSubcategory::new("password", "settings:account.password"),
                        SettingsSubcategory::new("sessions", "settings:pages.sessions")
                            .description("settings:account.activeSessionsDescription"),
                    ]),
                SettingsPage::new("privacy", "settings:pages.privacy", IconName::Shield)
                    .stacked()
                    .subcategories(vec![
                        SettingsSubcategory::new("general", "settings:privacy.title"),
                        SettingsSubcategory::new("activity", "settings:nav.activity"),
                        SettingsSubcategory::new("blocked", "settings:privacy.blockedUsers"),
                    ]),
            ],
        ),
        SettingsCategory::new(
            "look-and-feel",
            Some("settings:nav.lookAndFeel"),
            vec![
                SettingsPage::new("appearance", "settings:pages.appearance", IconName::Palette)
                    .subcategories(vec![
                        SettingsSubcategory::new("theme", "settings:appearance.themes"),
                        SettingsSubcategory::new("icons", "settings:appearance.icons"),
                        SettingsSubcategory::new("layout", "settings:layout.title"),
                    ]),
                SettingsPage::new(
                    "accessibility",
                    "settings:nav.accessibilityAndLanguage",
                    IconName::Person,
                ),
            ],
        ),
        SettingsCategory::new(
            "communication",
            Some("settings:nav.communication"),
            vec![
                SettingsPage::new("messages", "settings:pages.messages", IconName::ChatText)
                    .stacked()
                    .subcategories(vec![
                        SettingsSubcategory::new("display", "settings:textAndChat.displayTitle"),
                        SettingsSubcategory::new("media", "settings:textAndChat.mediaTitle"),
                        SettingsSubcategory::new("composer", "settings:composer.title"),
                    ]),
                SettingsPage::new(
                    "notifications",
                    "settings:pages.notifications",
                    IconName::Bell,
                )
                .stacked()
                .subcategories(vec![
                    SettingsSubcategory::new("alerts", "settings:nav.alerts"),
                    SettingsSubcategory::new("sounds", "settings:notifications.soundsTitle")
                        .description("settings:notifications.soundsDescription"),
                ]),
                SettingsPage::new(
                    "voice",
                    "settings:pages.voiceAndVideo",
                    IconName::Microphone,
                )
                .stacked()
                .subcategories(vec![
                    SettingsSubcategory::new("voice", "settings:voice.title"),
                    SettingsSubcategory::new("camera", "settings:voice.camera"),
                    SettingsSubcategory::new(
                        "screen-share",
                        "settings:notifications.sounds.stream",
                    ),
                ]),
            ],
        ),
        SettingsCategory::new(
            "integrations",
            Some("settings:nav.integrations"),
            vec![
                SettingsPage::new(
                    "connections",
                    "settings:pages.connections",
                    IconName::LinkSimple,
                )
                .subcategories(vec![
                    SettingsSubcategory::new("accounts", "settings:nav.accounts"),
                    SettingsSubcategory::new("discord-import", "settings:pages.discordImport"),
                ]),
                SettingsPage::new(
                    "applications",
                    "settings:pages.applications",
                    IconName::Code,
                ),
            ],
        ),
        SettingsCategory::new(
            "desktop",
            Some("settings:categories.desktopSettings"),
            vec![
                SettingsPage::new("desktop", "settings:desktop.title", IconName::Desktop)
                    .stacked()
                    .subcategories(vec![
                        SettingsSubcategory::new("general", "settings:nav.general"),
                        SettingsSubcategory::new("keybinds", "settings:pages.keybinds")
                            .description("settings:keybinds.description"),
                    ]),
                SettingsPage::new(
                    "games",
                    "settings:pages.registeredGames",
                    IconName::GameController,
                ),
            ]
            .into_iter()
            .chain(crate::main_process::overlay::is_supported().then(|| {
                SettingsPage::new("overlay", "settings:pages.overlay", IconName::MonitorPlay)
            }))
            .collect(),
        ),
        SettingsCategory::new(
            "about",
            Some("settings:about"),
            vec![
                SettingsPage::new("whats-new", "common:whatsNew.title", IconName::Sparkle)
                    .description("settings:whatsNew.description")
                    .full_width(),
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::settings::types::resolve_settings_location;

    #[test]
    fn every_alias_points_at_an_existing_page() {
        let categories = user_settings_categories();
        for (alias, target) in USER_SETTINGS_ALIASES {
            let address = resolve_settings_location(&categories, alias, USER_SETTINGS_ALIASES)
                .expect("a visible page")
                .address();
            assert!(
                address == *target || address.starts_with(&format!("{target}/")),
                "{alias} opened {address}"
            );
        }
    }
}
