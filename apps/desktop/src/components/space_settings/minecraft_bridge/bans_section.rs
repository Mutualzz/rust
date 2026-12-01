use gpui::{AnyElement, Context, div, prelude::*};
use mutualzz_client::bridges::BridgeBans;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::rest_message;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{ActiveTheme, ButtonProps, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::minecraft::minecraft_avatar::minecraft_avatar;
use crate::stores::query_client;

use super::MinecraftBridgeSettings;
use super::bridge_header::small_button;
use super::parts::bridge_section;

const BANNED_ON_FORMAT: &str = "M/D/YYYY";
const BAN_AVATAR_SIZE: f32 = 28.0;

fn bans_key(space_id: &str) -> QueryKey {
    QueryKey::new(["space", space_id, "bridge", "bans"])
}

impl MinecraftBridgeSettings {
    fn unban_player(&mut self, minecraft_uuid: String, cx: &mut Context<Self>) {
        self.unbanning = Some(minecraft_uuid.clone());
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        self.run_mutation(
            async move { rest.unban_bridge_player(&space_id, &minecraft_uuid).await },
            |settings, result, cx| {
                settings.unbanning = None;
                match result {
                    Ok(unbanned) => {
                        let detail = settings.bridge(cx);
                        let failed: Vec<String> = unbanned
                            .results
                            .iter()
                            .filter(|result| !result.ok)
                            .map(|result| match detail.as_ref() {
                                Some(detail) => detail.server_label(&result.server_id),
                                None => result.server_id.clone(),
                            })
                            .collect();
                        if failed.is_empty() {
                            crate::components::toast::show_success(
                                t("settings:minecraftBridge.unbanDone"),
                                cx,
                            );
                        } else {
                            crate::components::toast::show_warning(
                                t_args(
                                    "settings:minecraftBridge.unbanPartial",
                                    &[("servers", &failed.join(", "))],
                                ),
                                cx,
                            );
                        }
                        query_client::invalidate(
                            &["space", &settings.space_id, "bridge", "bans"],
                            cx,
                        );
                    }
                    Err(error) => settings.error = Some(rest_message(&error)),
                }
            },
            cx,
        );
    }

    pub(super) fn bans_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let key = bans_key(&self.space_id);
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        query_client::ensure(
            &key,
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let space_id = space_id.clone();
                async move { rest.bridge_bans(&space_id).await }
            },
            cx,
        );
        let muted = cx.theme().typography.colors.muted;
        let bans = query_client::data::<BridgeBans>(&key, cx)
            .map(|bans| bans.bans.clone())
            .unwrap_or_default();
        let rows: Vec<AnyElement> = if bans.is_empty() {
            vec![
                div()
                    .typography(TypographyLevel::BodyXs)
                    .text_color(muted)
                    .child(t("settings:minecraftBridge.bansEmpty"))
                    .into_any_element(),
            ]
        } else {
            bans.iter()
                .map(|ban| {
                    let banned_on = mutualzz_client::bridges::local_time(&ban.created_at)
                        .map(|time| {
                            mutualzz_client::date_format::format_date(BANNED_ON_FORMAT, &time)
                        })
                        .unwrap_or_default();
                    let admin = ban
                        .banned_by_name()
                        .unwrap_or_else(|| t("settings:minecraftBridge.unknownAdmin"));
                    let reason = ban
                        .reason
                        .as_ref()
                        .filter(|reason| !reason.is_empty())
                        .map(|reason| format!(" · {reason}"))
                        .unwrap_or_default();
                    let caption = format!(
                        "{}{reason}",
                        t_args(
                            "settings:minecraftBridge.bannedBy",
                            &[("name", &admin), ("date", &banned_on)],
                        )
                    );
                    let uuid = ban.minecraft_uuid.clone();
                    let unbanning = self.unbanning.as_deref() == Some(ban.minecraft_uuid.as_str());
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(theme_spacing(1.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme_spacing(1.25))
                                .min_w_0()
                                .child(minecraft_avatar(
                                    Some(&ban.minecraft_uuid),
                                    BAN_AVATAR_SIZE,
                                    cx,
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodySm)
                                                .child(ban.minecraft_name.clone()),
                                        )
                                        .child(
                                            div()
                                                .typography(TypographyLevel::BodyXs)
                                                .text_color(muted)
                                                .child(caption),
                                        ),
                                ),
                        )
                        .child(
                            small_button(
                                format!("bridge-unban-{}", ban.minecraft_uuid),
                                t("settings:minecraftBridge.unban"),
                                ButtonProps {
                                    variant: Variant::Soft,
                                    disabled: unbanning,
                                    ..button::default_props()
                                },
                            )
                            .on_click(cx.listener(
                                move |settings, _event, _window, cx| {
                                    settings.unban_player(uuid.clone(), cx)
                                },
                            )),
                        )
                        .into_any_element()
                })
                .collect()
        };
        bridge_section(
            t("settings:minecraftBridge.bansTitle"),
            Some(t("settings:minecraftBridge.bansHint")),
            rows,
            cx,
        )
    }
}
