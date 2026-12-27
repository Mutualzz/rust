use std::rc::Rc;

use super::*;
use crate::components::space_guide::space_guide_page::{space_guide_page, space_guide_page_data};
use crate::stores::space_guide_queries;

fn guide_skeleton(cx: &App) -> AnyElement {
    crate::components::skeletons::page_skeletons::channel_view_skeleton(
        mutualzz_i18n::t("space:guide.title"),
        cx,
    )
}

impl ChatView {
    pub(super) fn space_guide_view(
        &mut self,
        space_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = space_guide_queries::active_space_guide(&self.rest, space_id, cx);
        if !active.loading && active.guide.is_none() {
            let redirect_space_id = space_id.to_owned();
            cx.defer_in(window, move |chat, window, cx| {
                if chat.guide_space_id.as_deref() != Some(redirect_space_id.as_str()) {
                    return;
                }
                cx.update_global::<NavigationStore, _>(|store, _cx| store.replace_next_record());
                chat.navigate(AppRoute::SpaceHome(redirect_space_id), window, cx);
            });
            return guide_skeleton(cx);
        }
        let Some(guide) = active.guide else {
            return guide_skeleton(cx);
        };
        let Some(data) = space_guide_page_data(self.state.read(cx), &self.rest, space_id, guide)
        else {
            return guide_skeleton(cx);
        };
        let chat = cx.weak_entity();
        let rules_chat = cx.weak_entity();
        let rules_space_id = space_id.to_owned();
        let open_space_id = space_id.to_owned();
        let page = space_guide_page(
            data,
            &self.rest,
            Rc::new(move |channel_id, window, cx| {
                let route = AppRoute::SpaceChannel {
                    space_id: open_space_id.clone(),
                    channel_id: channel_id.to_owned(),
                };
                let _ = chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
            }),
            Rc::new(move |_window, cx| {
                let space_id = rules_space_id.clone();
                let _ = rules_chat.update(cx, |chat, cx| chat.open_guide_rules(space_id, cx));
            }),
            window,
            cx,
        );
        div()
            .size_full()
            .child(page)
            .children(self.guide_rules_modal_element(cx))
            .into_any_element()
    }

    fn open_guide_rules(&mut self, space_id: String, cx: &mut Context<Self>) {
        use crate::components::space_rules::space_rules_modal::{
            SpaceRulesClosed, SpaceRulesModal,
        };
        let rest = self.rest.clone();
        let client_state = self.state.clone();
        let modal = cx.new(|cx| SpaceRulesModal::new(rest, client_state, space_id, cx));
        let subscription = cx.subscribe(&modal, |chat, _modal, _event: &SpaceRulesClosed, cx| {
            chat.guide_rules_modal = None;
            cx.notify();
        });
        self.guide_rules_modal = Some((modal, subscription));
        cx.notify();
    }

    fn guide_rules_modal_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (modal, _subscription) = self.guide_rules_modal.as_ref()?;
        let chat = cx.weak_entity();
        Some(
            mutualzz_ui::Modal::new(
                SharedString::from("guide-rules-modal"),
                Rc::new(move |_window, cx| {
                    let _ = chat.update(cx, |chat, cx| {
                        chat.guide_rules_modal = None;
                        cx.notify();
                    });
                }),
                modal.clone(),
            )
            .show_close_button(false)
            .into_any_element(),
        )
    }

    pub(super) fn track_guide_channel_view(&self, cx: &mut Context<Self>) {
        let Section::Space(space_id) = &self.selected_section else {
            return;
        };
        let Some(channel_id) = self.visible_channel_id() else {
            return;
        };
        let space_id = space_id.clone();
        let channel_id = channel_id.to_owned();
        space_guide_queries::track_guide_channel_view(&self.rest, &space_id, &channel_id, cx);
    }
}
