use std::rc::Rc;

use gpui::{App, Context, Entity, Window};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;

use crate::components::modals::modal_form::FormDone;

pub type PreviousAvatarRemoved = Rc<dyn Fn(String, &mut App)>;

pub struct PreviousAvatarState {
    pub(crate) selected: Option<String>,
    pub(crate) focused: Option<String>,
    pub(crate) saving: bool,
    pub(crate) deleting: bool,
}

impl PreviousAvatarState {
    pub(crate) fn select(&mut self, hash: String, cx: &mut Context<Self>) {
        if self.saving || self.deleting {
            return;
        }
        self.selected = Some(hash);
        cx.notify();
    }

    pub(crate) fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.selected = None;
        cx.notify();
    }

    pub(crate) fn save(&mut self, rest: RestClient, on_saved: FormDone, cx: &mut Context<Self>) {
        let Some(hash) = self.selected.clone() else {
            return;
        };
        self.saving = true;
        cx.notify();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_me(serde_json::json!({ "avatar": hash })).await
        });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.saving = false;
                if result.is_ok() {
                    on_saved(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn delete(
        &mut self,
        hash: String,
        rest: RestClient,
        on_removed: PreviousAvatarRemoved,
        cx: &mut Context<Self>,
    ) {
        self.deleting = true;
        cx.notify();
        let request =
            Tokio::spawn_result(cx, async move { rest.delete_previous_avatar(&hash).await });
        cx.spawn(async move |state, cx| {
            let result = request.await;
            let _ = state.update(cx, |state, cx| {
                state.deleting = false;
                if let Ok(removed) = result {
                    on_removed(removed, cx);
                    state.selected = None;
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn use_previous_avatar(
    key: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<PreviousAvatarState> {
    window.use_keyed_state(key, cx, |_window, _cx| PreviousAvatarState {
        selected: None,
        focused: None,
        saving: false,
        deleting: false,
    })
}
