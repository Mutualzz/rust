use gpui::{App, Context, Entity, Window};
use gpui_tokio::Tokio;
use mutualzz_client::{DefaultAvatarVersion, RestClient};
use mutualzz_ui::ActiveTheme;
use mutualzz_ui_core::{ThemeKind, is_light, parse_css_color, random_hex_color};

use crate::components::modals::modal_form::FormDone;

pub const DEFAULT_AVATAR_TYPES: [u8; 6] = [0, 1, 2, 3, 4, 5];

pub struct DefaultAvatarState {
    pub(crate) selected_type: Option<u8>,
    pub(crate) custom_color: Option<String>,
    pub(crate) saving: bool,
}

impl DefaultAvatarState {
    pub(crate) fn version(&self, cx: &App) -> DefaultAvatarVersion {
        let background_is_light = match self.custom_color.as_deref().and_then(parse_css_color) {
            Some(color) => is_light(color),
            None => cx.theme().kind == ThemeKind::Light,
        };
        if background_is_light {
            DefaultAvatarVersion::Dark
        } else {
            DefaultAvatarVersion::Light
        }
    }

    pub(crate) fn select(&mut self, avatar_type: u8, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        self.selected_type = Some(avatar_type);
        cx.notify();
    }

    pub(crate) fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.selected_type = None;
        cx.notify();
    }

    pub(crate) fn toggle_custom_color(&mut self, cx: &mut Context<Self>) {
        self.custom_color = match self.custom_color {
            Some(_) => None,
            None => Some(random_hex_color()),
        };
        cx.notify();
    }

    pub(crate) fn set_custom_color(&mut self, color: String, cx: &mut Context<Self>) {
        self.custom_color = Some(color);
        cx.notify();
    }

    pub(crate) fn save(&mut self, rest: RestClient, on_saved: FormDone, cx: &mut Context<Self>) {
        let Some(avatar_type) = self.selected_type else {
            return;
        };
        let patch = serde_json::json!({
            "defaultAvatar": { "type": avatar_type, "color": self.custom_color },
            "avatar": null,
        });
        self.saving = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move { rest.update_me(patch).await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                if result.is_ok() {
                    on_saved(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn use_default_avatar(
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<DefaultAvatarState> {
    window.use_keyed_state(key, cx, |_window, _cx| DefaultAvatarState {
        selected_type: None,
        custom_color: None,
        saving: false,
    })
}
