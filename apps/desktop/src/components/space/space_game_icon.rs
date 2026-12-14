use gpui::{AnyElement, App, ObjectFit, SharedString, div, img, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_ui::ActiveTheme;

use crate::components::presence::activity_icon::nearest_icon_size;
use crate::stores::game_store::GameStore;

const ICON_RADIUS: f32 = 6.0;
const FALLBACK_ICON_RATIO: f32 = 0.6;

pub fn space_game_name(game_id: &str, cx: &App) -> String {
    cx.global::<GameStore>()
        .official_by_id(game_id)
        .map_or_else(|| game_id.to_owned(), |game| game.name.clone())
}

pub fn space_game_icon(game_id: &str, size: f32, rest: &RestClient, cx: &App) -> AnyElement {
    let url = rest.app_icon_url(game_id, nearest_icon_size(size * 2.0));
    let fallback_size = size * FALLBACK_ICON_RATIO;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(ICON_RADIUS))
        .overflow_hidden()
        .bg(cx.theme().colors.surface.solid())
        .child(
            img(url)
                .id(SharedString::from(format!("space-game-icon-{game_id}")))
                .size_full()
                .object_fit(ObjectFit::Cover)
                .with_fallback(move || {
                    Icon::new(IconName::GameController)
                        .weight(Weight::Fill)
                        .size(px(fallback_size))
                        .into_any_element()
                }),
        )
        .into_any_element()
}
