use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*};
use gpui_tokio::Tokio;
use mutualzz_i18n::t;
use mutualzz_protocol::SpaceBan;
use mutualzz_ui::{ActiveTheme, PaperProps, PaperVariant, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

use super::{SpaceSettingsEvent, SpaceSettingsModal};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::invite_table::EMPTY_PADDING_Y;
use crate::components::paper::{self, paper};
use crate::components::user::user_avatar::user_avatar;

const AVATAR_SIZE: f32 = 36.0;
const BAN_ELEVATION: u8 = 4;
const BAN_HOVER_ELEVATION: u8 = 2;

pub fn ban_matches(ban: &SpaceBan, search: &str) -> bool {
    if search.is_empty() {
        return true;
    }
    ban.user
        .as_ref()
        .is_some_and(|user| user.username.contains(search))
        || ban
            .user
            .as_ref()
            .and_then(|user| user.global_name.as_deref())
            .is_some_and(|global_name| global_name.contains(search))
        || ban.user_id.contains(search)
}

impl SpaceSettingsModal {
    pub(super) fn ensure_bans(&mut self, cx: &mut Context<Self>) {
        if self.bans_requested
            || self
                .client_state
                .read(cx)
                .space_bans
                .contains_key(&self.space_id)
        {
            return;
        }
        self.bans_requested = true;
        let rest = self.rest.clone();
        let space_id = self.space_id.clone();
        let request = Tokio::spawn_result(cx, async move { rest.space_bans(&space_id).await });
        let space_id = self.space_id.clone();
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.bans_requested = false;
                if let Ok(bans) = result {
                    modal.client_state.update(cx, |state, cx| {
                        state.set_space_bans(&space_id, bans);
                        cx.notify();
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ban_row(&self, ban: SpaceBan, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let hovered = self.hovered_ban.as_deref() == Some(ban.user_id.as_str());
        let hover_user = ban.user_id.clone();
        let user = ban.user.clone();
        let global_name = user.as_ref().and_then(|user| user.global_name.clone());
        let username = user
            .as_ref()
            .map(|user| user.username.clone())
            .unwrap_or_default();
        paper(
            PaperProps {
                variant: PaperVariant::Elevation,
                elevation: if hovered {
                    BAN_HOVER_ELEVATION
                } else {
                    BAN_ELEVATION
                },
                ..paper::default_props()
            },
            cx,
        )
        .shadow_none()
        .id(SharedString::from(format!("space-ban-{}", ban.user_id)))
        .p(theme_spacing(2.5))
        .cursor_pointer()
        .on_hover(cx.listener(move |modal, hovered: &bool, _window, cx| {
            if *hovered {
                modal.hovered_ban = Some(hover_user.clone());
            } else if modal.hovered_ban.as_deref() == Some(hover_user.as_str()) {
                modal.hovered_ban = None;
            }
            cx.notify();
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(theme_spacing(2.5))
                .child(user_avatar(
                    user.as_ref(),
                    &self.rest,
                    AVATAR_SIZE,
                    false,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .children(global_name.map(|global_name| {
                            div().font_weight(FontWeight::MEDIUM).child(global_name)
                        }))
                        .child(div().text_color(muted).child(username)),
                ),
        )
        .on_click(cx.listener(move |_modal, _event, _window, cx| {
            cx.emit(SpaceSettingsEvent::Unban(Box::new(ban.clone())))
        }))
        .into_any_element()
    }

    pub(super) fn bans_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().typography.colors.muted;
        let search = self.ban_search.read(cx).text().to_owned();
        let bans: Vec<SpaceBan> = self
            .client_state
            .read(cx)
            .space_bans
            .get(&self.space_id)
            .map(|bans| {
                bans.iter()
                    .filter(|ban| ban_matches(ban, &search))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let empty = bans.is_empty();
        let rows: Vec<AnyElement> = bans.into_iter().map(|ban| self.ban_row(ban, cx)).collect();
        let search_field = input_with_label(
            InputWithLabelProps {
                id: "space-settings-ban-search".into(),
                label: SharedString::default(),
                description: None,
                required: false,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.ban_search,
            window,
            cx,
        );
        paper(paper::default_props(), cx)
            .mt(theme_spacing(2.5))
            .p(theme_spacing(2.0))
            .gap(theme_spacing(2.5))
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.25))
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .child(t("space:bans.title")),
                    )
                    .child(
                        div()
                            .text_color(muted)
                            .mb(theme_spacing(2.5))
                            .child(t("space:bans.description")),
                    ),
            )
            .child(search_field)
            .when(empty, |column| {
                column.child(
                    div()
                        .flex()
                        .justify_center()
                        .items_center()
                        .py(gpui::px(EMPTY_PADDING_Y))
                        .child(
                            div()
                                .text_center()
                                .text_color(muted)
                                .child(t("space:bans.empty")),
                        ),
                )
            })
            .children(rows)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ban(user_id: &str, username: &str, global_name: Option<&str>) -> SpaceBan {
        let user = serde_json::json!({
            "id": user_id,
            "username": username,
            "globalName": global_name,
        });
        serde_json::from_value(serde_json::json!({
            "spaceId": "1",
            "userId": user_id,
            "user": user,
            "bannedById": "2",
            "reason": null,
            "createdAt": "2026-11-20T00:00:00.000Z",
        }))
        .expect("ban")
    }

    #[test]
    fn search_matches_username_global_name_and_id_case_sensitively() {
        let entry = ban("12345", "azrael", Some("Azrael"));
        assert!(ban_matches(&entry, ""));
        assert!(ban_matches(&entry, "zra"));
        assert!(ban_matches(&entry, "Azr"));
        assert!(ban_matches(&entry, "234"));
        assert!(!ban_matches(&entry, "AZRAEL"));
    }
}
