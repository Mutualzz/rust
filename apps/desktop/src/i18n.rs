use gpui::{App, BorrowAppContext};

use crate::stores::app_store::AppStore;

pub const SYSTEM_LOCALE: &str = "system";

#[cfg(windows)]
pub fn system_language() -> Option<String> {
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    use windows::core::PWSTR;

    let mut language_count = 0u32;
    let mut buffer_length = 0u32;
    unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut language_count,
            None,
            &mut buffer_length,
        )
        .ok()?;
    }
    let mut buffer = vec![0u16; buffer_length as usize];
    unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut language_count,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut buffer_length,
        )
        .ok()?;
    }
    let first_end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    let language = String::from_utf16_lossy(&buffer[..first_end]);
    (!language.is_empty()).then_some(language)
}

#[cfg(not(windows))]
pub fn system_language() -> Option<String> {
    std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .ok()
        .map(|value| value.split('.').next().unwrap_or_default().to_owned())
}

fn system_locale() -> &'static str {
    mutualzz_i18n::resolve_locale(system_language().as_deref())
}

pub fn preferred_locale(cx: &App) -> Option<&'static str> {
    cx.global::<AppStore>()
        .locale
        .as_deref()
        .filter(|locale| *locale != SYSTEM_LOCALE)
        .map(|locale| mutualzz_i18n::resolve_locale(Some(locale)))
}

pub fn init(cx: &mut App) {
    let locale = preferred_locale(cx).unwrap_or_else(system_locale);
    mutualzz_i18n::set_locale(locale);
    crate::contexts::app_theme::sync_ui_labels(cx);
}

pub fn set_preferred_locale(locale: &str, cx: &mut App) {
    if locale != SYSTEM_LOCALE && !mutualzz_i18n::is_supported_locale(locale) {
        return;
    }
    let next_locale = if locale == SYSTEM_LOCALE {
        system_locale()
    } else {
        mutualzz_i18n::resolve_locale(Some(locale))
    };
    let stored = (locale != SYSTEM_LOCALE).then(|| locale.to_owned());
    cx.update_global::<AppStore, _>(|store, _cx| store.set_locale(stored));
    mutualzz_i18n::set_locale(next_locale);
    crate::contexts::app_theme::sync_ui_labels(cx);
    cx.refresh_windows();
}
