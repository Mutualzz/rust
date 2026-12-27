use super::*;

use gpui::FontWeight;
use gpui_phosphor::Weight;
use mutualzz_client::bridges::BridgeSummary;
use mutualzz_ui::{PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::TypographyLevel;

use crate::components::paper::{self, paper};
use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::stores::bridge_queries::{bridges, bridges_key};

const PAGE_ELEVATION_EMBOSSED: i8 = 3;
const EMPTY_ICON_SIZE: f32 = 40.0;
const EMPTY_TEXT_MAX_WIDTH: f32 = 360.0;
const ROW_ICON_SIZE: f32 = 22.0;
const ROW_RADIUS: f32 = 10.0;
const UNREAD_DOT_SIZE: f32 = 8.0;

impl ChatView {
    fn me_bridges_container(&self, cx: &App) -> mutualzz_ui::Surface {
        paper(
            PaperProps {
                elevation: paper::embossed(PAGE_ELEVATION_EMBOSSED, 0),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .flex_1()
        .h_full()
        .overflow_hidden()
        .border_l_0()
        .border_r_0()
        .border_b_0()
        .gap(theme_spacing(2.0))
        .p(theme_spacing(4.0))
    }

    fn me_bridges_title(&self) -> AnyElement {
        div()
            .typography(TypographyLevel::TitleMd)
            .font_weight(FontWeight::BOLD)
            .child(t("settings:minecraftBridge.yourBridges"))
            .into_any_element()
    }

    pub(super) fn me_bridges_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.typography.colors.muted;
        let primary = theme.colors.primary;
        if crate::stores::query_client::state(&bridges_key(), cx).is_loading() {
            return self
                .me_bridges_container(cx)
                .child(self.me_bridges_title())
                .child(list_skeleton(
                    "me-bridges",
                    mutualzz_i18n::t("chat:loading"),
                    3,
                    ListRowSkeletonProps {
                        leading: ListRowSkeletonLeading::Icon,
                        ..ListRowSkeletonProps::default()
                    },
                    cx,
                ))
                .into_any_element();
        }
        let all: Vec<BridgeSummary> = bridges(cx).to_vec();
        if all.is_empty() {
            return self
                .me_bridges_container(cx)
                .items_center()
                .justify_center()
                .child(Icon::new(IconName::Cube).size(px(EMPTY_ICON_SIZE)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .max_w(px(EMPTY_TEXT_MAX_WIDTH))
                        .child(
                            div()
                                .typography(TypographyLevel::TitleMd)
                                .font_weight(FontWeight::BOLD)
                                .text_center()
                                .child(t("settings:minecraftBridge.sidebarEmptyTitle")),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .text_color(muted)
                                .text_center()
                                .child(t("settings:minecraftBridge.sidebarEmpty")),
                        ),
                )
                .into_any_element();
        }

        let state = self.state.read(cx);
        let space_name = |space_id: &str| {
            state
                .spaces
                .iter()
                .find(|space| space.id == space_id)
                .map(|space| space.name.clone())
        };
        let mut groups: Vec<(String, Vec<BridgeSummary>)> = Vec::new();
        for bridge in all {
            match groups
                .iter_mut()
                .find(|(space_id, _)| *space_id == bridge.space_id)
            {
                Some((_, list)) => list.push(bridge),
                None => groups.push((bridge.space_id.clone(), vec![bridge])),
            }
        }
        groups
            .sort_by_key(|(space_id, _)| space_name(space_id).unwrap_or_else(|| space_id.clone()));
        let sections: Vec<AnyElement> = groups
            .into_iter()
            .map(|(space_id, list)| {
                let label = space_name(&space_id)
                    .unwrap_or_else(|| t("settings:minecraftBridge.unknownSpace"));
                let rows: Vec<AnyElement> = list
                    .into_iter()
                    .map(|bridge| {
                        let unread = state
                            .bridge_chat
                            .unread_for(&bridge.id)
                            .map_or(bridge.unread, |unread| unread.unread);
                        let route = AppRoute::SpaceBridge {
                            space_id: bridge.space_id.clone(),
                            bridge_id: bridge.id.clone(),
                        };
                        let open_chat = cx.weak_entity();
                        paper(
                            PaperProps {
                                variant: PaperVariant::Plain,
                                ..paper::default_props()
                            },
                            cx,
                        )
                        .id(SharedString::from(format!("me-bridge-{}", bridge.id)))
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.25))
                        .rounded(px(ROW_RADIUS))
                        .px(theme_spacing(1.25))
                        .py(theme_spacing(1.0))
                        .cursor_pointer()
                        .on_click(move |_event, window, cx| {
                            let route = route.clone();
                            let _ =
                                open_chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
                        })
                        .child(
                            Icon::new(IconName::Cube)
                                .weight(if unread {
                                    Weight::Fill
                                } else {
                                    Weight::Regular
                                })
                                .size(px(ROW_ICON_SIZE)),
                        )
                        .child(
                            div().flex().flex_col().flex_1().min_w_0().child(
                                div()
                                    .typography(TypographyLevel::BodySm)
                                    .when(unread, |name| name.font_weight(FontWeight::BOLD))
                                    .child(bridge.name.clone()),
                            ),
                        )
                        .when(unread, |row| {
                            row.child(
                                div()
                                    .flex_none()
                                    .size(px(UNREAD_DOT_SIZE))
                                    .rounded_full()
                                    .bg(primary),
                            )
                        })
                        .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.0))
                    .child(
                        div()
                            .typography(TypographyLevel::LabelSm)
                            .text_color(muted)
                            .child(label),
                    )
                    .children(rows)
                    .into_any_element()
            })
            .collect();
        self.me_bridges_container(cx)
            .id("me-bridges-page")
            .overflow_y_scroll()
            .child(self.me_bridges_title())
            .children(sections)
            .into_any_element()
    }
}
