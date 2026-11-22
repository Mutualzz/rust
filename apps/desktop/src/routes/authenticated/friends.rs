use gpui::{AnyElement, App, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_i18n::t;
use mutualzz_ui::{ActiveTheme, Button, ButtonColor, ButtonProps, PaperProps, StyledTypography};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::button;
use crate::components::friends::add_friend_tab::{SendFriendRequestHandler, add_friend_tab};
use crate::components::friends::all_tab::all_tab;
use crate::components::friends::online_tab::online_tab;
use crate::components::friends::pending_tab::pending_tab;
use crate::components::friends::{FriendActionHandler, FriendsData};
use crate::components::paper::{self, paper};

const TITLE_ICON_SIZE: f32 = 24.0;
const SEPARATOR_DOT_SIZE: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum FriendsTab {
    #[default]
    Online,
    All,
    Pending,
    AddFriend,
}

fn tab_button(
    label: &str,
    tab: FriendsTab,
    selected: FriendsTab,
    tab_state: gpui::Entity<FriendsTab>,
) -> gpui::AnyElement {
    let is_add_friend = tab == FriendsTab::AddFriend;
    let is_selected = tab == selected;
    Button::new(
        format!("friends-tab-{tab:?}"),
        label.to_owned(),
        ButtonProps {
            variant: match (is_add_friend, is_selected) {
                (_, true) => Variant::Soft,
                (true, false) => Variant::Solid,
                (false, false) => Variant::Plain,
            },
            color: if is_add_friend {
                ButtonColor::from(Color::Primary)
            } else {
                button::default_props().color
            },
            ..button::default_props()
        },
    )
    .on_click(move |_event, _window, cx| {
        tab_state.update(cx, |current, cx| {
            *current = tab;
            cx.notify();
        });
    })
    .into_any_element()
}

pub fn friends_page(
    data: &FriendsData,
    on_action: FriendActionHandler,
    on_send_request: SendFriendRequestHandler,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let tab_state = window.use_keyed_state("friends-tab", cx, |_window, _cx| FriendsTab::default());
    let selected = *tab_state.read(cx);
    let text_color = cx.theme().typography.colors.primary;

    let content = match selected {
        FriendsTab::Online => Some(online_tab(data, &on_action, window, cx)),
        FriendsTab::All => Some(all_tab(data, &on_action, window, cx)),
        FriendsTab::Pending if data.has_pending() => {
            Some(pending_tab(data, &on_action, window, cx))
        }
        FriendsTab::AddFriend => Some(add_friend_tab(data, on_send_request, window, cx)),
        FriendsTab::Pending => None,
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .child(
            paper(
                PaperProps {
                    elevation: crate::components::paper::embossed(4, 0),
                    ..paper::default_props()
                },
                cx,
            )
            .border_l_0()
            .border_r_0()
            .p(theme_spacing(2.5))
            .items_center()
            .gap(theme_spacing(2.5))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(
                        Icon::new(IconName::Person)
                            .weight(Weight::Fill)
                            .size(px(TITLE_ICON_SIZE))
                            .color(text_color),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodyLg)
                            .child(t("chat:friends.title")),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .size(px(SEPARATOR_DOT_SIZE))
                    .rounded_full()
                    .bg(text_color),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(2.5))
                    .child(tab_button(
                        &t("chat:friends.tabs.online"),
                        FriendsTab::Online,
                        selected,
                        tab_state.clone(),
                    ))
                    .child(tab_button(
                        &t("chat:friends.tabs.all"),
                        FriendsTab::All,
                        selected,
                        tab_state.clone(),
                    ))
                    .when(data.has_pending(), |tabs| {
                        tabs.child(tab_button(
                            &t("chat:friends.tabs.pending"),
                            FriendsTab::Pending,
                            selected,
                            tab_state.clone(),
                        ))
                    })
                    .child(tab_button(
                        &t("chat:friends.tabs.addFriend"),
                        FriendsTab::AddFriend,
                        selected,
                        tab_state.clone(),
                    )),
            ),
        )
        .child(
            paper(
                PaperProps {
                    elevation: crate::components::paper::embossed(3, 0),
                    ..paper::default_props()
                },
                cx,
            )
            .border_l_0()
            .border_r_0()
            .border_b_0()
            .p(theme_spacing(2.5))
            .flex_1()
            .min_h_0()
            .children(content),
        )
        .into_any_element()
}
