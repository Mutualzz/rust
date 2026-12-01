use super::*;
use crate::routes::authenticated::staff::StaffPanel;

impl ChatView {
    pub(super) fn apply_staff_route(&mut self, route: &AppRoute, cx: &mut Context<Self>) {
        let AppRoute::Staff(page) = route else {
            self.staff_panel = None;
            return;
        };
        match &self.staff_panel {
            Some(panel) => panel.update(cx, |panel, cx| panel.set_page(page.clone(), cx)),
            None => {
                let chat = cx.weak_entity();
                let rest = self.rest.clone();
                let page = page.clone();
                self.staff_panel = Some(cx.new(|cx| StaffPanel::new(page, chat, rest, cx)));
            }
        }
    }
}
