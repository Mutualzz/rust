use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::ortc::{
    can_receive, can_send, generate_probator_rtp_parameters, get_extended_rtp_capabilities,
    get_recv_rtp_capabilities, get_send_rtp_capabilities, get_sending_remote_rtp_parameters,
    get_sending_rtp_parameters, reduce_codecs, validate_and_normalize_rtp_capabilities,
    validate_and_normalize_rtp_parameters,
};
use super::ortc_utils::{add_header_extension_support, add_nack_support_for_opus};
use super::sdp::common_utils::{
    add_header_extension, apply_codec_parameters, extract_dtls_parameters,
    extract_rtp_capabilities, get_cname,
};
use super::sdp::unified_plan_utils::{add_legacy_simulcast, get_rtp_encodings};
use super::sdp::{
    MediaSectionIndex, RemoteSdp, RemoteSdpOptions, RemoteSdpReceiveOptions, RemoteSdpSendOptions,
};
use super::types::{
    DtlsParameters, DtlsRole, ExtendedRtpCapabilities, ExtraHeaderExtension, IceCandidate,
    IceParameters, MediaKind, PlainRtpParameters, ProducerCodecOptions, RtpCapabilities,
    RtpCodecCapability, RtpEncodingParameters, RtpHeaderExtensionDirection, RtpParameters,
};
use crate::sdp_transform::parse;

const SEND_OFFER_SDP: &str = include_str!("fixtures/sdp/chrome_send_offer.sdp");
const SIMULCAST_OFFER_SDP: &str = include_str!("fixtures/sdp/chrome_simulcast_offer.sdp");
const ANSWER_SDP: &str = include_str!("fixtures/sdp/answer_for_codec_parameters.sdp");
const ROUTER: &str = include_str!("fixtures/router_rtp_capabilities.json");
const ROUTER_NORMALIZED: &str = include_str!("fixtures/router_rtp_capabilities_normalized.json");
const LOCAL_EXTRACTED: &str = include_str!("fixtures/local_capabilities_extracted.json");
const LOCAL_NORMALIZED: &str = include_str!("fixtures/local_capabilities_normalized.json");
const LOCAL: &str = include_str!("fixtures/local_capabilities.json");
const LOCAL_EXTRA: &str = include_str!("fixtures/local_capabilities_extra_extensions.json");
const EXTENDED_REMOTE_ORDER: &str = include_str!("fixtures/extended_remote_order.json");
const EXTENDED_LOCAL_ORDER: &str = include_str!("fixtures/extended_local_order.json");
const RECV_RAW: &str = include_str!("fixtures/recv_rtp_capabilities_raw.json");
const RECV: &str = include_str!("fixtures/recv_rtp_capabilities.json");
const SEND: &str = include_str!("fixtures/send_rtp_capabilities.json");
const CAN_SEND: &str = include_str!("fixtures/can_send.json");
const SENDING: &str = include_str!("fixtures/sending_rtp_parameters.json");
const SENDING_VARIANTS: &str = include_str!("fixtures/sending_remote_rtp_parameters_variants.json");
const REDUCE: &str = include_str!("fixtures/reduce_codecs.json");
const CONSUMERS: &str = include_str!("fixtures/consumers.json");
const SDP_UTILS: &str = include_str!("fixtures/sdp_utils.json");
const APPLY_CODEC_PARAMETERS: &str = include_str!("fixtures/apply_codec_parameters.json");
const TRANSPORT: &str = include_str!("fixtures/transport.json");
const REMOTE_SDP_SEND: &str = include_str!("fixtures/remote_sdp_send.json");
const REMOTE_SDP_RECEIVE: &str = include_str!("fixtures/remote_sdp_receive.json");
const REMOTE_SDP_PLAIN: &str = include_str!("fixtures/remote_sdp_plain.json");

const TRANSPORT_WIDE_CC_URI: &str =
    "http://www.ietf.org/id/draft-holmer-rmcat-transport-wide-cc-extensions-01";
const ABS_SEND_TIME_URI: &str = "http://www.webrtc.org/experiments/rtp-hdrext/abs-send-time";

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).expect("fixture json")
}

fn to_json(value: &impl Serialize) -> Value {
    serde_json::to_value(value).expect("serializable value")
}

fn from_json<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).expect("deserializable fixture")
}

fn sorted_config(config: &str) -> String {
    let mut parts: Vec<&str> = config.split(';').collect();
    parts.sort_unstable();
    parts.join(";")
}

fn normalize_sdp(sdp: &str) -> String {
    sdp.split("\r\n")
        .map(|line| match line.strip_prefix("a=fmtp:") {
            Some(rest) => match rest.split_once(' ') {
                Some((payload, config)) => format!("a=fmtp:{payload} {}", sorted_config(config)),
                None => line.to_owned(),
            },
            None => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

fn normalize_fmtp_values(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if object.contains_key("payload")
                && let Some(Value::String(config)) = object.get_mut("config")
            {
                *config = sorted_config(config);
            }
            for inner in object.values_mut() {
                normalize_fmtp_values(inner);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(normalize_fmtp_values),
        _ => {}
    }
}

fn without_undefined(mut value: Value) -> Value {
    fn strip(value: &mut Value) {
        match value {
            Value::Object(object) => {
                object.retain(|_, inner| !inner.is_null());
                object.values_mut().for_each(strip);
            }
            Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut value);
    value
}

fn assert_sdp_eq(actual: &str, expected: &Value, step: &str) {
    let expected = expected.as_str().expect("sdp string");
    assert_eq!(
        normalize_sdp(actual),
        normalize_sdp(expected),
        "step {step}"
    );
}

fn local_capabilities() -> RtpCapabilities {
    let mut capabilities = extract_rtp_capabilities(&parse(SEND_OFFER_SDP));
    validate_and_normalize_rtp_capabilities(&mut capabilities).expect("valid local capabilities");
    add_nack_support_for_opus(&mut capabilities);
    capabilities
}

fn router_capabilities() -> RtpCapabilities {
    let mut capabilities: RtpCapabilities = from_json(&fixture(ROUTER));
    validate_and_normalize_rtp_capabilities(&mut capabilities).expect("valid router capabilities");
    capabilities
}

fn send_extended() -> ExtendedRtpCapabilities {
    get_extended_rtp_capabilities(&mut local_capabilities(), &mut router_capabilities(), true)
}

fn recv_capabilities() -> RtpCapabilities {
    let extended =
        get_extended_rtp_capabilities(&mut local_capabilities(), &mut router_capabilities(), false);
    let mut capabilities = get_recv_rtp_capabilities(&extended);
    validate_and_normalize_rtp_capabilities(&mut capabilities).expect("valid recv capabilities");
    capabilities
}

fn send_capabilities() -> RtpCapabilities {
    let mut capabilities = get_send_rtp_capabilities(&send_extended());
    validate_and_normalize_rtp_capabilities(&mut capabilities).expect("valid send capabilities");
    capabilities
}

fn find_capability(capabilities: &RtpCapabilities, mime_type: &str) -> RtpCodecCapability {
    capabilities
        .codecs
        .iter()
        .find(|codec| codec.mime_type.eq_ignore_ascii_case(mime_type))
        .cloned()
        .expect("capability codec")
}

#[test]
fn extract_rtp_capabilities_matches_javascript() {
    let mut capabilities = extract_rtp_capabilities(&parse(SEND_OFFER_SDP));
    assert_eq!(
        without_undefined(to_json(&capabilities)),
        fixture(LOCAL_EXTRACTED)
    );
    validate_and_normalize_rtp_capabilities(&mut capabilities).expect("valid");
    assert_eq!(to_json(&capabilities), fixture(LOCAL_NORMALIZED));
    add_nack_support_for_opus(&mut capabilities);
    assert_eq!(to_json(&capabilities), fixture(LOCAL));
}

#[test]
fn add_header_extension_support_matches_javascript() {
    let mut capabilities = local_capabilities();
    let uri = "http://www.webrtc.org/experiments/rtp-hdrext/abs-capture-time";
    for extension in [
        ExtraHeaderExtension {
            kind: MediaKind::Audio,
            uri: uri.to_owned(),
            direction: Some(RtpHeaderExtensionDirection::Sendrecv),
        },
        ExtraHeaderExtension {
            kind: MediaKind::Video,
            uri: uri.to_owned(),
            direction: Some(RtpHeaderExtensionDirection::Sendrecv),
        },
        ExtraHeaderExtension {
            kind: MediaKind::Audio,
            uri: "urn:ietf:params:rtp-hdrext:ssrc-audio-level".to_owned(),
            direction: None,
        },
        ExtraHeaderExtension {
            kind: MediaKind::Video,
            uri: "urn:mediasoup:params:rtp-hdrext:packet-id".to_owned(),
            direction: None,
        },
    ] {
        add_header_extension_support(&mut capabilities, &extension);
    }
    assert_eq!(to_json(&capabilities), fixture(LOCAL_EXTRA));
}

#[test]
fn router_capabilities_normalize_like_javascript() {
    assert_eq!(to_json(&router_capabilities()), fixture(ROUTER_NORMALIZED));
}

#[test]
fn extended_capabilities_match_javascript() {
    for (prefer_local, expected) in [(false, EXTENDED_REMOTE_ORDER), (true, EXTENDED_LOCAL_ORDER)] {
        let expected = fixture(expected);
        let mut local = local_capabilities();
        let mut remote = router_capabilities();
        let extended = get_extended_rtp_capabilities(&mut local, &mut remote, prefer_local);
        assert_eq!(
            to_json(&extended),
            expected["extended"],
            "prefer local {prefer_local}"
        );
        assert_eq!(
            to_json(&local),
            expected["localAfter"],
            "prefer local {prefer_local}"
        );
        assert_eq!(
            to_json(&remote),
            expected["remoteAfter"],
            "prefer local {prefer_local}"
        );
    }
}

#[test]
fn recv_and_send_capabilities_match_javascript() {
    let extended =
        get_extended_rtp_capabilities(&mut local_capabilities(), &mut router_capabilities(), false);
    assert_eq!(
        to_json(&get_recv_rtp_capabilities(&extended)),
        fixture(RECV_RAW)
    );
    assert_eq!(to_json(&recv_capabilities()), fixture(RECV));
    let send = send_capabilities();
    assert_eq!(to_json(&send), fixture(SEND));
    let expected = fixture(CAN_SEND);
    assert_eq!(
        Value::Bool(can_send(MediaKind::Audio, &send)),
        expected["audio"]
    );
    assert_eq!(
        Value::Bool(can_send(MediaKind::Video, &send)),
        expected["video"]
    );
    assert_eq!(
        Value::Bool(can_send(MediaKind::Audio, &RtpCapabilities::default())),
        expected["emptyAudio"]
    );
}

#[test]
fn sending_rtp_parameters_match_javascript() {
    let extended = send_extended();
    let expected = fixture(SENDING);
    assert_eq!(
        to_json(&get_sending_rtp_parameters(MediaKind::Audio, &extended)),
        expected["audio"]
    );
    assert_eq!(
        to_json(&get_sending_rtp_parameters(MediaKind::Video, &extended)),
        expected["video"]
    );
    assert_eq!(
        to_json(&get_sending_remote_rtp_parameters(
            MediaKind::Audio,
            &extended
        )),
        expected["remoteAudio"]
    );
    assert_eq!(
        to_json(&get_sending_remote_rtp_parameters(
            MediaKind::Video,
            &extended
        )),
        expected["remoteVideo"]
    );

    let variants = fixture(SENDING_VARIANTS);
    let mut without_transport_cc = extended.clone();
    without_transport_cc
        .header_extensions
        .retain(|extension| extension.uri != TRANSPORT_WIDE_CC_URI);
    let mut without_congestion = without_transport_cc.clone();
    without_congestion
        .header_extensions
        .retain(|extension| extension.uri != ABS_SEND_TIME_URI);
    assert_eq!(
        to_json(&get_sending_remote_rtp_parameters(
            MediaKind::Video,
            &without_transport_cc
        )),
        variants["absSendTimeOnly"]
    );
    assert_eq!(
        to_json(&get_sending_remote_rtp_parameters(
            MediaKind::Video,
            &without_congestion
        )),
        variants["noCongestionControl"]
    );
}

#[test]
fn reduce_codecs_matches_javascript() {
    let extended = send_extended();
    let expected = fixture(REDUCE);
    let send = send_capabilities();
    let h264 = find_capability(&send, "video/h264");
    let vp9 = find_capability(&send, "video/vp9");
    assert_eq!(to_json(&h264), expected["h264Capability"]);
    assert_eq!(to_json(&vp9), expected["vp9Capability"]);
    let video = get_sending_rtp_parameters(MediaKind::Video, &extended).codecs;
    let audio = get_sending_rtp_parameters(MediaKind::Audio, &extended).codecs;
    assert_eq!(
        to_json(&reduce_codecs(&video, None).expect("first")),
        expected["first"]
    );
    assert_eq!(
        to_json(&reduce_codecs(&audio, None).expect("first audio")),
        expected["firstAudio"]
    );
    assert_eq!(
        to_json(&reduce_codecs(&video, Some(&h264)).expect("h264")),
        expected["h264"]
    );
    assert_eq!(
        to_json(&reduce_codecs(&video, Some(&vp9)).expect("vp9")),
        expected["vp9"]
    );
    let error = reduce_codecs(&audio, Some(&h264)).expect_err("no match");
    assert_eq!(Value::String(error.message().to_owned()), expected["error"]);
}

#[test]
fn rtp_parameters_validation_and_probator_match_javascript() {
    let expected = fixture(CONSUMERS);
    let recv = recv_capabilities();

    let mut bare: RtpParameters = from_json(&expected["bare"]);
    validate_and_normalize_rtp_parameters(&mut bare).expect("valid bare parameters");
    assert_eq!(to_json(&bare), expected["bareNormalized"]);

    let mut audio: RtpParameters = from_json(&expected["audio"]);
    assert_eq!(
        Value::Bool(can_receive(&mut audio, &recv).expect("audio")),
        expected["canReceiveAudio"]
    );
    assert_eq!(to_json(&audio), expected["audioNormalized"]);
    let mut video: RtpParameters = from_json(&expected["video"]);
    assert_eq!(
        Value::Bool(can_receive(&mut video, &recv).expect("video")),
        expected["canReceiveVideo"]
    );
    let mut unknown: RtpParameters = from_json(&expected["video"]);
    unknown.codecs[0].payload_type = 99;
    assert_eq!(
        Value::Bool(can_receive(&mut unknown, &recv).expect("unknown")),
        expected["canReceiveUnknown"]
    );
    let mut empty = RtpParameters::default();
    assert_eq!(
        Value::Bool(can_receive(&mut empty, &recv).expect("empty")),
        expected["canReceiveEmpty"]
    );

    let video: RtpParameters = from_json(&expected["video"]);
    assert_eq!(
        to_json(&generate_probator_rtp_parameters(&video).expect("probator")),
        expected["probator"]
    );
}

#[test]
fn sdp_utils_match_javascript() {
    let expected = fixture(SDP_UTILS);
    let offer = parse(SEND_OFFER_SDP);
    let audio_offer = &offer["media"][0];
    let video_offer = &offer["media"][1];
    assert_eq!(
        to_json(&extract_dtls_parameters(&offer).expect("dtls")),
        expected["dtls"]
    );
    assert_eq!(
        Value::String(get_cname(audio_offer)),
        expected["audioCname"]
    );
    assert_eq!(
        Value::String(get_cname(video_offer)),
        expected["videoCname"]
    );

    let extended = send_extended();
    let video_codecs = reduce_codecs(
        &get_sending_rtp_parameters(MediaKind::Video, &extended).codecs,
        None,
    )
    .expect("video codecs");
    let audio_codecs = reduce_codecs(
        &get_sending_rtp_parameters(MediaKind::Audio, &extended).codecs,
        None,
    )
    .expect("audio codecs");
    assert_eq!(
        to_json(&get_rtp_encodings(audio_offer, &audio_codecs).expect("audio encodings")),
        expected["audioEncodings"]
    );
    assert_eq!(
        to_json(&get_rtp_encodings(video_offer, &video_codecs).expect("video encodings")),
        expected["videoEncodings"]
    );
    assert_eq!(
        to_json(&get_rtp_encodings(video_offer, &video_codecs[..1]).expect("single codec")),
        expected["videoEncodingsSingleCodec"]
    );

    let mut legacy = video_offer.clone();
    add_legacy_simulcast(&mut legacy, 3).expect("legacy simulcast");
    assert_eq!(legacy, expected["legacySimulcast"]);
    assert!(add_legacy_simulcast(&mut video_offer.clone(), 1).is_err());
    assert!(get_rtp_encodings(&serde_json::json!({}), &video_codecs).is_err());
}

#[test]
fn apply_codec_parameters_matches_javascript() {
    let expected = fixture(APPLY_CODEC_PARAMETERS);
    let consumers = fixture(CONSUMERS);
    let stereo: RtpParameters = from_json(&consumers["audio"]);
    let mut mono = stereo.clone();
    mono.codecs[0]
        .parameters
        .insert("sprop-stereo".to_owned(), Value::from(0));
    let mut answer = parse(ANSWER_SDP);
    apply_codec_parameters(&stereo, &mut answer["media"][0]);
    apply_codec_parameters(&mono, &mut answer["media"][1]);
    let mut actual_media = answer["media"].clone();
    let mut expected_media = expected["answerMedia"].clone();
    normalize_fmtp_values(&mut actual_media);
    normalize_fmtp_values(&mut expected_media);
    assert_eq!(actual_media, expected_media);

    let mut video_offer = parse(SEND_OFFER_SDP)["media"][1].clone();
    add_header_extension(
        &mut video_offer,
        "http://www.webrtc.org/experiments/rtp-hdrext/abs-capture-time",
        15,
    );
    assert_eq!(video_offer["ext"], expected["addHeaderExtension"]);
    let mut empty = serde_json::json!({ "type": "audio" });
    add_header_extension(&mut empty, "urn:x", 1);
    assert_eq!(empty, expected["addHeaderExtensionEmpty"]);
}

struct TransportFixture {
    ice_parameters: IceParameters,
    ice_candidates: Vec<IceCandidate>,
    dtls_parameters: DtlsParameters,
}

fn transport_fixture() -> TransportFixture {
    let transport = fixture(TRANSPORT);
    TransportFixture {
        ice_parameters: from_json(&transport["iceParameters"]),
        ice_candidates: from_json(&transport["iceCandidates"]),
        dtls_parameters: from_json(&transport["dtlsParameters"]),
    }
}

fn assert_index(actual: &MediaSectionIndex, expected: &Value, step: &str) {
    assert_eq!(Value::from(actual.index), expected["idx"], "step {step}");
    assert_eq!(
        actual.reuse_mid.clone().map_or(Value::Null, Value::String),
        expected.get("reuseMid").cloned().unwrap_or(Value::Null),
        "step {step}"
    );
}

#[test]
fn remote_sdp_send_flow_matches_javascript() {
    let expected = fixture(REMOTE_SDP_SEND);
    let steps = expected["steps"].as_array().expect("steps");
    let transport = transport_fixture();
    let extended = send_extended();
    let send = send_capabilities();
    let h264 = find_capability(&send, "video/h264");
    let offer = parse(SEND_OFFER_SDP);
    let simulcast_offer = parse(SIMULCAST_OFFER_SDP);
    let mut remote_sdp = RemoteSdp::new(RemoteSdpOptions {
        ice_parameters: Some(transport.ice_parameters),
        ice_candidates: Some(transport.ice_candidates),
        dtls_parameters: Some(transport.dtls_parameters),
        plain_rtp_parameters: None,
    })
    .expect("remote sdp");
    let mut step_index = 0;
    let mut check = |remote_sdp: &mut RemoteSdp, name: &str| -> Value {
        let step = steps[step_index].clone();
        step_index += 1;
        assert_eq!(step["name"], Value::String(name.to_owned()));
        assert_sdp_eq(&remote_sdp.get_sdp(), &step["sdp"], name);
        step
    };

    let send_media = |remote_sdp: &mut RemoteSdp,
                      offer_media: &Value,
                      kind: MediaKind,
                      capability: Option<&RtpCodecCapability>,
                      codec_options: Option<&ProducerCodecOptions>|
     -> (MediaSectionIndex, RtpParameters) {
        let index = remote_sdp.get_next_media_section_idx();
        let mut sending = get_sending_rtp_parameters(kind, &extended);
        sending.codecs = reduce_codecs(&sending.codecs, capability).expect("sending codecs");
        let mut remote = get_sending_remote_rtp_parameters(kind, &extended);
        remote.codecs = reduce_codecs(&remote.codecs, capability).expect("remote codecs");
        remote_sdp
            .send(RemoteSdpSendOptions {
                offer_media_object: offer_media,
                reuse_mid: index.reuse_mid.as_deref(),
                offer_rtp_parameters: &mut sending,
                answer_rtp_parameters: &remote,
                codec_options,
            })
            .expect("send");
        (index, sending)
    };

    let audio_options = ProducerCodecOptions {
        opus_stereo: Some(true),
        opus_fec: Some(true),
        opus_dtx: Some(true),
        opus_max_playback_rate: Some(48000),
        opus_max_average_bitrate: Some(128_000),
        opus_ptime: Some(20),
        ..ProducerCodecOptions::default()
    };
    let (index, sending) = send_media(
        &mut remote_sdp,
        &offer["media"][0],
        MediaKind::Audio,
        None,
        Some(&audio_options),
    );
    let step = check(&mut remote_sdp, "sendAudio");
    assert_index(&index, &step["index"], "sendAudio");
    assert_eq!(to_json(&sending), step["offerRtpParameters"]);

    let video_options = ProducerCodecOptions {
        video_google_start_bitrate: Some(1000),
        video_google_max_bitrate: Some(3000),
        video_google_min_bitrate: Some(100),
        ..ProducerCodecOptions::default()
    };
    let (index, sending) = send_media(
        &mut remote_sdp,
        &offer["media"][1],
        MediaKind::Video,
        None,
        Some(&video_options),
    );
    let step = check(&mut remote_sdp, "sendVideo");
    assert_index(&index, &step["index"], "sendVideo");
    assert_eq!(to_json(&sending), step["offerRtpParameters"]);

    remote_sdp.pause_media_section("1").expect("pause");
    check(&mut remote_sdp, "pauseVideo");
    remote_sdp
        .resume_sending_media_section("1")
        .expect("resume");
    check(&mut remote_sdp, "resumeVideo");
    let closed = remote_sdp.close_media_section("1").expect("close video");
    let step = check(&mut remote_sdp, "closeVideo");
    assert_eq!(Value::Bool(closed), step["closed"]);
    let closed = remote_sdp.close_media_section("0").expect("close first");
    let step = check(&mut remote_sdp, "closeFirst");
    assert_eq!(Value::Bool(closed), step["closed"]);

    let mut reused_offer = offer["media"][1].clone();
    reused_offer["mid"] = Value::String("2".to_owned());
    let (index, sending) = send_media(
        &mut remote_sdp,
        &reused_offer,
        MediaKind::Video,
        Some(&h264),
        None,
    );
    let step = check(&mut remote_sdp, "sendH264Reusing");
    assert_index(&index, &step["index"], "sendH264Reusing");
    assert_eq!(to_json(&sending), step["offerRtpParameters"]);

    let empty_options = ProducerCodecOptions::default();
    let (index, sending) = send_media(
        &mut remote_sdp,
        &simulcast_offer["media"][0],
        MediaKind::Video,
        None,
        Some(&empty_options),
    );
    let step = check(&mut remote_sdp, "sendSimulcast");
    assert_index(&index, &step["index"], "sendSimulcast");
    assert_eq!(to_json(&sending), step["offerRtpParameters"]);

    let encodings = [
        RtpEncodingParameters {
            rid: Some("r0".to_owned()),
            active: Some(true),
            ..RtpEncodingParameters::default()
        },
        RtpEncodingParameters {
            rid: Some("r1".to_owned()),
            active: Some(false),
            ..RtpEncodingParameters::default()
        },
        RtpEncodingParameters {
            active: Some(true),
            ..RtpEncodingParameters::default()
        },
    ];
    remote_sdp
        .mux_media_section_simulcast("3", &encodings)
        .expect("mux simulcast");
    check(&mut remote_sdp, "muxSimulcast");

    remote_sdp.update_ice_parameters(IceParameters {
        username_fragment: "newufrag".to_owned(),
        password: "newpassword".to_owned(),
        ice_lite: None,
    });
    remote_sdp.update_dtls_role(DtlsRole::Client);
    remote_sdp.set_session_extmap_allow_mixed();
    let next_index = remote_sdp.get_next_media_section_idx();
    let step = check(&mut remote_sdp, "updateIceAndDtls");
    assert_index(&next_index, &step["index"], "updateIceAndDtls");
    assert_eq!(step_index, steps.len());

    let error = remote_sdp
        .pause_media_section("nope")
        .expect_err("missing mid");
    assert_eq!(
        Value::String(error.message().to_owned()),
        expected["missingError"]
    );
}

#[test]
fn remote_sdp_receive_flow_matches_javascript() {
    let expected = fixture(REMOTE_SDP_RECEIVE);
    let steps = expected["steps"].as_array().expect("steps");
    let consumers = fixture(CONSUMERS);
    let audio: RtpParameters = from_json(&consumers["audio"]);
    let video: RtpParameters = from_json(&consumers["video"]);
    let transport = transport_fixture();
    let mut remote_sdp = RemoteSdp::new(RemoteSdpOptions {
        ice_parameters: Some(IceParameters {
            username_fragment: "recvufrag".to_owned(),
            password: "recvpassword".to_owned(),
            ice_lite: Some(true),
        }),
        ice_candidates: Some(transport.ice_candidates[..1].to_vec()),
        dtls_parameters: Some(transport.dtls_parameters),
        plain_rtp_parameters: None,
    })
    .expect("remote sdp");
    let mut step_index = 0;
    let mut check = |remote_sdp: &mut RemoteSdp, name: &str| {
        let step = &steps[step_index];
        step_index += 1;
        assert_eq!(step["name"], Value::String(name.to_owned()));
        assert_sdp_eq(&remote_sdp.get_sdp(), &step["sdp"], name);
    };
    let receive = |remote_sdp: &mut RemoteSdp,
                   mid: &str,
                   kind: MediaKind,
                   parameters: &RtpParameters,
                   stream_id: Option<&str>,
                   track_id: Option<&str>| {
        remote_sdp
            .receive(RemoteSdpReceiveOptions {
                mid,
                kind,
                offer_rtp_parameters: parameters,
                stream_id,
                track_id,
            })
            .expect("receive");
    };

    receive(
        &mut remote_sdp,
        "0",
        MediaKind::Audio,
        &audio,
        Some("stream-a"),
        Some("consumer-audio"),
    );
    check(&mut remote_sdp, "receiveAudio");
    receive(
        &mut remote_sdp,
        "1",
        MediaKind::Video,
        &video,
        Some("stream-a"),
        Some("consumer-video"),
    );
    check(&mut remote_sdp, "receiveVideo");
    let probator = generate_probator_rtp_parameters(&video).expect("probator");
    receive(
        &mut remote_sdp,
        "probator",
        MediaKind::Video,
        &probator,
        Some("probator"),
        Some("probator"),
    );
    check(&mut remote_sdp, "receiveProbator");
    remote_sdp.update_dtls_role(DtlsRole::Server);
    check(&mut remote_sdp, "updateDtlsRole");
    remote_sdp.pause_media_section("0").expect("pause");
    check(&mut remote_sdp, "pauseAudio");
    remote_sdp
        .resume_receiving_media_section("0")
        .expect("resume");
    check(&mut remote_sdp, "resumeAudio");
    assert!(remote_sdp.close_media_section("1").expect("close"));
    check(&mut remote_sdp, "closeVideo");
    let mut next = video.clone();
    next.mid = Some("3".to_owned());
    next.encodings = vec![RtpEncodingParameters {
        ssrc: Some(99_887_766),
        ..RtpEncodingParameters::default()
    }];
    next.rtcp = Default::default();
    receive(
        &mut remote_sdp,
        "3",
        MediaKind::Video,
        &next,
        None,
        Some("consumer-video-2"),
    );
    check(&mut remote_sdp, "receiveReusingVideo");
    remote_sdp
        .disable_media_section("probator")
        .expect("disable");
    check(&mut remote_sdp, "disableProbator");
    receive(
        &mut remote_sdp,
        "4",
        MediaKind::Audio,
        &audio,
        Some("stream-b"),
        Some("consumer-audio-2"),
    );
    check(&mut remote_sdp, "receiveAnotherAudio");
    assert_eq!(step_index, steps.len());
}

#[test]
fn remote_sdp_plain_rtp_matches_javascript() {
    let expected = fixture(REMOTE_SDP_PLAIN);
    let audio: RtpParameters = from_json(&fixture(CONSUMERS)["audio"]);
    let mut remote_sdp = RemoteSdp::new(RemoteSdpOptions {
        plain_rtp_parameters: Some(PlainRtpParameters {
            ip: "192.0.2.5".to_owned(),
            ip_version: 4,
            port: 41000,
        }),
        ..RemoteSdpOptions::default()
    })
    .expect("remote sdp");
    remote_sdp
        .receive(RemoteSdpReceiveOptions {
            mid: "0",
            kind: MediaKind::Audio,
            offer_rtp_parameters: &audio,
            stream_id: Some("s"),
            track_id: Some("t"),
        })
        .expect("receive");
    assert_sdp_eq(&remote_sdp.get_sdp(), &expected["sdp"], "plain");
}
