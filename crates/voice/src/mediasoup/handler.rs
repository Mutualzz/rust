use std::collections::HashMap;
use std::fmt;

use futures_util::future::BoxFuture;
use libwebrtc::MediaType;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection::{AnswerOptions, OfferOptions, PeerConnection};
use libwebrtc::peer_connection_factory::{IceServer, PeerConnectionFactory, RtcConfiguration};
use libwebrtc::rtp_parameters::{
    DegradationPreference, RtpEncodingParameters as NativeEncodingParameters,
};
use libwebrtc::rtp_transceiver::{RtpTransceiver, RtpTransceiverDirection, RtpTransceiverInit};
use libwebrtc::session_description::{SdpType, SessionDescription};
use serde_json::Value;

use super::MediasoupError;
use super::ortc;
use super::ortc_utils::{add_header_extension_support, add_nack_support_for_opus};
use super::sdp::common_utils::{
    apply_codec_parameters, extract_dtls_parameters, extract_rtp_capabilities, get_cname,
};
use super::sdp::unified_plan_utils::get_rtp_encodings;
use super::sdp::{RemoteSdp, RemoteSdpOptions, RemoteSdpReceiveOptions, RemoteSdpSendOptions};
use super::types::{
    DtlsParameters, DtlsRole, ExtraHeaderExtension, IceCandidate, IceParameters, MediaKind,
    ProducerCodecOptions, RtpCapabilities, RtpCodecCapability, RtpCodecParameters,
    RtpEncodingParameters, RtpHeaderExtensionDirection, RtpParameters,
};
use crate::sdp_transform;

const ABS_CAPTURE_TIME_URI: &str = "http://www.webrtc.org/experiments/rtp-hdrext/abs-capture-time";
const NATIVE_VIDEO_SCALABILITY_MODE: &str = "L3T3";
const SIMULCAST_SCALABILITY_MODE: &str = "L1T3";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerError {
    Mediasoup(MediasoupError),
    Rtc(String),
    Sdp(String),
    Signaling(String),
    Rejected { code: String, message: String },
    NotFound(String),
    Closed,
}

impl fmt::Display for HandlerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mediasoup(error) => write!(formatter, "{error}"),
            Self::Rtc(message)
            | Self::Sdp(message)
            | Self::Signaling(message)
            | Self::Rejected { message, .. } => formatter.write_str(message),
            Self::NotFound(what) => write!(formatter, "{what} not found"),
            Self::Closed => formatter.write_str("method called in a closed handler"),
        }
    }
}

impl std::error::Error for HandlerError {}

impl From<MediasoupError> for HandlerError {
    fn from(error: MediasoupError) -> Self {
        Self::Mediasoup(error)
    }
}

impl From<libwebrtc::RtcError> for HandlerError {
    fn from(error: libwebrtc::RtcError) -> Self {
        Self::Rtc(error.message)
    }
}

impl From<libwebrtc::session_description::SdpParseError> for HandlerError {
    fn from(error: libwebrtc::session_description::SdpParseError) -> Self {
        Self::Sdp(error.to_string())
    }
}

pub type HandlerResult<T> = Result<T, HandlerError>;
pub type ConnectTransport =
    Box<dyn Fn(DtlsParameters) -> BoxFuture<'static, Result<(), String>> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportDirection {
    Send,
    Recv,
}

pub struct HandlerOptions {
    pub direction: TransportDirection,
    pub ice_parameters: IceParameters,
    pub ice_candidates: Vec<IceCandidate>,
    pub dtls_parameters: DtlsParameters,
    pub ice_servers: Vec<IceServer>,
    pub router_rtp_capabilities: RtpCapabilities,
}

pub struct SendResult {
    pub local_id: String,
    pub rtp_parameters: RtpParameters,
    pub transceiver: RtpTransceiver,
}

pub struct ReceiveOptions {
    pub track_id: String,
    pub kind: MediaKind,
    pub rtp_parameters: RtpParameters,
    pub stream_id: Option<String>,
}

pub struct ReceiveResult {
    pub local_id: String,
    pub track: Option<MediaStreamTrack>,
    pub transceiver: RtpTransceiver,
}

fn offer_options() -> OfferOptions {
    OfferOptions {
        ice_restart: false,
        offer_to_receive_audio: None,
        offer_to_receive_video: None,
    }
}

fn configuration(ice_servers: Vec<IceServer>) -> RtcConfiguration {
    let mut configuration = RtcConfiguration::default();
    configuration.ice_servers = ice_servers;
    configuration
}

fn transceiver_init(
    direction: RtpTransceiverDirection,
    send_encodings: Vec<NativeEncodingParameters>,
) -> RtpTransceiverInit {
    RtpTransceiverInit {
        direction,
        stream_ids: Vec::new(),
        send_encodings,
    }
}

fn simulcast_encodings(encodings: &[RtpEncodingParameters]) -> Vec<RtpEncodingParameters> {
    let is_simulcast = encodings.len() > 1;
    encodings
        .iter()
        .enumerate()
        .map(|(index, encoding)| {
            let mut encoding = encoding.clone();
            encoding.active = Some(encoding.active.unwrap_or(true));
            if is_simulcast {
                encoding.rid = Some(format!("r{index}"));
                encoding.scalability_mode = Some(SIMULCAST_SCALABILITY_MODE.to_owned());
            }
            encoding
        })
        .collect()
}

fn native_encoding(encoding: &RtpEncodingParameters) -> NativeEncodingParameters {
    NativeEncodingParameters {
        active: encoding.active.unwrap_or(true),
        max_bitrate: encoding.max_bitrate.map(u64::from),
        max_framerate: encoding.max_framerate,
        rid: encoding.rid.clone().unwrap_or_default(),
        scale_resolution_down_by: encoding.scale_resolution_down_by,
        scalability_mode: encoding.scalability_mode.clone(),
        ..NativeEncodingParameters::default()
    }
}

fn complete_encoding(
    offered: RtpEncodingParameters,
    requested: RtpEncodingParameters,
) -> RtpEncodingParameters {
    RtpEncodingParameters {
        active: requested.active.or(offered.active),
        ssrc: requested.ssrc.or(offered.ssrc),
        rid: requested.rid.or(offered.rid),
        codec_payload_type: requested.codec_payload_type.or(offered.codec_payload_type),
        rtx: requested.rtx.or(offered.rtx),
        dtx: requested.dtx.or(offered.dtx),
        scalability_mode: requested.scalability_mode.or(offered.scalability_mode),
        scale_resolution_down_by: requested
            .scale_resolution_down_by
            .or(offered.scale_resolution_down_by),
        max_bitrate: requested.max_bitrate.or(offered.max_bitrate),
        max_framerate: requested.max_framerate.or(offered.max_framerate),
        adaptive_ptime: requested.adaptive_ptime.or(offered.adaptive_ptime),
        priority: requested.priority.or(offered.priority),
        network_priority: requested.network_priority.or(offered.network_priority),
    }
}

fn sending_encodings(
    mut requested: Vec<RtpEncodingParameters>,
    offer_media_object: &Value,
    codecs: &[RtpCodecParameters],
) -> HandlerResult<Vec<RtpEncodingParameters>> {
    if requested.len() > 1 {
        return Ok(requested);
    }
    let mut encodings = get_rtp_encodings(offer_media_object, codecs)?;
    if let Some(requested) = requested.pop()
        && let Some(offered) = encodings.first_mut()
    {
        *offered = complete_encoding(std::mem::take(offered), requested);
    }
    Ok(encodings)
}

pub fn local_rtp_capabilities(
    local_sdp: &Value,
    extra_header_extensions: &[ExtraHeaderExtension],
) -> HandlerResult<RtpCapabilities> {
    let mut capabilities = extract_rtp_capabilities(local_sdp);
    ortc::validate_and_normalize_rtp_capabilities(&mut capabilities)?;
    add_nack_support_for_opus(&mut capabilities);
    for extension in extra_header_extensions {
        add_header_extension_support(&mut capabilities, extension);
    }
    Ok(capabilities)
}

pub async fn native_rtp_capabilities(
    factory: &PeerConnectionFactory,
    direction: RtpTransceiverDirection,
) -> HandlerResult<RtpCapabilities> {
    let peer_connection = factory.create_peer_connection(configuration(Vec::new()))?;
    let offer = async {
        peer_connection
            .add_transceiver_for_media(MediaType::Audio, transceiver_init(direction, Vec::new()))?;
        peer_connection.add_transceiver_for_media(
            MediaType::Video,
            transceiver_init(
                direction,
                vec![NativeEncodingParameters {
                    scalability_mode: Some(NATIVE_VIDEO_SCALABILITY_MODE.to_owned()),
                    ..NativeEncodingParameters::default()
                }],
            ),
        )?;
        peer_connection.create_offer(offer_options()).await
    }
    .await;
    peer_connection.close();
    let sdp = sdp_transform::parse(&offer?.to_string());
    local_rtp_capabilities(&sdp, &[])
}

fn msid_stream_id(msid: Option<&str>) -> Option<String> {
    msid?.split_whitespace().next().map(str::to_owned)
}

fn opposite_role(role: DtlsRole) -> DtlsRole {
    if role == DtlsRole::Client {
        DtlsRole::Server
    } else {
        DtlsRole::Client
    }
}

fn track_kind(track: &MediaStreamTrack) -> MediaKind {
    match track {
        MediaStreamTrack::Audio(_) => MediaKind::Audio,
        MediaStreamTrack::Video(_) => MediaKind::Video,
    }
}

pub struct Handler {
    direction: TransportDirection,
    remote_sdp: RemoteSdp,
    router_rtp_capabilities: RtpCapabilities,
    forced_local_dtls_role: Option<DtlsRole>,
    peer_connection: PeerConnection,
    transceivers: HashMap<String, RtpTransceiver>,
    send_stream_id: String,
    transport_ready: bool,
    closed: bool,
}

impl Handler {
    pub fn new(factory: &PeerConnectionFactory, options: HandlerOptions) -> HandlerResult<Self> {
        let forced_local_dtls_role = options
            .dtls_parameters
            .role
            .filter(|role| *role != DtlsRole::Auto)
            .map(opposite_role);
        let remote_sdp = RemoteSdp::new(RemoteSdpOptions {
            ice_parameters: Some(options.ice_parameters),
            ice_candidates: Some(options.ice_candidates),
            dtls_parameters: Some(options.dtls_parameters),
            plain_rtp_parameters: None,
        })?;
        let peer_connection = factory.create_peer_connection(configuration(options.ice_servers))?;
        Ok(Self {
            direction: options.direction,
            remote_sdp,
            router_rtp_capabilities: options.router_rtp_capabilities,
            forced_local_dtls_role,
            peer_connection,
            transceivers: HashMap::new(),
            send_stream_id: libwebrtc::native::create_random_uuid(),
            transport_ready: false,
            closed: false,
        })
    }

    pub fn peer_connection(&self) -> &PeerConnection {
        &self.peer_connection
    }

    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.peer_connection.close();
    }

    fn assert_open(&self, direction: TransportDirection) -> HandlerResult<()> {
        if self.closed {
            return Err(HandlerError::Closed);
        }
        if self.direction != direction {
            return Err(HandlerError::Mediasoup(MediasoupError::Invalid(format!(
                "method can just be called for handlers with \"{}\" direction",
                if direction == TransportDirection::Send {
                    "send"
                } else {
                    "recv"
                }
            ))));
        }
        Ok(())
    }

    async fn setup_transport(
        &mut self,
        local_sdp: &Value,
        connect: &ConnectTransport,
    ) -> HandlerResult<()> {
        let local_dtls_role = self.forced_local_dtls_role.unwrap_or(DtlsRole::Client);
        let mut dtls_parameters = extract_dtls_parameters(local_sdp)?;
        dtls_parameters.role = Some(local_dtls_role);
        self.remote_sdp
            .update_dtls_role(opposite_role(local_dtls_role));
        connect(dtls_parameters)
            .await
            .map_err(HandlerError::Signaling)?;
        self.transport_ready = true;
        Ok(())
    }

    pub async fn send(
        &mut self,
        track: MediaStreamTrack,
        encodings: &[RtpEncodingParameters],
        codec_options: Option<&ProducerCodecOptions>,
        codec: Option<&RtpCodecCapability>,
        connect: &ConnectTransport,
    ) -> HandlerResult<SendResult> {
        self.assert_open(TransportDirection::Send)?;
        let requested_encodings = simulcast_encodings(encodings);
        let kind = track_kind(&track);
        let media_section = self.remote_sdp.get_next_media_section_idx();
        let transceiver = self.peer_connection.add_transceiver(
            track.clone(),
            RtpTransceiverInit {
                direction: RtpTransceiverDirection::SendOnly,
                stream_ids: vec![self.send_stream_id.clone()],
                send_encodings: requested_encodings.iter().map(native_encoding).collect(),
            },
        )?;
        let offer = self.peer_connection.create_offer(offer_options()).await?;
        let local_sdp = sdp_transform::parse(&offer.to_string());
        if local_sdp
            .get("extmapAllowMixed")
            .is_some_and(|value| !value.is_null())
        {
            self.remote_sdp.set_session_extmap_allow_mixed();
        }
        let native_rtp_capabilities = local_rtp_capabilities(
            &local_sdp,
            &[ExtraHeaderExtension {
                kind,
                uri: ABS_CAPTURE_TIME_URI.to_owned(),
                direction: Some(RtpHeaderExtensionDirection::Sendonly),
            }],
        )?;
        let send_extended_rtp_capabilities = ortc::get_extended_rtp_capabilities(
            &mut native_rtp_capabilities.clone(),
            &mut self.router_rtp_capabilities.clone(),
            false,
        );
        let mut sending_rtp_parameters =
            ortc::get_sending_rtp_parameters(kind, &send_extended_rtp_capabilities);
        sending_rtp_parameters.codecs = ortc::reduce_codecs(&sending_rtp_parameters.codecs, codec)?;
        let mut sending_remote_rtp_parameters =
            ortc::get_sending_remote_rtp_parameters(kind, &send_extended_rtp_capabilities);
        sending_remote_rtp_parameters.codecs =
            ortc::reduce_codecs(&sending_remote_rtp_parameters.codecs, codec)?;
        if !self.transport_ready {
            self.setup_transport(&local_sdp, connect).await?;
        }
        self.peer_connection.set_local_description(offer).await?;
        let local_id = transceiver
            .mid()
            .ok_or_else(|| HandlerError::NotFound("transceiver mid".to_owned()))?;
        sending_rtp_parameters.mid = Some(local_id.clone());
        let offer_media_object = local_sdp
            .get("media")
            .and_then(|media| media.get(media_section.index))
            .cloned()
            .ok_or_else(|| HandlerError::NotFound("offer media section".to_owned()))?;
        sending_rtp_parameters.rtcp.cname = Some(get_cname(&offer_media_object));
        sending_rtp_parameters.msid = Some(format!("{} {}", self.send_stream_id, track.id()));
        sending_rtp_parameters.encodings = sending_encodings(
            requested_encodings,
            &offer_media_object,
            &sending_rtp_parameters.codecs,
        )?;
        self.remote_sdp.send(RemoteSdpSendOptions {
            offer_media_object: &offer_media_object,
            reuse_mid: media_section.reuse_mid.as_deref(),
            offer_rtp_parameters: &mut sending_rtp_parameters,
            answer_rtp_parameters: &sending_remote_rtp_parameters,
            codec_options,
        })?;
        let answer = SessionDescription::parse(&self.remote_sdp.get_sdp(), SdpType::Answer)?;
        self.peer_connection.set_remote_description(answer).await?;
        self.transceivers
            .insert(local_id.clone(), transceiver.clone());
        Ok(SendResult {
            local_id,
            rtp_parameters: sending_rtp_parameters,
            transceiver,
        })
    }

    pub fn set_degradation_preference(
        &self,
        local_id: &str,
        preference: DegradationPreference,
    ) -> HandlerResult<()> {
        let transceiver = self
            .transceivers
            .get(local_id)
            .ok_or_else(|| HandlerError::NotFound("associated RTCRtpTransceiver".to_owned()))?;
        let sender = transceiver.sender();
        let mut parameters = sender.parameters();
        parameters.set_degradation_preference(preference);
        sender.set_parameters(parameters)?;
        Ok(())
    }

    pub async fn stop_sending(&mut self, local_id: &str) -> HandlerResult<()> {
        if self.closed {
            return Ok(());
        }
        self.assert_open(TransportDirection::Send)?;
        let transceiver = self
            .transceivers
            .get(local_id)
            .cloned()
            .ok_or_else(|| HandlerError::NotFound("associated RTCRtpTransceiver".to_owned()))?;
        let sender = transceiver.sender();
        self.peer_connection.remove_track(sender)?;
        let mid = transceiver.mid().unwrap_or_else(|| local_id.to_owned());
        if self.remote_sdp.close_media_section(&mid)? {
            let _ = transceiver.stop();
        }
        let offer = self.peer_connection.create_offer(offer_options()).await?;
        self.peer_connection.set_local_description(offer).await?;
        let answer = SessionDescription::parse(&self.remote_sdp.get_sdp(), SdpType::Answer)?;
        self.peer_connection.set_remote_description(answer).await?;
        self.transceivers.remove(local_id);
        Ok(())
    }

    pub async fn receive(
        &mut self,
        options: ReceiveOptions,
        connect: &ConnectTransport,
    ) -> HandlerResult<ReceiveResult> {
        self.assert_open(TransportDirection::Recv)?;
        let local_id = options
            .rtp_parameters
            .mid
            .clone()
            .unwrap_or_else(|| self.transceivers.len().to_string());
        let stream_id = options
            .stream_id
            .clone()
            .or_else(|| msid_stream_id(options.rtp_parameters.msid.as_deref()))
            .or_else(|| options.rtp_parameters.rtcp.cname.clone())
            .unwrap_or_else(|| "-".to_owned());
        self.remote_sdp.receive(RemoteSdpReceiveOptions {
            mid: &local_id,
            kind: options.kind,
            offer_rtp_parameters: &options.rtp_parameters,
            stream_id: Some(&stream_id),
            track_id: Some(&options.track_id),
        })?;
        let offer = SessionDescription::parse(&self.remote_sdp.get_sdp(), SdpType::Offer)?;
        self.peer_connection.set_remote_description(offer).await?;
        let answer = self
            .peer_connection
            .create_answer(AnswerOptions::default())
            .await?;
        let mut local_sdp = sdp_transform::parse(&answer.to_string());
        if let Some(answer_media_object) = local_sdp
            .get_mut("media")
            .and_then(Value::as_array_mut)
            .and_then(|media| {
                media.iter_mut().find(|media_object| {
                    sdp_transform::string_of(media_object.get("mid")) == local_id
                })
            })
        {
            apply_codec_parameters(&options.rtp_parameters, answer_media_object);
        }
        let answer = SessionDescription::parse(&sdp_transform::write(&local_sdp), SdpType::Answer)?;
        if !self.transport_ready {
            self.setup_transport(&local_sdp, connect).await?;
        }
        self.peer_connection.set_local_description(answer).await?;
        let transceiver = self
            .peer_connection
            .transceivers()
            .into_iter()
            .find(|transceiver| transceiver.mid().as_deref() == Some(local_id.as_str()))
            .ok_or_else(|| HandlerError::NotFound("new RTCRtpTransceiver".to_owned()))?;
        self.transceivers
            .insert(local_id.clone(), transceiver.clone());
        Ok(ReceiveResult {
            local_id,
            track: transceiver.receiver().track(),
            transceiver,
        })
    }

    pub async fn stop_receiving(&mut self, local_ids: &[String]) -> HandlerResult<()> {
        if self.closed {
            return Ok(());
        }
        self.assert_open(TransportDirection::Recv)?;
        for local_id in local_ids {
            let transceiver = self
                .transceivers
                .get(local_id)
                .ok_or_else(|| HandlerError::NotFound("associated RTCRtpTransceiver".to_owned()))?;
            let mid = transceiver.mid().unwrap_or_else(|| local_id.clone());
            self.remote_sdp.close_media_section(&mid)?;
        }
        let offer = SessionDescription::parse(&self.remote_sdp.get_sdp(), SdpType::Offer)?;
        self.peer_connection.set_remote_description(offer).await?;
        let answer = self
            .peer_connection
            .create_answer(AnswerOptions::default())
            .await?;
        self.peer_connection.set_local_description(answer).await?;
        for local_id in local_ids {
            self.transceivers.remove(local_id);
        }
        Ok(())
    }
}
