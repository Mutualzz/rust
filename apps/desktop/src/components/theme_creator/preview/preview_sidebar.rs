use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, div, prelude::*, px};
use mutualzz_client::theme_creator::preview_data::PreviewData;
use mutualzz_ui::{PaperProps, PaperVariant};
use mutualzz_ui_core::{SurfaceRole, WallpaperSurfaceRole};

use super::super::ThemeCreatorPage;
use crate::components::channel::channel_list::ChannelList;
use crate::components::channel::channel_list_item::{ChannelListEntry, ChannelListItemHandlers};
use crate::components::paper::{self, paper};
use crate::components::space::spaces_sidebar::{SpaceRailItem, SpacesSidebar};
use crate::components::user::user_bar::UserBar;

const SIDEBAR_WIDTH: f32 = 320.0;
const PREVIEW_SPACE_ID: &str = "theme-creator-preview";

impl ThemeCreatorPage {
    pub(super) fn preview_sidebar(&self, data: &PreviewData, cx: &App) -> AnyElement {
        let state = self.client_state.read(cx);
        let rail = SpacesSidebar {
            on_dms: false,
            show_unread_dms_pill: false,
            dm_mention_count: 0,
            spaces: data
                .rail_space_ids
                .iter()
                .enumerate()
                .filter_map(|(index, space_id)| {
                    let space = state.spaces.iter().find(|space| &space.id == space_id)?;
                    Some(SpaceRailItem {
                        id: space.id.clone(),
                        name: space.name.clone(),
                        icon_url: self.rest.space_icon_url(space),
                        selected: index == 0,
                        unread: false,
                    })
                })
                .collect(),
            on_select_dms: Rc::new(|_window, _cx| {}),
            on_select_space: Rc::new(|_space_id, _window, _cx| {}),
            explore_active: false,
            on_select_explore: Rc::new(|_window, _cx| {}),
            sortable: None,
            on_sort_key: None,
        };
        let active_channel_id = data
            .channel_rows
            .iter()
            .find(|row| row.active)
            .map(|row| row.id.clone());
        let channel_list = ChannelList {
            space_id: data
                .space_id
                .clone()
                .unwrap_or_else(|| PREVIEW_SPACE_ID.to_owned()),
            space_name: SharedString::from(data.space_name.clone()),
            banner_url: None,
            banner_color: None,
            space_flags: 0,
            menu_open: false,
            can_invite: false,
            can_manage: false,
            active_channel_id,
            entries: data
                .channel_rows
                .iter()
                .map(|row| ChannelListEntry {
                    id: row.id.clone(),
                    name: row.name.clone(),
                    channel_type: row.channel_type,
                    has_parent: row.nested,
                    icon_url: None,
                    rounded_icon: false,
                    is_unread: row.unread,
                    mention_count: row.mention_count,
                    notification_muted: false,
                    active: row.active,
                    is_collapsed: false,
                    can_manage: false,
                    can_open_settings: false,
                    can_invite: false,
                    can_connect: true,
                    voice_active: false,
                    voice_members: Vec::new(),
                    nsfw_locked: false,
                    threads: Vec::new(),
                })
                .collect(),
            handlers: ChannelListItemHandlers {
                on_open_channel: Rc::new(|_channel_id, _window, _cx| {}),
                on_toggle_category: Rc::new(|_category_id, _window, _cx| {}),
                on_join_voice: Rc::new(|_channel_id, _window, _cx| {}),
                on_open_voice_chat: Rc::new(|_channel_id, _window, _cx| {}),
                on_open_thread: Rc::new(|_thread_id, _window, _cx| {}),
            },
            sortable: None,
            voice: None,
            bridges: None,
        };
        let user_bar = state.current_user.clone().map(|account| {
            let status = data.people[0].status.clone();
            UserBar {
                account,
                status,
                summary: None,
                rest: self.rest.clone(),
                on_open_settings: Rc::new(|_window, _cx| {}),
                on_open_account: None,
                voice: crate::components::user::user_bar::UserBarVoiceControls {
                    pill: None,
                    effective_self_mute: false,
                    space_mute: false,
                    effective_self_deaf: false,
                    space_deaf: false,
                    on_toggle_mute: Rc::new(|_window, _cx| {}),
                    on_toggle_deafen: Rc::new(|_window, _cx| {}),
                },
            }
        });
        paper(
            PaperProps {
                variant: PaperVariant::Plain,
                elevation: paper::embossed(1, 0),
                surface_role: Some(SurfaceRole::Wallpaper(WallpaperSurfaceRole::Chrome)),
                ..PaperProps::default()
            },
            cx,
        )
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .h_full()
        .w(px(SIDEBAR_WIDTH))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .child(rail)
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(channel_list),
                ),
        )
        .children(user_bar)
        .into_any_element()
    }
}
