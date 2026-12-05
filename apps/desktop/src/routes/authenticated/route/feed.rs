use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, Context, Window, div, prelude::*, px};
use gpui_phosphor::IconName;
use mutualzz_client::ModeKey;
use mutualzz_client::navigation::{AppRoute, FeedTab};
use mutualzz_client::posts::FeedVariant;
use mutualzz_ui_core::theme_spacing;

use super::{ChatView, MessagesAction, Section};
use crate::components::navigation::sidebar_rail::{
    RailIconItem, SIDEBAR_RAIL_WIDTH, sidebar_rail_divider, sidebar_rail_icon_item,
    sidebar_rail_logo, sidebar_rail_paper, sidebar_rail_scroll,
};
use crate::components::paper::{self, paper};
use crate::components::post::post_list::{PostList, PostSource};
use crate::components::user::user_bar::UserBar;

const USER_BAR_WIDTH: f32 = 280.0;
const CONTENT_RADIUS: f32 = 12.0;

fn feed_variant(tab: FeedTab) -> FeedVariant {
    match tab {
        FeedTab::Explore => FeedVariant::ForYou,
        FeedTab::Friends => FeedVariant::Friends,
        FeedTab::Saved => FeedVariant::Saved,
    }
}

impl ChatView {
    pub(super) fn apply_feed_route(&mut self, route: &AppRoute, cx: &mut Context<Self>) {
        self.feed_route = match route {
            AppRoute::Feed(_) | AppRoute::FeedPost(_) => Some(route.clone()),
            _ => None,
        };
        let wanted = match route {
            AppRoute::Feed(tab) => Some(PostSource::Feed(feed_variant(*tab))),
            AppRoute::FeedPost(post_id) => Some(PostSource::Detail(post_id.clone())),
            _ => None,
        };
        let current = self
            .feed_list
            .as_ref()
            .map(|(source, _list)| source.clone());
        if wanted == current {
            return;
        }
        self.feed_list = wanted.map(|source| {
            let rest = self.rest.clone();
            let client_state = self.state.clone();
            let chat = cx.weak_entity();
            let patcher: crate::components::profile::editor::profile_editor_page::MessagesPatcher =
                Rc::new(move |patch, cx| {
                    let _ = chat.update(cx, |chat, cx| {
                        chat.handle_messages_action(MessagesAction::Patch(patch), cx)
                    });
                });
            let open_chat = cx.weak_entity();
            let open_post: crate::components::post::post_card::PostAction =
                Rc::new(move |post_id, window, cx| {
                    let _ = open_chat.update(cx, |chat, cx| {
                        chat.navigate(AppRoute::FeedPost(post_id), window, cx)
                    });
                });
            let list_source = source.clone();
            let list =
                cx.new(|cx| PostList::new(list_source, rest, client_state, patcher, open_post, cx));
            (source, list)
        });
    }

    fn feed_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let tab = match &self.feed_route {
            Some(AppRoute::Feed(tab)) => Some(*tab),
            _ => None,
        };
        let chat_mode = match self.selected_section {
            Section::DirectMessages => ModeKey::Dms,
            Section::SpacesList | Section::Space(_) => ModeKey::Spaces,
        };
        let chat_label = match chat_mode {
            ModeKey::Dms => t("space:sidebar.directMessages"),
            _ => t("space:sidebar.spaces"),
        };
        let logo_chat = cx.weak_entity();
        let item = |id: &'static str,
                    label: &str,
                    icon: IconName,
                    target: FeedTab,
                    cx: &mut Context<Self>| {
            let chat = cx.weak_entity();
            sidebar_rail_icon_item(
                RailIconItem {
                    id: id.into(),
                    label: label.into(),
                    icon,
                    active: tab == Some(target),
                    unread: false,
                    on_click: Rc::new(move |window, cx| {
                        let _ = chat.update(cx, |chat, cx| {
                            chat.navigate(AppRoute::Feed(target), window, cx)
                        });
                    }),
                },
                cx,
            )
        };
        let explore = item(
            "feed-explore",
            &t("chat:feed.sidebar.explore"),
            IconName::Scribble,
            FeedTab::Explore,
            cx,
        );
        let friends = item(
            "feed-friends",
            &t("chat:feed.sidebar.friends"),
            IconName::Users,
            FeedTab::Friends,
            cx,
        );
        let saves = item(
            "feed-saves",
            &t("chat:feed.sidebar.saves"),
            IconName::BookmarkSimple,
            FeedTab::Saved,
            cx,
        );
        sidebar_rail_paper(cx)
            .child(sidebar_rail_logo(
                &chat_label,
                false,
                false,
                None,
                Rc::new(move |window, cx| {
                    let _ = logo_chat
                        .update(cx, |chat, cx| chat.navigate_to_mode(chat_mode, window, cx));
                }),
                cx,
            ))
            .child(sidebar_rail_divider(cx))
            .child(
                sidebar_rail_scroll("feed-sidebar-scroll")
                    .child(explore)
                    .child(friends)
                    .child(saves),
            )
            .into_any_element()
    }

    pub(super) fn feed_page(
        &mut self,
        user_bar: Option<UserBar>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.feed_route.as_ref()?;
        let sidebar = self.feed_sidebar(cx);
        let content = self
            .feed_list
            .as_ref()
            .map(|(_variant, list)| list.clone().into_any_element());
        Some(
            div()
                .relative()
                .flex()
                .flex_row()
                .size_full()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .w(px(SIDEBAR_RAIL_WIDTH))
                        .h_full()
                        .child(sidebar),
                )
                .child(
                    paper(paper::default_props(), cx)
                        .border_r_0()
                        .border_b_0()
                        .rounded_tl(px(CONTENT_RADIUS))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .p(theme_spacing(5.0))
                        .children(content),
                )
                .children(user_bar.map(|user_bar| {
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .w(px(USER_BAR_WIDTH))
                        .child(user_bar)
                }))
                .into_any_element(),
        )
    }
}
