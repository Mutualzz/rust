use std::sync::LazyLock;

use gpui::{AnyElement, App, Entity, SharedString, div, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, HorizontalAlign, StyledTypography,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::settings::SettingsAction;
use crate::components::settings::state::{SettingsState, guarded};
use crate::main_process::updater::installed_app_version;

const LINK_GAP_X: f32 = 2.5;
const LINK_GAP_Y: f32 = 1.0;

static APP_VERSION: LazyLock<String> = LazyLock::new(installed_app_version);

const FOOTER_LINKS: [(&str, &str); 6] = [
    ("settings:privacyPolicy", "https://mutualzz.com/privacy"),
    ("settings:termsOfService", "https://mutualzz.com/tos"),
    (
        "settings:communityGuidelines",
        "https://mutualzz.com/guidelines",
    ),
    ("settings:credits", "https://mutualzz.com/credits"),
    ("settings:disclaimer", "https://mutualzz.com/disclaimer"),
    ("settings:about", "https://mutualzz.com/about"),
];

fn footer_button(
    id: &'static str,
    label_key: &str,
    icon: IconName,
    color: Color,
    on_click: SettingsAction,
) -> AnyElement {
    Button::new(
        id,
        t(label_key),
        ButtonProps {
            color: ButtonColor::from(color),
            variant: Variant::Plain,
            horizontal_align: HorizontalAlign::Left,
            ..button::default_props()
        },
    )
    .start_decorator(Icon::new(icon).weight(Weight::Fill))
    .on_click(move |_event, window, cx| on_click(window, cx))
    .into_any_element()
}

pub fn user_settings_footer(
    state: &Entity<SettingsState>,
    on_open_support: SettingsAction,
    on_log_out: SettingsAction,
    cx: &App,
) -> Vec<AnyElement> {
    let info = cx.theme().colors.info;
    let muted = cx.theme().typography.colors.muted;
    let links = FOOTER_LINKS.into_iter().map(|(label_key, url)| {
        div()
            .id(SharedString::from(url))
            .typography(TypographyLevel::BodyXs)
            .text_color(info)
            .cursor_pointer()
            .hover(|link| link.underline())
            .child(t(label_key))
            .on_click(move |_event, _window, cx| cx.open_url(url))
    });
    vec![
        footer_button(
            "user-settings-support",
            "settings:helpAndSupport",
            IconName::Lifebuoy,
            Color::Info,
            guarded(state, on_open_support),
        ),
        footer_button(
            "user-settings-log-out",
            "settings:logOut",
            IconName::SignOut,
            Color::Danger,
            guarded(state, on_log_out),
        ),
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .pt(theme_spacing(1.0))
            .px(theme_spacing(1.0))
            .gap_x(theme_spacing(LINK_GAP_X))
            .gap_y(theme_spacing(LINK_GAP_Y))
            .children(links)
            .into_any_element(),
        div()
            .pt(theme_spacing(1.0))
            .px(theme_spacing(1.0))
            .typography(TypographyLevel::BodyXs)
            .text_color(muted)
            .child(t_args(
                "settings:desktop.versionNew",
                &[("version", &*APP_VERSION)],
            ))
            .into_any_element(),
    ]
}
