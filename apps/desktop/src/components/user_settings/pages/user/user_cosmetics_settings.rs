use gpui::{AnyElement, App, Entity, prelude::*};
use mutualzz_client::{ClientState, RestClient};

use crate::components::cosmetic_creator::cosmetics_field::{CosmeticsField, OpenCosmeticCreator};
use crate::components::settings::settings_card::settings_card;

pub fn user_cosmetics_settings(
    client_state: Entity<ClientState>,
    rest: RestClient,
    on_open: OpenCosmeticCreator,
    cx: &App,
) -> AnyElement {
    settings_card(cx)
        .child(CosmeticsField {
            id: "settings-cosmetics".into(),
            space_id: None,
            client_state,
            rest,
            on_open,
        })
        .into_any_element()
}
