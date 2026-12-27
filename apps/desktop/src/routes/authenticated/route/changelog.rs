use super::*;

use crate::components::modals::whats_new_modal::{WhatsNewModalProps, whats_new_modal};
use crate::components::user_settings::pages::app::app_whats_new_settings::{
    WHATS_NEW_ADDRESS, set_linked_changelog,
};
use mutualzz_client::changelogs::CHANGELOG_PLATFORM;

impl ChatView {
    pub(crate) fn check_changelog(&mut self, cx: &mut Context<Self>) {
        if self.changelog_in_flight
            || self.needs_onboarding(cx)
            || self.profile_nudge_pending
            || self.profile_nudge_open
            || self.state.read(cx).show_tour
        {
            return;
        }
        self.changelog_in_flight = true;
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.unseen_changelog(CHANGELOG_PLATFORM, env!("CARGO_PKG_VERSION"))
                .await
        });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.changelog_in_flight = false;
                let Ok(Some(unseen)) = result else {
                    return;
                };
                if chat.shown_changelog_ids.contains(&unseen.changelog.id)
                    || chat.changelog.is_some()
                {
                    return;
                }
                chat.shown_changelog_ids.insert(unseen.changelog.id.clone());
                chat.changelog = Some(unseen);
                cx.notify();
            });
        })
        .detach();
    }

    fn ack_changelog(&mut self, close_first: bool, cx: &mut Context<Self>) {
        let Some(changelog_id) = self
            .changelog
            .as_ref()
            .map(|unseen| unseen.changelog.id.clone())
        else {
            return;
        };
        if close_first {
            self.changelog = None;
            cx.notify();
        }
        let rest = self.rest.clone();
        let ack_id = changelog_id.clone();
        let request = Tokio::spawn_result(cx, async move { rest.ack_changelog(&ack_id).await });
        cx.spawn(async move |chat, cx| {
            if request.await.is_err() {
                return;
            }
            let _ = chat.update(cx, |chat, cx| {
                chat.state.update(cx, |state, cx| {
                    state.mark_changelog_seen(&changelog_id);
                    cx.notify();
                });
                if chat
                    .changelog
                    .as_ref()
                    .is_some_and(|unseen| unseen.changelog.id == changelog_id)
                {
                    chat.changelog = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_whats_new(&mut self, changelog_id: Option<String>, cx: &mut Context<Self>) {
        if let Some(changelog_id) = changelog_id {
            set_linked_changelog(changelog_id, cx);
        }
        if !self.user_settings_open {
            self.user_settings_initial_address = WHATS_NEW_ADDRESS;
            self.user_settings_open = true;
        }
        cx.notify();
    }

    pub(super) fn changelog_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let unseen = self.changelog.as_ref()?;
        let ack = cx.weak_entity();
        let see_all = cx.weak_entity();
        let content = whats_new_modal(
            WhatsNewModalProps {
                changelog: &unseen.changelog,
                rest: &self.rest,
                missed_count: unseen.missed_count,
                on_ack: Rc::new(move |_window, cx| {
                    let _ = ack.update(cx, |chat, cx| chat.ack_changelog(false, cx));
                }),
                on_see_all: Some(Rc::new(move |_window, cx| {
                    let _ = see_all.update(cx, |chat, cx| {
                        chat.open_whats_new(None, cx);
                        chat.ack_changelog(true, cx);
                    });
                })),
            },
            window,
            cx,
        );
        Some(
            mutualzz_ui::Modal::new(
                SharedString::from("whats-new"),
                Rc::new(|_window, _cx| {}),
                content,
            )
            .show_close_button(false)
            .into_any_element(),
        )
    }
}
