use mutualzz_client::channel_follows::{FollowsPatch, show_all_channels_patch};

use super::*;
use crate::components::channel::browse_channels::{
    BrowseChannelsHandlers, ChannelsRolesPage, browse_channels, browse_channels_data,
};
use crate::components::context_item::{ContextItem, context_item};
use crate::components::context_menu::ContextMenuEntry;
use crate::components::settings::settings_tabs::{
    SettingsTabItem, SettingsTabsVariant, settings_tabs_with,
};

type FollowCheckedReader = Rc<dyn Fn(&App) -> bool>;
type FollowChangeHandler = Rc<dyn Fn(bool, &mut App)>;

const BROWSE_SAVE_FAILED: &str = "space:browseChannels.saveFailed";

fn follow_checkbox_entry(
    id: &'static str,
    label: String,
    checked: FollowCheckedReader,
    on_change: FollowChangeHandler,
) -> ContextMenuEntry {
    ContextMenuEntry::Element(Rc::new(move |menu, cx| {
        let is_checked = checked(cx);
        let on_change = on_change.clone();
        context_item(
            ContextItem::new(label.clone(), move |_window, cx| on_change(!is_checked, cx))
                .end_checkbox(is_checked)
                .keep_open(),
            id,
            menu,
            cx,
        )
        .into_any_element()
    }))
}

impl ChatView {
    pub(super) fn channel_follow_entry(
        &self,
        space_id: &str,
        channel_id: &str,
        is_category: bool,
        cx: &mut Context<Self>,
    ) -> ContextMenuEntry {
        let state = self.state.clone();
        let checked_space = space_id.to_owned();
        let checked_channel = channel_id.to_owned();
        let chat = cx.weak_entity();
        let change_space = space_id.to_owned();
        let change_channel = channel_id.to_owned();
        follow_checkbox_entry(
            "context-follow-channel",
            if is_category {
                t("space:browseChannels.followCategory")
            } else {
                t("space:browseChannels.follow")
            },
            Rc::new(move |cx| {
                let state = state.read(cx);
                !state.hides_unfollowed_channels(&checked_space)
                    || state.is_channel_followed(&checked_space, &checked_channel)
            }),
            Rc::new(move |followed, cx| {
                let space_id = change_space.clone();
                let channel_id = change_channel.clone();
                let _ = chat.update(cx, |chat, cx| {
                    chat.set_channel_followed(
                        space_id,
                        channel_id,
                        followed,
                        BROWSE_SAVE_FAILED,
                        cx,
                    )
                });
            }),
        )
    }

    pub(super) fn show_all_channels_entries(
        &self,
        space_id: &str,
        cx: &mut Context<Self>,
    ) -> Vec<ContextMenuEntry> {
        let state = self.state.clone();
        let checked_space = space_id.to_owned();
        let chat = cx.weak_entity();
        let change_space = space_id.to_owned();
        let browse_chat = cx.weak_entity();
        let browse_space = space_id.to_owned();
        vec![
            follow_checkbox_entry(
                "context-show-all-channels",
                t("space:browseChannels.showAll"),
                Rc::new(move |cx| !state.read(cx).hides_unfollowed_channels(&checked_space)),
                Rc::new(move |show_all, cx| {
                    let space_id = change_space.clone();
                    let _ = chat.update(cx, |chat, cx| {
                        chat.set_show_all_channels(space_id, show_all, cx)
                    });
                }),
            ),
            ContextMenuEntry::Item(
                ContextItem::new(t("space:browseChannels.title"), move |window, cx| {
                    let route = AppRoute::SpaceBrowse(browse_space.clone());
                    let _ = browse_chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
                })
                .end_icon(IconName::ListMagnifyingGlass, Weight::Bold),
            ),
        ]
    }

    pub(crate) fn set_channel_followed(
        &mut self,
        space_id: String,
        channel_id: String,
        followed: bool,
        failure_key: &'static str,
        cx: &mut Context<Self>,
    ) {
        let patch = self
            .state
            .read(cx)
            .channel_follow_patch(&space_id, &channel_id, followed);
        self.submit_channel_follows(space_id, patch, failure_key, cx);
    }

    pub(crate) fn set_show_all_channels(
        &mut self,
        space_id: String,
        show_all: bool,
        cx: &mut Context<Self>,
    ) {
        self.submit_channel_follows(
            space_id,
            show_all_channels_patch(show_all),
            BROWSE_SAVE_FAILED,
            cx,
        );
    }

    fn submit_channel_follows(
        &mut self,
        space_id: String,
        patch: FollowsPatch,
        failure_key: &'static str,
        cx: &mut Context<Self>,
    ) {
        let previous = self.state.update(cx, |state, cx| {
            let previous = state.space_channel_follows.get(&space_id).cloned();
            state.apply_channel_follows_patch(&space_id, &patch);
            cx.notify();
            previous
        });
        let rest = self.rest.clone();
        let request_space_id = space_id.clone();
        let body = patch.to_body();
        let request = Tokio::spawn_result(cx, async move {
            rest.patch_space_channel_follows(&request_space_id, body)
                .await
        });
        let state = self.state.clone();
        cx.spawn(async move |_chat, cx| {
            let result = request.await;
            cx.update(|cx| match result {
                Ok(follows) => state.update(cx, |state, cx| {
                    state
                        .space_channel_follows
                        .insert(follows.space_id.clone(), follows);
                    cx.notify();
                }),
                Err(error) => {
                    eprintln!("failed to save channel follows for {space_id}: {error:#}");
                    state.update(cx, |state, cx| {
                        state.restore_channel_follows(&space_id, previous);
                        cx.notify();
                    });
                    crate::components::toast::show_error(t(failure_key), cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn browse_channels_page(
        &mut self,
        space_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(data) = browse_channels_data(self.state.read(cx), &self.rest, space_id) else {
            return crate::components::skeletons::page_skeletons::channel_view_skeleton(
                t("space:browseChannels.title"),
                cx,
            );
        };
        crate::stores::space_guide_queries::ensure_space_onboarding(&self.rest, space_id, cx);
        let onboarding = crate::stores::query_client::data::<
            mutualzz_client::space_onboarding::SpaceOnboarding,
        >(
            &mutualzz_client::space_onboarding::onboarding_query_key(space_id),
            cx,
        )
        .cloned()
        .filter(|onboarding| mutualzz_client::space_onboarding::is_customizable(Some(onboarding)));
        let channels_roles = onboarding.map(|onboarding| {
            let tab_chat = cx.weak_entity();
            let tabs = settings_tabs_with(
                "channels-roles-tabs",
                vec![
                    SettingsTabItem {
                        id: super::channels_roles::ChannelsRolesTab::Customize,
                        label: t("space:channelsRoles.customize").into(),
                        badge: None,
                    },
                    SettingsTabItem {
                        id: super::channels_roles::ChannelsRolesTab::Browse,
                        label: t("space:browseChannels.title").into(),
                        badge: Some(data.channel_count().to_string().into()),
                    },
                ],
                self.channels_roles_tab,
                SettingsTabsVariant::Underline,
                Rc::new(move |tab, _window, cx| {
                    let _ = tab_chat.update(cx, |chat, cx| chat.set_channels_roles_tab(tab, cx));
                }),
                cx,
            );
            let customize = (self.channels_roles_tab
                == super::channels_roles::ChannelsRolesTab::Customize)
                .then(|| self.channels_roles_customize(space_id, &onboarding, window, cx));
            ChannelsRolesPage { tabs, customize }
        });
        if channels_roles.is_none() {
            self.inline_profile = None;
        }
        let scroll = self.space_page_scroll.clone();
        let show_all_chat = cx.weak_entity();
        let follow_chat = cx.weak_entity();
        let open_chat = cx.weak_entity();
        let show_all_space = space_id.to_owned();
        let follow_space = space_id.to_owned();
        let open_space = space_id.to_owned();
        browse_channels(
            data,
            BrowseChannelsHandlers {
                on_show_all: Rc::new(move |show_all, _window, cx| {
                    let space_id = show_all_space.clone();
                    let _ = show_all_chat.update(cx, |chat, cx| {
                        chat.set_show_all_channels(space_id, show_all, cx)
                    });
                }),
                on_follow: Rc::new(move |channel_id, followed, _window, cx| {
                    let space_id = follow_space.clone();
                    let channel_id = channel_id.to_owned();
                    let _ = follow_chat.update(cx, |chat, cx| {
                        chat.set_channel_followed(
                            space_id,
                            channel_id,
                            followed,
                            BROWSE_SAVE_FAILED,
                            cx,
                        )
                    });
                }),
                on_open: Rc::new(move |channel_id, window, cx| {
                    let route = AppRoute::SpaceChannel {
                        space_id: open_space.clone(),
                        channel_id: channel_id.to_owned(),
                    };
                    let _ = open_chat.update(cx, |chat, cx| chat.navigate(route, window, cx));
                }),
            },
            channels_roles,
            &scroll,
            window,
            cx,
        )
    }
}
