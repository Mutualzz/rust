use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::{t, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, PaperProps, PaperVariant, StyledNumerals, StyledTypography,
    Tooltip, TooltipPlacement, TooltipProps, icon_slot,
};
use mutualzz_ui_core::{
    ColorValue, Size, SizeValue, SurfaceRole, TypographyLevel, Variant, WallpaperSurfaceRole,
    theme_spacing,
};

use crate::components::button;
use crate::components::paper::{self, paper};
use crate::components::unread_indicator::unread_indicator;

const LIST_PADDING_TOP: f32 = 16.0;
const ROW_RADIUS: f32 = 6.0;
const ROW_MIN_HEIGHT: f32 = 28.0;
const ICON_SIZE: f32 = 16.0;
const DISCONNECTED_OPACITY: f32 = 0.5;
const EMPHASIZED_WEIGHT: f32 = 700.0;
const REGULAR_WEIGHT: f32 = 600.0;

pub type BridgeOpenHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;
pub type BridgeSettingsHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
pub struct BridgeChannelEntry {
    pub id: String,
    pub name: SharedString,
    pub hub_connected: bool,
    pub online_count: usize,
    pub unread: bool,
    pub active: bool,
    pub is_member: bool,
}

#[derive(IntoElement)]
pub struct BridgeChannelList {
    pub entries: Vec<BridgeChannelEntry>,
    pub can_manage: bool,
    pub on_open: BridgeOpenHandler,
    pub on_open_settings: BridgeSettingsHandler,
}

fn status_label(entry: &BridgeChannelEntry) -> String {
    let status = if !entry.hub_connected {
        t("settings:minecraftBridge.hubDisconnected")
    } else if entry.online_count == 0 {
        t("settings:minecraftBridge.onlineNone")
    } else {
        t_count(
            "settings:minecraftBridge.onlineCount",
            entry.online_count as i64,
            &[],
        )
    };
    if entry.is_member {
        format!("{status} · {}", t("settings:minecraftBridge.roleMember"))
    } else {
        status
    }
}

fn bridge_row(entry: BridgeChannelEntry, on_open: BridgeOpenHandler, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let text_colors = theme.typography.colors;
    let active = entry.active;
    let tooltip_label = status_label(&entry);
    let bridge_id = entry.id.clone();

    let row = paper(
        PaperProps {
            variant: if active {
                PaperVariant::Soft
            } else {
                PaperVariant::Plain
            },
            color: if active {
                ColorValue::Custom(text_colors.primary)
            } else {
                PaperProps::default().color
            },
            surface_role: (active && mutualzz_ui::has_wallpaper())
                .then_some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Card)),
            ..paper::default_props()
        },
        cx,
    )
    .w_full()
    .flex_row()
    .items_center()
    .justify_between()
    .rounded(px(ROW_RADIUS))
    .px(theme_spacing(1.5))
    .py(theme_spacing(1.0))
    .min_h(px(ROW_MIN_HEIGHT))
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.5))
            .flex_1()
            .min_w_0()
            .child(icon_slot(
                ICON_SIZE,
                Icon::new(IconName::Cube).weight(if active {
                    Weight::Fill
                } else {
                    Weight::Regular
                }),
            ))
            .child(
                div()
                    .min_w_0()
                    .typography(TypographyLevel::LabelSm)
                    .text_color(text_colors.secondary)
                    .font_weight(FontWeight(if entry.unread || active {
                        EMPHASIZED_WEIGHT
                    } else {
                        REGULAR_WEIGHT
                    }))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(entry.name.clone()),
            ),
    )
    .child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(1.0))
            .when(entry.hub_connected && entry.online_count > 0, |counts| {
                counts.child(
                    div()
                        .typography(TypographyLevel::LabelXs)
                        .text_color(text_colors.muted)
                        .tabular_numbers()
                        .child(entry.online_count.to_string()),
                )
            })
            .children(unread_indicator(0, entry.unread && !active, cx)),
    );

    Tooltip::new(
        SharedString::from(format!("bridge-tooltip-{}", entry.id)),
        TooltipProps {
            placement: TooltipPlacement::Right,
            ..crate::components::tooltip::props(tooltip_label)
        },
    )
    .child(
        div()
            .id(SharedString::from(format!("bridge-{}", entry.id)))
            .flex()
            .flex_col()
            .ml(theme_spacing(1.5))
            .mr(theme_spacing(2.5))
            .px(theme_spacing(1.5))
            .cursor_pointer()
            .when(!entry.hub_connected && !active, |row| {
                row.opacity(DISCONNECTED_OPACITY)
            })
            .on_click(move |_event, window, cx| on_open(&bridge_id, window, cx))
            .child(row),
    )
    .into_any_element()
}

impl RenderOnce for BridgeChannelList {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text_colors = cx.theme().typography.colors;
        let list = div()
            .id("bridge-channel-list")
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .flex_1()
            .min_h_0()
            .pt(px(LIST_PADDING_TOP))
            .overflow_y_scroll();

        if self.entries.is_empty() {
            let on_open_settings = self.on_open_settings.clone();
            return list.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(theme_spacing(1.5))
                    .mt(theme_spacing(2.0))
                    .px(theme_spacing(2.5))
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(text_colors.secondary)
                            .text_center()
                            .child(if self.can_manage {
                                t("settings:minecraftBridge.noBridgesAdmin")
                            } else {
                                t("settings:minecraftBridge.noBridgesMember")
                            }),
                    )
                    .when(self.can_manage, |empty| {
                        empty.child(
                            Button::new(
                                "bridge-open-space-settings",
                                t("settings:minecraftBridge.openSpaceSettings"),
                                ButtonProps {
                                    size: SizeValue::Size(Size::Sm),
                                    variant: Variant::Soft,
                                    ..button::default_props()
                                },
                            )
                            .on_click(move |_event, window, cx| on_open_settings(window, cx)),
                        )
                    }),
            );
        }

        let rows: Vec<AnyElement> = self
            .entries
            .into_iter()
            .map(|entry| bridge_row(entry, self.on_open.clone(), cx))
            .collect();
        list.children(rows)
    }
}
