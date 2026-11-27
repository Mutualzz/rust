pub mod active_sessions_settings;
pub mod pages;
pub mod settings_field;
pub mod user_settings_content;
pub mod user_settings_modal;
pub mod user_settings_sidebar;

use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::App;
use gpui_phosphor::IconName;

pub enum SettingsToast {
    Success(String),
    Error(String),
}

pub type ToastHandler = Rc<dyn Fn(SettingsToast, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum UserSettingsPage {
    #[default]
    Profile,
    MyAccount,
    Sessions,
    Expressions,
    Connections,
    DiscordImport,
    Applications,
    Appearance,
    Language,
    Messages,
    Notifications,
    Privacy,
    VoiceAndVideo,
    Keybinds,
    RegisteredGames,
    Desktop,
}

impl UserSettingsPage {
    pub fn label(self) -> String {
        let key = match self {
            Self::Profile => "settings:pages.profile",
            Self::MyAccount => "settings:pages.myAccount",
            Self::Sessions => "settings:pages.sessions",
            Self::Expressions => "settings:pages.expressions",
            Self::Connections => "settings:pages.connections",
            Self::DiscordImport => "settings:pages.discordImport",
            Self::Applications => "settings:pages.applications",
            Self::Appearance => "settings:pages.appearance",
            Self::Language => "settings:pages.languageAndInput",
            Self::Messages => "settings:pages.messages",
            Self::Notifications => "settings:pages.notifications",
            Self::Privacy => "settings:pages.privacy",
            Self::VoiceAndVideo => "settings:pages.voiceAndVideo",
            Self::Keybinds => "settings:pages.keybinds",
            Self::RegisteredGames => "settings:pages.registeredGames",
            Self::Desktop => "settings:pages.desktop",
        };
        t(key)
    }

    pub fn title(self) -> String {
        self.label()
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Profile => IconName::Pencil,
            Self::MyAccount => IconName::UserGear,
            Self::Sessions => IconName::Devices,
            Self::Expressions => IconName::Smiley,
            Self::Connections => IconName::LinkSimple,
            Self::DiscordImport => IconName::DownloadSimple,
            Self::Applications => IconName::Code,
            Self::Appearance => IconName::Palette,
            Self::Language => IconName::Translate,
            Self::Messages => IconName::ChatText,
            Self::Notifications => IconName::Bell,
            Self::Privacy => IconName::Shield,
            Self::VoiceAndVideo => IconName::Microphone,
            Self::Keybinds => IconName::Keyboard,
            Self::RegisteredGames => IconName::GameController,
            Self::Desktop => IconName::Desktop,
        }
    }
}

pub struct SettingsCategory {
    pub title_key: &'static str,
    pub pages: &'static [UserSettingsPage],
}

pub const SETTINGS_CATEGORIES: [SettingsCategory; 3] = [
    SettingsCategory {
        title_key: "settings:categories.userSettings",
        pages: &[
            UserSettingsPage::MyAccount,
            UserSettingsPage::Sessions,
            UserSettingsPage::Expressions,
            UserSettingsPage::Connections,
            UserSettingsPage::DiscordImport,
            UserSettingsPage::Applications,
        ],
    },
    SettingsCategory {
        title_key: "settings:categories.appSettings",
        pages: &[
            UserSettingsPage::Appearance,
            UserSettingsPage::Language,
            UserSettingsPage::Messages,
            UserSettingsPage::Notifications,
            UserSettingsPage::Privacy,
            UserSettingsPage::VoiceAndVideo,
        ],
    },
    SettingsCategory {
        title_key: "settings:categories.desktopSettings",
        pages: &[
            UserSettingsPage::Keybinds,
            UserSettingsPage::RegisteredGames,
            UserSettingsPage::Desktop,
        ],
    },
];
