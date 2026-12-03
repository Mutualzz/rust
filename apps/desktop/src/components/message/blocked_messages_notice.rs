use std::rc::Rc;

use gpui::{App, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px};
use mutualzz_i18n::{t, t_count};
use mutualzz_ui::{ActiveTheme, KeyTarget, StyledTypography};
use mutualzz_ui_core::{TypographyLevel, theme_spacing};

const FOCUS_RADIUS: f32 = 4.0;

type ToggleHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct BlockedMessagesNotice {
    id: SharedString,
    count: usize,
    is_expanded: bool,
    on_toggle: ToggleHandler,
}

impl BlockedMessagesNotice {
    pub fn new(
        id: impl Into<SharedString>,
        on_toggle: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            count: 1,
            is_expanded: false,
            on_toggle: Rc::new(on_toggle),
        }
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    pub fn expanded(mut self, is_expanded: bool) -> Self {
        self.is_expanded = is_expanded;
        self
    }
}

impl RenderOnce for BlockedMessagesNotice {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text_colors = cx.theme().typography.colors;
        let label = t(if self.is_expanded {
            "chat:blockedMessages.hide"
        } else {
            "chat:blockedMessages.show"
        });
        let key_toggle = self.on_toggle.clone();
        let on_toggle = self.on_toggle;
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(0.75))
            .typography(TypographyLevel::BodySm)
            .child(div().text_color(text_colors.secondary).child(t_count(
                "chat:blockedMessages.count",
                self.count as i64,
                &[],
            )))
            .child(
                div()
                    .id(SharedString::from(format!("{}-toggle", self.id)))
                    .role(Role::Button)
                    .aria_label(label.clone())
                    .aria_expanded(self.is_expanded)
                    .relative()
                    .cursor_pointer()
                    .text_color(text_colors.accent)
                    .hover(|link| link.underline())
                    .on_click(move |_event, window, cx| {
                        cx.stop_propagation();
                        on_toggle(window, cx);
                    })
                    .child(label)
                    .child(
                        KeyTarget::new(SharedString::from(format!("{}-key", self.id)))
                            .radius(px(FOCUS_RADIUS))
                            .on_click(move |_event, window, cx| {
                                cx.stop_propagation();
                                key_toggle(window, cx);
                            }),
                    ),
            )
    }
}
