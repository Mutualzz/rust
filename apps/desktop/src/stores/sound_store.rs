use std::cell::Cell;
use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use gpui::{App, Global};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};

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
    MuteOff,
    DeafenOn,
    DeafenOff,
    PttStart,
    PttStop,
    StreamStart,
    StreamStop,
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
            Self::MuteOn | Self::MuteOff => "mute",
            Self::DeafenOn | Self::DeafenOff => "deafen",
            Self::PttStart | Self::PttStop => "ptt",
            Self::StreamStart | Self::StreamStop => "stream",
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
            Self::MuteOff => include_bytes!("../../assets/sounds/mute_off.ogg"),
            Self::DeafenOn => include_bytes!("../../assets/sounds/deafen_on.ogg"),
            Self::DeafenOff => include_bytes!("../../assets/sounds/deafen_off.ogg"),
            Self::PttStart => include_bytes!("../../assets/sounds/ptt_start.ogg"),
            Self::PttStop => include_bytes!("../../assets/sounds/ptt_stop.ogg"),
            Self::StreamStart => include_bytes!("../../assets/sounds/stream_start.ogg"),
            Self::StreamStop => include_bytes!("../../assets/sounds/stream_stop.ogg"),
        }
    }
}

enum SoundCommand {
    Play(AppSound),
    PlayLoop(AppSound),
    StopLoop,
    StopAll,
}

pub struct SoundStore {
    commands: Sender<SoundCommand>,
    looping: Cell<Option<AppSound>>,
}

impl Global for SoundStore {}

struct AudioOutput {
    sink: Option<MixerDeviceSink>,
    players: Vec<Player>,
    loop_player: Option<Player>,
}

impl AudioOutput {
    fn ensure_sink(&mut self) -> bool {
        if self.sink.is_none() {
            match DeviceSinkBuilder::open_default_sink() {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    self.sink = Some(sink);
                }
                Err(error) => {
                    eprintln!("failed to open audio output: {error}");
                    return false;
                }
            }
        }
        true
    }

    fn play_loop(&mut self, sound: AppSound) {
        self.stop_loop();
        if !self.ensure_sink() {
            return;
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
        player.append(decoder.repeat_infinite());
        self.loop_player = Some(player);
    }

    fn stop_loop(&mut self) {
        if let Some(player) = self.loop_player.take() {
            player.stop();
        }
    }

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
        self.stop_loop();
    }
}

fn run_audio_thread(commands: Receiver<SoundCommand>) {
    let mut output = AudioOutput {
        sink: None,
        players: Vec::new(),
        loop_player: None,
    };
    while let Ok(command) = commands.recv() {
        match command {
            SoundCommand::Play(sound) => output.play(sound),
            SoundCommand::PlayLoop(sound) => output.play_loop(sound),
            SoundCommand::StopLoop => output.stop_loop(),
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
    cx.set_global(SoundStore {
        commands,
        looping: Cell::new(None),
    });
}

pub fn set_loop(sound: Option<AppSound>, cx: &App) {
    let store = cx.global::<SoundStore>();
    let wanted = sound.filter(|sound| can_play(*sound, cx));
    if store.looping.get() == wanted {
        return;
    }
    store.looping.set(wanted);
    let _ = store.commands.send(match wanted {
        Some(sound) => SoundCommand::PlayLoop(sound),
        None => SoundCommand::StopLoop,
    });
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
    let store = cx.global::<SoundStore>();
    store.looping.set(None);
    let _ = store.commands.send(SoundCommand::StopAll);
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
            AppSound::PttStop,
            AppSound::StreamStart,
            AppSound::StreamStop,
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
