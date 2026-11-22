use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, Context, Window, div, prelude::*};
use mutualzz_client::Invite;
use mutualzz_ui::{Button, ButtonProps};
use mutualzz_ui_core::theme_spacing;

use super::ChannelSettingsModal;
use crate::components::invite_table::{
    COPIED_RESET, InviteRowProps, copy_invite_url, delete_invite, invite_row, invite_table_header,
    invites_empty,
};
use crate::components::markdown::markdown_renderer::MONOSPACE_FONT;

impl ChannelSettingsModal {
    fn copy_invite(&mut self, code: String, cx: &mut Context<Self>) {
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

    pub(super) fn invites_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let invites: Vec<Invite> = self
            .client_state
            .read(cx)
            .space_invites
            .get(&self.space_id)
            .map(|invites| {
                invites
                    .iter()
                    .filter(|invite| invite.channel_id.as_deref() == Some(self.channel_id.as_str()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let count = invites.len();
        let hover_modal = cx.weak_entity();
        let copy_modal = cx.weak_entity();
        let rest = self.rest.clone();
        let delete_space_id = self.space_id.clone();
        let on_hover: crate::components::invite_table::InviteHoverAction =
            Rc::new(move |code, hovered, _window, cx| {
                let _ = hover_modal.update(cx, |modal, cx| {
                    if hovered {
                        modal.hovered_invite = Some(code);
                    } else if modal.hovered_invite.as_deref() == Some(code.as_str()) {
                        modal.hovered_invite = None;
                    }
                    cx.notify();
                });
            });
        let on_copy: crate::components::invite_table::InviteAction =
            Rc::new(move |code, _window, cx| {
                let _ = copy_modal.update(cx, |modal, cx| modal.copy_invite(code, cx));
            });
        let on_delete: crate::components::invite_table::InviteAction =
            Rc::new(move |code, _window, cx| delete_invite(&rest, &delete_space_id, code, cx));
        let rows: Vec<AnyElement> = invites
            .into_iter()
            .enumerate()
            .map(|(index, invite)| {
                let hovered = self.hovered_invite.as_deref() == Some(invite.code.as_str());
                let copied = self.copied_invite.as_deref() == Some(invite.code.as_str());
                invite_row(
                    InviteRowProps {
                        id_prefix: "channel",
                        invite,
                        channel_name: None,
                        last: index + 1 == count,
                        hovered,
                        copied,
                        monospace_expiry_column: false,
                        on_hover: on_hover.clone(),
                        on_copy: on_copy.clone(),
                        on_delete: on_delete.clone(),
                    },
                    &self.rest,
                    cx,
                )
            })
            .collect();
        let space_id = self.space_id.clone();
        div()
            .id("channel-settings-invites")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(theme_spacing(4.0))
            .mt(theme_spacing(1.0))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_family(MONOSPACE_FONT)
                            .child(t("space:invites.activeLinks")),
                    )
                    .child(
                        Button::new(
                            "channel-settings-create-invite",
                            t("space:channels.createInviteLink"),
                            ButtonProps::default(),
                        )
                        .on_click(move |_event, _window, cx| {
                            crate::routes::authenticated::open_space_invite(
                                space_id.clone(),
                                None,
                                cx,
                            )
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .when(count > 0, |column| column.child(invite_table_header(cx)))
                    .when(count == 0, |column| {
                        column.child(invites_empty(&t("space:invites.empty"), cx))
                    })
                    .child(div().flex().flex_col().justify_center().children(rows)),
            )
            .into_any_element()
    }
}
