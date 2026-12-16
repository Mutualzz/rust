use std::cell::Cell;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use gpui::{App, Global};
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::stores::app_store::AppStore;

const DEFAULT_VOLUME: f32 = 0.45;
const SOUNDBOARD_POLL: Duration = Duration::from_millis(100);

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

pub struct SoundboardClip {
    pub sender_id: String,
    pub bytes: Arc<[u8]>,
    pub sound_volume: f32,
    pub volume_factor: f32,
    pub device_id: Option<String>,
}

enum SoundCommand {
    Play(AppSound),
    PlayLoop(AppSound),
    StopLoop,
    StopAll,
    PlaySoundboard(SoundboardClip),
    SetSoundboardVolume(f32),
    StopSoundboardFrom(String),
    StopSoundboard,
    PlayPreview {
        bytes: Arc<[u8]>,
        volume: f32,
        token: u64,
        clip: Option<(Duration, Duration)>,
    },
    SetPreviewVolume(f32),
    StopPreview,
}

enum SoundboardEvent {
    Started(String),
    Ended(String),
    Cleared,
    PreviewEnded(u64),
}

pub struct SoundStore {
    commands: Sender<SoundCommand>,
    looping: Cell<Option<AppSound>>,
}

#[derive(Default)]
pub struct SoundboardPlayback {
    playing_by_user: HashMap<String, u32>,
    previewing: Option<(u64, String)>,
    preview_token: u64,
}

impl Global for SoundboardPlayback {}

impl SoundboardPlayback {
    pub fn is_user_playing(&self, user_id: &str) -> bool {
        self.playing_by_user.contains_key(user_id)
    }

    fn apply(&mut self, event: SoundboardEvent) {
        match event {
            SoundboardEvent::Started(user_id) => {
                *self.playing_by_user.entry(user_id).or_default() += 1;
            }
            SoundboardEvent::Ended(user_id) => {
                if let Some(count) = self.playing_by_user.get_mut(&user_id) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        self.playing_by_user.remove(&user_id);
                    }
                }
            }
            SoundboardEvent::Cleared => self.playing_by_user.clear(),
            SoundboardEvent::PreviewEnded(token) => {
                if self
                    .previewing
                    .as_ref()
                    .is_some_and(|(current, _)| *current == token)
                {
                    self.previewing = None;
                }
            }
        }
    }

    pub fn previewing(&self) -> Option<&str> {
        self.previewing
            .as_ref()
            .map(|(_, sound_id)| sound_id.as_str())
    }
}

struct SoundboardPlayer {
    sender_id: String,
    sound_volume: f32,
    player: Player,
}

impl Global for SoundStore {}

struct AudioOutput {
    sink: Option<MixerDeviceSink>,
    players: Vec<Player>,
    loop_player: Option<Player>,
    soundboard_sink: Option<(Option<String>, MixerDeviceSink)>,
    soundboard_players: Vec<SoundboardPlayer>,
    preview_player: Option<(u64, Player)>,
    soundboard_events: UnboundedSender<SoundboardEvent>,
}

fn output_device(device_id: Option<&str>) -> Option<rodio::Device> {
    let host = rodio::cpal::default_host();
    if let Some(device_id) = device_id {
        let found = host.output_devices().ok().and_then(|mut devices| {
            devices.find(|device| {
                device
                    .id()
                    .is_ok_and(|candidate| candidate.id() == device_id)
            })
        });
        if found.is_some() {
            return found;
        }
    }
    host.default_output_device()
}

fn open_device_sink(device_id: Option<&str>) -> Option<MixerDeviceSink> {
    let device = output_device(device_id)?;
    let opened = DeviceSinkBuilder::from_device(device).and_then(|builder| builder.open_stream());
    match opened {
        Ok(mut sink) => {
            sink.log_on_drop(false);
            Some(sink)
        }
        Err(error) => {
            eprintln!("failed to open soundboard output: {error}");
            None
        }
    }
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

    fn play_soundboard(&mut self, clip: SoundboardClip) {
        let sink_matches = self
            .soundboard_sink
            .as_ref()
            .is_some_and(|(device_id, _)| *device_id == clip.device_id);
        if !sink_matches {
            self.stop_soundboard();
            self.soundboard_sink = open_device_sink(clip.device_id.as_deref())
                .map(|sink| (clip.device_id.clone(), sink));
        }
        let Some((_, sink)) = &self.soundboard_sink else {
            return;
        };
        let decoder = match Decoder::new(Cursor::new(clip.bytes)) {
            Ok(decoder) => decoder,
            Err(error) => {
                eprintln!("failed to decode soundboard sound: {error}");
                return;
            }
        };
        let player = Player::connect_new(sink.mixer());
        player.set_volume((clip.sound_volume * clip.volume_factor).min(1.0));
        player.append(decoder);
        let _ = self
            .soundboard_events
            .send(SoundboardEvent::Started(clip.sender_id.clone()));
        self.soundboard_players.push(SoundboardPlayer {
            sender_id: clip.sender_id,
            sound_volume: clip.sound_volume,
            player,
        });
    }

    fn set_soundboard_volume(&mut self, volume_factor: f32) {
        for playing in &self.soundboard_players {
            playing
                .player
                .set_volume((playing.sound_volume * volume_factor).min(1.0));
        }
    }

    fn stop_soundboard_from(&mut self, sender_id: &str) {
        self.soundboard_players.retain(|playing| {
            if playing.sender_id != sender_id {
                return true;
            }
            playing.player.stop();
            false
        });
        let _ = self.soundboard_events.send(SoundboardEvent::Cleared);
        for playing in &self.soundboard_players {
            let _ = self
                .soundboard_events
                .send(SoundboardEvent::Started(playing.sender_id.clone()));
        }
    }

    fn stop_soundboard(&mut self) {
        for playing in self.soundboard_players.drain(..) {
            playing.player.stop();
        }
        let _ = self.soundboard_events.send(SoundboardEvent::Cleared);
    }

    fn play_preview(
        &mut self,
        bytes: Arc<[u8]>,
        volume: f32,
        token: u64,
        clip: Option<(Duration, Duration)>,
    ) {
        self.stop_preview();
        if !self.ensure_sink() {
            return;
        }
        let Some(sink) = &self.sink else {
            return;
        };
        let decoder = match Decoder::new(Cursor::new(bytes)) {
            Ok(decoder) => decoder,
            Err(error) => {
                eprintln!("failed to decode sound preview: {error}");
                let _ = self
                    .soundboard_events
                    .send(SoundboardEvent::PreviewEnded(token));
                return;
            }
        };
        let player = Player::connect_new(sink.mixer());
        player.set_volume(volume.clamp(0.0, 1.0));
        match clip {
            Some((skip, take)) => player.append(decoder.skip_duration(skip).take_duration(take)),
            None => player.append(decoder),
        }
        self.preview_player = Some((token, player));
    }

    fn set_preview_volume(&mut self, volume: f32) {
        if let Some((_, player)) = &self.preview_player {
            player.set_volume(volume.clamp(0.0, 1.0));
        }
    }

    fn stop_preview(&mut self) {
        if let Some((_, player)) = self.preview_player.take() {
            player.stop();
        }
    }

    fn is_polling(&self) -> bool {
        !self.soundboard_players.is_empty() || self.preview_player.is_some()
    }

    fn release_finished_soundboard(&mut self) {
        if let Some((token, _)) = self
            .preview_player
            .as_ref()
            .filter(|(_, player)| player.empty())
        {
            let _ = self
                .soundboard_events
                .send(SoundboardEvent::PreviewEnded(*token));
            self.preview_player = None;
        }
        let events = &self.soundboard_events;
        self.soundboard_players.retain(|playing| {
            if !playing.player.empty() {
                return true;
            }
            let _ = events.send(SoundboardEvent::Ended(playing.sender_id.clone()));
            false
        });
    }
}

fn run_audio_thread(
    commands: Receiver<SoundCommand>,
    soundboard_events: UnboundedSender<SoundboardEvent>,
) {
    let mut output = AudioOutput {
        sink: None,
        players: Vec::new(),
        loop_player: None,
        soundboard_sink: None,
        soundboard_players: Vec::new(),
        preview_player: None,
        soundboard_events,
    };
    loop {
        let command = if !output.is_polling() {
            commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            commands.recv_timeout(SOUNDBOARD_POLL)
        };
        match command {
            Ok(SoundCommand::Play(sound)) => output.play(sound),
            Ok(SoundCommand::PlayLoop(sound)) => output.play_loop(sound),
            Ok(SoundCommand::StopLoop) => output.stop_loop(),
            Ok(SoundCommand::StopAll) => output.stop_all(),
            Ok(SoundCommand::PlaySoundboard(clip)) => output.play_soundboard(clip),
            Ok(SoundCommand::SetSoundboardVolume(volume_factor)) => {
                output.set_soundboard_volume(volume_factor)
            }
            Ok(SoundCommand::StopSoundboardFrom(sender_id)) => {
                output.stop_soundboard_from(&sender_id)
            }
            Ok(SoundCommand::StopSoundboard) => output.stop_soundboard(),
            Ok(SoundCommand::PlayPreview {
                bytes,
                volume,
                token,
                clip,
            }) => output.play_preview(bytes, volume, token, clip),
            Ok(SoundCommand::SetPreviewVolume(volume)) => output.set_preview_volume(volume),
            Ok(SoundCommand::StopPreview) => output.stop_preview(),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        output.release_finished_soundboard();
    }
}

pub fn init(cx: &mut App) {
    let (commands, receiver) = mpsc::channel();
    let (soundboard_sender, mut soundboard_events) = unbounded_channel();
    let spawned = thread::Builder::new()
        .name("mutualzz-audio".to_owned())
        .spawn(move || run_audio_thread(receiver, soundboard_sender));
    if let Err(error) = spawned {
        eprintln!("failed to start audio thread: {error}");
    }
    cx.set_global(SoundStore {
        commands,
        looping: Cell::new(None),
    });
    cx.set_global(SoundboardPlayback::default());
    cx.spawn(async move |cx| {
        while let Some(event) = soundboard_events.recv().await {
            cx.update(|cx| {
                cx.global_mut::<SoundboardPlayback>().apply(event);
                cx.refresh_windows();
            });
        }
    })
    .detach();
}

fn send(command: SoundCommand, cx: &App) {
    let _ = cx.global::<SoundStore>().commands.send(command);
}

pub fn play_soundboard(clip: SoundboardClip, cx: &App) {
    send(SoundCommand::PlaySoundboard(clip), cx);
}

pub fn set_soundboard_volume(volume_factor: f32, cx: &App) {
    send(SoundCommand::SetSoundboardVolume(volume_factor), cx);
}

pub fn stop_soundboard_from(sender_id: String, cx: &App) {
    send(SoundCommand::StopSoundboardFrom(sender_id), cx);
}

pub fn stop_soundboard(cx: &App) {
    send(SoundCommand::StopSoundboard, cx);
}

pub fn play_preview(sound_id: String, bytes: Arc<[u8]>, volume: f32, cx: &mut App) {
    play_preview_clip(sound_id, bytes, volume, None, cx);
}

pub fn play_preview_clip(
    sound_id: String,
    bytes: Arc<[u8]>,
    volume: f32,
    clip: Option<(Duration, Duration)>,
    cx: &mut App,
) {
    let playback = cx.global_mut::<SoundboardPlayback>();
    playback.preview_token += 1;
    let token = playback.preview_token;
    playback.previewing = Some((token, sound_id));
    send(
        SoundCommand::PlayPreview {
            bytes,
            volume,
            token,
            clip,
        },
        cx,
    );
}

pub fn set_preview_volume(volume: f32, cx: &App) {
    send(SoundCommand::SetPreviewVolume(volume), cx);
}

pub struct DecodedSound {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub duration_ms: f32,
}

pub fn decode_sound(bytes: Arc<[u8]>, keep_samples: bool) -> Option<DecodedSound> {
    let decoder = Decoder::new(Cursor::new(bytes)).ok()?;
    let channels = decoder.channels().get();
    let sample_rate = decoder.sample_rate().get();
    if !keep_samples && let Some(duration) = decoder.total_duration() {
        return Some(DecodedSound {
            samples: Vec::new(),
            sample_rate,
            duration_ms: (duration.as_secs_f32() * 1000.0).round(),
        });
    }
    let interleaved: Vec<f32> = decoder.collect();
    let samples = mutualzz_client::sound_editing::first_channel(&interleaved, channels);
    if samples.is_empty() {
        return None;
    }
    let duration_ms = (samples.len() as f32 / sample_rate as f32 * 1000.0).round();
    Some(DecodedSound {
        samples: if keep_samples { samples } else { Vec::new() },
        sample_rate,
        duration_ms,
    })
}

pub fn stop_preview(cx: &mut App) {
    if cx.global::<SoundboardPlayback>().previewing.is_none() {
        return;
    }
    cx.global_mut::<SoundboardPlayback>().previewing = None;
    send(SoundCommand::StopPreview, cx);
}

pub fn previewing_sound(cx: &App) -> Option<&str> {
    cx.try_global::<SoundboardPlayback>()
        .and_then(SoundboardPlayback::previewing)
}

pub fn is_user_playing_sound(user_id: &str, cx: &App) -> bool {
    cx.try_global::<SoundboardPlayback>()
        .is_some_and(|playback| playback.is_user_playing(user_id))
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
    fn soundboard_playback_counts_overlapping_sounds() {
        let mut playback = SoundboardPlayback::default();
        playback.apply(SoundboardEvent::Started("2".to_owned()));
        playback.apply(SoundboardEvent::Started("2".to_owned()));
        playback.apply(SoundboardEvent::Ended("2".to_owned()));
        assert!(playback.is_user_playing("2"));
        playback.apply(SoundboardEvent::Ended("2".to_owned()));
        assert!(!playback.is_user_playing("2"));
        playback.apply(SoundboardEvent::Started("3".to_owned()));
        playback.apply(SoundboardEvent::Cleared);
        assert!(!playback.is_user_playing("3"));
    }

    #[test]
    fn previews_use_the_on_variant() {
        assert_eq!(AppSound::preview_for("mute"), Some(AppSound::MuteOn));
        assert_eq!(AppSound::MuteOn.toggle_id(), "mute");
    }
}
