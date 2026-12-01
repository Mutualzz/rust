use gpui::{AnyElement, App, prelude::*};
use mutualzz_i18n::{SUPPORTED_LOCALES, locale_native_name, t};

use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field_owned,
};
use crate::i18n::{SYSTEM_LOCALE, preferred_locale, set_preferred_locale};

pub fn app_language_settings(cx: &App) -> AnyElement {
    let title = t("common:language.title");
    let options = std::iter::once((
        SYSTEM_LOCALE.to_owned(),
        t("common:language.systemDefault").into(),
    ))
    .chain(
        SUPPORTED_LOCALES
            .iter()
            .map(|locale| ((*locale).to_owned(), locale_native_name(locale).into())),
    )
    .collect();
    let row = settings_select_field_owned(
        "language-locale",
        &title,
        Some(&t("common:language.description")),
        preferred_locale(cx).unwrap_or(SYSTEM_LOCALE).to_owned(),
        options,
        |value, _window, cx| set_preferred_locale(&value, cx),
        cx,
    )
    .into_any_element();
    settings_section(&title, vec![row], cx).into_any_element()
}
