use mutualzz_protocol::CallStatus;

use crate::state::ClientState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallTileKind {
    Participant,
    Screen,
    Ringing,
    Caller,
}

impl CallTileKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Participant => "participant",
            Self::Screen => "screen",
            Self::Ringing => "ringing",
            Self::Caller => "caller",
        }
    }

    pub fn can_focus(self) -> bool {
        matches!(self, Self::Participant | Self::Screen)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CallTile {
    pub user_id: String,
    pub kind: CallTileKind,
}

impl CallTile {
    pub fn new(user_id: &str, kind: CallTileKind) -> Self {
        Self {
            user_id: user_id.to_owned(),
            kind,
        }
    }

    pub fn key(&self) -> String {
        format!("{}-{}", self.user_id, self.kind.name())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallStage {
    focused: Option<(String, CallTile)>,
    open_channel_id: Option<String>,
    player_hidden: bool,
    pub strip_visible: bool,
    pub fullscreen: bool,
}

impl Default for CallStage {
    fn default() -> Self {
        Self {
            focused: None,
            open_channel_id: None,
            player_hidden: false,
            strip_visible: true,
            fullscreen: false,
        }
    }
}

impl CallStage {
    pub fn open_channel_id(&self) -> Option<&str> {
        self.open_channel_id.as_deref()
    }

    pub fn focus(&mut self, channel_id: &str, tile: CallTile) {
        self.focused = Some((channel_id.to_owned(), tile));
        self.player_hidden = false;
    }

    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    pub fn hide_player(&mut self) {
        self.player_hidden = true;
    }

    fn set_open_channel(&mut self, channel_id: Option<&str>) {
        if self.open_channel_id.as_deref() == channel_id {
            return;
        }
        self.open_channel_id = channel_id.map(str::to_owned);
        self.strip_visible = true;
        if channel_id.is_some()
            && self
                .focused
                .as_ref()
                .is_some_and(|(focused_channel_id, _tile)| {
                    Some(focused_channel_id.as_str()) == channel_id
                })
        {
            self.player_hidden = false;
        }
    }
}

impl ClientState {
    pub fn is_in_call(&self, channel_id: &str) -> bool {
        self.voice.current_channel_id() == Some(channel_id) && self.voice.is_active()
    }

    pub fn is_user_screen_sharing(&self, user_id: &str) -> bool {
        if self.own_user_id().as_deref() == Some(user_id) {
            self.voice.screen_share_enabled
        } else {
            self.voice.video.is_remote_screen_sharing(user_id)
        }
    }

    pub fn call_tiles(&self, channel_id: &str) -> Vec<CallTile> {
        let self_id = self.own_user_id();
        let mut user_ids: Vec<&str> = self
            .voice_states
            .by_channel(channel_id)
            .into_iter()
            .map(|state| state.user_id.as_str())
            .collect();
        if let Some(self_id) = self_id.as_deref()
            && self.is_in_call(channel_id)
            && !user_ids.contains(&self_id)
        {
            user_ids.push(self_id);
        }

        let call = self.calls.get(channel_id);
        let ringing_for_me = self_id
            .as_deref()
            .is_some_and(|self_id| self.calls.is_ringing_for_me(channel_id, self_id));
        let caller_id = call.map(|call| call.initiator_id.as_str());
        if let Some(call) = call
            && ringing_for_me
            && call.status == CallStatus::Ringing
            && !user_ids.contains(&call.initiator_id.as_str())
        {
            user_ids.push(&call.initiator_id);
        }

        let mut tiles = Vec::new();
        for user_id in &user_ids {
            let is_caller = ringing_for_me && caller_id == Some(user_id);
            tiles.push(CallTile::new(
                user_id,
                if is_caller {
                    CallTileKind::Caller
                } else {
                    CallTileKind::Participant
                },
            ));
            if self.is_user_screen_sharing(user_id) {
                tiles.push(CallTile::new(user_id, CallTileKind::Screen));
            }
        }
        for ringing_id in call.into_iter().flat_map(|call| &call.ringing) {
            if self_id.as_deref() != Some(ringing_id.as_str())
                && !user_ids.contains(&ringing_id.as_str())
            {
                tiles.push(CallTile::new(ringing_id, CallTileKind::Ringing));
            }
        }
        tiles
    }

    pub fn is_tile_showing_video(&self, tile: &CallTile) -> bool {
        let video = &self.voice.video;
        match tile.kind {
            CallTileKind::Screen => {
                video.is_watching(&tile.user_id) && video.screen_producer(&tile.user_id).is_some()
            }
            CallTileKind::Participant => video.camera_producer(&tile.user_id).is_some(),
            CallTileKind::Ringing | CallTileKind::Caller => false,
        }
    }

    pub fn has_call_video(&self, channel_id: &str) -> bool {
        let self_id = self.own_user_id();
        self.call_tiles(channel_id)
            .iter()
            .any(|tile| match tile.kind {
                CallTileKind::Screen => true,
                CallTileKind::Participant if self_id.as_deref() == Some(tile.user_id.as_str()) => {
                    self.voice.camera_live
                }
                _ => self.is_tile_showing_video(tile),
            })
    }

    pub fn focused_call_tile(&self, channel_id: &str) -> Option<&CallTile> {
        let (focused_channel_id, tile) = self.call_stage.focused.as_ref()?;
        let shown = focused_channel_id == channel_id
            && tile.kind.can_focus()
            && self.is_in_call(channel_id)
            && self.call_tiles(channel_id).contains(tile);
        shown.then_some(tile)
    }

    pub fn call_player(&self) -> Option<(&str, &CallTile)> {
        let (channel_id, _tile) = self.call_stage.focused.as_ref()?;
        if self.call_stage.player_hidden || self.call_stage.open_channel_id() == Some(channel_id) {
            return None;
        }
        let tile = self.focused_call_tile(channel_id)?;
        let is_self = self.own_user_id().as_deref() == Some(tile.user_id.as_str());
        (!is_self && self.is_tile_showing_video(tile)).then_some((channel_id.as_str(), tile))
    }

    pub fn sync_call_stage(&mut self, open_channel_id: Option<&str>) {
        self.call_stage.set_open_channel(open_channel_id);
        let focus_lost = self
            .call_stage
            .focused
            .as_ref()
            .is_some_and(|(channel_id, _tile)| self.focused_call_tile(channel_id).is_none());
        if focus_lost {
            self.call_stage.clear_focus();
        }
        if self.call_stage.fullscreen
            && !open_channel_id.is_some_and(|channel_id| self.is_in_call(channel_id))
        {
            self.call_stage.fullscreen = false;
        }
    }
}

pub const CALL_TILE_GAP: f32 = 8.0;
pub const TILE_ASPECT: f32 = 16.0 / 9.0;
pub const STRIP_TILE_WIDTH: f32 = 160.0;
pub const STRIP_TILE_HEIGHT: f32 = 90.0;
const MIN_TILE_WIDTH: f32 = 140.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CallGridLayout {
    pub columns: usize,
    pub tile_width: f32,
    pub tile_height: f32,
}

fn grid_layout(columns: usize, tile_width: f32) -> CallGridLayout {
    CallGridLayout {
        columns,
        tile_width: tile_width.floor(),
        tile_height: (tile_width / TILE_ASPECT).floor(),
    }
}

pub fn fit_call_grid(tile_count: usize, width: f32, height: f32) -> Option<CallGridLayout> {
    if tile_count == 0 || width <= 0.0 || height <= 0.0 {
        return None;
    }
    let mut best_columns = 1;
    let mut best_width = 0.0_f32;
    for columns in 1..=tile_count {
        let rows = tile_count.div_ceil(columns);
        let width_limit = (width - CALL_TILE_GAP * (columns - 1) as f32) / columns as f32;
        let height_limit = (height - CALL_TILE_GAP * (rows - 1) as f32) / rows as f32;
        let tile_width = width_limit.min(height_limit * TILE_ASPECT);
        if tile_width > best_width {
            best_columns = columns;
            best_width = tile_width;
        }
    }
    let min_width = MIN_TILE_WIDTH.min(width);
    if best_width >= min_width {
        return Some(grid_layout(best_columns, best_width));
    }
    let columns_that_fit = ((width + CALL_TILE_GAP) / (min_width + CALL_TILE_GAP)).floor() as usize;
    Some(grid_layout(
        columns_that_fit.clamp(1, tile_count),
        min_width,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallStrip {
    Side,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CallFocusLayout {
    pub strip: Option<CallStrip>,
    pub tile_width: f32,
    pub tile_height: f32,
}

fn fit_aspect(strip: Option<CallStrip>, aspect: f32, width: f32, height: f32) -> CallFocusLayout {
    let tile_width = width.min(height * aspect).max(0.0);
    CallFocusLayout {
        strip,
        tile_width: tile_width.floor(),
        tile_height: (tile_width / aspect).floor(),
    }
}

pub fn fit_call_focus(aspect: f32, width: f32, height: f32, has_strip: bool) -> CallFocusLayout {
    if !has_strip {
        return fit_aspect(None, aspect, width, height);
    }
    let side = fit_aspect(
        Some(CallStrip::Side),
        aspect,
        width - STRIP_TILE_WIDTH - CALL_TILE_GAP,
        height,
    );
    let below = fit_aspect(
        Some(CallStrip::Below),
        aspect,
        width,
        height - STRIP_TILE_HEIGHT - CALL_TILE_GAP,
    );
    if side.tile_width >= below.tile_width {
        side
    } else {
        below
    }
}

pub const PLAYER_WIDTH: f32 = 320.0;
pub const PLAYER_HEIGHT: f32 = 180.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallPlayerCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

impl CallPlayerCorner {
    pub fn position(self, area: (f32, f32)) -> (f32, f32) {
        let (left, top) = match self {
            Self::TopLeft => (0.0, 0.0),
            Self::TopRight => (area.0, 0.0),
            Self::BottomLeft => (0.0, area.1),
            Self::BottomRight => area,
        };
        clamp_player(left, top, area)
    }

    pub fn nearest(left: f32, top: f32, area: (f32, f32)) -> Self {
        let on_right = left + PLAYER_WIDTH / 2.0 > area.0 / 2.0;
        let on_bottom = top + PLAYER_HEIGHT / 2.0 > area.1 / 2.0;
        match (on_bottom, on_right) {
            (true, true) => Self::BottomRight,
            (true, false) => Self::BottomLeft,
            (false, true) => Self::TopRight,
            (false, false) => Self::TopLeft,
        }
    }
}

pub fn clamp_player(left: f32, top: f32, area: (f32, f32)) -> (f32, f32) {
    (
        left.min(area.0 - PLAYER_WIDTH).max(0.0),
        top.min(area.1 - PLAYER_HEIGHT).max(0.0),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::voice::{VideoKind, VoiceConnectionStatus, VoiceTarget};

    const DM: &str = "90";

    fn call_state() -> ClientState {
        let mut state = ClientState::default();
        state.current_user = serde_json::from_value(json!({ "id": "1", "username": "me" })).ok();
        for user_id in ["1", "2"] {
            state.voice_states.upsert(
                serde_json::from_value(
                    json!({ "userId": user_id, "channelId": DM, "joinedAt": 10 }),
                )
                .expect("voice state"),
            );
        }
        state.voice.target = Some(VoiceTarget {
            space_id: None,
            channel_id: DM.to_owned(),
        });
        state.voice.status = VoiceConnectionStatus::Connected;
        state
    }

    fn call(status: &str, initiator_id: &str, ringing: &[&str]) -> mutualzz_protocol::ApiCall {
        serde_json::from_value(json!({
            "id": "7",
            "channelId": DM,
            "initiatorId": initiator_id,
            "status": status,
            "ringing": ringing,
        }))
        .expect("call")
    }

    fn screen_of(user_id: &str) -> CallTile {
        CallTile::new(user_id, CallTileKind::Screen)
    }

    #[test]
    fn tiles_cover_participants_screens_and_people_still_ringing() {
        let mut state = call_state();
        state.calls.set(call("active", "1", &["3"]));
        state
            .voice
            .video
            .on_screen_share_available("2", "screen", VideoKind::Screen);
        assert_eq!(
            state.call_tiles(DM),
            [
                CallTile::new("1", CallTileKind::Participant),
                CallTile::new("2", CallTileKind::Participant),
                screen_of("2"),
                CallTile::new("3", CallTileKind::Ringing),
            ]
        );
    }

    #[test]
    fn an_incoming_call_shows_its_caller() {
        let mut state = call_state();
        state.voice_states.clear();
        state.voice.target = None;
        state.voice.status = VoiceConnectionStatus::Idle;
        state.calls.set(call("ringing", "2", &["1"]));
        assert_eq!(
            state.call_tiles(DM),
            [CallTile::new("2", CallTileKind::Caller)]
        );
    }

    #[test]
    fn the_player_follows_a_focused_video_to_other_pages() {
        let mut state = call_state();
        state.sync_call_stage(Some(DM));
        state
            .voice
            .video
            .on_screen_share_available("2", "screen", VideoKind::Screen);
        state.voice.video.mark_watching("2", "screen");
        state.call_stage.focus(DM, screen_of("2"));
        assert!(state.focused_call_tile(DM).is_some());
        assert!(state.focused_call_tile("other").is_none());
        assert!(state.call_player().is_none());

        state.sync_call_stage(Some("other"));
        assert_eq!(state.call_player(), Some((DM, &screen_of("2"))));
        state.call_stage.hide_player();
        assert!(state.call_player().is_none());
        state.sync_call_stage(Some(DM));
        state.sync_call_stage(None);
        assert!(state.call_player().is_some());

        state.voice.video.on_producer_closed("screen", Some("1"));
        state.sync_call_stage(None);
        state
            .voice
            .video
            .on_screen_share_available("2", "next", VideoKind::Screen);
        state.voice.video.mark_watching("2", "next");
        assert!(state.call_player().is_none());
    }

    #[test]
    fn own_tiles_never_float_and_leaving_clears_the_focus() {
        let mut state = call_state();
        state
            .voice
            .video
            .on_video_consumed("1", "camera", VideoKind::Camera);
        state
            .call_stage
            .focus(DM, CallTile::new("1", CallTileKind::Participant));
        assert!(state.focused_call_tile(DM).is_some());
        assert!(state.call_player().is_none());
        state.voice.status = VoiceConnectionStatus::Idle;
        state.sync_call_stage(None);
        state.voice.status = VoiceConnectionStatus::Connected;
        assert!(state.focused_call_tile(DM).is_none());
    }

    #[test]
    fn fullscreen_ends_when_the_call_page_closes() {
        let mut state = call_state();
        state.call_stage.fullscreen = true;
        state.sync_call_stage(Some(DM));
        assert!(state.call_stage.fullscreen);
        state.sync_call_stage(Some("other"));
        assert!(!state.call_stage.fullscreen);
    }

    #[test]
    fn grids_fit_their_area() {
        assert_eq!(fit_call_grid(0, 800.0, 600.0), None);
        let pair = fit_call_grid(2, 1250.0, 416.0).expect("grid");
        assert_eq!((pair.columns, pair.tile_width), (2, 621.0));
        let tall = fit_call_grid(2, 400.0, 900.0).expect("grid");
        assert_eq!(tall.columns, 1);
        for tile_count in 1..=30 {
            let layout = fit_call_grid(tile_count, 900.0, 500.0).expect("grid");
            let rows = tile_count.div_ceil(layout.columns) as f32;
            let width = layout.columns as f32 * (layout.tile_width + CALL_TILE_GAP) - CALL_TILE_GAP;
            assert!(width <= 900.0);
            if layout.tile_width > MIN_TILE_WIDTH {
                assert!(rows * (layout.tile_height + CALL_TILE_GAP) - CALL_TILE_GAP <= 500.0);
            }
        }
        assert_eq!(
            fit_call_grid(50, 300.0, 100.0).map(|grid| (grid.columns, grid.tile_width)),
            Some((2, MIN_TILE_WIDTH))
        );
    }

    #[test]
    fn the_strip_goes_where_the_focused_tile_stays_bigger() {
        let wide = fit_call_focus(TILE_ASPECT, 1250.0, 416.0, true);
        assert_eq!(
            (wide.strip, wide.tile_width, wide.tile_height),
            (Some(CallStrip::Side), 739.0, 416.0)
        );
        let square = fit_call_focus(TILE_ASPECT, 900.0, 900.0, true);
        assert_eq!(
            (square.strip, square.tile_width, square.tile_height),
            (Some(CallStrip::Below), 900.0, 506.0)
        );
        assert_eq!(fit_call_focus(TILE_ASPECT, 900.0, 900.0, false).strip, None);
    }

    #[test]
    fn the_player_snaps_to_the_nearest_corner() {
        let area = (1200.0, 600.0);
        for corner in [
            CallPlayerCorner::TopLeft,
            CallPlayerCorner::TopRight,
            CallPlayerCorner::BottomLeft,
            CallPlayerCorner::BottomRight,
        ] {
            let (left, top) = corner.position(area);
            assert_eq!(CallPlayerCorner::nearest(left, top, area), corner);
        }
        assert_eq!(CallPlayerCorner::BottomRight.position(area), (880.0, 420.0));
        assert_eq!(clamp_player(50.0, 50.0, (100.0, 100.0)), (0.0, 0.0));
    }
}
