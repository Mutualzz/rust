use std::sync::{Arc, Mutex};

use libwebrtc::audio_source::AudioSourceOptions;
use libwebrtc::audio_source::native::NativeAudioSource;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::video_source::VideoResolution;
use libwebrtc::video_source::native::NativeVideoSource;
use serde_json::{Value, json};

use super::handler::ConnectTransport;
use super::transport::{Device, ProduceRequest, TransportOptions};
use super::types::{
    DtlsParameters, DtlsRole, MediaKind, ProducerCodecOptions, RtpCapabilities, RtpParameters,
};
use crate::camera::CameraResolution;
use crate::session::camera_encodings;

const ROUTER: &str = include_str!("fixtures/router_rtp_capabilities.json");
const TRANSPORT: &str = include_str!("fixtures/transport.json");
const CONSUMERS: &str = include_str!("fixtures/consumers.json");

fn transport_options(id: &str) -> TransportOptions {
    let mut options: Value = serde_json::from_str(TRANSPORT).expect("transport fixture");
    options["id"] = json!(id);
    serde_json::from_value(options).expect("transport options")
}

fn recording_connect() -> (ConnectTransport, Arc<Mutex<Vec<DtlsParameters>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = calls.clone();
    let connect: ConnectTransport = Box::new(move |dtls_parameters| {
        recorded.lock().expect("calls").push(dtls_parameters);
        Box::pin(async { Ok(()) })
    });
    (connect, calls)
}

async fn load_device() -> Device {
    let router: RtpCapabilities = serde_json::from_str(ROUTER).expect("router fixture");
    Device::load(PeerConnectionFactory::default(), router)
        .await
        .expect("device loads")
}

#[tokio::test]
async fn device_loads_from_native_libwebrtc_capabilities() {
    let device = load_device().await;
    assert!(device.can_produce(MediaKind::Audio));
    assert!(device.can_produce(MediaKind::Video));
    assert!(
        device
            .recv_rtp_capabilities()
            .codecs
            .iter()
            .any(|codec| codec.mime_type.eq_ignore_ascii_case("audio/opus"))
    );
}

#[tokio::test]
async fn send_transport_produces_audio_with_a_dtls_client_role() {
    let factory = PeerConnectionFactory::default();
    let router: RtpCapabilities = serde_json::from_str(ROUTER).expect("router fixture");
    let device = Device::load(factory.clone(), router)
        .await
        .expect("device loads");
    let (connect, connect_calls) = recording_connect();
    let produced = Arc::new(Mutex::new(Vec::<(MediaKind, RtpParameters, Value)>::new()));
    let recorded = produced.clone();
    let produce: ProduceRequest = Box::new(move |kind, rtp_parameters, app_data| {
        recorded
            .lock()
            .expect("produced")
            .push((kind, rtp_parameters, app_data));
        Box::pin(async { Ok("producer-1".to_owned()) })
    });
    let transport = device
        .create_send_transport(transport_options("send-transport"), connect, produce)
        .expect("send transport");
    let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
    let track = MediaStreamTrack::Audio(factory.create_audio_track("mic", source));
    let producer = transport
        .produce(
            track,
            &[],
            Some(&ProducerCodecOptions {
                opus_stereo: Some(false),
                opus_dtx: Some(true),
                ..ProducerCodecOptions::default()
            }),
            None,
            json!({ "mediaKind": "audio" }),
        )
        .await
        .expect("produce");
    assert_eq!(producer.id, "producer-1");
    assert_eq!(producer.rtp_parameters.mid.as_deref(), Some("0"));
    assert!(
        producer.rtp_parameters.codecs[0]
            .mime_type
            .eq_ignore_ascii_case("audio/opus")
    );
    assert!(producer.rtp_parameters.encodings[0].ssrc.is_some());
    assert_eq!(
        producer.rtp_parameters.codecs[0].parameters.get("usedtx"),
        Some(&json!(1))
    );
    {
        let connect_calls = connect_calls.lock().expect("calls");
        assert_eq!(connect_calls.len(), 1);
        assert_eq!(connect_calls[0].role, Some(DtlsRole::Client));
    }
    assert_eq!(
        produced.lock().expect("produced")[0].2,
        json!({ "mediaKind": "audio" })
    );
    transport
        .close_producer(&producer)
        .await
        .expect("close producer");
    transport.close().await;
}

#[tokio::test]
async fn send_transport_produces_simulcast_video() {
    let factory = PeerConnectionFactory::default();
    let router: RtpCapabilities = serde_json::from_str(ROUTER).expect("router fixture");
    let device = Device::load(factory.clone(), router)
        .await
        .expect("device loads");
    let (connect, _connect_calls) = recording_connect();
    let produce: ProduceRequest = Box::new(move |_kind, _rtp_parameters, _app_data| {
        Box::pin(async { Ok("producer-1".to_owned()) })
    });
    let transport = device
        .create_send_transport(transport_options("send-transport"), connect, produce)
        .expect("send transport");
    let source = NativeVideoSource::new(
        VideoResolution {
            width: 1280,
            height: 720,
        },
        false,
    );
    let track = MediaStreamTrack::Video(factory.create_video_track("camera", source));
    let encodings = camera_encodings(CameraResolution {
        width: 1280,
        height: 720,
    });
    let producer = transport
        .produce(
            track,
            &encodings,
            Some(&ProducerCodecOptions {
                video_google_start_bitrate: Some(1000),
                ..ProducerCodecOptions::default()
            }),
            None,
            json!({ "mediaKind": "camera" }),
        )
        .await
        .expect("produce");
    let sent = serde_json::to_value(&producer.rtp_parameters.encodings).expect("encodings");
    assert_eq!(
        sent.as_array().expect("array").len(),
        3,
        "one encoding per layer"
    );
    for (index, encoding) in sent.as_array().expect("array").iter().enumerate() {
        assert_eq!(encoding["rid"], json!(format!("r{index}")));
        assert_eq!(encoding["scalabilityMode"], json!("L1T3"));
        assert!(encoding.get("ssrc").is_none());
    }
    assert!(
        producer
            .rtp_parameters
            .header_extensions
            .iter()
            .any(|extension| extension.uri == "urn:ietf:params:rtp-hdrext:sdes:rtp-stream-id")
    );
    transport
        .close_producer(&producer)
        .await
        .expect("close producer");
    transport.close().await;
}

#[tokio::test]
async fn recv_transport_consumes_audio_and_returns_a_track() {
    let device = load_device().await;
    let (connect, connect_calls) = recording_connect();
    let transport = device
        .create_recv_transport(transport_options("recv-transport"), connect)
        .expect("recv transport");
    let consumers: Value = serde_json::from_str(CONSUMERS).expect("consumers fixture");
    let rtp_parameters: RtpParameters =
        serde_json::from_value(consumers["audio"].clone()).expect("audio consumer parameters");
    let consumer = transport
        .consume(
            "consumer-1".to_owned(),
            "producer-1".to_owned(),
            MediaKind::Audio,
            rtp_parameters,
        )
        .await
        .expect("consume");
    assert!(matches!(consumer.track, Some(MediaStreamTrack::Audio(_))));
    assert_eq!(connect_calls.lock().expect("calls").len(), 1);
    transport
        .close_consumer(&consumer)
        .await
        .expect("close consumer");
    transport.close().await;
}
