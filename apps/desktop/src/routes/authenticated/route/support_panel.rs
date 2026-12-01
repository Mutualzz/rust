use super::*;
use crate::routes::authenticated::support::{SupportPanel, SupportRoute};

impl ChatView {
    pub(super) fn apply_support_route(&mut self, route: &AppRoute, cx: &mut Context<Self>) {
        let Some(support_route) = SupportRoute::from_app_route(route) else {
            self.support_panel = None;
            return;
        };
        match &self.support_panel {
            Some(panel) => panel.update(cx, |panel, cx| panel.set_route(support_route, cx)),
            None => {
                let chat = cx.weak_entity();
                let rest = self.rest.clone();
                self.support_panel =
                    Some(cx.new(|cx| SupportPanel::new(support_route, chat, rest, cx)));
            }
        }
    }
}
