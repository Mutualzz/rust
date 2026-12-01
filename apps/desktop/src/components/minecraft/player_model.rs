use std::sync::LazyLock;

use gpui::{AnyElement, DispatchPhase, EntityId, MouseMoveEvent, canvas, div, prelude::*, px};
use mutualzz_client::bridges::minecraft_skin_url;

use crate::stores::web_embed_store::{self, WebEmbedPlacement};

const MODEL_WIDTH: f32 = 180.0;
const MODEL_HEIGHT: f32 = 300.0;
const LOOK_ANCHOR_HEIGHT: f32 = 0.15;
const PLAYER_MODEL_SCRIPT: &str = include_str!("../../../assets/player_model/player_model.js");

static PLAYER_MODEL_PAGE: LazyLock<String> = LazyLock::new(|| {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>html,body{{margin:0;padding:0;background:transparent;overflow:hidden}}canvas{{display:block}}</style></head><body><canvas id=\"player-model\"></canvas><script>{}</script></body></html>",
        PLAYER_MODEL_SCRIPT.replace("</script", "<\\/script")
    )
});

pub fn player_model(
    key: String,
    minecraft_uuid: &str,
    armor_json: String,
    owner: EntityId,
) -> Option<AnyElement> {
    if !web_embed_store::is_supported() {
        return None;
    }
    let skin = minecraft_skin_url(minecraft_uuid);
    Some(
        div()
            .flex_none()
            .w(px(MODEL_WIDTH))
            .h(px(MODEL_HEIGHT))
            .child(
                canvas(
                    |bounds, window, _cx| web_embed_store::prepaint(bounds, window),
                    move |bounds, hitbox, window, cx| {
                        web_embed_store::place_html(
                            &key,
                            PLAYER_MODEL_PAGE.clone(),
                            WebEmbedPlacement {
                                bounds,
                                clip: window.content_mask().bounds,
                                radius: 0.0,
                            },
                            &hitbox,
                            window,
                            cx,
                        );
                        let mouse = window.mouse_position();
                        let viewport = window.viewport_size();
                        let center_x = bounds.origin.x + bounds.size.width / 2.0;
                        let anchor_y = bounds.origin.y + bounds.size.height * LOOK_ANCHOR_HEIGHT;
                        let look_x =
                            f32::from(mouse.x - center_x) / f32::from(viewport.width).max(1.0);
                        let look_y =
                            f32::from(mouse.y - anchor_y) / f32::from(viewport.height).max(1.0);
                        let state = serde_json::json!({
                            "skin": skin,
                            "armor": armor_json,
                            "dx": look_x,
                            "dy": look_y,
                        });
                        web_embed_store::set_control(
                            &key,
                            format!(
                                "window.__mzPlayerModel && window.__mzPlayerModel.update({state});"
                            ),
                            cx,
                        );
                        window.on_mouse_event(
                            move |_event: &MouseMoveEvent, phase, _window, cx| {
                                if phase == DispatchPhase::Bubble {
                                    cx.notify(owner);
                                }
                            },
                        );
                    },
                )
                .size_full(),
            )
            .into_any_element(),
    )
}
