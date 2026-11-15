use std::time::Duration;

use gpui::{Context, EventEmitter, FontWeight, SharedString, Window, div, prelude::*, px};

use crate::theme::ActiveTheme;

const DISMISS_AFTER: Duration = Duration::from_secs(6);
const MAX_VISIBLE: usize = 3;

pub struct NotificationClicked {
    pub id: u64,
}

struct Notification {
    id: u64,
    title: SharedString,
    body: SharedString,
}

#[derive(Default)]
pub struct NotificationStack {
    notifications: Vec<Notification>,
    next_id: u64,
}

impl EventEmitter<NotificationClicked> for NotificationStack {}

impl NotificationStack {
    pub fn push(
        &mut self,
        title: impl Into<SharedString>,
        body: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;

        self.notifications.push(Notification {
            id,
            title: title.into(),
            body: body.into(),
        });
        if self.notifications.len() > MAX_VISIBLE {
            self.notifications.remove(0);
        }

        cx.spawn(async move |stack, cx| {
            cx.background_executor().timer(DISMISS_AFTER).await;
            let _ = stack.update(cx, |stack, cx| stack.dismiss(id, cx));
        })
        .detach();

        cx.notify();
        id
    }

    pub fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        let count_before = self.notifications.len();
        self.notifications
            .retain(|notification| notification.id != id);
        if self.notifications.len() != count_before {
            cx.notify();
        }
    }

    pub fn is_visible(&self, id: u64) -> bool {
        self.notifications
            .iter()
            .any(|notification| notification.id == id)
    }
}

impl Render for NotificationStack {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        div()
            .absolute()
            .bottom_4()
            .right_4()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(340.0))
            .children(self.notifications.iter().map(|notification| {
                let id = notification.id;
                div()
                    .id(SharedString::from(format!("notification-{id}")))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(colors.border)
                    .bg(colors.surface)
                    .shadow_lg()
                    .cursor_pointer()
                    .hover(|style| style.bg(colors.surface_raised))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(colors.text_primary)
                            .child(notification.title.clone()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.text_secondary)
                            .child(notification.body.clone()),
                    )
                    .on_click(cx.listener(move |stack, _event, _window, cx| {
                        cx.emit(NotificationClicked { id });
                        stack.dismiss(id, cx);
                    }))
            }))
    }
}
