use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoKind {
    Camera,
    Screen,
    ScreenAudio,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoiceVideo {
    producer_users: HashMap<String, String>,
    producer_kinds: HashMap<String, VideoKind>,
    camera_by_user: HashMap<String, String>,
    camera_orientation_by_user: HashMap<String, u16>,
    screen_by_user: HashMap<String, String>,
    screen_audio_by_user: HashMap<String, String>,
    available_screen_shares: HashMap<String, String>,
    available_screen_audio_shares: HashMap<String, String>,
    watched_screen_shares: HashSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProducerClosed {
    pub release_producer_ids: Vec<String>,
    pub own_screen_ended: bool,
}

impl VoiceVideo {
    pub fn camera_producer(&self, user_id: &str) -> Option<&str> {
        self.camera_by_user.get(user_id).map(String::as_str)
    }

    pub fn screen_producer(&self, user_id: &str) -> Option<&str> {
        self.screen_by_user.get(user_id).map(String::as_str)
    }

    pub fn camera_orientation(&self, user_id: &str) -> Option<u16> {
        self.camera_orientation_by_user.get(user_id).copied()
    }

    pub fn available_screen_share(&self, user_id: &str) -> Option<&str> {
        self.available_screen_shares
            .get(user_id)
            .map(String::as_str)
    }

    pub fn available_screen_audio_share(&self, user_id: &str) -> Option<&str> {
        self.available_screen_audio_shares
            .get(user_id)
            .map(String::as_str)
    }

    pub fn is_watching(&self, user_id: &str) -> bool {
        self.watched_screen_shares.contains(user_id)
    }

    pub fn is_remote_screen_sharing(&self, user_id: &str) -> bool {
        self.available_screen_shares.contains_key(user_id)
            || self.screen_by_user.contains_key(user_id)
    }

    pub fn video_producer_for_user(&self, user_id: &str) -> Option<&str> {
        self.screen_producer(user_id)
            .or_else(|| self.camera_producer(user_id))
    }

    pub fn on_video_consumed(&mut self, user_id: &str, producer_id: &str, kind: VideoKind) {
        self.producer_users
            .insert(producer_id.to_owned(), user_id.to_owned());
        self.producer_kinds.insert(producer_id.to_owned(), kind);
        let by_user = match kind {
            VideoKind::Screen => &mut self.screen_by_user,
            VideoKind::Camera | VideoKind::ScreenAudio => &mut self.camera_by_user,
        };
        by_user.insert(user_id.to_owned(), producer_id.to_owned());
    }

    pub fn on_screen_audio_consumed(&mut self, user_id: &str, producer_id: &str) {
        self.screen_audio_by_user
            .insert(user_id.to_owned(), producer_id.to_owned());
        self.producer_users
            .insert(producer_id.to_owned(), user_id.to_owned());
        self.producer_kinds
            .insert(producer_id.to_owned(), VideoKind::ScreenAudio);
    }

    pub fn on_screen_share_available(&mut self, user_id: &str, producer_id: &str, kind: VideoKind) {
        let available = match kind {
            VideoKind::ScreenAudio => &mut self.available_screen_audio_shares,
            VideoKind::Screen | VideoKind::Camera => &mut self.available_screen_shares,
        };
        available.insert(user_id.to_owned(), producer_id.to_owned());
        self.producer_users
            .insert(producer_id.to_owned(), user_id.to_owned());
        self.producer_kinds.insert(producer_id.to_owned(), kind);
    }

    pub fn set_camera_orientation(&mut self, user_id: &str, orientation: u16) {
        self.camera_orientation_by_user
            .insert(user_id.to_owned(), orientation);
    }

    pub fn on_producer_closed(
        &mut self,
        producer_id: &str,
        self_id: Option<&str>,
    ) -> ProducerClosed {
        let mut closed = ProducerClosed::default();
        let (Some(user_id), Some(kind)) = (
            self.producer_users.get(producer_id).cloned(),
            self.producer_kinds.get(producer_id).copied(),
        ) else {
            return closed;
        };
        match kind {
            VideoKind::Screen => {
                self.available_screen_shares.remove(&user_id);
                self.available_screen_audio_shares.remove(&user_id);
                self.watched_screen_shares.remove(&user_id);
                if self.screen_by_user.get(&user_id).map(String::as_str) == Some(producer_id) {
                    self.screen_by_user.remove(&user_id);
                }
                if let Some(audio_producer_id) = self.screen_audio_by_user.remove(&user_id) {
                    closed.release_producer_ids.push(audio_producer_id);
                }
                closed.own_screen_ended = self_id == Some(user_id.as_str());
            }
            VideoKind::ScreenAudio => {
                self.available_screen_audio_shares.remove(&user_id);
                if self.screen_audio_by_user.get(&user_id).map(String::as_str) == Some(producer_id)
                {
                    self.screen_audio_by_user.remove(&user_id);
                }
            }
            VideoKind::Camera => {
                if self.camera_by_user.get(&user_id).map(String::as_str) == Some(producer_id) {
                    self.camera_by_user.remove(&user_id);
                    self.camera_orientation_by_user.remove(&user_id);
                }
            }
        }
        self.producer_users.remove(producer_id);
        self.producer_kinds.remove(producer_id);
        closed
    }

    pub fn on_producer_released(&mut self, producer_id: &str) {
        let Some(user_id) = self.producer_users.get(producer_id) else {
            return;
        };
        for by_user in [&mut self.screen_by_user, &mut self.screen_audio_by_user] {
            if by_user.get(user_id).map(String::as_str) == Some(producer_id) {
                by_user.remove(user_id);
            }
        }
    }

    pub fn mark_watching(&mut self, user_id: &str, producer_id: &str) {
        self.watched_screen_shares.insert(user_id.to_owned());
        self.screen_by_user
            .insert(user_id.to_owned(), producer_id.to_owned());
    }

    pub fn stop_watching(&mut self, user_id: &str) -> Vec<String> {
        let mut released = Vec::new();
        if let Some(producer_id) = self.screen_by_user.remove(user_id) {
            released.push(producer_id);
        }
        if let Some(producer_id) = self.screen_audio_by_user.remove(user_id) {
            released.push(producer_id);
        }
        self.watched_screen_shares.remove(user_id);
        released
    }

    pub fn forget_user(&mut self, user_id: &str) {
        self.camera_by_user.remove(user_id);
        self.camera_orientation_by_user.remove(user_id);
        self.screen_by_user.remove(user_id);
        self.screen_audio_by_user.remove(user_id);
        self.available_screen_shares.remove(user_id);
        self.available_screen_audio_shares.remove(user_id);
        self.watched_screen_shares.remove(user_id);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_screens_wait_until_watched_and_close_with_their_audio() {
        let mut video = VoiceVideo::default();
        video.on_screen_share_available("2", "screen-1", VideoKind::Screen);
        video.on_screen_share_available("2", "audio-1", VideoKind::ScreenAudio);
        assert!(video.is_remote_screen_sharing("2"));
        assert!(!video.is_watching("2"));
        assert_eq!(video.screen_producer("2"), None);

        video.mark_watching("2", "screen-1");
        video.on_screen_audio_consumed("2", "audio-1");
        assert!(video.is_watching("2"));
        assert_eq!(video.video_producer_for_user("2"), Some("screen-1"));

        let closed = video.on_producer_closed("screen-1", Some("1"));
        assert_eq!(closed.release_producer_ids, ["audio-1"]);
        assert!(!closed.own_screen_ended);
        assert!(!video.is_remote_screen_sharing("2"));
        assert!(!video.is_watching("2"));
    }

    #[test]
    fn cameras_map_per_user_and_screen_wins_for_the_main_video() {
        let mut video = VoiceVideo::default();
        video.on_video_consumed("2", "camera-1", VideoKind::Camera);
        video.set_camera_orientation("2", 90);
        assert_eq!(video.video_producer_for_user("2"), Some("camera-1"));
        video.on_video_consumed("2", "screen-1", VideoKind::Screen);
        assert_eq!(video.video_producer_for_user("2"), Some("screen-1"));
        video.on_producer_closed("camera-1", Some("1"));
        assert_eq!(video.camera_producer("2"), None);
        assert_eq!(video.camera_orientation("2"), None);
        assert_eq!(video.stop_watching("2"), ["screen-1".to_owned()]);
    }

    #[test]
    fn releasing_a_producer_keeps_the_share_available() {
        let mut video = VoiceVideo::default();
        video.on_screen_share_available("2", "screen-1", VideoKind::Screen);
        video.on_video_consumed("2", "screen-1", VideoKind::Screen);
        video.on_producer_released("other");
        assert_eq!(video.screen_producer("2"), Some("screen-1"));
        video.on_producer_released("screen-1");
        assert_eq!(video.screen_producer("2"), None);
        assert!(video.is_remote_screen_sharing("2"));
    }

    #[test]
    fn own_screen_closing_is_reported() {
        let mut video = VoiceVideo::default();
        video.on_video_consumed("1", "screen-self", VideoKind::Screen);
        assert!(
            video
                .on_producer_closed("screen-self", Some("1"))
                .own_screen_ended
        );
    }
}
