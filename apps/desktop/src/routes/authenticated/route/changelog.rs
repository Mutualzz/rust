use super::*;

impl ChatView {
    pub(crate) fn check_changelog(&mut self, cx: &mut Context<Self>) {
        if self.changelog_in_flight || self.needs_onboarding(cx) {
            return;
        }
        self.changelog_in_flight = true;
        let rest = self.rest.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.unseen_changelog(env!("CARGO_PKG_VERSION")).await
        });
        cx.spawn(async move |chat, cx| {
            let result = request.await;
            let _ = chat.update(cx, |chat, cx| {
                chat.changelog_in_flight = false;
                let Ok(Some(changelog)) = result else {
                    return;
                };
                if chat.shown_changelog_ids.contains(&changelog.id) || chat.changelog.is_some() {
                    return;
                }
                chat.shown_changelog_ids.insert(changelog.id.clone());
                chat.changelog = Some(changelog);
                cx.notify();
            });
        })
        .detach();
    }

    fn ack_changelog(&mut self, cx: &mut Context<Self>) {
        let Some(changelog_id) = self
            .changelog
            .as_ref()
            .map(|changelog| changelog.id.clone())
        else {
            return;
        };
        let rest = self.rest.clone();
        let request =
            Tokio::spawn_result(cx, async move { rest.ack_changelog(&changelog_id).await });
        cx.spawn(async move |chat, cx| {
            if request.await.is_err() {
                return;
            }
            let _ = chat.update(cx, |chat, cx| {
                chat.changelog = None;
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn changelog_element(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let changelog = self.changelog.as_ref()?;
        let ack = cx.weak_entity();
        let content = crate::components::modals::whats_new_modal::whats_new_modal(
            changelog,
            &self.rest,
            Rc::new(move |_window, cx| {
                let _ = ack.update(cx, |chat, cx| chat.ack_changelog(cx));
            }),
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
