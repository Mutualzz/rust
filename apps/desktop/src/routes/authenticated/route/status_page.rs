use super::*;
use crate::components::status::status_page::StatusPage;

impl ChatView {
    pub(super) fn apply_status_route(&mut self, route: &AppRoute, cx: &mut Context<Self>) {
        if !matches!(route, AppRoute::Status) {
            self.status_page = None;
            return;
        }
        if self.status_page.is_none() {
            self.status_page = Some(cx.new(StatusPage::new));
        }
    }
}
