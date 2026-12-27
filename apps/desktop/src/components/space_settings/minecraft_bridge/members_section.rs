use gpui::{AnyElement, Context, ScrollEvent, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::bridges::{BRIDGE_MEMBERS_PAGE_SIZE, BridgeMembers, PlayerModerationAction};
use mutualzz_client::query::QueryOptions;
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Input, InputProps, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, theme_spacing};

use crate::components::skeletons::list_row_skeleton::{
    ListRowSkeletonLeading, ListRowSkeletonProps, list_skeleton,
};
use crate::stores::query_client;

use super::bridge_header::{small_button, soft_props};
use super::parts::bridge_section;
use super::{MEMBERS_SEARCH_DEBOUNCE, MinecraftBridgeSettings, members_key};

const MEMBERS_LIST_MAX_HEIGHT: f32 = 360.0;
const MEMBERS_LOAD_MORE_DISTANCE: f32 = 200.0;

impl MinecraftBridgeSettings {
    fn ensure_members(&self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let search = self.members_query.clone();
        let key = members_key(&self.space_id, &self.members_query);
        let count_key = key.clone();
        query_client::ensure_finished_with_app(
            &key,
            QueryOptions::default(),
            move |cx| {
                let loaded_pages = query_client::data::<BridgeMembers>(&count_key, cx)
                    .map_or(1, |members| members.pages.len().max(1));
                let rest = rest.clone();
                let space_id = space_id.clone();
                let search = search.clone();
                async move {
                    let mut pages = Vec::new();
                    for index in 0..loaded_pages {
                        let page = rest
                            .space_bridge_members(
                                &space_id,
                                index * BRIDGE_MEMBERS_PAGE_SIZE,
                                &search,
                            )
                            .await?;
                        let has_more = page.has_more;
                        pages.push(page);
                        if !has_more {
                            break;
                        }
                    }
                    Ok(BridgeMembers { pages })
                }
            },
            |members, _cx| members,
            cx,
        );
    }

    fn load_more_members(&mut self, cx: &mut Context<Self>) {
        if self.loading_more_members {
            return;
        }
        let key = members_key(&self.space_id, &self.members_query);
        let Some(offset) =
            query_client::data::<BridgeMembers>(&key, cx).and_then(BridgeMembers::next_offset)
        else {
            return;
        };
        self.loading_more_members = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let search = self.members_query.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.space_bridge_members(&space_id, offset, &search).await
        });
        cx.spawn(async move |settings, cx| {
            let result = request.await;
            let _ = settings.update(cx, |settings, cx| {
                if let Ok(page) = result {
                    query_client::update_data::<BridgeMembers>(
                        &key,
                        |members| {
                            if members.next_offset() == Some(offset) {
                                members.pages.push(page);
                            }
                        },
                        cx,
                    );
                }
                settings.loading_more_members = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn check_members_end(&mut self, cx: &mut Context<Self>) {
        let offset = self.members_scroll.offset();
        let max_offset = self.members_scroll.max_offset();
        if f32::from(max_offset.y + offset.y) <= MEMBERS_LOAD_MORE_DISTANCE {
            self.load_more_members(cx);
        }
    }

    pub(super) fn debounce_members_search(&mut self, cx: &mut Context<Self>) {
        self.members_search_task = Some(cx.spawn(async move |settings, cx| {
            cx.background_executor()
                .timer(MEMBERS_SEARCH_DEBOUNCE)
                .await;
            let _ = settings.update(cx, |settings, cx| {
                settings.members_query = settings.members_search.read(cx).text().trim().to_owned();
                cx.notify();
            });
        }));
    }

    fn open_moderation(
        &mut self,
        bridge_id: String,
        action: PlayerModerationAction,
        minecraft_uuid: String,
        minecraft_name: String,
        cx: &mut Context<Self>,
    ) {
        use crate::components::modals::player_moderation_modal::{
            PlayerModerationEvent, PlayerModerationModal, PlayerModerationTarget,
        };
        let rest = self.rest.clone();
        let target = PlayerModerationTarget {
            space_id: self.space_id.clone(),
            bridge_id,
            action,
            minecraft_uuid,
            minecraft_name,
        };
        let modal = cx.new(|cx| PlayerModerationModal::new(rest, target, cx));
        let subscription = cx.subscribe(
            &modal,
            |settings, _modal, event: &PlayerModerationEvent, cx| match event {
                PlayerModerationEvent::Close => {
                    settings.moderation = None;
                    cx.notify();
                }
            },
        );
        self.moderation = Some((modal, subscription));
        cx.notify();
    }

    pub(super) fn members_section(
        &mut self,
        bridge_id: String,
        can_ban: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.ensure_members(cx);
        let muted = cx.theme().typography.colors.muted;
        let key = members_key(&self.space_id, &self.members_query);
        let state = query_client::state(&key, cx);
        let members: Vec<_> = query_client::data::<BridgeMembers>(&key, cx)
            .map(|members| members.members().cloned().collect())
            .unwrap_or_default();
        let searching = !self.members_query.is_empty();
        let list: AnyElement = if state.is_loading() {
            list_skeleton(
                "bridge-members",
                mutualzz_i18n::t("chat:loading"),
                4,
                ListRowSkeletonProps {
                    leading: ListRowSkeletonLeading::Avatar,
                    ..ListRowSkeletonProps::default()
                },
                cx,
            )
            .into_any_element()
        } else if members.is_empty() {
            div()
                .typography(TypographyLevel::BodyXs)
                .text_color(muted)
                .child(if searching {
                    t("settings:minecraftBridge.membersNoResults")
                } else {
                    t("settings:minecraftBridge.membersEmpty")
                })
                .into_any_element()
        } else {
            div()
                .id("bridge-members-list")
                .flex()
                .flex_col()
                .max_h(px(MEMBERS_LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(&self.members_scroll)
                .on_scroll(cx.listener(|settings, _event: &ScrollEvent, _window, cx| {
                    settings.check_members_end(cx)
                }))
                .children(members.iter().map(|member| {
                    let status = if member.online {
                        t("settings:minecraftBridge.membersOnline")
                    } else {
                        t("settings:minecraftBridge.membersOffline")
                    };
                    let minecraft = member
                        .minecraft_name
                        .as_ref()
                        .map(|name| format!(" · {name}"))
                        .unwrap_or_default();
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(theme_spacing(1.0))
                        .py(theme_spacing(0.75))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodySm)
                                        .child(member.display_name()),
                                )
                                .child(
                                    div()
                                        .typography(TypographyLevel::BodyXs)
                                        .text_color(muted)
                                        .child(format!("{status}{minecraft}")),
                                ),
                        )
                        .when_some(
                            member
                                .minecraft_uuid
                                .clone()
                                .zip(member.minecraft_name.clone())
                                .filter(|_player| can_ban),
                            |row, (uuid, name)| {
                                let ban_bridge_id = bridge_id.clone();
                                row.child(
                                    small_button(
                                        format!("bridge-member-ban-{}", member.user_id),
                                        t("settings:minecraftBridge.ban"),
                                        soft_props(Color::Danger),
                                    )
                                    .on_click(cx.listener(
                                        move |settings, _event, _window, cx| {
                                            settings.open_moderation(
                                                ban_bridge_id.clone(),
                                                PlayerModerationAction::Ban,
                                                uuid.clone(),
                                                name.clone(),
                                                cx,
                                            )
                                        },
                                    )),
                                )
                            },
                        )
                }))
                .into_any_element()
        };
        bridge_section(
            t("settings:minecraftBridge.membersTitle"),
            Some(t("settings:minecraftBridge.membersHint")),
            vec![
                Input::new(
                    "bridge-member-search",
                    &self.members_search,
                    InputProps {
                        full_width: true,
                        ..InputProps::default()
                    },
                )
                .into_any_element(),
                list,
            ],
            cx,
        )
    }
}
