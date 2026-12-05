use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use futures_util::future::BoxFuture;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection::PeerConnectionState;
use libwebrtc::peer_connection_factory::{IceServer, PeerConnectionFactory};
use libwebrtc::rtp_transceiver::RtpTransceiverDirection;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::{Mutex, watch};

use super::handler::{
    ConnectTransport, Handler, HandlerError, HandlerOptions, HandlerResult, ReceiveOptions,
    TransportDirection, native_rtp_capabilities,
};
use super::ortc;
use super::types::{
    DtlsParameters, IceCandidate, IceParameters, MediaKind, ProducerCodecOptions, RtpCapabilities,
    RtpCodecCapability, RtpEncodingParameters, RtpParameters,
};

pub const PROBATOR_TRACK_ID: &str = "probator";

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum IceServerUrls {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IceServerOptions {
    pub urls: IceServerUrls,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub credential: Option<String>,
}

impl From<IceServerOptions> for IceServer {
    fn from(options: IceServerOptions) -> Self {
        Self {
            urls: match options.urls {
                IceServerUrls::One(url) => vec![url],
                IceServerUrls::Many(urls) => urls,
            },
            username: options.username.unwrap_or_default(),
            password: options.credential.unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransportOptions {
    pub id: String,
    pub ice_parameters: IceParameters,
    pub ice_candidates: Vec<IceCandidate>,
    pub dtls_parameters: DtlsParameters,
    #[serde(default)]
    pub ice_servers: Vec<IceServerOptions>,
}

pub type ProduceRequest = Box<
    dyn Fn(MediaKind, RtpParameters, Value) -> BoxFuture<'static, HandlerResult<String>>
        + Send
        + Sync,
>;

pub struct Producer {
    pub id: String,
    pub local_id: String,
    pub kind: MediaKind,
    pub track: MediaStreamTrack,
    pub rtp_parameters: RtpParameters,
}

impl Producer {
    pub fn pause(&self) {
        self.track.set_enabled(false);
    }

    pub fn resume(&self) {
        self.track.set_enabled(true);
    }
}

pub struct Consumer {
    pub id: String,
    pub local_id: String,
    pub producer_id: String,
    pub kind: MediaKind,
    pub track: Option<MediaStreamTrack>,
    pub rtp_parameters: RtpParameters,
}

pub struct Transport {
    pub id: String,
    direction: TransportDirection,
    handler: Mutex<Handler>,
    connect: ConnectTransport,
    produce: Option<ProduceRequest>,
    recv_rtp_capabilities: RtpCapabilities,
    can_produce_audio: bool,
    can_produce_video: bool,
    probator_created: AtomicBool,
    connection_state: watch::Receiver<PeerConnectionState>,
}

impl Transport {
    pub fn direction(&self) -> TransportDirection {
        self.direction
    }

    pub fn connection_state(&self) -> watch::Receiver<PeerConnectionState> {
        self.connection_state.clone()
    }

    pub async fn produce(
        &self,
        track: MediaStreamTrack,
        encodings: &[RtpEncodingParameters],
        codec_options: Option<&ProducerCodecOptions>,
        codec: Option<&RtpCodecCapability>,
        app_data: Value,
    ) -> HandlerResult<Producer> {
        let kind = match &track {
            MediaStreamTrack::Audio(_) => MediaKind::Audio,
            MediaStreamTrack::Video(_) => MediaKind::Video,
        };
        let can_produce = match kind {
            MediaKind::Audio => self.can_produce_audio,
            MediaKind::Video => self.can_produce_video,
        };
        let Some(produce) = self.produce.as_ref() else {
            return Err(HandlerError::Signaling(
                "not a sending transport".to_owned(),
            ));
        };
        if !can_produce {
            return Err(HandlerError::Signaling(format!(
                "cannot produce {}",
                if kind == MediaKind::Audio {
                    "audio"
                } else {
                    "video"
                }
            )));
        }
        let mut handler = self.handler.lock().await;
        let sent = handler
            .send(
                track.clone(),
                encodings,
                codec_options,
                codec,
                &self.connect,
            )
            .await?;
        let mut rtp_parameters = sent.rtp_parameters;
        let produced = match ortc::validate_and_normalize_rtp_parameters(&mut rtp_parameters) {
            Ok(()) => produce(kind, rtp_parameters.clone(), app_data).await,
            Err(error) => Err(HandlerError::Mediasoup(error)),
        };
        match produced {
            Ok(id) => Ok(Producer {
                id,
                local_id: sent.local_id,
                kind,
                track,
                rtp_parameters,
            }),
            Err(error) => {
                let _ = handler.stop_sending(&sent.local_id).await;
                Err(error)
            }
        }
    }

    pub async fn set_degradation_preference(
        &self,
        producer: &Producer,
        preference: libwebrtc::rtp_parameters::DegradationPreference,
    ) -> HandlerResult<()> {
        self.handler
            .lock()
            .await
            .set_degradation_preference(&producer.local_id, preference)
    }

    pub async fn close_producer(&self, producer: &Producer) -> HandlerResult<()> {
        self.handler
            .lock()
            .await
            .stop_sending(&producer.local_id)
            .await
    }

    pub async fn consume(
        &self,
        id: String,
        producer_id: String,
        kind: MediaKind,
        rtp_parameters: RtpParameters,
    ) -> HandlerResult<Consumer> {
        let mut rtp_parameters = rtp_parameters;
        if !ortc::can_receive(&mut rtp_parameters, &self.recv_rtp_capabilities)? {
            return Err(HandlerError::Signaling(
                "cannot consume this Producer".to_owned(),
            ));
        }
        let mut handler = self.handler.lock().await;
        let received = handler
            .receive(
                ReceiveOptions {
                    track_id: id.clone(),
                    kind,
                    rtp_parameters: rtp_parameters.clone(),
                    stream_id: None,
                },
                &self.connect,
            )
            .await?;
        if kind == MediaKind::Video
            && !self.probator_created.load(Ordering::SeqCst)
            && let Ok(probator_rtp_parameters) =
                ortc::generate_probator_rtp_parameters(&rtp_parameters)
        {
            let probator = handler
                .receive(
                    ReceiveOptions {
                        track_id: PROBATOR_TRACK_ID.to_owned(),
                        kind: MediaKind::Video,
                        rtp_parameters: probator_rtp_parameters,
                        stream_id: None,
                    },
                    &self.connect,
                )
                .await;
            if probator.is_ok() {
                self.probator_created.store(true, Ordering::SeqCst);
            }
        }
        Ok(Consumer {
            id,
            local_id: received.local_id,
            producer_id,
            kind,
            track: received.track,
            rtp_parameters,
        })
    }

    pub async fn close_consumer(&self, consumer: &Consumer) -> HandlerResult<()> {
        self.handler
            .lock()
            .await
            .stop_receiving(std::slice::from_ref(&consumer.local_id))
            .await
    }

    pub async fn close(&self) {
        self.handler.lock().await.close();
    }

    pub async fn stats(&self) -> HandlerResult<Vec<libwebrtc::stats::RtcStats>> {
        let peer_connection = self.handler.lock().await.peer_connection().clone();
        Ok(peer_connection.get_stats().await?)
    }
}

pub struct Device {
    factory: PeerConnectionFactory,
    router_rtp_capabilities: RtpCapabilities,
    recv_rtp_capabilities: RtpCapabilities,
    can_produce_audio: bool,
    can_produce_video: bool,
}

impl Device {
    pub async fn load(
        factory: PeerConnectionFactory,
        router_rtp_capabilities: RtpCapabilities,
    ) -> HandlerResult<Self> {
        let mut router_rtp_capabilities = router_rtp_capabilities;
        ortc::validate_and_normalize_rtp_capabilities(&mut router_rtp_capabilities)?;
        let mut native_recv =
            native_rtp_capabilities(&factory, RtpTransceiverDirection::RecvOnly).await?;
        ortc::validate_and_normalize_rtp_capabilities(&mut native_recv)?;
        let mut native_send =
            native_rtp_capabilities(&factory, RtpTransceiverDirection::SendOnly).await?;
        ortc::validate_and_normalize_rtp_capabilities(&mut native_send)?;
        let recv_extended = ortc::get_extended_rtp_capabilities(
            &mut native_recv,
            &mut router_rtp_capabilities,
            false,
        );
        let mut recv_rtp_capabilities = ortc::get_recv_rtp_capabilities(&recv_extended);
        ortc::validate_and_normalize_rtp_capabilities(&mut recv_rtp_capabilities)?;
        let send_extended = ortc::get_extended_rtp_capabilities(
            &mut native_send,
            &mut router_rtp_capabilities,
            false,
        );
        let mut send_rtp_capabilities = ortc::get_send_rtp_capabilities(&send_extended);
        ortc::validate_and_normalize_rtp_capabilities(&mut send_rtp_capabilities)?;
        Ok(Self {
            factory,
            router_rtp_capabilities,
            can_produce_audio: ortc::can_send(MediaKind::Audio, &send_rtp_capabilities),
            can_produce_video: ortc::can_send(MediaKind::Video, &send_rtp_capabilities),
            recv_rtp_capabilities,
        })
    }

    pub fn recv_rtp_capabilities(&self) -> &RtpCapabilities {
        &self.recv_rtp_capabilities
    }

    pub fn can_produce(&self, kind: MediaKind) -> bool {
        match kind {
            MediaKind::Audio => self.can_produce_audio,
            MediaKind::Video => self.can_produce_video,
        }
    }

    pub fn create_send_transport(
        &self,
        options: TransportOptions,
        connect: ConnectTransport,
        produce: ProduceRequest,
    ) -> HandlerResult<Arc<Transport>> {
        self.create_transport(TransportDirection::Send, options, connect, Some(produce))
    }

    pub fn create_recv_transport(
        &self,
        options: TransportOptions,
        connect: ConnectTransport,
    ) -> HandlerResult<Arc<Transport>> {
        self.create_transport(TransportDirection::Recv, options, connect, None)
    }

    fn create_transport(
        &self,
        direction: TransportDirection,
        options: TransportOptions,
        connect: ConnectTransport,
        produce: Option<ProduceRequest>,
    ) -> HandlerResult<Arc<Transport>> {
        let handler = Handler::new(
            &self.factory,
            HandlerOptions {
                direction,
                ice_parameters: options.ice_parameters,
                ice_candidates: options.ice_candidates,
                dtls_parameters: options.dtls_parameters,
                ice_servers: options
                    .ice_servers
                    .into_iter()
                    .map(IceServer::from)
                    .collect(),
                router_rtp_capabilities: self.router_rtp_capabilities.clone(),
            },
        )?;
        let (state_sender, connection_state) = watch::channel(PeerConnectionState::New);
        handler
            .peer_connection()
            .on_connection_state_change(Some(Box::new(move |state| {
                let _ = state_sender.send(state);
            })));
        Ok(Arc::new(Transport {
            id: options.id,
            direction,
            handler: Mutex::new(handler),
            connect,
            produce,
            recv_rtp_capabilities: self.recv_rtp_capabilities.clone(),
            can_produce_audio: self.can_produce_audio,
            can_produce_video: self.can_produce_video,
            probator_created: AtomicBool::new(false),
            connection_state,
        }))
    }
}
