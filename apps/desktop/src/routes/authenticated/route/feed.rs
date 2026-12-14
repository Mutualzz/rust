use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, Context, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::navigation::{AppRoute, FeedTab};
use mutualzz_client::posts::FeedVariant;
use mutualzz_ui::{Button, ButtonProps, HorizontalAlign, PaperProps};
use mutualzz_ui_core::{SurfaceRole, Variant, WallpaperSurfaceRole, theme_spacing};

use super::{CHANNEL_LIST_RADIUS, ChatView, MessagesAction, Section};
use crate::components::button;
use crate::components::paper::{self, paper};
use crate::components::post::post_list::{PostList, PostSource};
use crate::components::quick_switcher::quick_switcher_button::quick_switcher_button;
use crate::stores::app_store::ListColumn;

const SIDEBAR_PADDING: f32 = 1.75;
const SIDEBAR_SPACING: f32 = 1.25;
const CONTENT_ELEVATION_EMBOSSED: i8 = 3;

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

    pub(super) fn list_column(&self) -> ListColumn {
        if self.feed_route.is_some() || self.explore_active() {
            ListColumn::Feed
        } else if self.selected_section == Section::DirectMessages {
            ListColumn::DirectMessages
        } else {
            ListColumn::Spaces
        }
    }

    pub(super) fn feed_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let active_tab = match &self.feed_route {
            Some(AppRoute::Feed(tab)) => Some(*tab),
            _ => None,
        };
        let items = [
            (
                "feed-explore",
                t("chat:feed.sidebar.explore"),
                IconName::Scribble,
                FeedTab::Explore,
            ),
            (
                "feed-friends",
                t("chat:feed.sidebar.friends"),
                IconName::Users,
                FeedTab::Friends,
            ),
            (
                "feed-saves",
                t("chat:feed.sidebar.saves"),
                IconName::BookmarkSimple,
                FeedTab::Saved,
            ),
        ];
        let buttons: Vec<AnyElement> = items
            .into_iter()
            .map(|(id, label, icon, tab)| {
                Button::new(
                    id,
                    label,
                    ButtonProps {
                        full_width: true,
                        horizontal_align: HorizontalAlign::Left,
                        variant: if active_tab == Some(tab) {
                            Variant::Soft
                        } else {
                            Variant::Plain
                        },
                        ..button::default_props()
                    },
                )
                .start_decorator(Icon::new(icon).weight(Weight::Fill))
                .on_click(cx.listener(move |chat, _event, window, cx| {
                    chat.navigate(AppRoute::Feed(tab), window, cx);
                }))
                .into_any_element()
            })
            .collect();
        paper(
            PaperProps {
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..paper::default_props()
            },
            cx,
        )
        .relative()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .rounded_tl(px(CHANNEL_LIST_RADIUS))
        .border_b_0()
        .child(
            div()
                .flex()
                .flex_col()
                .p(theme_spacing(SIDEBAR_PADDING))
                .gap(theme_spacing(SIDEBAR_SPACING))
                .child(quick_switcher_button(
                    cx.listener(|chat, _event, window, cx| {
                        chat.toggle_quick_switcher(window, cx);
                    }),
                    cx,
                ))
                .children(buttons),
        )
        .into_any_element()
    }

    pub(super) fn feed_content(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.feed_route.as_ref()?;
        let list = self
            .feed_list
            .as_ref()
            .map(|(_source, list)| list.clone().into_any_element());
        Some(
            paper(
                PaperProps {
                    elevation: paper::embossed(CONTENT_ELEVATION_EMBOSSED, 0),
                    ..paper::default_props()
                },
                cx,
            )
            .border_l_0()
            .border_r_0()
            .border_b_0()
            .flex_1()
            .min_w_0()
            .h_full()
            .children(list)
            .into_any_element(),
        )
    }
}
