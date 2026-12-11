use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use futures_util::StreamExt;
use libwebrtc::audio_stream::native::NativeAudioStream;
use libwebrtc::audio_track::RtcAudioTrack;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::stats::RtcStats;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{Mutex, mpsc};

use crate::camera::{CALL_RESOLUTION, CameraCapture, CameraResolution};
use crate::devices::PlatformAudio;
use crate::loopback::LoopbackAudio;
use crate::mediasoup::handler::{ConnectTransport, HandlerError};
use crate::mediasoup::transport::{
    Consumer, Device, ProduceRequest, Producer, Transport, TransportOptions,
};
use crate::mediasoup::types::{
    MediaKind as RtpKind, ProducerCodecOptions, RtpCapabilities, RtpEncodingParameters,
    RtpParameters,
};
use crate::noise::{NoiseFallback, NoiseQuality};
use crate::screen::ScreenCapture;
use crate::signaling::{
    MediaKind, NewProducer, VoiceOpcode, VoicePush, VoiceRpcError, VoiceSocket,
};
use crate::video::VideoFeed;

const MIC_TRACK_LABEL: &str = "microphone";
const CAMERA_TRACK_LABEL: &str = "camera";
const SCREEN_TRACK_LABEL: &str = "screen";
const SCREEN_AUDIO_TRACK_LABEL: &str = "screen-audio";
const CAMERA_START_BITRATE: u32 = 1000;
const CAMERA_MAX_BITRATE: u32 = 9000;
const LARGE_CAMERA_LONG_SIDE: u32 = 1280;
const MEDIUM_CAMERA_LONG_SIDE: u32 = 640;
const LARGE_CAMERA_LAYERS: &[(f64, u32)] = &[(4.0, 120_000), (2.0, 300_000), (1.0, 1_000_000)];
const MEDIUM_CAMERA_LAYERS: &[(f64, u32)] = &[(2.0, 250_000), (1.0, 1_000_000)];
const TOO_MANY_VIDEOS: &str = "TOO_MANY_VIDEOS";
const TEARDOWN_CLOSE_CODE: u16 = 1000;
const LEVEL_TICK: Duration = Duration::from_millis(75);
const LEVEL_SAMPLE_RATE: i32 = 48_000;
const LEVEL_CHANNELS: i32 = 1;
const SAMPLE_SCALE: f32 = 32768.0;
const DEFAULT_USER_VOLUME: u32 = 100;
const MAX_USER_GAIN: f64 = 2.0;
const DEFAULT_VOICE_VOLUME: u32 = 100;
const MAX_VOICE_VOLUME: u32 = 200;

pub fn camera_encodings(resolution: CameraResolution) -> Vec<RtpEncodingParameters> {
    let long_side = resolution.width.max(resolution.height);
    let layers = if long_side >= LARGE_CAMERA_LONG_SIDE {
        LARGE_CAMERA_LAYERS
    } else if long_side >= MEDIUM_CAMERA_LONG_SIDE {
        MEDIUM_CAMERA_LAYERS
    } else {
        &[]
    };
    layers
        .iter()
        .map(
            |&(scale_resolution_down_by, max_bitrate)| RtpEncodingParameters {
                scale_resolution_down_by: Some(scale_resolution_down_by),
                max_bitrate: Some(max_bitrate),
                ..RtpEncodingParameters::default()
            },
        )
        .collect()
}

pub fn voice_volume_to_gain(volume: u32) -> f64 {
    f64::from(volume.min(MAX_VOICE_VOLUME)) / f64::from(DEFAULT_VOICE_VOLUME)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserAudioMix {
    pub muted: bool,
    pub volume: u32,
}

impl Default for UserAudioMix {
    fn default() -> Self {
        Self {
            muted: false,
            volume: DEFAULT_USER_VOLUME,
        }
    }
}

impl UserAudioMix {
    pub fn gain(&self) -> f64 {
        if self.muted {
            0.0
        } else {
            MAX_USER_GAIN.min(f64::from(self.volume) / f64::from(DEFAULT_USER_VOLUME))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    Socket(String),
    Rpc(VoiceRpcError),
    Media(HandlerError),
    InvalidReply(String),
    Camera(String),
    Screen(String),
    Microphone(String),
}

impl SessionError {
    pub fn is_video_limit(&self) -> bool {
        matches!(
            self,
            Self::Media(HandlerError::Rejected { code, .. }) if code == TOO_MANY_VIDEOS
        )
    }
}

impl fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socket(message)
            | Self::InvalidReply(message)
            | Self::Camera(message)
            | Self::Screen(message)
            | Self::Microphone(message) => formatter.write_str(message),
            Self::Rpc(error) => write!(formatter, "{error}"),
            Self::Media(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<VoiceRpcError> for SessionError {
    fn from(error: VoiceRpcError) -> Self {
        Self::Rpc(error)
    }
}

impl From<HandlerError> for SessionError {
    fn from(error: HandlerError) -> Self {
        Self::Media(error)
    }
}

pub type SessionResult<T> = Result<T, SessionError>;

#[derive(Debug, Clone, PartialEq)]
pub struct UserLevel {
    pub user_id: String,
    pub level: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionEvent {
    AudioConsumed {
        user_id: String,
        producer_id: String,
        kind: MediaKind,
    },
    VideoConsumed {
        user_id: String,
        producer_id: String,
        kind: MediaKind,
    },
    ProducerClosed {
        producer_id: String,
    },
    ScreenShareAvailable {
        user_id: String,
        producer_id: String,
        kind: MediaKind,
    },
    CameraOrientation {
        user_id: String,
        orientation: u16,
    },
    MicFailed,
    NoiseSuppressionFallback {
        reason: String,
    },
    SocketClosed {
        code: Option<u16>,
        reason: String,
    },
    Levels(Vec<UserLevel>),
}

fn root_mean_square(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples
        .iter()
        .map(|sample| {
            let normalized = f32::from(*sample) / SAMPLE_SCALE;
            normalized * normalized
        })
        .sum();
    (sum / samples.len() as f32).sqrt()
}

fn mic_level(stats: &[RtcStats]) -> Option<f32> {
    stats.iter().find_map(|stats| match stats {
        RtcStats::MediaSource(source) if source.source.kind == "audio" => {
            Some(source.audio.audio_level as f32)
        }
        _ => None,
    })
}

#[derive(Debug, Clone)]
pub struct VoiceSessionOptions {
    pub endpoint: String,
    pub token: String,
    pub self_user_id: String,
    pub input_device_id: Option<String>,
    pub output_device_id: Option<String>,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub space_mute: bool,
    pub push_to_talk: bool,
    pub noise_suppression: bool,
    pub noise_suppression_quality: NoiseQuality,
    pub microphone_volume: u32,
    pub speaker_volume: u32,
    pub user_audio_mixes: HashMap<String, UserAudioMix>,
    pub screen_audio_mixes: HashMap<String, UserAudioMix>,
}

impl Default for VoiceSessionOptions {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            token: String::new(),
            self_user_id: String::new(),
            input_device_id: None,
            output_device_id: None,
            self_mute: false,
            self_deaf: false,
            space_mute: false,
            push_to_talk: false,
            noise_suppression: true,
            noise_suppression_quality: NoiseQuality::Standard,
            microphone_volume: DEFAULT_VOICE_VOLUME,
            speaker_volume: DEFAULT_VOICE_VOLUME,
            user_audio_mixes: HashMap::new(),
            screen_audio_mixes: HashMap::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConsumerOptions {
    id: String,
    producer_id: String,
    kind: RtpKind,
    rtp_parameters: RtpParameters,
}

#[derive(Default)]
struct SessionState {
    consumers: HashMap<String, Consumer>,
    producer_users: HashMap<String, String>,
    consumed_kinds: HashMap<String, MediaKind>,
    level_tasks: HashMap<String, tokio::task::AbortHandle>,
    video_tasks: HashMap<String, tokio::task::AbortHandle>,
    mic: Option<Producer>,
    mic_capture: Option<crate::capture::MicCapture>,
    camera: Option<(Producer, CameraCapture)>,
    screen: Option<(Producer, ScreenCapture)>,
    screen_audio: Option<(Producer, LoopbackAudio, RtcAudioTrack)>,
    self_mute: bool,
    self_deaf: bool,
    space_mute: bool,
    push_to_talk: bool,
    push_to_talk_pressed: bool,
}

impl SessionState {
    fn should_transmit(&self) -> bool {
        let input_open = !self.push_to_talk || self.push_to_talk_pressed;
        !self.self_mute && !self.space_mute && !self.self_deaf && input_open
    }

    fn apply_mic_transmission(&self) {
        let Some(mic) = self.mic.as_ref() else {
            return;
        };
        if self.should_transmit() {
            mic.resume();
        } else {
            mic.pause();
        }
    }
}

struct SessionInner {
    factory: PeerConnectionFactory,
    audio: Option<PlatformAudio>,
    socket: VoiceSocket,
    device: Device,
    send_transport: Arc<Transport>,
    recv_transport: Arc<Transport>,
    self_user_id: String,
    input_device_id: Mutex<Option<String>>,
    closed: AtomicBool,
    produce_lock: Mutex<()>,
    consume_locks: StdMutex<HashMap<String, Arc<Mutex<()>>>>,
    state: Mutex<SessionState>,
    levels: StdMutex<HashMap<String, UserLevel>>,
    user_audio_mixes: StdMutex<HashMap<String, UserAudioMix>>,
    screen_audio_mixes: StdMutex<HashMap<String, UserAudioMix>>,
    video_feeds: StdMutex<HashMap<String, VideoFeed>>,
    speaker_volume: AtomicU32,
    output_silenced: AtomicBool,
    noise_suppression: AtomicBool,
    noise_suppression_quality: StdMutex<NoiseQuality>,
    events: mpsc::UnboundedSender<SessionEvent>,
}

#[derive(Clone)]
pub struct VoiceSession {
    inner: Arc<SessionInner>,
}

fn transport_options(reply: &Value) -> SessionResult<TransportOptions> {
    serde_json::from_value(
        reply
            .get("transportOptions")
            .cloned()
            .unwrap_or(Value::Null),
    )
    .map_err(|error| SessionError::InvalidReply(format!("transportOptions: {error}")))
}

fn connect_request(socket: VoiceSocket, transport_id: String) -> ConnectTransport {
    Box::new(move |dtls_parameters| {
        let socket = socket.clone();
        let transport_id = transport_id.clone();
        Box::pin(async move {
            socket
                .request(
                    VoiceOpcode::ConnectTransport,
                    json!({ "transportId": transport_id, "dtlsParameters": dtls_parameters }),
                )
                .await
                .map(|_reply| ())
                .map_err(|error| error.to_string())
        })
    })
}

fn produce_request(socket: VoiceSocket, transport_id: String) -> ProduceRequest {
    Box::new(move |kind, rtp_parameters, app_data| {
        let socket = socket.clone();
        let transport_id = transport_id.clone();
        Box::pin(async move {
            let reply = socket
                .request_with_retry(
                    VoiceOpcode::Produce,
                    json!({
                        "transportId": transport_id,
                        "kind": kind,
                        "rtpParameters": rtp_parameters,
                        "appData": app_data,
                    }),
                )
                .await
                .map_err(|error| match error {
                    VoiceRpcError::Server {
                        code: Some(code),
                        message,
                    } => HandlerError::Rejected { code, message },
                    error => HandlerError::Signaling(error.to_string()),
                })?;
            reply
                .get("producerId")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| HandlerError::Signaling("missing producerId".to_owned()))
        })
    })
}

impl VoiceSession {
    pub async fn connect(
        factory: PeerConnectionFactory,
        options: VoiceSessionOptions,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> SessionResult<Self> {
        let audio = PlatformAudio::acquire(&factory);
        if let Some(output_device_id) = options.output_device_id.as_deref() {
            crate::playout::set_playout_device(&factory, Some(output_device_id));
        }
        crate::playout::set_playout_enabled(&factory, !options.self_deaf);

        let (socket, pushes) = VoiceSocket::connect(&options.endpoint)
            .await
            .map_err(|error| SessionError::Socket(error.to_string()))?;
        match Self::setup(factory, audio, socket.clone(), options, events).await {
            Ok(session) => {
                tokio::spawn(session.clone().run_pushes(pushes));
                tokio::spawn(session.clone().run_levels());
                Ok(session)
            }
            Err(error) => {
                socket.close(TEARDOWN_CLOSE_CODE, "teardown");
                Err(error)
            }
        }
    }

    async fn setup(
        factory: PeerConnectionFactory,
        audio: Option<PlatformAudio>,
        socket: VoiceSocket,
        options: VoiceSessionOptions,
        events: mpsc::UnboundedSender<SessionEvent>,
    ) -> SessionResult<Self> {
        let auth = socket
            .request(VoiceOpcode::Authenticate, json!({ "token": options.token }))
            .await?;
        let rtp_capabilities = match auth.get("rtpCapabilities").filter(|value| !value.is_null()) {
            Some(capabilities) => capabilities.clone(),
            None => socket
                .request(VoiceOpcode::GetRtpCapabilities, json!({}))
                .await?
                .get("rtpCapabilities")
                .cloned()
                .unwrap_or(Value::Null),
        };
        let router_rtp_capabilities: RtpCapabilities = serde_json::from_value(rtp_capabilities)
            .map_err(|error| SessionError::InvalidReply(format!("rtpCapabilities: {error}")))?;
        let device = Device::load(factory.clone(), router_rtp_capabilities).await?;

        let (recv_reply, send_reply) = tokio::try_join!(
            socket.request(
                VoiceOpcode::CreateTransport,
                json!({ "direction": "receive" })
            ),
            socket.request(VoiceOpcode::CreateTransport, json!({ "direction": "send" })),
        )?;
        let recv_options = transport_options(&recv_reply)?;
        let send_options = transport_options(&send_reply)?;

        let recv_connect = connect_request(socket.clone(), recv_options.id.clone());
        let recv_transport = device.create_recv_transport(recv_options, recv_connect)?;
        let send_connect = connect_request(socket.clone(), send_options.id.clone());
        let send_produce = produce_request(socket.clone(), send_options.id.clone());
        let send_transport =
            device.create_send_transport(send_options, send_connect, send_produce)?;

        let session = Self {
            inner: Arc::new(SessionInner {
                factory,
                audio,
                socket,
                device,
                send_transport,
                recv_transport,
                self_user_id: options.self_user_id,
                input_device_id: Mutex::new(options.input_device_id),
                closed: AtomicBool::new(false),
                produce_lock: Mutex::new(()),
                consume_locks: StdMutex::new(HashMap::new()),
                state: Mutex::new(SessionState {
                    self_mute: options.self_mute,
                    self_deaf: options.self_deaf,
                    space_mute: options.space_mute,
                    push_to_talk: options.push_to_talk,
                    ..SessionState::default()
                }),
                levels: StdMutex::new(HashMap::new()),
                user_audio_mixes: StdMutex::new(options.user_audio_mixes),
                screen_audio_mixes: StdMutex::new(options.screen_audio_mixes),
                video_feeds: StdMutex::new(HashMap::new()),
                speaker_volume: AtomicU32::new(options.speaker_volume),
                output_silenced: AtomicBool::new(false),
                noise_suppression: AtomicBool::new(options.noise_suppression),
                noise_suppression_quality: StdMutex::new(options.noise_suppression_quality),
                events,
            }),
        };
        session.set_microphone_volume(options.microphone_volume);

        let socket = session.inner.socket.clone();
        let recv_rtp_capabilities = session.inner.device.recv_rtp_capabilities().clone();
        tokio::spawn(async move {
            let _ = socket
                .request(
                    VoiceOpcode::SetRtpCapabilities,
                    json!({ "rtpCapabilities": recv_rtp_capabilities }),
                )
                .await;
        });
        Ok(session)
    }

    pub fn is_closed(&self) -> bool {
        self.inner.closed.load(Ordering::SeqCst)
    }

    fn emit(&self, event: SessionEvent) {
        let _ = self.inner.events.send(event);
    }

    async fn run_pushes(self, mut pushes: mpsc::UnboundedReceiver<VoicePush>) {
        while let Some(push) = pushes.recv().await {
            if self.is_closed() {
                return;
            }
            match push {
                VoicePush::NewProducer(new_producer) => self.on_new_producer(new_producer),
                VoicePush::ProducerClosed { producer_id } => {
                    self.cleanup_producer(&producer_id).await;
                    self.emit(SessionEvent::ProducerClosed { producer_id });
                }
                VoicePush::PeerLeft { user_id } => self.cleanup_producers_for_user(&user_id).await,
                VoicePush::PeerJoined { .. } => {}
                VoicePush::Closed { code, reason } => {
                    self.emit(SessionEvent::SocketClosed { code, reason });
                    return;
                }
            }
        }
    }

    fn on_new_producer(&self, new_producer: NewProducer) {
        let NewProducer {
            producer_id,
            user_id,
            media_kind,
            video_orientation,
        } = new_producer;
        if media_kind == MediaKind::Camera
            && let Some(orientation) = video_orientation
        {
            self.emit(SessionEvent::CameraOrientation {
                user_id: user_id.clone(),
                orientation,
            });
        }
        if matches!(media_kind, MediaKind::Screen | MediaKind::ScreenAudio)
            && user_id != self.inner.self_user_id
        {
            self.emit(SessionEvent::ScreenShareAvailable {
                user_id,
                producer_id,
                kind: media_kind,
            });
            return;
        }
        let session = self.clone();
        tokio::spawn(async move {
            let _ = session
                .consume_producer(producer_id, user_id, media_kind)
                .await;
        });
    }

    fn consume_lock(&self, producer_id: &str) -> Arc<Mutex<()>> {
        self.inner
            .consume_locks
            .lock()
            .map(|mut locks| locks.entry(producer_id.to_owned()).or_default().clone())
            .unwrap_or_default()
    }

    pub async fn consume_producer(
        &self,
        producer_id: String,
        user_id: String,
        media_kind: MediaKind,
    ) -> SessionResult<()> {
        let consume_lock = self.consume_lock(&producer_id);
        let guard = consume_lock.lock().await;
        let consumed = self
            .start_consumer(producer_id.clone(), user_id, media_kind)
            .await;
        drop(guard);
        drop(consume_lock);
        if let Ok(mut locks) = self.inner.consume_locks.lock()
            && locks
                .get(&producer_id)
                .is_some_and(|lock| Arc::strong_count(lock) == 1)
        {
            locks.remove(&producer_id);
        }
        consumed
    }

    async fn start_consumer(
        &self,
        producer_id: String,
        user_id: String,
        media_kind: MediaKind,
    ) -> SessionResult<()> {
        if self.is_closed()
            || self
                .inner
                .state
                .lock()
                .await
                .consumers
                .contains_key(&producer_id)
        {
            return Ok(());
        }
        let reply = self
            .inner
            .socket
            .request_with_retry(VoiceOpcode::Consume, json!({ "producerId": producer_id }))
            .await?;
        if self.is_closed() {
            return Ok(());
        }
        let options: ConsumerOptions =
            serde_json::from_value(reply.get("consumerOptions").cloned().unwrap_or(Value::Null))
                .map_err(|error| SessionError::InvalidReply(format!("consumerOptions: {error}")))?;
        let server_consumer_id = options.id.clone();
        let consumer = match self
            .inner
            .recv_transport
            .consume(
                options.id,
                options.producer_id,
                options.kind,
                options.rtp_parameters,
            )
            .await
        {
            Ok(consumer) => consumer,
            Err(error) => {
                self.close_server_consumer(server_consumer_id);
                return Err(error.into());
            }
        };
        if self.is_closed() {
            let _ = self.inner.recv_transport.close_consumer(&consumer).await;
            return Ok(());
        }
        let consumer_id = consumer.id.clone();
        let level_track = match &consumer.track {
            Some(MediaStreamTrack::Audio(track)) => Some(track.clone()),
            _ => None,
        };
        let video_track = match &consumer.track {
            Some(MediaStreamTrack::Video(track)) => Some(track.clone()),
            _ => None,
        };
        let kind = match (consumer.kind, media_kind) {
            (RtpKind::Video, MediaKind::Screen) => MediaKind::Screen,
            (RtpKind::Video, _) => MediaKind::Camera,
            (RtpKind::Audio, MediaKind::ScreenAudio) => MediaKind::ScreenAudio,
            (RtpKind::Audio, _) => MediaKind::Audio,
        };
        {
            let mut state = self.inner.state.lock().await;
            state.consumers.insert(producer_id.clone(), consumer);
            state
                .producer_users
                .insert(producer_id.clone(), user_id.clone());
            state.consumed_kinds.insert(producer_id.clone(), kind);
            if kind == MediaKind::ScreenAudio
                && let Some(track) = level_track.as_ref()
            {
                track.set_volume(self.kind_output_gain(&user_id, kind));
            }
            if kind == MediaKind::Audio
                && let Some(track) = level_track
            {
                track.set_volume(self.output_gain(&user_id));
                let task = tokio::spawn(self.clone().track_level(
                    producer_id.clone(),
                    user_id.clone(),
                    track,
                ));
                state
                    .level_tasks
                    .insert(producer_id.clone(), task.abort_handle());
            }
            if let Some(track) = video_track {
                let feed = VideoFeed::default();
                if let Ok(mut feeds) = self.inner.video_feeds.lock() {
                    feeds.insert(producer_id.clone(), feed.clone());
                }
                let task = tokio::spawn(crate::video::pump_frames(track, feed));
                state
                    .video_tasks
                    .insert(producer_id.clone(), task.abort_handle());
            }
        }
        if matches!(kind, MediaKind::Audio | MediaKind::ScreenAudio) {
            self.emit(SessionEvent::AudioConsumed {
                user_id,
                producer_id: producer_id.clone(),
                kind,
            });
        } else {
            self.emit(SessionEvent::VideoConsumed {
                user_id,
                producer_id: producer_id.clone(),
                kind,
            });
        }
        let resumed = self
            .inner
            .socket
            .request(
                VoiceOpcode::ResumeConsumer,
                json!({ "consumerId": consumer_id }),
            )
            .await;
        if let Err(error) = resumed {
            self.release_consumer(&producer_id).await;
            return Err(error.into());
        }
        Ok(())
    }

    fn user_audio_mix(&self, user_id: &str) -> UserAudioMix {
        self.inner
            .user_audio_mixes
            .lock()
            .map(|mixes| mixes.get(user_id).copied().unwrap_or_default())
            .unwrap_or_default()
    }

    pub fn set_user_audio_mix(&self, user_id: &str, mix: UserAudioMix) {
        if let Ok(mut mixes) = self.inner.user_audio_mixes.lock() {
            mixes.insert(user_id.to_owned(), mix);
        }
    }

    fn output_gain(&self, user_id: &str) -> f64 {
        self.kind_output_gain(user_id, MediaKind::Audio)
    }

    fn kind_output_gain(&self, user_id: &str, kind: MediaKind) -> f64 {
        if self.inner.output_silenced.load(Ordering::Relaxed) {
            return 0.0;
        }
        let speaker_volume = self.inner.speaker_volume.load(Ordering::Relaxed);
        let mix = if kind == MediaKind::ScreenAudio {
            self.screen_audio_mix(user_id)
        } else {
            self.user_audio_mix(user_id)
        };
        mix.gain() * voice_volume_to_gain(speaker_volume)
    }

    fn screen_audio_mix(&self, user_id: &str) -> UserAudioMix {
        self.inner
            .screen_audio_mixes
            .lock()
            .map(|mixes| mixes.get(user_id).copied().unwrap_or_default())
            .unwrap_or_default()
    }

    pub fn set_screen_audio_mix(&self, user_id: &str, mix: UserAudioMix) {
        if let Ok(mut mixes) = self.inner.screen_audio_mixes.lock() {
            mixes.insert(user_id.to_owned(), mix);
        }
    }

    pub async fn set_output_silenced(&self, silenced: bool) {
        if self.inner.output_silenced.swap(silenced, Ordering::Relaxed) == silenced {
            return;
        }
        self.apply_output_gains(None).await;
    }

    pub async fn apply_user_audio_mix(&self, user_id: &str) {
        self.apply_output_gains(Some(user_id)).await;
    }

    pub async fn set_speaker_volume(&self, volume: u32) {
        self.inner.speaker_volume.store(volume, Ordering::Relaxed);
        self.apply_output_gains(None).await;
    }

    pub fn set_microphone_volume(&self, volume: u32) {
        let gain = voice_volume_to_gain(volume) as f32;
        crate::capture::set_capture_gain(gain);
        self.inner.factory.set_capture_post_gain(gain);
    }

    async fn apply_output_gains(&self, only_user_id: Option<&str>) {
        let state = self.inner.state.lock().await;
        for (producer_id, owner) in &state.producer_users {
            let Some(kind) = state
                .consumed_kinds
                .get(producer_id)
                .copied()
                .filter(|kind| matches!(kind, MediaKind::Audio | MediaKind::ScreenAudio))
            else {
                continue;
            };
            if only_user_id.is_some_and(|user_id| user_id != owner) {
                continue;
            }
            if let Some(Consumer {
                track: Some(MediaStreamTrack::Audio(track)),
                ..
            }) = state.consumers.get(producer_id)
            {
                track.set_volume(self.kind_output_gain(owner, kind));
            }
        }
    }

    pub fn video_feed(&self, producer_id: &str) -> Option<VideoFeed> {
        self.inner
            .video_feeds
            .lock()
            .ok()
            .and_then(|feeds| feeds.get(producer_id).cloned())
    }

    pub async fn release_consumer(&self, producer_id: &str) {
        if let Some(consumer_id) = self.cleanup_producer(producer_id).await {
            self.close_server_consumer(consumer_id);
        }
    }

    fn close_server_consumer(&self, consumer_id: String) {
        if self.is_closed() {
            return;
        }
        let socket = self.inner.socket.clone();
        tokio::spawn(async move {
            let _ = socket
                .request(
                    VoiceOpcode::CloseConsumer,
                    json!({ "consumerId": consumer_id }),
                )
                .await;
        });
    }

    async fn cleanup_producer(&self, producer_id: &str) -> Option<String> {
        let consumer = {
            let mut state = self.inner.state.lock().await;
            state.producer_users.remove(producer_id);
            state.consumed_kinds.remove(producer_id);
            if let Some(task) = state.level_tasks.remove(producer_id) {
                task.abort();
            }
            if let Some(task) = state.video_tasks.remove(producer_id) {
                task.abort();
            }
            state.consumers.remove(producer_id)
        };
        self.remove_level(producer_id);
        if let Ok(mut feeds) = self.inner.video_feeds.lock() {
            feeds.remove(producer_id);
        }
        let consumer = consumer?;
        let _ = self.inner.recv_transport.close_consumer(&consumer).await;
        Some(consumer.id)
    }

    async fn cleanup_producers_for_user(&self, user_id: &str) {
        let producer_ids: Vec<String> = self
            .inner
            .state
            .lock()
            .await
            .producer_users
            .iter()
            .filter(|(_producer_id, owner)| owner.as_str() == user_id)
            .map(|(producer_id, _owner)| producer_id.clone())
            .collect();
        for producer_id in producer_ids {
            self.cleanup_producer(&producer_id).await;
            self.emit(SessionEvent::ProducerClosed { producer_id });
        }
    }

    pub async fn start_mic(&self) -> SessionResult<()> {
        if self.is_closed() {
            return Ok(());
        }
        let factory = &self.inner.factory;
        let input_device_id = self.inner.input_device_id.lock().await.clone();
        let noise_suppression = self.inner.noise_suppression.load(Ordering::Relaxed);
        let noise_suppression_quality = self.noise_suppression_quality();
        let fallback_events = self.inner.events.clone();
        let on_noise_fallback: NoiseFallback = Arc::new(move |reason| {
            let _ = fallback_events.send(SessionEvent::NoiseSuppressionFallback { reason });
        });
        let (track, mic_capture) = if crate::capture::uses_own_capture() {
            let capture = match crate::capture::MicCapture::start(
                input_device_id.as_deref(),
                noise_suppression,
                noise_suppression_quality,
                Some(on_noise_fallback),
            ) {
                Ok(capture) => capture,
                Err(error) => {
                    self.emit(SessionEvent::MicFailed);
                    return Err(SessionError::Microphone(error.to_string()));
                }
            };
            let track = MediaStreamTrack::Audio(
                factory.create_audio_track(MIC_TRACK_LABEL, capture.source()),
            );
            (track, Some(capture))
        } else {
            crate::select_input_device(factory, input_device_id.as_deref());
            factory.set_adm_recording_enabled(true);
            crate::noise::apply_noise_suppression(
                factory,
                noise_suppression,
                noise_suppression_quality,
                Some(on_noise_fallback),
            );
            let track =
                MediaStreamTrack::Audio(factory.create_device_audio_track_with_noise_suppression(
                    MIC_TRACK_LABEL,
                    !noise_suppression,
                ));
            (track, None)
        };
        let produced = {
            let _produce_guard = self.inner.produce_lock.lock().await;
            self.inner
                .send_transport
                .produce(
                    track,
                    &[],
                    Some(&ProducerCodecOptions {
                        opus_stereo: Some(false),
                        opus_dtx: Some(!noise_suppression),
                        ..ProducerCodecOptions::default()
                    }),
                    None,
                    json!({ "mediaKind": MediaKind::Audio.as_wire() }),
                )
                .await
        };
        let producer = match produced {
            Ok(producer) => producer,
            Err(error) => {
                factory.set_adm_recording_enabled(false);
                self.emit(SessionEvent::MicFailed);
                return Err(error.into());
            }
        };
        if self.is_closed() {
            let _ = self.inner.send_transport.close_producer(&producer).await;
            return Ok(());
        }
        let mut state = self.inner.state.lock().await;
        state.mic = Some(producer);
        state.mic_capture = mic_capture;
        state.apply_mic_transmission();
        Ok(())
    }

    pub async fn start_camera(&self, device_id: Option<String>) -> SessionResult<()> {
        if self.is_closed() {
            return Ok(());
        }
        self.stop_camera().await;
        let capture =
            tokio::task::spawn_blocking(move || CameraCapture::start(device_id, CALL_RESOLUTION))
                .await
                .map_err(|error| SessionError::Camera(error.to_string()))?
                .map_err(|error| SessionError::Camera(error.to_string()))?;
        let track = MediaStreamTrack::Video(
            self.inner
                .factory
                .create_video_track(CAMERA_TRACK_LABEL, capture.source()),
        );
        let producer = {
            let _produce_guard = self.inner.produce_lock.lock().await;
            self.inner
                .send_transport
                .produce(
                    track,
                    &camera_encodings(capture.resolution()),
                    Some(&ProducerCodecOptions {
                        video_google_start_bitrate: Some(CAMERA_START_BITRATE),
                        video_google_max_bitrate: Some(CAMERA_MAX_BITRATE),
                        ..ProducerCodecOptions::default()
                    }),
                    None,
                    json!({ "mediaKind": MediaKind::Camera.as_wire() }),
                )
                .await?
        };
        if self.is_closed() {
            let _ = self.inner.send_transport.close_producer(&producer).await;
            return Ok(());
        }
        self.inner.state.lock().await.camera = Some((producer, capture));
        Ok(())
    }

    pub async fn stop_camera(&self) {
        let Some((producer, capture)) = self.inner.state.lock().await.camera.take() else {
            return;
        };
        drop(capture);
        let _ = self.inner.send_transport.close_producer(&producer).await;
        let socket = self.inner.socket.clone();
        let producer_id = producer.id.clone();
        tokio::spawn(async move {
            let _ = socket
                .request(
                    VoiceOpcode::CloseProducer,
                    json!({ "producerId": producer_id }),
                )
                .await;
        });
    }

    pub async fn start_screen_share(
        &self,
        source_id: String,
        quality: String,
        include_audio: bool,
    ) -> SessionResult<bool> {
        if self.is_closed() {
            return Ok(false);
        }
        self.stop_screen_share().await;
        let runtime = tokio::runtime::Handle::current();
        let ended_session = self.clone();
        let capture_quality = quality.clone();
        let capture = tokio::task::spawn_blocking(move || {
            ScreenCapture::start(&source_id, &capture_quality, move || {
                runtime.spawn(async move { ended_session.stop_screen_share().await });
            })
        })
        .await
        .map_err(|error| SessionError::Screen(error.to_string()))?
        .map_err(|error| SessionError::Screen(error.to_string()))?;
        let (start_bitrate, max_bitrate) = crate::screen::quality_bitrates(&quality);
        let track = MediaStreamTrack::Video(
            self.inner
                .factory
                .create_video_track(SCREEN_TRACK_LABEL, capture.source()),
        );
        let producer = {
            let _produce_guard = self.inner.produce_lock.lock().await;
            self.inner
                .send_transport
                .produce(
                    track,
                    &[],
                    Some(&ProducerCodecOptions {
                        video_google_start_bitrate: Some(start_bitrate),
                        video_google_max_bitrate: Some(max_bitrate),
                        ..ProducerCodecOptions::default()
                    }),
                    None,
                    json!({ "mediaKind": MediaKind::Screen.as_wire() }),
                )
                .await?
        };
        if self.is_closed() {
            let _ = self.inner.send_transport.close_producer(&producer).await;
            return Ok(false);
        }
        if quality != "720p15" {
            let _ = self
                .inner
                .send_transport
                .set_degradation_preference(
                    &producer,
                    libwebrtc::rtp_parameters::DegradationPreference::MaintainFramerate,
                )
                .await;
        }
        let producer_id = producer.id.clone();
        if let Ok(mut feeds) = self.inner.video_feeds.lock() {
            feeds.insert(producer_id.clone(), capture.preview());
        }
        self.inner.state.lock().await.screen = Some((producer, capture));
        self.emit(SessionEvent::VideoConsumed {
            user_id: self.inner.self_user_id.clone(),
            producer_id,
            kind: MediaKind::Screen,
        });
        if !include_audio {
            return Ok(false);
        }
        let loopback = match tokio::task::spawn_blocking(LoopbackAudio::start).await {
            Ok(Ok(loopback)) => loopback,
            _ => return Ok(false),
        };
        let audio_track = self
            .inner
            .factory
            .create_audio_track(SCREEN_AUDIO_TRACK_LABEL, loopback.source());
        let produced = {
            let _produce_guard = self.inner.produce_lock.lock().await;
            self.inner
                .send_transport
                .produce(
                    MediaStreamTrack::Audio(audio_track.clone()),
                    &[],
                    None,
                    None,
                    json!({ "mediaKind": MediaKind::ScreenAudio.as_wire() }),
                )
                .await
        };
        let Ok(audio_producer) = produced else {
            return Ok(false);
        };
        self.inner.state.lock().await.screen_audio = Some((audio_producer, loopback, audio_track));
        Ok(true)
    }

    pub async fn stop_screen_share(&self) {
        let (screen, screen_audio) = {
            let mut state = self.inner.state.lock().await;
            (state.screen.take(), state.screen_audio.take())
        };
        if let Some((producer, loopback, _track)) = screen_audio {
            drop(loopback);
            self.close_own_producer(&producer).await;
        }
        if let Some((producer, capture)) = screen {
            let _ = tokio::task::spawn_blocking(move || drop(capture)).await;
            if let Ok(mut feeds) = self.inner.video_feeds.lock() {
                feeds.remove(&producer.id);
            }
            self.close_own_producer(&producer).await;
            self.emit(SessionEvent::ProducerClosed {
                producer_id: producer.id.clone(),
            });
        }
    }

    pub async fn set_screen_share_audio_muted(&self, muted: bool) {
        if let Some((_producer, _loopback, track)) =
            self.inner.state.lock().await.screen_audio.as_ref()
        {
            track.set_enabled(!muted);
        }
    }

    async fn close_own_producer(&self, producer: &Producer) {
        let _ = self.inner.send_transport.close_producer(producer).await;
        let socket = self.inner.socket.clone();
        let producer_id = producer.id.clone();
        tokio::spawn(async move {
            let _ = socket
                .request(
                    VoiceOpcode::CloseProducer,
                    json!({ "producerId": producer_id }),
                )
                .await;
        });
    }

    pub async fn local_camera_preview(&self) -> Option<VideoFeed> {
        self.inner
            .state
            .lock()
            .await
            .camera
            .as_ref()
            .map(|(_producer, capture)| capture.preview())
    }

    async fn dispose_mic(&self) {
        let (producer, mic_capture) = {
            let mut state = self.inner.state.lock().await;
            (state.mic.take(), state.mic_capture.take())
        };
        drop(mic_capture);
        let Some(producer) = producer else {
            return;
        };
        let _ = self.inner.send_transport.close_producer(&producer).await;
        self.inner.factory.set_adm_recording_enabled(false);
        let socket = self.inner.socket.clone();
        let producer_id = producer.id.clone();
        tokio::spawn(async move {
            let _ = socket
                .request(
                    VoiceOpcode::CloseProducer,
                    json!({ "producerId": producer_id }),
                )
                .await;
        });
    }

    pub async fn restart_mic(&self) -> SessionResult<()> {
        drop(self.inner.produce_lock.lock().await);
        if self.is_closed() {
            return Ok(());
        }
        self.dispose_mic().await;
        self.start_mic().await
    }

    pub async fn set_noise_suppression(&self, enabled: bool) -> SessionResult<()> {
        if self
            .inner
            .noise_suppression
            .swap(enabled, Ordering::Relaxed)
            == enabled
        {
            return Ok(());
        }
        if self.inner.state.lock().await.mic.is_none() {
            return Ok(());
        }
        self.restart_mic().await
    }

    fn noise_suppression_quality(&self) -> NoiseQuality {
        self.inner
            .noise_suppression_quality
            .lock()
            .map(|quality| *quality)
            .unwrap_or_default()
    }

    pub async fn set_noise_suppression_quality(&self, quality: NoiseQuality) -> SessionResult<()> {
        let changed = match self.inner.noise_suppression_quality.lock() {
            Ok(mut current) => std::mem::replace(&mut *current, quality) != quality,
            Err(_) => false,
        };
        if !changed
            || !self.inner.noise_suppression.load(Ordering::Relaxed)
            || self.inner.state.lock().await.mic.is_none()
        {
            return Ok(());
        }
        self.restart_mic().await
    }

    pub async fn set_input_device_id(&self, input_device_id: Option<String>) {
        *self.inner.input_device_id.lock().await = input_device_id;
    }

    pub async fn set_output_device_id(&self, output_device_id: Option<String>) {
        let Some(output_device_id) = output_device_id else {
            return;
        };
        let _state = self.inner.state.lock().await;
        crate::playout::set_playout_device(&self.inner.factory, Some(&output_device_id));
    }

    pub async fn set_self_mute(&self, muted: bool) {
        let mut state = self.inner.state.lock().await;
        state.self_mute = muted;
        state.apply_mic_transmission();
    }

    pub async fn set_self_deaf(&self, deafened: bool) {
        let mut state = self.inner.state.lock().await;
        state.self_deaf = deafened;
        state.apply_mic_transmission();
        crate::playout::set_playout_enabled(&self.inner.factory, !deafened);
    }

    pub async fn is_self_deaf(&self) -> bool {
        self.inner.state.lock().await.self_deaf
    }

    pub async fn has_mic(&self) -> bool {
        self.inner.state.lock().await.mic.is_some()
    }

    pub async fn set_space_mute(&self, muted: bool) {
        let mut state = self.inner.state.lock().await;
        state.space_mute = muted;
        state.apply_mic_transmission();
    }

    pub async fn set_input_mode(&self, push_to_talk: bool) {
        let mut state = self.inner.state.lock().await;
        state.push_to_talk = push_to_talk;
        if !push_to_talk {
            state.push_to_talk_pressed = false;
        }
        state.apply_mic_transmission();
    }

    pub async fn set_push_to_talk_pressed(&self, pressed: bool) {
        let mut state = self.inner.state.lock().await;
        if !state.push_to_talk || state.push_to_talk_pressed == pressed {
            return;
        }
        state.push_to_talk_pressed = pressed;
        state.apply_mic_transmission();
    }

    pub async fn is_transmitting(&self) -> bool {
        let state = self.inner.state.lock().await;
        state.mic.is_some() && state.should_transmit()
    }

    pub fn audio_devices(&self) -> crate::AudioDevices {
        self.inner
            .audio
            .as_ref()
            .map(PlatformAudio::devices)
            .unwrap_or_default()
    }

    pub fn shutdown(&self) -> bool {
        if self.inner.closed.swap(true, Ordering::SeqCst) {
            return false;
        }
        self.inner.socket.close(TEARDOWN_CLOSE_CODE, "teardown");
        true
    }

    pub async fn teardown(&self) {
        if !self.shutdown() {
            return;
        }
        let (mic, camera, consumers) = {
            let mut state = self.inner.state.lock().await;
            state.producer_users.clear();
            state.consumed_kinds.clear();
            for (_producer_id, task) in state.level_tasks.drain() {
                task.abort();
            }
            for (_producer_id, task) in state.video_tasks.drain() {
                task.abort();
            }
            let consumers: Vec<Consumer> = state
                .consumers
                .drain()
                .map(|(_id, consumer)| consumer)
                .collect();
            let screen = state.screen.take();
            let screen_audio = state.screen_audio.take();
            drop(screen_audio);
            if let Some((producer, capture)) = screen {
                drop(capture);
                drop(producer);
            }
            drop(state.mic_capture.take());
            (state.mic.take(), state.camera.take(), consumers)
        };
        if let Ok(mut feeds) = self.inner.video_feeds.lock() {
            feeds.clear();
        }
        if let Some(mic) = mic {
            let _ = self.inner.send_transport.close_producer(&mic).await;
        }
        if let Some((producer, capture)) = camera {
            drop(capture);
            let _ = self.inner.send_transport.close_producer(&producer).await;
        }
        for consumer in consumers {
            let _ = self.inner.recv_transport.close_consumer(&consumer).await;
        }
        self.inner.send_transport.close().await;
        self.inner.recv_transport.close().await;
        self.inner.factory.set_adm_recording_enabled(false);
        crate::playout::set_playout_enabled(&self.inner.factory, false);
        if let Ok(mut levels) = self.inner.levels.lock() {
            levels.clear();
        }
    }

    fn remove_level(&self, producer_id: &str) {
        if let Ok(mut levels) = self.inner.levels.lock() {
            levels.remove(producer_id);
        }
    }

    async fn track_level(self, producer_id: String, user_id: String, track: RtcAudioTrack) {
        let mut stream = NativeAudioStream::new(track, LEVEL_SAMPLE_RATE, LEVEL_CHANNELS);
        while let Some(frame) = stream.next().await {
            if self.is_closed() {
                return;
            }
            let level = root_mean_square(&frame.data);
            if let Ok(mut levels) = self.inner.levels.lock() {
                levels.insert(
                    producer_id.clone(),
                    UserLevel {
                        user_id: user_id.clone(),
                        level,
                    },
                );
            }
        }
    }

    async fn run_levels(self) {
        let mut tick = tokio::time::interval(LEVEL_TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            if self.is_closed() {
                return;
            }
            let mut levels: Vec<UserLevel> = Vec::new();
            if let Ok(remote) = self.inner.levels.lock() {
                for remote_level in remote.values() {
                    match levels
                        .iter_mut()
                        .find(|level| level.user_id == remote_level.user_id)
                    {
                        Some(level) => level.level = level.level.max(remote_level.level),
                        None => levels.push(remote_level.clone()),
                    }
                }
            }
            let has_mic = self.inner.state.lock().await.mic.is_some();
            if has_mic && let Ok(stats) = self.inner.send_transport.stats().await {
                levels.push(UserLevel {
                    user_id: self.inner.self_user_id.clone(),
                    level: mic_level(&stats).unwrap_or(0.0),
                });
            }
            self.emit(SessionEvent::Levels(levels));
        }
    }
}

#[cfg(test)]
mod tests;
