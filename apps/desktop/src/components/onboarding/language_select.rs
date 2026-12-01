use gpui::{AnyElement, App, div, prelude::*, px};
use mutualzz_i18n::{SUPPORTED_LOCALES, locale_native_name, t};
use mutualzz_ui::{Select, SelectOption, SelectProps};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant};

use crate::i18n::{SYSTEM_LOCALE, preferred_locale, set_preferred_locale};

const WIDTH: f32 = 200.0;

pub fn language_select(cx: &App) -> AnyElement {
    let option = |value: &'static str, label: String| SelectOption {
        value: value.into(),
        label: label.into(),
        variant: None,
        content: None,
    };
    let options = std::iter::once(option(SYSTEM_LOCALE, t("common:language.systemDefault")))
        .chain(
            SUPPORTED_LOCALES
                .iter()
                .map(|locale| option(locale, locale_native_name(locale).to_owned())),
        )
        .collect();
    div()
        .flex_none()
        .w(px(WIDTH))
        .child(
            Select::new(
                "onboarding-language",
                SelectProps {
                    color: Color::Neutral.into(),
                    variant: Variant::Outlined,
                    size: SizeValue::Size(Size::Sm),
                    ..SelectProps::default()
                },
                options,
                Some(preferred_locale(cx).unwrap_or(SYSTEM_LOCALE).into()),
            )
            .on_change(|value, _window, cx| set_preferred_locale(&value, cx)),
        )
        .into_any_element()
}
