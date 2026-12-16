pub mod call_controls;
pub mod call_focus;
pub mod call_grid;
pub mod call_join_controls;
pub mod call_screen_share;
pub mod call_stream_volume;
pub mod call_tile;
pub mod call_tile_controls;
pub mod call_tile_name;
pub mod soundboard_picker;
pub mod stage_view;

use gpui::{ClickEvent, Context, Hsla, WeakEntity, Window};
use mutualzz_client::RestClient;
use mutualzz_client::voice::{CallTile, VoiceConnectionStatus};
use mutualzz_protocol::{DisplayNameStyle, User};
use mutualzz_voice::video::VideoFeed;

use crate::routes::authenticated::{ChatView, UserMenuTarget};

#[derive(Clone)]
pub enum CallScreen {
    Starting,
    Available { joining: bool },
    Showing(VideoFeed),
}

#[derive(Clone)]
pub struct CallTileData {
    pub tile: CallTile,
    pub user: Option<User>,
    pub display_name: String,
    pub name_style: Option<DisplayNameStyle>,
    pub accent: Option<Hsla>,
    pub is_self: bool,
    pub speaking: bool,
    pub connecting: bool,
    pub muted: bool,
    pub space_muted: bool,
    pub deafened: bool,
    pub space_deafened: bool,
    pub minecraft: bool,
    pub mobile_client: bool,
    pub live: bool,
    pub has_stream_audio: bool,
    pub camera_feed: Option<VideoFeed>,
    pub camera_orientation: Option<u16>,
    pub screen: Option<CallScreen>,
    pub menu_target: Option<UserMenuTarget>,
    pub member_avatar: Option<String>,
    pub member_cosmetics: Option<mutualzz_protocol::EquippedCosmetics>,
}

#[derive(Clone)]
pub struct CallControlsData {
    pub status: VoiceConnectionStatus,
    pub joined_at: Option<i64>,
    pub muted: bool,
    pub space_muted: bool,
    pub deafened: bool,
    pub space_deafened: bool,
    pub camera_on: bool,
    pub sharing: bool,
    pub stream_supports_audio: bool,
    pub stream_audio_on: bool,
    pub soundboard: soundboard_picker::SoundboardPickerData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallJoin {
    Answer,
    JoinCall,
    JoinVoice,
}

#[derive(Clone)]
pub struct CallStageData {
    pub channel_id: String,
    pub space_id: Option<String>,
    pub tiles: Vec<CallTileData>,
    pub focused: Option<CallTile>,
    pub has_video: bool,
    pub strip_visible: bool,
    pub fullscreen: bool,
    pub controls: Option<CallControlsData>,
    pub join: Option<CallJoin>,
    pub rest: RestClient,
    pub chat: WeakEntity<ChatView>,
}

impl CallStageData {
    pub fn can_focus(&self, tile: &CallTile) -> bool {
        self.controls.is_some() && tile.kind.can_focus()
    }

    pub fn is_focused(&self, tile: &CallTile) -> bool {
        self.focused.as_ref() == Some(tile)
    }
}

pub fn chat_click(
    chat: &WeakEntity<ChatView>,
    run: impl Fn(&mut ChatView, &mut Window, &mut Context<ChatView>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static {
    let chat = chat.clone();
    move |_event, window, cx| {
        cx.stop_propagation();
        let _ = chat.update(cx, |chat, cx| run(chat, window, cx));
    }
}
