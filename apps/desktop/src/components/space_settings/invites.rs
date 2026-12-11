use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*};
use gpui_tokio::Tokio;
use mutualzz_client::Invite;
use mutualzz_ui::{Button, ButtonProps, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use super::SpaceSettingsModal;
use crate::components::invite_table::{
    COPIED_RESET, InviteAction, InviteHoverAction, InviteRowProps, copy_invite_url, delete_invite,
    invite_row, invite_table_header, invites_empty,
};
use crate::components::settings::settings_card::flush_settings_card;

const HEADER_BUTTON_GAP: f32 = 10.0;

impl SpaceSettingsModal {
    pub(super) fn copy_space_invite(&mut self, code: String, cx: &mut Context<Self>) {
        copy_invite_url(&code, cx);
        self.copied_invite = Some(code.clone());
        cx.notify();
        cx.spawn(async move |modal, cx| {
            cx.background_executor().timer(COPIED_RESET).await;
            let _ = modal.update(cx, |modal, cx| {
                if modal.copied_invite.as_deref() == Some(code.as_str()) {
                    modal.copied_invite = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn delete_all_invites(&mut self, cx: &mut Context<Self>) {
        let has_invites = self
            .client_state
            .read(cx)
            .space_invites
            .get(&self.space_id)
            .is_some_and(|invites| !invites.is_empty());
        if !has_invites || self.deleting_all_invites {
            return;
        }
        let space_id = self.space_id.clone();
        self.client_state.update(cx, |state, cx| {
            state.clear_space_invites(&space_id);
            cx.notify();
        });
        self.deleting_all_invites = true;
        let rest = self.rest.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.delete_all_space_invites(&space_id).await },
            );
        cx.spawn(async move |modal, cx| {
            let _ = request.await;
            let _ = modal.update(cx, |modal, cx| {
                modal.deleting_all_invites = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn invites_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let vanity_section = self.vanity_section(window, cx);
        let (invites, channel_names): (Vec<Invite>, Vec<Option<String>>) = {
            let state = self.client_state.read(cx);
            let invites = state
                .space_invites
                .get(&self.space_id)
                .cloned()
                .unwrap_or_default();
            let channel_names = invites
                .iter()
                .map(|invite| {
                    invite
                        .channel_id
                        .as_ref()
                        .and_then(|channel_id| state.channels.get(channel_id))
                        .and_then(|channel| channel.name.clone())
                })
                .collect();
            (invites, channel_names)
        };
        let count = invites.len();
        let hover_modal = cx.weak_entity();
        let copy_modal = cx.weak_entity();
        let rest = self.rest.clone();
        let delete_space_id = self.space_id.clone();
        let on_hover: InviteHoverAction = Rc::new(move |code, hovered, _window, cx| {
            let _ = hover_modal.update(cx, |modal, cx| {
                if hovered {
                    modal.hovered_invite = Some(code);
                } else if modal.hovered_invite.as_deref() == Some(code.as_str()) {
                    modal.hovered_invite = None;
                }
                cx.notify();
            });
        });
        let on_copy: InviteAction = Rc::new(move |code, _window, cx| {
            let _ = copy_modal.update(cx, |modal, cx| modal.copy_space_invite(code, cx));
        });
        let on_delete: InviteAction =
            Rc::new(move |code, _window, cx| delete_invite(&rest, &delete_space_id, code, cx));
        let rows: Vec<AnyElement> = invites
            .into_iter()
            .zip(channel_names)
            .enumerate()
            .map(|(index, (invite, channel_name))| {
                let hovered = self.hovered_invite.as_deref() == Some(invite.code.as_str());
                let copied = self.copied_invite.as_deref() == Some(invite.code.as_str());
                invite_row(
                    InviteRowProps {
                        id_prefix: "space",
                        invite,
                        channel_name,
                        last: index + 1 == count,
                        hovered,
                        copied,
                        monospace_expiry_column: true,
                        on_hover: on_hover.clone(),
                        on_copy: on_copy.clone(),
                        on_delete: on_delete.clone(),
                    },
                    &self.rest,
                    window,
                    cx,
                )
            })
            .collect();
        let space_id = self.space_id.clone();
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(4.0))
            .children(vanity_section)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .typography(TypographyLevel::TitleSm)
                            .font_weight(FontWeight::BOLD)
                            .child(t("space:invites.activeLinks")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(gpui::px(HEADER_BUTTON_GAP))
                            .child(
                                Button::new(
                                    "space-settings-delete-all-invites",
                                    t("space:actions.deleteAllInvites"),
                                    ButtonProps {
                                        color: Color::Danger.into(),
                                        variant: Variant::Soft,
                                        disabled: count == 0,
                                        ..ButtonProps::default()
                                    },
                                )
                                .on_click(cx.listener(
                                    |modal, _event, _window, cx| modal.delete_all_invites(cx),
                                )),
                            )
                            .child(
                                Button::new(
                                    "space-settings-create-invite",
                                    t("space:actions.createInviteLink"),
                                    ButtonProps::default(),
                                )
                                .on_click(
                                    move |_event, _window, cx| {
                                        crate::routes::authenticated::open_space_invite(
                                            space_id.clone(),
                                            None,
                                            cx,
                                        )
                                    },
                                ),
                            ),
                    ),
            )
            .child(
                flush_settings_card(cx)
                    .when(count > 0, |column| {
                        column.child(div().pt(theme_spacing(2.5)).child(invite_table_header(cx)))
                    })
                    .when(count == 0, |column| {
                        column.child(invites_empty(&t("space:invites.empty"), cx))
                    })
                    .child(div().flex().flex_col().justify_center().children(rows)),
            )
            .into_any_element()
    }
}
