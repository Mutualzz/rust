use mutualzz_protocol::{VoiceServerUpdatePayload, VoiceState};
use serde_json::{Value, json};

pub const VOICE_JOIN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
pub const VOICE_KEEP_ALIVE: std::time::Duration = std::time::Duration::from_secs(15);
const VOICE_CLIENT_DESKTOP: &str = "desktop";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTarget {
    pub space_id: Option<String>,
    pub channel_id: String,
}

impl VoiceTarget {
    fn matches(&self, space_id: Option<&str>, channel_id: &str) -> bool {
        self.space_id.as_deref() == space_id && self.channel_id == channel_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoiceConnectionStatus {
    #[default]
    Idle,
    Connecting,
    Connected,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoicePreferences {
    pub self_mute: bool,
    pub self_deaf: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceCredentials {
    pub endpoint: String,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeave {
    pub play_disconnect: bool,
    pub clear_own_state: bool,
    pub notify_server: bool,
    pub dm_call_channel_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct VoiceConnection {
    pub target: Option<VoiceTarget>,
    pub status: VoiceConnectionStatus,
    pub error: Option<String>,
    pub session_id: Option<String>,
    pub pending: Option<VoiceCredentials>,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub space_mute: bool,
    pub space_deaf: bool,
    pub channel_switch_in_progress: bool,
    pub input_mode: super::VoiceInputMode,
    pub push_to_talk_active: bool,
    pub speaking_threshold: Option<f32>,
    pub disconnect_banner: Option<String>,
    pub disconnected_from: Option<VoiceTarget>,
    pub gateway_ready: bool,
    pub speaking_users: std::collections::HashSet<String>,
    pub mic_test_isolation: Option<(bool, bool)>,
    pub video: super::VoiceVideo,
    pub camera_enabled: bool,
    pub camera_live: bool,
    pub screen_live: bool,
    pub screen_share_enabled: bool,
    pub screen_share_starting: bool,
    pub screen_share_audio_enabled: bool,
    pub screen_share_supports_audio: bool,
    speaking_detectors: std::collections::HashMap<String, super::SpeakingDetector>,
    generation: u64,
}

impl VoiceConnection {
    pub fn clear_screen_share(&mut self) {
        self.screen_share_enabled = false;
        self.screen_share_starting = false;
        self.screen_share_audio_enabled = false;
        self.screen_share_supports_audio = false;
    }

    pub fn is_user_speaking(&self, user_id: &str) -> bool {
        self.speaking_users.contains(user_id)
    }

    pub(crate) fn clear_speaking(&mut self) {
        self.speaking_users.clear();
        self.speaking_detectors.clear();
    }

    pub(crate) fn apply_levels(
        &mut self,
        levels: &[(String, f32)],
        self_user_id: Option<&str>,
        push_to_talk: bool,
        threshold: f32,
        now: i64,
    ) -> bool {
        let mut changed = false;
        let report_self =
            !self.effective_self_mute() && (!push_to_talk || self.push_to_talk_active);
        self.speaking_detectors.retain(|user_id, _detector| {
            levels
                .iter()
                .any(|(level_user_id, _level)| level_user_id == user_id)
        });
        let before = self.speaking_users.len();
        let detectors = &self.speaking_detectors;
        self.speaking_users
            .retain(|user_id| detectors.contains_key(user_id));
        changed |= before != self.speaking_users.len();
        for (user_id, level) in levels {
            let detector = self.speaking_detectors.entry(user_id.clone()).or_default();
            if self_user_id == Some(user_id.as_str()) && !report_self {
                if detector.reset() {
                    self.speaking_users.remove(user_id);
                    changed = true;
                }
                continue;
            }
            match detector.update(*level, threshold, now) {
                Some(true) => {
                    self.speaking_users.insert(user_id.clone());
                    changed = true;
                }
                Some(false) => {
                    self.speaking_users.remove(user_id);
                    changed = true;
                }
                None => {}
            }
        }
        changed
    }

    pub fn effective_self_mute(&self) -> bool {
        self.space_mute || self.space_deaf || self.self_deaf || self.self_mute
    }

    pub fn effective_self_deaf(&self) -> bool {
        self.space_deaf || self.self_deaf
    }

    pub fn current_channel_id(&self) -> Option<&str> {
        self.target
            .as_ref()
            .map(|target| target.channel_id.as_str())
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn next_generation(&mut self) -> u64 {
        self.push_to_talk_active = false;
        self.generation += 1;
        self.generation
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self.status,
            VoiceConnectionStatus::Connecting | VoiceConnectionStatus::Connected
        )
    }

    pub fn joining_channel_id(&self) -> Option<&str> {
        (self.status == VoiceConnectionStatus::Connecting)
            .then(|| self.current_channel_id())
            .flatten()
    }

    fn is_same_target(&self, target: &VoiceTarget) -> bool {
        self.target
            .as_ref()
            .is_some_and(|current| current.matches(target.space_id.as_deref(), &target.channel_id))
    }

    fn apply_preferences(&mut self, preferences: VoicePreferences) {
        self.self_deaf = preferences.self_deaf;
        self.self_mute = preferences.self_mute || preferences.self_deaf;
    }

    pub fn join(&mut self, target: VoiceTarget, preferences: VoicePreferences) -> Option<bool> {
        let same = self.is_same_target(&target);
        if same && self.status != VoiceConnectionStatus::Failed {
            return None;
        }
        let teardown_previous = self.target.is_some() && !same;
        if teardown_previous {
            self.channel_switch_in_progress = false;
        }
        self.pending = None;
        self.prime(target, preferences);
        Some(teardown_previous)
    }

    pub fn prime_join(&mut self, target: VoiceTarget, preferences: VoicePreferences) -> bool {
        let teardown_previous = self.target.is_some() && !self.is_same_target(&target);
        if teardown_previous {
            self.channel_switch_in_progress = false;
        }
        self.prime(target, preferences);
        teardown_previous
    }

    fn prime(&mut self, target: VoiceTarget, preferences: VoicePreferences) {
        self.target = Some(target);
        self.status = VoiceConnectionStatus::Connecting;
        self.error = None;
        self.apply_preferences(preferences);
    }

    pub fn voice_state_update(&self, refresh_rtc: bool) -> Value {
        let mut payload = json!({
            "spaceId": self.target.as_ref().and_then(|target| target.space_id.clone()),
            "channelId": self.current_channel_id(),
            "selfMute": self.space_mute || self.self_mute,
            "selfDeaf": self.space_deaf || self.self_deaf,
            "selfVideo": self.camera_live,
            "selfStream": self.screen_live,
            "client": VOICE_CLIENT_DESKTOP,
        });
        if refresh_rtc && let Some(object) = payload.as_object_mut() {
            object.insert("refreshRtc".to_owned(), Value::Bool(true));
        }
        payload
    }

    pub fn should_accept_server_update(
        &self,
        payload: &VoiceServerUpdatePayload,
        gateway_session_id: Option<&str>,
        own_state: Option<&VoiceState>,
        call_exists: impl Fn(&str) -> bool,
    ) -> bool {
        let space_id = payload.space_id.as_deref();
        if let Some(target) = &self.target {
            if target.matches(space_id, &payload.channel_id) {
                return true;
            }
            return self.session_id.as_deref() == Some(payload.session_id.as_str())
                && (self.status == VoiceConnectionStatus::Connected
                    || self.channel_switch_in_progress);
        }
        if gateway_session_id != Some(payload.session_id.as_str()) {
            return false;
        }
        if let Some(own_state) = own_state
            && let Some(own_channel_id) = own_state.channel_id.as_deref()
        {
            if space_id.is_none() && !call_exists(&payload.channel_id) {
                return false;
            }
            return own_state.space_id.as_deref() == space_id
                && own_channel_id == payload.channel_id;
        }
        space_id.is_none()
            && self.status == VoiceConnectionStatus::Connecting
            && call_exists(&payload.channel_id)
    }

    pub fn accept_server_update(
        &mut self,
        payload: &VoiceServerUpdatePayload,
    ) -> Option<VoiceCredentials> {
        if payload.voice_endpoint.trim().is_empty() {
            return None;
        }
        let credentials = VoiceCredentials {
            endpoint: payload.voice_endpoint.clone(),
            token: payload.voice_token.clone(),
        };
        self.pending = Some(credentials.clone());
        self.channel_switch_in_progress = true;
        self.target = Some(VoiceTarget {
            space_id: payload.space_id.clone(),
            channel_id: payload.channel_id.clone(),
        });
        self.session_id = Some(payload.session_id.clone());
        self.status = VoiceConnectionStatus::Connecting;
        self.error = None;
        Some(credentials)
    }

    pub fn mark_connected(&mut self) {
        self.status = VoiceConnectionStatus::Connected;
        self.channel_switch_in_progress = false;
    }

    fn reset_to(&mut self, status: VoiceConnectionStatus, error: Option<String>) {
        self.status = status;
        self.camera_enabled = false;
        self.clear_screen_share();
        self.error = error;
        self.target = None;
        self.session_id = None;
        self.pending = None;
        self.channel_switch_in_progress = false;
    }

    pub fn fail(&mut self, message: String) -> Option<VoiceTarget> {
        let failed = self.target.clone();
        self.next_generation();
        self.reset_to(VoiceConnectionStatus::Failed, Some(message));
        failed
    }

    pub fn leave(&mut self, minecraft_owns_session: bool) -> Option<VoiceLeave> {
        if self.status == VoiceConnectionStatus::Failed && self.target.is_none() {
            self.status = VoiceConnectionStatus::Idle;
            self.error = None;
            return None;
        }
        let play_disconnect = self.is_active();
        let dm_call_channel_id = self
            .target
            .as_ref()
            .filter(|target| target.space_id.is_none())
            .map(|target| target.channel_id.clone());
        self.next_generation();
        self.reset_to(VoiceConnectionStatus::Idle, None);
        Some(VoiceLeave {
            play_disconnect: play_disconnect && !minecraft_owns_session,
            clear_own_state: !minecraft_owns_session,
            notify_server: !minecraft_owns_session,
            dm_call_channel_id: dm_call_channel_id.filter(|_channel_id| !minecraft_owns_session),
        })
    }

    pub fn remote_call_ended(&mut self, channel_id: &str) -> Option<bool> {
        if self.current_channel_id() != Some(channel_id) {
            return None;
        }
        let play_disconnect = self.is_active();
        self.next_generation();
        self.reset_to(VoiceConnectionStatus::Idle, None);
        Some(play_disconnect)
    }

    pub fn yield_to_minecraft(&mut self) -> bool {
        if self.target.is_none() && !self.is_active() {
            return false;
        }
        self.next_generation();
        self.reset_to(VoiceConnectionStatus::Idle, None);
        true
    }

    pub fn sync_own_state(&mut self, state: &VoiceState, preferences: VoicePreferences) -> bool {
        let was_space_muted = self.space_mute || self.space_deaf;
        self.space_mute = state.space_mute;
        self.space_deaf = state.space_deaf;
        let in_voice = state.channel_id.is_some();
        if in_voice {
            self.self_mute = self.space_mute || state.self_mute;
            self.self_deaf = self.space_deaf || state.self_deaf;
        } else {
            self.self_mute = self.space_mute || preferences.self_mute;
            self.self_deaf = self.space_deaf || preferences.self_deaf;
            if self.self_deaf {
                self.self_mute = true;
            }
        }
        was_space_muted
            && !self.space_mute
            && !self.space_deaf
            && in_voice
            && self.status == VoiceConnectionStatus::Connected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(space_id: Option<&str>, channel_id: &str) -> VoiceTarget {
        VoiceTarget {
            space_id: space_id.map(str::to_owned),
            channel_id: channel_id.to_owned(),
        }
    }

    fn server_update(
        space_id: Option<&str>,
        channel_id: &str,
        endpoint: &str,
    ) -> VoiceServerUpdatePayload {
        serde_json::from_value(json!({
            "roomId": "room",
            "spaceId": space_id,
            "channelId": channel_id,
            "voiceEndpoint": endpoint,
            "voiceToken": "token",
            "sessionId": "session",
        }))
        .expect("server update")
    }

    fn own_state(space_id: Option<&str>, channel_id: Option<&str>) -> VoiceState {
        serde_json::from_value(json!({
            "userId": "me",
            "spaceId": space_id,
            "channelId": channel_id,
            "selfMute": false,
            "selfDeaf": false,
            "spaceMute": false,
            "spaceDeaf": false,
            "sessionId": "session",
        }))
        .expect("voice state")
    }

    #[test]
    fn joining_the_same_channel_twice_is_ignored_unless_it_failed() {
        let mut connection = VoiceConnection::default();
        let preferences = VoicePreferences {
            self_mute: false,
            self_deaf: true,
        };
        assert_eq!(
            connection.join(target(Some("space"), "voice"), preferences),
            Some(false)
        );
        assert!(connection.self_mute && connection.self_deaf);
        assert_eq!(
            connection.join(target(Some("space"), "voice"), preferences),
            None
        );
        assert_eq!(
            connection.join(target(Some("space"), "other"), preferences),
            Some(true)
        );
        connection.status = VoiceConnectionStatus::Failed;
        assert_eq!(
            connection.join(target(Some("space"), "other"), preferences),
            Some(false)
        );
    }

    #[test]
    fn state_update_payload_forces_space_mute_and_refresh() {
        let mut connection = VoiceConnection::default();
        connection.join(target(Some("space"), "voice"), VoicePreferences::default());
        connection.space_mute = true;
        assert_eq!(
            connection.voice_state_update(true),
            json!({
                "spaceId": "space",
                "channelId": "voice",
                "selfMute": true,
                "selfDeaf": false,
                "selfVideo": false,
                "selfStream": false,
                "client": "desktop",
                "refreshRtc": true,
            })
        );
        let left = VoiceConnection::default().voice_state_update(false);
        assert_eq!(left["channelId"], Value::Null);
        assert!(left.get("refreshRtc").is_none());
    }

    #[test]
    fn server_updates_are_accepted_only_for_the_current_target() {
        let mut connection = VoiceConnection::default();
        let no_calls = |_channel_id: &str| false;
        assert!(!connection.should_accept_server_update(
            &server_update(Some("space"), "voice", ""),
            Some("session"),
            None,
            no_calls
        ));
        assert!(connection.should_accept_server_update(
            &server_update(Some("space"), "voice", ""),
            Some("session"),
            Some(&own_state(Some("space"), Some("voice"))),
            no_calls
        ));
        assert!(!connection.should_accept_server_update(
            &server_update(None, "dm", ""),
            Some("session"),
            Some(&own_state(None, Some("dm"))),
            no_calls
        ));
        connection.prime_join(target(None, "dm"), VoicePreferences::default());
        assert!(connection.should_accept_server_update(
            &server_update(None, "dm", ""),
            Some("session"),
            None,
            no_calls
        ));
        assert!(!connection.should_accept_server_update(
            &server_update(None, "other", ""),
            Some("session"),
            None,
            no_calls
        ));
        connection.target = None;
        assert!(connection.should_accept_server_update(
            &server_update(None, "dm", ""),
            Some("session"),
            None,
            |_channel_id| true
        ));
    }

    #[test]
    fn moves_are_accepted_only_for_the_voice_session_while_connected_or_switching() {
        let mut connection = VoiceConnection::default();
        let accepts = |connection: &VoiceConnection, channel_id: &str| {
            connection.should_accept_server_update(
                &server_update(Some("space"), channel_id, "ws://voice"),
                Some("reconnected-gateway"),
                None,
                |_channel_id| false,
            )
        };
        connection.join(target(Some("space"), "voice"), VoicePreferences::default());
        assert!(!accepts(&connection, "moved"));
        connection.accept_server_update(&server_update(Some("space"), "voice", "ws://voice"));
        connection.mark_connected();
        assert!(accepts(&connection, "moved"));
        connection.accept_server_update(&server_update(Some("space"), "moved", "ws://voice"));
        assert!(accepts(&connection, "moved-again"));
        connection.join(
            target(Some("space"), "clicked"),
            VoicePreferences::default(),
        );
        assert!(!accepts(&connection, "moved-again"));
        assert!(accepts(&connection, "clicked"));
        connection.mark_connected();
        connection.session_id = Some("other-session".to_owned());
        assert!(!accepts(&connection, "moved"));
    }

    #[test]
    fn idle_clients_ignore_updates_for_another_gateway_session() {
        let connection = VoiceConnection::default();
        let own = own_state(Some("space"), Some("voice"));
        let accepts = |gateway_session_id: Option<&str>| {
            connection.should_accept_server_update(
                &server_update(Some("space"), "voice", "ws://voice"),
                gateway_session_id,
                Some(&own),
                |_channel_id| false,
            )
        };
        assert!(accepts(Some("session")));
        assert!(!accepts(Some("other-session")));
        assert!(!accepts(None));
    }

    #[test]
    fn server_update_without_endpoint_is_rejected() {
        let mut connection = VoiceConnection::default();
        assert!(
            connection
                .accept_server_update(&server_update(Some("space"), "voice", "  "))
                .is_none()
        );
        let credentials = connection
            .accept_server_update(&server_update(Some("space"), "voice", "ws://voice"))
            .expect("credentials");
        assert_eq!(credentials.endpoint, "ws://voice");
        assert_eq!(connection.session_id.as_deref(), Some("session"));
        assert!(connection.channel_switch_in_progress);
        connection.mark_connected();
        assert_eq!(connection.status, VoiceConnectionStatus::Connected);
        assert!(!connection.channel_switch_in_progress);
    }

    #[test]
    fn leaving_reports_dm_cleanup_and_respects_minecraft() {
        let mut connection = VoiceConnection::default();
        connection.join(target(None, "dm"), VoicePreferences::default());
        connection.mark_connected();
        assert_eq!(
            connection.leave(false),
            Some(VoiceLeave {
                play_disconnect: true,
                clear_own_state: true,
                notify_server: true,
                dm_call_channel_id: Some("dm".to_owned()),
            })
        );
        connection.join(target(Some("space"), "voice"), VoicePreferences::default());
        let minecraft = connection.leave(true).expect("leave");
        assert!(!minecraft.notify_server && !minecraft.play_disconnect);
        connection.join(target(Some("space"), "voice"), VoicePreferences::default());
        assert_eq!(
            connection.fail("boom".to_owned()),
            Some(target(Some("space"), "voice"))
        );
        assert_eq!(connection.leave(false), None);
        assert_eq!(connection.status, VoiceConnectionStatus::Idle);
    }

    #[test]
    fn own_state_sync_restarts_the_mic_after_space_unmute() {
        let mut connection = VoiceConnection::default();
        connection.join(target(Some("space"), "voice"), VoicePreferences::default());
        connection.mark_connected();
        let mut muted = own_state(Some("space"), Some("voice"));
        muted.space_mute = true;
        assert!(!connection.sync_own_state(&muted, VoicePreferences::default()));
        assert!(connection.self_mute);
        assert!(connection.sync_own_state(
            &own_state(Some("space"), Some("voice")),
            VoicePreferences::default()
        ));
        assert!(!connection.self_mute);
        connection.sync_own_state(
            &own_state(None, None),
            VoicePreferences {
                self_mute: false,
                self_deaf: true,
            },
        );
        assert!(connection.self_mute && connection.self_deaf);
    }
}
