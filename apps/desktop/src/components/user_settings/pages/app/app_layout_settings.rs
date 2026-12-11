use gpui::{AnyElement, App, div, prelude::*};
use mutualzz_i18n::t;
use mutualzz_ui_core::{UiDensityScale, theme_spacing};

use crate::components::user_settings::pages::app::app_appearance_settings::{
    AppearanceAction, AppearanceProps, appearance_toggle,
};
use crate::components::user_settings::settings_field::{
    settings_action_row, settings_section, settings_select_field,
};

const SECTION_GAP: f32 = 7.5;

pub fn app_layout_settings(props: AppearanceProps, cx: &App) -> AnyElement {
    let AppearanceProps {
        values, on_action, ..
    } = props;
    let density_action = on_action.clone();
    let density = settings_select_field(
        "ui-density",
        &t("settings:appearance.uiDensity"),
        Some(&t("settings:appearance.uiDensityDescription")),
        values.ui_density.setting_value(),
        &[
            ("compact", &t("settings:appearance.uiDensityCompact")),
            ("default", &t("settings:profile.blocks.quoteDefault")),
            ("spacious", &t("settings:appearance.uiDensitySpacious")),
        ],
        move |value, window, cx| {
            density_action(
                AppearanceAction::SetUiDensity(UiDensityScale::from_setting(&value)),
                window,
                cx,
            )
        },
        cx,
    )
    .into_any_element();
    let toggles = vec![
        density,
        appearance_toggle(
            "prefer-embossed",
            "settings:appearance.preferEmbossed",
            None,
            values.prefer_embossed,
            AppearanceAction::SetPreferEmbossed,
            &on_action,
            cx,
        ),
        appearance_toggle(
            "default-member-list",
            "settings:layout.defaultMemberListVisible",
            Some("settings:layout.defaultMemberListVisibleDescription"),
            values.default_member_list_visible,
            AppearanceAction::SetDefaultMemberListVisible,
            &on_action,
            cx,
        ),
    ];
    let resets = [
        (
            "reset-channel-list-width",
            "settings:layout.resetChannelListWidth",
            AppearanceAction::ResetChannelListWidth,
        ),
        (
            "reset-dm-list-width",
            "settings:layout.resetDmChannelListWidth",
            AppearanceAction::ResetDmChannelListWidth,
        ),
        (
            "reset-feed-sidebar-width",
            "settings:layout.resetFeedSidebarWidth",
            AppearanceAction::ResetFeedSidebarWidth,
        ),
        (
            "reset-collapsed-categories",
            "settings:layout.resetCollapsedCategories",
            AppearanceAction::ResetCollapsedCategories,
        ),
        (
            "reset-space-order",
            "settings:layout.resetSpaceOrder",
            AppearanceAction::ResetSpaceOrder,
        ),
    ]
    .into_iter()
    .map(|(id, key, action)| {
        let on_action = on_action.clone();
        settings_action_row(
            id,
            &t(key),
            Some(&t(&format!("{key}Description"))),
            &t(&format!("{key}Action")),
            move |window, cx| on_action(action.clone(), window, cx),
            cx,
        )
        .into_any_element()
    })
    .collect();
    div()
        .flex()
        .flex_col()
        .gap(theme_spacing(SECTION_GAP))
        .child(settings_section("", toggles, cx))
        .child(settings_section("", resets, cx))
        .into_any_element()
}
