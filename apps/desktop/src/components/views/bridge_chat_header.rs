use gpui::{AnyElement, App, FontWeight, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::bridges::BridgeRole;
use mutualzz_i18n::{t, t_count};
use mutualzz_ui::{ActiveTheme, ButtonColor, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing, wallpaper_divider};

use crate::components::dm_channel::dm_channel_header::{
    DM_HEADER_HEIGHT, DmHeaderAction, header_action,
};
use crate::components::paper::{self, paper};

const HEADER_ICON_SIZE: f32 = 24.0;
const ACTION_GAP: f32 = 10.0;

pub struct BridgeChatHeaderProps {
    pub name: String,
    pub online_count: usize,
    pub hub_connected: bool,
    pub role: Option<BridgeRole>,
    pub member_list_visible: bool,
    pub on_toggle_member_list: DmHeaderAction,
    pub on_open_inventory: DmHeaderAction,
}

pub fn bridge_chat_header(props: BridgeChatHeaderProps, cx: &App) -> AnyElement {
    let text_colors = cx.theme().typography.colors;
    let subtitle = if !props.hub_connected {
        t("settings:minecraftBridge.hubDisconnected")
    } else if props.online_count == 0 {
        t("settings:minecraftBridge.onlineNone")
    } else {
        t_count(
            "settings:minecraftBridge.onlineCount",
            props.online_count as i64,
            &[],
        )
    };
    let role_label = match props.role {
        Some(BridgeRole::Member) => Some(t("settings:minecraftBridge.roleMember")),
        Some(BridgeRole::Admin) => Some(t("settings:minecraftBridge.roleOwner")),
        Some(BridgeRole::Unknown) | None => None,
    };
    let details = role_label
        .into_iter()
        .chain(std::iter::once(subtitle))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");

    paper(
        PaperProps {
            elevation: paper::embossed(5, 0),
            ..paper::default_props()
        },
        cx,
    )
    .shadow_none()
    .border_l_0()
    .border_r_0()
    .border_t_0()
    .when(mutualzz_ui::has_wallpaper(), |header| {
        header
            .bg(gpui::transparent_black())
            .border_b_1()
            .border_color(wallpaper_divider(cx.theme()))
    })
    .flex_row()
    .flex_none()
    .items_center()
    .justify_between()
    .w_full()
    .p(theme_spacing(2.5))
    .h(px(DM_HEADER_HEIGHT))
    .max_h(px(DM_HEADER_HEIGHT))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .flex_1()
            .gap(theme_spacing(2.0))
            .min_w_0()
            .child(
                Icon::new(IconName::Cube)
                    .weight(Weight::Fill)
                    .size(px(HEADER_ICON_SIZE)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .gap(theme_spacing(1.0))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .typography(TypographyLevel::LabelSm)
                            .font_weight(FontWeight::BOLD)
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(props.name),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .typography(TypographyLevel::BodyXs)
                            .text_color(text_colors.muted)
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(format!("· {details}")),
                    ),
            ),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(ACTION_GAP))
            .child(header_action(
                "bridge-open-inventory",
                &t("settings:minecraftBridge.inventoryButton"),
                IconName::Backpack,
                None,
                false,
                Some(props.on_open_inventory),
                cx,
            ))
            .child(header_action(
                "bridge-toggle-members",
                &t("settings:minecraftBridge.toggleMembers"),
                IconName::Users,
                props
                    .member_list_visible
                    .then(|| ButtonColor::from(Color::Success)),
                false,
                Some(props.on_toggle_member_list),
                cx,
            )),
    )
    .into_any_element()
}
