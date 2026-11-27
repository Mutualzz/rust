use serde_json::Value;

use super::h264;
use super::js::{defined, is_rtx_mime_type, mime_type_parts, number_equals, strict_equals};
use super::types::{
    ExtendedRtpCapabilities, ExtendedRtpCodecCapability, ExtendedRtpHeaderExtension, MediaKind,
    Parameters, RtcpFeedback, RtcpParameters, RtpCapabilities, RtpCodecCapability,
    RtpCodecParameters, RtpEncodingParameters, RtpHeaderExtension, RtpHeaderExtensionDirection,
    RtpHeaderExtensionParameters, RtpParameters,
};
use super::{MediasoupError, MediasoupResult};

pub const RTP_PROBATOR_MID: &str = "probator";
pub const RTP_PROBATOR_SSRC: u32 = 1234;
pub const RTP_PROBATOR_CODEC_PAYLOAD_TYPE: u8 = 127;

const TRANSPORT_WIDE_CC_URI: &str =
    "http://www.ietf.org/id/draft-holmer-rmcat-transport-wide-cc-extensions-01";
const ABS_SEND_TIME_URI: &str = "http://www.webrtc.org/experiments/rtp-hdrext/abs-send-time";

pub(crate) trait CodecDescription {
    fn mime_type(&self) -> &str;
    fn clock_rate(&self) -> u32;
    fn channels(&self) -> Option<u8>;
    fn parameters(&self) -> &Parameters;
    fn parameters_mut(&mut self) -> &mut Parameters;
}

impl CodecDescription for RtpCodecCapability {
    fn mime_type(&self) -> &str {
        &self.mime_type
    }

    fn clock_rate(&self) -> u32 {
        self.clock_rate
    }

    fn channels(&self) -> Option<u8> {
        self.channels
    }

    fn parameters(&self) -> &Parameters {
        &self.parameters
    }

    fn parameters_mut(&mut self) -> &mut Parameters {
        &mut self.parameters
    }
}

impl CodecDescription for RtpCodecParameters {
    fn mime_type(&self) -> &str {
        &self.mime_type
    }

    fn clock_rate(&self) -> u32 {
        self.clock_rate
    }

    fn channels(&self) -> Option<u8> {
        self.channels
    }

    fn parameters(&self) -> &Parameters {
        &self.parameters
    }

    fn parameters_mut(&mut self) -> &mut Parameters {
        &mut self.parameters
    }
}

enum ProfileLevelIdUpdate {
    Keep,
    Set(String),
    Remove,
}

pub fn validate_and_normalize_rtp_capabilities(
    capabilities: &mut RtpCapabilities,
) -> MediasoupResult<()> {
    for codec in &mut capabilities.codecs {
        validate_and_normalize_rtp_codec_capability(codec)?;
    }
    for extension in &mut capabilities.header_extensions {
        validate_and_normalize_rtp_header_extension(extension)?;
    }
    Ok(())
}

pub fn validate_and_normalize_rtp_parameters(
    parameters: &mut RtpParameters,
) -> MediasoupResult<()> {
    for codec in &mut parameters.codecs {
        validate_and_normalize_rtp_codec_parameters(codec)?;
    }
    for extension in &mut parameters.header_extensions {
        validate_rtp_header_extension_parameters(extension)?;
    }
    for encoding in &mut parameters.encodings {
        validate_and_normalize_rtp_encoding_parameters(encoding);
    }
    validate_and_normalize_rtcp_parameters(&mut parameters.rtcp);
    Ok(())
}

pub fn get_extended_rtp_capabilities(
    local_capabilities: &mut RtpCapabilities,
    remote_capabilities: &mut RtpCapabilities,
    prefer_local_codecs_order: bool,
) -> ExtendedRtpCapabilities {
    let mut extended = ExtendedRtpCapabilities::default();
    if prefer_local_codecs_order {
        for local_index in 0..local_capabilities.codecs.len() {
            if is_rtx_codec(Some(&local_capabilities.codecs[local_index])) {
                continue;
            }
            let Some(remote_index) =
                find_and_apply_match(&mut remote_capabilities.codecs, |remote_codec| {
                    match_codecs(remote_codec, &local_capabilities.codecs[local_index], true)
                })
            else {
                continue;
            };
            let local_codec = &mut local_capabilities.codecs[local_index];
            let remote_codec = &remote_capabilities.codecs[remote_index];
            sync_profile_level_id(remote_codec, local_codec);
            let local_codec = &local_capabilities.codecs[local_index];
            extended
                .codecs
                .push(extended_codec(local_codec, remote_codec));
        }
    } else {
        for remote_index in 0..remote_capabilities.codecs.len() {
            if is_rtx_codec(Some(&remote_capabilities.codecs[remote_index])) {
                continue;
            }
            let Some(local_index) =
                find_and_apply_match(&mut local_capabilities.codecs, |local_codec| {
                    match_codecs(local_codec, &remote_capabilities.codecs[remote_index], true)
                })
            else {
                continue;
            };
            let local_codec = &local_capabilities.codecs[local_index];
            let remote_codec = &mut remote_capabilities.codecs[remote_index];
            sync_profile_level_id(local_codec, remote_codec);
            let remote_codec = &remote_capabilities.codecs[remote_index];
            extended
                .codecs
                .push(extended_codec(local_codec, remote_codec));
        }
    }

    for extended_codec in &mut extended.codecs {
        let matching_local_rtx = local_capabilities.codecs.iter().find(|local_codec| {
            is_rtx_codec(Some(*local_codec))
                && number_equals(
                    local_codec.parameters.get("apt"),
                    f64::from(extended_codec.local_payload_type),
                )
        });
        let matching_remote_rtx = remote_capabilities.codecs.iter().find(|remote_codec| {
            is_rtx_codec(Some(*remote_codec))
                && number_equals(
                    remote_codec.parameters.get("apt"),
                    f64::from(extended_codec.remote_payload_type),
                )
        });
        if let (Some(local_rtx), Some(remote_rtx)) = (matching_local_rtx, matching_remote_rtx) {
            extended_codec.local_rtx_payload_type = Some(local_rtx.preferred_payload_type);
            extended_codec.remote_rtx_payload_type = Some(remote_rtx.preferred_payload_type);
        }
    }

    for remote_extension in &remote_capabilities.header_extensions {
        let Some(matching_local_extension) = local_capabilities
            .header_extensions
            .iter()
            .find(|local_extension| match_header_extensions(local_extension, remote_extension))
        else {
            continue;
        };
        let direction = match remote_extension.direction {
            Some(RtpHeaderExtensionDirection::Recvonly) => RtpHeaderExtensionDirection::Sendonly,
            Some(RtpHeaderExtensionDirection::Sendonly) => RtpHeaderExtensionDirection::Recvonly,
            Some(RtpHeaderExtensionDirection::Inactive) => RtpHeaderExtensionDirection::Inactive,
            Some(RtpHeaderExtensionDirection::Sendrecv) | None => {
                RtpHeaderExtensionDirection::Sendrecv
            }
        };
        extended.header_extensions.push(ExtendedRtpHeaderExtension {
            kind: remote_extension.kind,
            uri: remote_extension.uri.clone(),
            send_id: matching_local_extension.preferred_id,
            recv_id: remote_extension.preferred_id,
            encrypt: matching_local_extension.preferred_encrypt.unwrap_or(false),
            direction,
        });
    }

    extended
}

fn find_and_apply_match(
    codecs: &mut [RtpCodecCapability],
    mut matcher: impl FnMut(&RtpCodecCapability) -> Option<ProfileLevelIdUpdate>,
) -> Option<usize> {
    for (index, codec) in codecs.iter_mut().enumerate() {
        if let Some(update) = matcher(codec) {
            apply_profile_level_id_update(codec.parameters_mut(), &update);
            return Some(index);
        }
    }
    None
}

fn sync_profile_level_id(source: &RtpCodecCapability, target: &mut RtpCodecCapability) {
    if !source.mime_type.eq_ignore_ascii_case("video/h264") {
        return;
    }
    match source.parameters.get("profile-level-id") {
        Some(value) => {
            target
                .parameters
                .insert("profile-level-id".to_owned(), value.clone());
        }
        None => {
            target.parameters.remove("profile-level-id");
        }
    }
}

fn apply_profile_level_id_update(parameters: &mut Parameters, update: &ProfileLevelIdUpdate) {
    match update {
        ProfileLevelIdUpdate::Keep => {}
        ProfileLevelIdUpdate::Set(value) => {
            parameters.insert("profile-level-id".to_owned(), Value::String(value.clone()));
        }
        ProfileLevelIdUpdate::Remove => {
            parameters.remove("profile-level-id");
        }
    }
}

fn extended_codec(
    local_codec: &RtpCodecCapability,
    remote_codec: &RtpCodecCapability,
) -> ExtendedRtpCodecCapability {
    ExtendedRtpCodecCapability {
        kind: local_codec.kind,
        mime_type: local_codec.mime_type.clone(),
        local_payload_type: local_codec.preferred_payload_type,
        local_rtx_payload_type: None,
        remote_payload_type: remote_codec.preferred_payload_type,
        remote_rtx_payload_type: None,
        clock_rate: local_codec.clock_rate,
        channels: local_codec.channels,
        local_parameters: local_codec.parameters.clone(),
        remote_parameters: remote_codec.parameters.clone(),
        rtcp_feedback: reduce_rtcp_feedback(
            &local_codec.rtcp_feedback,
            &remote_codec.rtcp_feedback,
        ),
    }
}

pub fn get_recv_rtp_capabilities(extended: &ExtendedRtpCapabilities) -> RtpCapabilities {
    get_rtp_capabilities(RtpHeaderExtensionDirection::Recvonly, extended)
}

pub fn get_send_rtp_capabilities(extended: &ExtendedRtpCapabilities) -> RtpCapabilities {
    get_rtp_capabilities(RtpHeaderExtensionDirection::Sendonly, extended)
}

pub fn get_sending_rtp_parameters(
    kind: MediaKind,
    extended: &ExtendedRtpCapabilities,
) -> RtpParameters {
    sending_parameters(kind, extended, false)
}

pub fn get_sending_remote_rtp_parameters(
    kind: MediaKind,
    extended: &ExtendedRtpCapabilities,
) -> RtpParameters {
    let mut rtp_parameters = sending_parameters(kind, extended, true);
    let has_extension = |uri: &str| {
        rtp_parameters
            .header_extensions
            .iter()
            .any(|extension| extension.uri == uri)
    };
    let removed_types: &[&str] = if has_extension(TRANSPORT_WIDE_CC_URI) {
        &["goog-remb"]
    } else if has_extension(ABS_SEND_TIME_URI) {
        &["transport-cc"]
    } else {
        &["transport-cc", "goog-remb"]
    };
    for codec in &mut rtp_parameters.codecs {
        codec
            .rtcp_feedback
            .retain(|feedback| !removed_types.contains(&feedback.feedback_type.as_str()));
    }
    rtp_parameters
}

fn sending_parameters(
    kind: MediaKind,
    extended: &ExtendedRtpCapabilities,
    use_remote_parameters: bool,
) -> RtpParameters {
    let mut rtp_parameters = RtpParameters::default();
    for extended_codec in &extended.codecs {
        if extended_codec.kind != kind {
            continue;
        }
        rtp_parameters.codecs.push(RtpCodecParameters {
            mime_type: extended_codec.mime_type.clone(),
            payload_type: extended_codec.local_payload_type,
            clock_rate: extended_codec.clock_rate,
            channels: extended_codec.channels,
            parameters: if use_remote_parameters {
                extended_codec.remote_parameters.clone()
            } else {
                extended_codec.local_parameters.clone()
            },
            rtcp_feedback: extended_codec.rtcp_feedback.clone(),
        });
        if let Some(rtx_payload_type) = extended_codec
            .local_rtx_payload_type
            .filter(|payload_type| *payload_type != 0)
        {
            rtp_parameters.codecs.push(RtpCodecParameters {
                mime_type: format!("{}/rtx", extended_codec.kind.as_str()),
                payload_type: rtx_payload_type,
                clock_rate: extended_codec.clock_rate,
                channels: None,
                parameters: apt_parameters(extended_codec.local_payload_type),
                rtcp_feedback: Vec::new(),
            });
        }
    }
    for extended_extension in &extended.header_extensions {
        if extended_extension.kind != kind
            || (extended_extension.direction != RtpHeaderExtensionDirection::Sendrecv
                && extended_extension.direction != RtpHeaderExtensionDirection::Sendonly)
        {
            continue;
        }
        rtp_parameters
            .header_extensions
            .push(RtpHeaderExtensionParameters {
                uri: extended_extension.uri.clone(),
                id: extended_extension.send_id,
                encrypt: extended_extension.encrypt,
                parameters: Parameters::new(),
            });
    }
    rtp_parameters
}

fn apt_parameters(payload_type: u8) -> Parameters {
    let mut parameters = Parameters::new();
    parameters.insert("apt".to_owned(), Value::from(payload_type));
    parameters
}

pub fn reduce_codecs(
    codecs: &[RtpCodecParameters],
    capability_codec: Option<&RtpCodecCapability>,
) -> MediasoupResult<Vec<RtpCodecParameters>> {
    let mut filtered_codecs = Vec::new();
    match capability_codec {
        None => {
            if let Some(first_codec) = codecs.first() {
                filtered_codecs.push(first_codec.clone());
            }
            if let Some(second_codec) = codecs.get(1).filter(|codec| is_rtx_codec(Some(*codec))) {
                filtered_codecs.push(second_codec.clone());
            }
        }
        Some(capability_codec) => {
            for (index, codec) in codecs.iter().enumerate() {
                if match_codecs(codec, capability_codec, true).is_some() {
                    filtered_codecs.push(codec.clone());
                    if let Some(next_codec) = codecs
                        .get(index + 1)
                        .filter(|next| is_rtx_codec(Some(*next)))
                    {
                        filtered_codecs.push(next_codec.clone());
                    }
                    break;
                }
            }
            if filtered_codecs.is_empty() {
                return Err(MediasoupError::type_error("no matching codec found"));
            }
        }
    }
    Ok(filtered_codecs)
}

pub fn generate_probator_rtp_parameters(
    video_rtp_parameters: &RtpParameters,
) -> MediasoupResult<RtpParameters> {
    let mut video_rtp_parameters = video_rtp_parameters.clone();
    validate_and_normalize_rtp_parameters(&mut video_rtp_parameters)?;
    let mut first_codec = video_rtp_parameters
        .codecs
        .first()
        .cloned()
        .ok_or_else(|| MediasoupError::type_error("no codecs in video RTP parameters"))?;
    first_codec.payload_type = RTP_PROBATOR_CODEC_PAYLOAD_TYPE;
    Ok(RtpParameters {
        mid: Some(RTP_PROBATOR_MID.to_owned()),
        codecs: vec![first_codec],
        header_extensions: video_rtp_parameters.header_extensions,
        encodings: vec![RtpEncodingParameters {
            ssrc: Some(RTP_PROBATOR_SSRC),
            ..RtpEncodingParameters::default()
        }],
        rtcp: RtcpParameters {
            cname: Some("probator".to_owned()),
            ..RtcpParameters::default()
        },
        msid: None,
    })
}

pub fn can_send(kind: MediaKind, rtp_capabilities: &RtpCapabilities) -> bool {
    rtp_capabilities
        .codecs
        .iter()
        .any(|codec| codec.kind == kind)
}

pub fn can_receive(
    rtp_parameters: &mut RtpParameters,
    rtp_capabilities: &RtpCapabilities,
) -> MediasoupResult<bool> {
    validate_and_normalize_rtp_parameters(rtp_parameters)?;
    let Some(first_media_codec) = rtp_parameters.codecs.first() else {
        return Ok(false);
    };
    Ok(rtp_capabilities
        .codecs
        .iter()
        .any(|codec| codec.preferred_payload_type == first_media_codec.payload_type))
}

fn validate_codec_parameters(parameters: &mut Parameters) -> MediasoupResult<()> {
    for (key, value) in parameters.iter_mut() {
        if value.is_null() {
            *value = Value::String(String::new());
        }
        if !value.is_string() && !value.is_number() {
            return Err(MediasoupError::type_error(format!(
                "invalid codec parameter [key:{key}s, value:{}]",
                super::js::template_string(Some(value))
            )));
        }
        if key == "apt" && !value.is_number() {
            return Err(MediasoupError::type_error("invalid codec apt parameter"));
        }
    }
    Ok(())
}

fn validate_mime_type(mime_type: &str) -> MediasoupResult<String> {
    if mime_type.is_empty() {
        return Err(MediasoupError::type_error("missing codec.mimeType"));
    }
    let (kind, _) = mime_type_parts(mime_type)
        .ok_or_else(|| MediasoupError::type_error("invalid codec.mimeType"))?;
    Ok(kind.to_lowercase())
}

fn validate_and_normalize_rtp_codec_capability(
    codec: &mut RtpCodecCapability,
) -> MediasoupResult<()> {
    let kind = validate_mime_type(&codec.mime_type)?;
    codec.kind = MediaKind::from_name(&kind).unwrap_or_default();
    if codec.kind == MediaKind::Audio {
        if codec.channels.is_none() {
            codec.channels = Some(1);
        }
    } else {
        codec.channels = None;
    }
    validate_codec_parameters(&mut codec.parameters)?;
    for feedback in &mut codec.rtcp_feedback {
        validate_and_normalize_rtcp_feedback(feedback)?;
    }
    Ok(())
}

fn validate_and_normalize_rtcp_feedback(feedback: &mut RtcpFeedback) -> MediasoupResult<()> {
    if feedback.feedback_type.is_empty() {
        return Err(MediasoupError::type_error("missing fb.type"));
    }
    if feedback.parameter.as_deref().is_none_or(str::is_empty) {
        feedback.parameter = Some(String::new());
    }
    Ok(())
}

fn validate_and_normalize_rtp_header_extension(
    extension: &mut RtpHeaderExtension,
) -> MediasoupResult<()> {
    if extension.uri.is_empty() {
        return Err(MediasoupError::type_error("missing ext.uri"));
    }
    if extension.preferred_encrypt != Some(true) {
        extension.preferred_encrypt = Some(false);
    }
    if extension.direction.is_none() {
        extension.direction = Some(RtpHeaderExtensionDirection::Sendrecv);
    }
    Ok(())
}

fn validate_and_normalize_rtp_codec_parameters(
    codec: &mut RtpCodecParameters,
) -> MediasoupResult<()> {
    let kind = validate_mime_type(&codec.mime_type)?;
    if kind == "audio" {
        if codec.channels.is_none() {
            codec.channels = Some(1);
        }
    } else {
        codec.channels = None;
    }
    validate_codec_parameters(&mut codec.parameters)?;
    for feedback in &mut codec.rtcp_feedback {
        validate_and_normalize_rtcp_feedback(feedback)?;
    }
    Ok(())
}

fn validate_rtp_header_extension_parameters(
    extension: &mut RtpHeaderExtensionParameters,
) -> MediasoupResult<()> {
    if extension.uri.is_empty() {
        return Err(MediasoupError::type_error("missing ext.uri"));
    }
    for value in extension.parameters.values_mut() {
        if value.is_null() {
            *value = Value::String(String::new());
        }
        if !value.is_string() && !value.is_number() {
            return Err(MediasoupError::type_error(
                "invalid header extension parameter",
            ));
        }
    }
    Ok(())
}

fn validate_and_normalize_rtp_encoding_parameters(encoding: &mut RtpEncodingParameters) {
    if encoding.dtx != Some(true) {
        encoding.dtx = Some(false);
    }
}

fn validate_and_normalize_rtcp_parameters(rtcp: &mut RtcpParameters) {
    if rtcp.reduced_size != Some(true) {
        rtcp.reduced_size = Some(true);
    }
}

fn get_rtp_capabilities(
    direction: RtpHeaderExtensionDirection,
    extended: &ExtendedRtpCapabilities,
) -> RtpCapabilities {
    let mut rtp_capabilities = RtpCapabilities::default();
    for extended_codec in &extended.codecs {
        rtp_capabilities.codecs.push(RtpCodecCapability {
            kind: extended_codec.kind,
            mime_type: extended_codec.mime_type.clone(),
            preferred_payload_type: extended_codec.remote_payload_type,
            clock_rate: extended_codec.clock_rate,
            channels: extended_codec.channels,
            parameters: extended_codec.local_parameters.clone(),
            rtcp_feedback: extended_codec.rtcp_feedback.clone(),
        });
        let Some(remote_rtx_payload_type) = extended_codec
            .remote_rtx_payload_type
            .filter(|payload_type| *payload_type != 0)
        else {
            continue;
        };
        rtp_capabilities.codecs.push(RtpCodecCapability {
            kind: extended_codec.kind,
            mime_type: format!("{}/rtx", extended_codec.kind.as_str()),
            preferred_payload_type: remote_rtx_payload_type,
            clock_rate: extended_codec.clock_rate,
            channels: None,
            parameters: apt_parameters(extended_codec.remote_payload_type),
            rtcp_feedback: Vec::new(),
        });
    }
    for extended_extension in &extended.header_extensions {
        if extended_extension.direction != RtpHeaderExtensionDirection::Sendrecv
            && extended_extension.direction != direction
        {
            continue;
        }
        rtp_capabilities.header_extensions.push(RtpHeaderExtension {
            kind: extended_extension.kind,
            uri: extended_extension.uri.clone(),
            preferred_id: extended_extension.recv_id,
            preferred_encrypt: Some(extended_extension.encrypt),
            direction: Some(extended_extension.direction),
        });
    }
    rtp_capabilities
}

pub(crate) fn is_rtx_codec(codec: Option<&impl CodecDescription>) -> bool {
    codec.is_some_and(|inner| is_rtx_mime_type(inner.mime_type()))
}

fn match_codecs(
    first_codec: &impl CodecDescription,
    second_codec: &impl CodecDescription,
    strict: bool,
) -> Option<ProfileLevelIdUpdate> {
    let first_mime_type = first_codec.mime_type().to_lowercase();
    let second_mime_type = second_codec.mime_type().to_lowercase();
    if first_mime_type != second_mime_type
        || first_codec.clock_rate() != second_codec.clock_rate()
        || first_codec.channels() != second_codec.channels()
    {
        return None;
    }
    if !strict {
        return Some(ProfileLevelIdUpdate::Keep);
    }
    match first_mime_type.as_str() {
        "video/h264" => {
            let zero = Value::from(0);
            let first_packetization_mode =
                defined(first_codec.parameters().get("packetization-mode")).unwrap_or(&zero);
            let second_packetization_mode =
                defined(second_codec.parameters().get("packetization-mode")).unwrap_or(&zero);
            if !strict_equals(
                Some(first_packetization_mode),
                Some(second_packetization_mode),
            ) {
                return None;
            }
            if !h264::is_same_profile(first_codec.parameters(), second_codec.parameters()) {
                return None;
            }
            match h264::generate_profile_level_id_string_for_answer(
                first_codec.parameters(),
                second_codec.parameters(),
            ) {
                Ok(Some(selected)) if !selected.is_empty() => {
                    Some(ProfileLevelIdUpdate::Set(selected))
                }
                Ok(_) => Some(ProfileLevelIdUpdate::Remove),
                Err(_) => None,
            }
        }
        "video/vp9" => {
            let zero = Value::from(0);
            let first_profile_id =
                defined(first_codec.parameters().get("profile-id")).unwrap_or(&zero);
            let second_profile_id =
                defined(second_codec.parameters().get("profile-id")).unwrap_or(&zero);
            if strict_equals(Some(first_profile_id), Some(second_profile_id)) {
                Some(ProfileLevelIdUpdate::Keep)
            } else {
                None
            }
        }
        _ => Some(ProfileLevelIdUpdate::Keep),
    }
}

fn match_header_extensions(
    first_extension: &RtpHeaderExtension,
    second_extension: &RtpHeaderExtension,
) -> bool {
    first_extension.kind == second_extension.kind && first_extension.uri == second_extension.uri
}

fn reduce_rtcp_feedback(
    first_feedback: &[RtcpFeedback],
    second_feedback: &[RtcpFeedback],
) -> Vec<RtcpFeedback> {
    let is_falsy = |parameter: &Option<String>| parameter.as_deref().is_none_or(str::is_empty);
    first_feedback
        .iter()
        .filter_map(|first| {
            second_feedback
                .iter()
                .find(|second| {
                    second.feedback_type == first.feedback_type
                        && (second.parameter == first.parameter
                            || (is_falsy(&second.parameter) && is_falsy(&first.parameter)))
                })
                .cloned()
        })
        .collect()
}
