use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use gpui::{App, Global};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};

use crate::stores::app_store::AppStore;

const DEFAULT_VOLUME: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppSound {
    Message,
    UserJoin,
    UserLeave,
    CallConnect,
    CallDisconnect,
    CallIncoming,
    CallOutgoing,
    CallDecline,
    MuteOn,
    DeafenOn,
    PttStart,
    StreamStart,
}

impl AppSound {
    pub const fn toggle_id(self) -> &'static str {
        match self {
            Self::Message => "message",
            Self::UserJoin => "user_join",
            Self::UserLeave => "user_leave",
            Self::CallConnect => "call_connect",
            Self::CallDisconnect => "call_disconnect",
            Self::CallIncoming => "call_incoming",
            Self::CallOutgoing => "call_outgoing",
            Self::CallDecline => "call_decline",
            Self::MuteOn => "mute",
            Self::DeafenOn => "deafen",
            Self::PttStart => "ptt",
            Self::StreamStart => "stream",
        }
    }

    pub fn preview_for(toggle_id: &str) -> Option<Self> {
        Some(match toggle_id {
            "message" => Self::Message,
            "call_incoming" => Self::CallIncoming,
            "call_outgoing" => Self::CallOutgoing,
            "call_connect" => Self::CallConnect,
            "call_disconnect" => Self::CallDisconnect,
            "call_decline" => Self::CallDecline,
            "user_join" => Self::UserJoin,
            "user_leave" => Self::UserLeave,
            "mute" => Self::MuteOn,
            "deafen" => Self::DeafenOn,
            "ptt" => Self::PttStart,
            "stream" => Self::StreamStart,
            _ => return None,
        })
    }

    const fn bytes(self) -> &'static [u8] {
        match self {
            Self::Message => include_bytes!("../../assets/sounds/message.ogg"),
            Self::UserJoin => include_bytes!("../../assets/sounds/user_join.ogg"),
            Self::UserLeave => include_bytes!("../../assets/sounds/user_leave.ogg"),
            Self::CallConnect => include_bytes!("../../assets/sounds/call_connect.ogg"),
            Self::CallDisconnect => include_bytes!("../../assets/sounds/call_disconnect.ogg"),
            Self::CallIncoming => include_bytes!("../../assets/sounds/call_incoming.ogg"),
            Self::CallOutgoing => include_bytes!("../../assets/sounds/call_outgoing.ogg"),
            Self::CallDecline => include_bytes!("../../assets/sounds/call_decline.ogg"),
            Self::MuteOn => include_bytes!("../../assets/sounds/mute_on.ogg"),
            Self::DeafenOn => include_bytes!("../../assets/sounds/deafen_on.ogg"),
            Self::PttStart => include_bytes!("../../assets/sounds/ptt_start.ogg"),
            Self::StreamStart => include_bytes!("../../assets/sounds/stream_start.ogg"),
        }
    }
}

enum SoundCommand {
    Play(AppSound),
    StopAll,
}

pub struct SoundStore {
    commands: Sender<SoundCommand>,
}

impl Global for SoundStore {}

struct AudioOutput {
    sink: Option<MixerDeviceSink>,
    players: Vec<Player>,
}

impl AudioOutput {
    fn play(&mut self, sound: AppSound) {
        self.players.retain(|player| !player.empty());
        if self.sink.is_none() {
            match DeviceSinkBuilder::open_default_sink() {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    self.sink = Some(sink);
                }
                Err(error) => {
                    eprintln!("failed to open audio output: {error}");
                    return;
                }
            }
        }
        let Some(sink) = &self.sink else {
            return;
        };
        let decoder = match Decoder::new(Cursor::new(sound.bytes())) {
            Ok(decoder) => decoder,
            Err(error) => {
                eprintln!("failed to decode sound {sound:?}: {error}");
                return;
            }
        };
        let player = Player::connect_new(sink.mixer());
        player.set_volume(DEFAULT_VOLUME);
        player.append(decoder);
        self.players.push(player);
    }

    fn stop_all(&mut self) {
        for player in self.players.drain(..) {
            player.stop();
        }
    }
}

fn run_audio_thread(commands: Receiver<SoundCommand>) {
    let mut output = AudioOutput {
        sink: None,
        players: Vec::new(),
    };
    while let Ok(command) = commands.recv() {
        match command {
            SoundCommand::Play(sound) => output.play(sound),
            SoundCommand::StopAll => output.stop_all(),
        }
    }
}

pub fn init(cx: &mut App) {
    let (commands, receiver) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("mutualzz-audio".to_owned())
        .spawn(move || run_audio_thread(receiver));
    if let Err(error) = spawned {
        eprintln!("failed to start audio thread: {error}");
    }
    cx.set_global(SoundStore { commands });
}

fn can_play(sound: AppSound, cx: &App) -> bool {
    let store = cx.global::<AppStore>();
    store.sounds_enabled
        && store
            .sound_toggles
            .get(sound.toggle_id())
            .copied()
            .unwrap_or(true)
}

pub fn play(sound: AppSound, cx: &App) {
    if can_play(sound, cx) {
        let _ = cx
            .global::<SoundStore>()
            .commands
            .send(SoundCommand::Play(sound));
    }
}

pub fn preview(toggle_id: &str, cx: &App) {
    if let Some(sound) = AppSound::preview_for(toggle_id) {
        let _ = cx
            .global::<SoundStore>()
            .commands
            .send(SoundCommand::Play(sound));
    }
}

pub fn stop_all(cx: &App) {
    let _ = cx
        .global::<SoundStore>()
        .commands
        .send(SoundCommand::StopAll);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_decodes() {
        let sounds = [
            AppSound::Message,
            AppSound::UserJoin,
            AppSound::UserLeave,
            AppSound::CallConnect,
            AppSound::CallDisconnect,
            AppSound::CallIncoming,
            AppSound::CallOutgoing,
            AppSound::CallDecline,
            AppSound::MuteOn,
            AppSound::DeafenOn,
            AppSound::PttStart,
            AppSound::StreamStart,
        ];
        for sound in sounds {
            assert!(
                Decoder::new(Cursor::new(sound.bytes())).is_ok(),
                "{sound:?}"
            );
        }
    }

    #[test]
    fn previews_use_the_on_variant() {
        assert_eq!(AppSound::preview_for("mute"), Some(AppSound::MuteOn));
        assert_eq!(AppSound::MuteOn.toggle_id(), "mute");
    }
}
