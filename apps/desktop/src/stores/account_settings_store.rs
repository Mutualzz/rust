use gpui::{App, Global};
use mutualzz_client::{MessagePreferences, PrivacyPreferences};

#[derive(Default)]
pub struct AccountSettingsStore {
    pub messages: MessagePreferences,
    pub privacy: PrivacyPreferences,
}

impl Global for AccountSettingsStore {}

pub fn init(cx: &mut App) {
    cx.set_global(AccountSettingsStore::default());
}

pub fn messages(cx: &App) -> &MessagePreferences {
    &cx.global::<AccountSettingsStore>().messages
}

pub fn privacy(cx: &App) -> &PrivacyPreferences {
    &cx.global::<AccountSettingsStore>().privacy
}

pub fn set_privacy(privacy: PrivacyPreferences, cx: &mut App) {
    if cx.global::<AccountSettingsStore>().privacy != privacy {
        cx.global_mut::<AccountSettingsStore>().privacy = privacy;
    }
}

pub fn set_messages(messages: MessagePreferences, cx: &mut App) {
    if cx.global::<AccountSettingsStore>().messages != messages {
        cx.global_mut::<AccountSettingsStore>().messages = messages;
    }
}
