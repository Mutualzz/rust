use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*};
use mutualzz_client::bridges::SpaceBridgeDetail;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::MinecraftBridgeSettings;

impl MinecraftBridgeSettings {
    pub(super) fn servers_section(
        &mut self,
        detail: &SpaceBridgeDetail,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let server_ids = detail.known_server_ids();
        let cards: Vec<AnyElement> = if server_ids.is_empty() {
            vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.none"))
                    .into_any_element(),
            ]
        } else {
            server_ids
                .iter()
                .map(|server_id| self.server_card(detail, server_id, window, cx))
                .collect()
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .typography(TypographyLevel::BodyMd)
                    .font_weight(FontWeight::BOLD)
                    .child(t("settings:minecraftBridge.servers")),
            )
            .children(cards)
            .into_any_element()
    }
}
