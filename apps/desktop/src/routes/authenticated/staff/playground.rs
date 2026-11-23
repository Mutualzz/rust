use std::rc::Rc;

use gpui::{Context, IntoElement, Render, SharedString, WeakEntity, Window, div, prelude::*, px};
use gpui_phosphor::IconName;
use mutualzz_client::staff::StaffPage;
use mutualzz_client::{DefaultAvatarVersion, RestClient};
use mutualzz_i18n::t;
use mutualzz_ui::PaperProps;
use mutualzz_ui_core::{Breakpoint, breakpoint_for_width, theme_spacing};

use super::navigate_staff;
use crate::components::paper::{self, paper};
use crate::components::staff::playground::pages::render_playground_page;
use crate::components::staff::playground::playground_docs::PreviewThemeMode;
use crate::components::staff::playground::playground_registry::find_playground_entry;
use crate::components::staff::playground::playground_sidebar::playground_sidebar;
use crate::components::staff::staff_panel_header::{
    StaffPanelHeaderProps, staff_corner_radius, staff_panel_header,
};
use crate::routes::authenticated::ChatView;

const CONTENT_MAX_WIDTH: f32 = 960.0;
const AVATAR_URL_SIZE: u32 = 128;

fn content_padding_x(breakpoint: Breakpoint) -> f32 {
    match breakpoint {
        Breakpoint::Xs => 2.0,
        Breakpoint::Sm => 4.0,
        _ => 6.0,
    }
}

fn content_padding_y(breakpoint: Breakpoint) -> f32 {
    match breakpoint {
        Breakpoint::Xs | Breakpoint::Sm => 3.0,
        _ => 5.0,
    }
}

pub struct StaffPlayground {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    active_id: Option<&'static str>,
    preview_theme: PreviewThemeMode,
}

impl StaffPlayground {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient) -> Self {
        Self {
            chat,
            rest,
            active_id: None,
            preview_theme: PreviewThemeMode::App,
        }
    }
}

impl Render for StaffPlayground {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let entry = find_playground_entry(self.active_id);
        let back_chat = self.chat.clone();
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:pages.playground").into(),
                icon: IconName::Flask,
                back_label: t("staff:title").into(),
                on_back: Rc::new(move |window, cx| {
                    navigate_staff(&back_chat, StaffPage::Home, window, cx);
                }),
                trailing: None,
            },
            window,
            cx,
        );

        let select_page = cx.weak_entity();
        let select_theme = cx.weak_entity();
        let sidebar = playground_sidebar(
            entry.id,
            Rc::new(move |id, _window, cx| {
                let _ = select_page.update(cx, |playground, cx| {
                    playground.active_id = Some(id);
                    cx.notify();
                });
            }),
            self.preview_theme,
            Rc::new(move |mode, _window, cx| {
                let _ = select_theme.update(cx, |playground, cx| {
                    playground.preview_theme = mode;
                    cx.notify();
                });
            }),
            cx,
        );
        let avatar_url = self
            .chat
            .upgrade()
            .and_then(|chat| chat.read(cx).current_user(cx))
            .map(|user| {
                SharedString::from(self.rest.user_avatar_url(
                    &user,
                    DefaultAvatarVersion::Light,
                    AVATAR_URL_SIZE,
                    true,
                ))
            });
        let page = render_playground_page(entry, self.preview_theme, avatar_url, window, cx);
        let radius = staff_corner_radius(breakpoint);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .child(header)
            .child(
                paper(
                    PaperProps {
                        elevation: paper::embossed(2, 0),
                        ..paper::default_props()
                    },
                    cx,
                )
                .border_t_0()
                .border_l_0()
                .border_b_0()
                .rounded_tr(radius)
                .rounded_br(radius)
                .flex_row()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(sidebar)
                .child(
                    div()
                        .id("playground-content")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .overflow_y_scroll()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .w_full()
                                .max_w(px(CONTENT_MAX_WIDTH))
                                .mx_auto()
                                .px(theme_spacing(content_padding_x(breakpoint)))
                                .py(theme_spacing(content_padding_y(breakpoint)))
                                .child(page),
                        ),
                ),
            )
    }
}
