use std::rc::Rc;

use gpui::{AnyElement, App, Empty, Entity, SharedString, Window, div, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_protocol::User;
use mutualzz_ui_core::parse_css_color;

use crate::components::settings::settings_identity_card::{
    SettingsIdentityCardProps, settings_identity_card,
};
use crate::components::settings::state::{SettingsState, navigate};
use crate::components::user::user_avatar::user_avatar;
use crate::components::user::user_display_name::{UserDisplayNameProps, user_display_name};

const AVATAR_SIZE: f32 = 44.0;

pub fn user_settings_identity(
    account: Option<&User>,
    rest: &RestClient,
    state: &Entity<SettingsState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(account) = account else {
        return Empty.into_any_element();
    };
    let title = user_display_name(
        UserDisplayNameProps {
            id: "settings-identity-name".into(),
            text: account.display_name(),
            user_id: Some(&account.id),
            style: account.display_name_style.as_ref(),
            fallback_color: None,
        },
        div,
        window,
        cx,
    );
    let icon = user_avatar(Some(account), rest, AVATAR_SIZE, false, cx).into_any_element();
    let click_state = state.clone();
    settings_identity_card(
        SettingsIdentityCardProps {
            icon,
            title,
            subtitle: Some(SharedString::from(format!("@{}", account.username))),
            accent_color: account.accent_color.as_deref().and_then(parse_css_color),
            on_click: Some(Rc::new(move |window, cx| {
                navigate(&click_state, "profile", window, cx)
            })),
        },
        cx,
    )
}
