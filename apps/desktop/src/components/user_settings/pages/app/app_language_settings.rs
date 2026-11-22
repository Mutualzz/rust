use gpui::{App, div, prelude::*};
use mutualzz_protocol::PrivacyPreferencesPatch;
use mutualzz_ui_core::theme_spacing;

use crate::components::user_settings::pages::app::app_privacy_settings::{
    PrivacyAction, PrivacyHandler,
};
use crate::components::user_settings::settings_field::{
    settings_section, settings_select_field_owned, settings_toggle_row,
};
use crate::i18n::{SYSTEM_LOCALE, preferred_locale, set_preferred_locale};
use crate::stores::app_store::AppStore;
use mutualzz_i18n::{SUPPORTED_LOCALES, locale_native_name, t};

pub struct LanguageProps {
    pub convert_emoticons: bool,
    pub on_action: PrivacyHandler,
}

pub fn app_language_settings(props: LanguageProps, cx: &mut App) -> impl IntoElement {
    let on_action = props.on_action;
    let spellcheck_enabled = cx.global::<AppStore>().spellcheck_enabled;
    let language_title = t("common:language.title");
    let language_options = std::iter::once((
        SYSTEM_LOCALE.to_owned(),
        t("common:language.systemDefault").into(),
    ))
    .chain(
        SUPPORTED_LOCALES
            .iter()
            .map(|locale| ((*locale).to_owned(), locale_native_name(locale).into())),
    )
    .collect();
    let language_rows = vec![
        settings_select_field_owned(
            "language-locale",
            &language_title,
            Some(&t("common:language.description")),
            preferred_locale(cx).unwrap_or(SYSTEM_LOCALE).to_owned(),
            language_options,
            |value, _window, cx| set_preferred_locale(&value, cx),
            cx,
        )
        .into_any_element(),
    ];
    let input_rows = vec![
        settings_toggle_row(
            "language-convert-emoticons",
            &t("settings:appearance.convertEmoticons"),
            Some(&t("settings:appearance.convertEmoticonsDescription")),
            props.convert_emoticons,
            move |checked, _window, cx| {
                on_action(
                    PrivacyAction::Patch(PrivacyPreferencesPatch {
                        convert_emoticons: Some(checked),
                        ..PrivacyPreferencesPatch::default()
                    }),
                    cx,
                );
            },
            cx,
        )
        .into_any_element(),
        settings_toggle_row(
            "language-spellcheck",
            &t("settings:appearance.spellcheck"),
            Some(&t("settings:appearance.spellcheckDescription")),
            spellcheck_enabled,
            |_checked, _window, cx| {
                cx.update_global::<AppStore, _>(|store, _cx| store.toggle_spellcheck_enabled());
                let enabled = cx.global::<AppStore>().spellcheck_enabled;
                mutualzz_ui::set_spellcheck_enabled(cx, enabled);
                cx.refresh_windows();
            },
            cx,
        )
        .into_any_element(),
    ];
    div()
        .flex()
        .flex_col()
        .pt(theme_spacing(2.5))
        .pb(theme_spacing(5.0))
        .gap(theme_spacing(7.5))
        .child(settings_section(&language_title, language_rows, cx))
        .child(settings_section(
            &t("settings:languageInput.inputTitle"),
            input_rows,
            cx,
        ))
}
