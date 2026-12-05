use mutualzz_i18n::t_args;
use std::time::Duration;

use gpui::App;
use mutualzz_client::ModeKey;
use mutualzz_client::SpaceRemovalNotice;
use mutualzz_client::navigation::{RouteMemory, resolve_mode_route};

use super::*;

const REMOVAL_TOAST_KEY: &str = "space-removal";
const REMOVAL_TOAST_DURATION: Duration = Duration::from_secs(5);

pub(super) fn show_space_removal(notice: SpaceRemovalNotice, cx: &mut App) {
    let message = if notice.banned {
        t_args(
            "space:moderation.youWereBanned",
            &[("name", &notice.space_name)],
        )
    } else {
        t_args(
            "space:moderation.youWereKicked",
            &[("name", &notice.space_name)],
        )
    };
    crate::components::toast::show_info_keyed(
        REMOVAL_TOAST_KEY,
        message,
        REMOVAL_TOAST_DURATION,
        true,
        cx,
    );
}

enum RemovalAction {
    PickSpace,
    ChannelGone(AppRoute),
}

impl ChatView {
    pub(super) fn guard_removed_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.route_resumed {
            return;
        }
        let action = {
            let state = self.state.read(cx);
            let channel_gone = self.message_pane.is_some()
                && self
                    .selected_channel_id
                    .as_ref()
                    .is_some_and(|channel_id| !state.channels.contains_key(channel_id));
            match &self.selected_section {
                Section::Space(space_id) => {
                    if !state.spaces.iter().any(|space| &space.id == space_id) {
                        Some(RemovalAction::PickSpace)
                    } else if channel_gone {
                        Some(RemovalAction::ChannelGone(AppRoute::SpaceHome(
                            space_id.clone(),
                        )))
                    } else {
                        None
                    }
                }
                Section::SpacesList => {
                    (!state.spaces.is_empty()).then_some(RemovalAction::PickSpace)
                }
                Section::DirectMessages => {
                    channel_gone.then_some(RemovalAction::ChannelGone(AppRoute::DirectMessagesHome))
                }
            }
        };
        match action {
            None => {}
            Some(RemovalAction::ChannelGone(route)) => {
                self.stash_open_channel(cx);
                self.selected_channel_id = None;
                self.navigate(route, window, cx);
                cx.notify();
            }
            Some(RemovalAction::PickSpace) => {
                self.stash_open_channel(cx);
                self.selected_channel_id = None;
                let most_recent_space_id = self.route_memory_space(cx);
                let memory = RouteMemory {
                    most_recent_space_id: most_recent_space_id.as_deref(),
                    most_recent_by_space: &self.most_recent_by_space,
                };
                let route = resolve_mode_route(self.state.read(cx), &memory, ModeKey::Spaces);
                self.navigate(route, window, cx);
                cx.notify();
            }
        }
    }
}
