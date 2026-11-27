use serde_json::{Map, Value, json};

use crate::mediasoup::js::{
    as_u8, as_u32, is_rtx_mime_type, is_truthy, number_equals, template_string, to_number,
};
use crate::mediasoup::types::{
    DtlsFingerprint, DtlsParameters, DtlsRole, MediaKind, RtcpFeedback, RtpCapabilities,
    RtpCodecCapability, RtpHeaderExtension, RtpParameters,
};
use crate::mediasoup::{MediasoupError, MediasoupResult};
use crate::sdp_transform::{parse_params, string_of};

fn array_of<'value>(object: &'value Value, key: &str) -> &'value [Value] {
    object
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub fn extract_rtp_capabilities(sdp_object: &Value) -> RtpCapabilities {
    let mut codecs: Vec<RtpCodecCapability> = Vec::new();
    let mut header_extensions: Vec<RtpHeaderExtension> = Vec::new();

    for media in array_of(sdp_object, "media") {
        let Some(kind) = media
            .get("type")
            .and_then(Value::as_str)
            .and_then(MediaKind::from_name)
        else {
            continue;
        };

        for rtp in array_of(media, "rtp") {
            let Some(payload_type) = as_u8(rtp.get("payload")) else {
                continue;
            };
            let codec = RtpCodecCapability {
                kind,
                mime_type: format!("{}/{}", kind.as_str(), template_string(rtp.get("codec"))),
                preferred_payload_type: payload_type,
                clock_rate: as_u32(rtp.get("rate")).unwrap_or_default(),
                channels: as_u8(rtp.get("encoding")),
                parameters: Map::new(),
                rtcp_feedback: Vec::new(),
            };
            match codecs
                .iter_mut()
                .find(|existing| existing.preferred_payload_type == payload_type)
            {
                Some(existing) => *existing = codec,
                None => codecs.push(codec),
            }
        }

        for fmtp in array_of(media, "fmtp") {
            let mut parameters = parse_params(&string_of(fmtp.get("config")));
            let Some(codec) = codecs.iter_mut().find(|codec| {
                number_equals(fmtp.get("payload"), f64::from(codec.preferred_payload_type))
            }) else {
                continue;
            };
            if let Some(profile_level_id) = parameters.get_mut("profile-level-id") {
                *profile_level_id = Value::String(template_string(Some(profile_level_id)));
            }
            codec.parameters = parameters;
        }

        for feedback_line in array_of(media, "rtcpFb") {
            let parameter = match feedback_line.get("subtype") {
                Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
                subtype @ Some(Value::Number(_)) if is_truthy(subtype) => Some(String::new()),
                _ => None,
            };
            let feedback = RtcpFeedback {
                feedback_type: template_string(feedback_line.get("type")),
                parameter,
            };
            let payload = feedback_line.get("payload");
            if matches!(payload, Some(Value::String(text)) if text == "*") {
                for codec in &mut codecs {
                    if codec.kind == kind && !is_rtx_mime_type(&codec.mime_type) {
                        codec.rtcp_feedback.push(feedback.clone());
                    }
                }
            } else {
                let payload_number = to_number(payload);
                if let Some(codec) = codecs
                    .iter_mut()
                    .find(|codec| f64::from(codec.preferred_payload_type) == payload_number)
                {
                    codec.rtcp_feedback.push(feedback);
                }
            }
        }

        for extension in array_of(media, "ext") {
            if is_truthy(extension.get("encrypt-uri")) {
                continue;
            }
            let Some(preferred_id) = as_u8(extension.get("value")) else {
                continue;
            };
            let header_extension = RtpHeaderExtension {
                kind,
                uri: template_string(extension.get("uri")),
                preferred_id,
                preferred_encrypt: None,
                direction: None,
            };
            match header_extensions
                .iter_mut()
                .find(|existing| existing.preferred_id == preferred_id)
            {
                Some(existing) => *existing = header_extension,
                None => header_extensions.push(header_extension),
            }
        }
    }

    RtpCapabilities {
        codecs,
        header_extensions,
    }
}

pub fn extract_dtls_parameters(sdp_object: &Value) -> MediasoupResult<DtlsParameters> {
    let present = |value: Option<&Value>| value.filter(|inner| !inner.is_null()).cloned();
    let mut setup = present(sdp_object.get("setup"));
    let mut fingerprint = present(sdp_object.get("fingerprint"));
    if !is_truthy(setup.as_ref()) || !is_truthy(fingerprint.as_ref()) {
        let media_object = array_of(sdp_object, "media")
            .iter()
            .find(|media| !number_equals(media.get("port"), 0.0));
        if let Some(media_object) = media_object {
            setup = setup.or_else(|| present(media_object.get("setup")));
            fingerprint = fingerprint.or_else(|| present(media_object.get("fingerprint")));
        }
    }
    if !is_truthy(setup.as_ref()) {
        return Err(MediasoupError::invalid(
            "no a=setup found at SDP session or media level",
        ));
    }
    let Some(fingerprint) = fingerprint.filter(|value| is_truthy(Some(value))) else {
        return Err(MediasoupError::invalid(
            "no a=fingerprint found at SDP session or media level",
        ));
    };
    let role = match setup.as_ref().and_then(Value::as_str) {
        Some("active") => Some(DtlsRole::Client),
        Some("passive") => Some(DtlsRole::Server),
        Some("actpass") => Some(DtlsRole::Auto),
        _ => None,
    };
    Ok(DtlsParameters {
        role,
        fingerprints: vec![DtlsFingerprint {
            algorithm: template_string(fingerprint.get("type")),
            value: template_string(fingerprint.get("hash")),
        }],
    })
}

pub fn get_cname(offer_media_object: &Value) -> String {
    array_of(offer_media_object, "ssrcs")
        .iter()
        .find(|line| line.get("attribute").and_then(Value::as_str) == Some("cname"))
        .and_then(|line| line.get("value"))
        .map(|value| string_of(Some(value)))
        .unwrap_or_default()
}

pub fn apply_codec_parameters(
    offer_rtp_parameters: &RtpParameters,
    answer_media_object: &mut Value,
) {
    let Some(answer) = answer_media_object.as_object_mut() else {
        return;
    };
    for codec in &offer_rtp_parameters.codecs {
        let mime_type = codec.mime_type.to_lowercase();
        if mime_type != "audio/opus" {
            continue;
        }
        let payload_type = f64::from(codec.payload_type);
        let has_rtp = answer
            .get("rtp")
            .and_then(Value::as_array)
            .is_some_and(|rtp| {
                rtp.iter()
                    .any(|line| number_equals(line.get("payload"), payload_type))
            });
        if !has_rtp {
            continue;
        }
        let fmtp_list = answer
            .entry("fmtp")
            .and_modify(|value| {
                if value.is_null() {
                    *value = Value::Array(Vec::new());
                }
            })
            .or_insert_with(|| Value::Array(Vec::new()));
        let Some(fmtp_list) = fmtp_list.as_array_mut() else {
            continue;
        };
        let fmtp_index = match fmtp_list
            .iter()
            .position(|fmtp| number_equals(fmtp.get("payload"), payload_type))
        {
            Some(index) => index,
            None => {
                fmtp_list.push(json!({ "payload": codec.payload_type, "config": "" }));
                fmtp_list.len() - 1
            }
        };
        let fmtp = &mut fmtp_list[fmtp_index];
        let mut parameters = parse_params(&string_of(fmtp.get("config")));
        if let Some(sprop_stereo) = codec
            .parameters
            .get("sprop-stereo")
            .filter(|value| !value.is_null())
        {
            let stereo = to_number(Some(sprop_stereo));
            let enabled = stereo != 0.0 && !stereo.is_nan();
            parameters.insert("stereo".to_owned(), Value::from(u8::from(enabled)));
        }
        let config = parameters
            .iter()
            .map(|(key, value)| format!("{key}={}", template_string(Some(value))))
            .collect::<Vec<_>>()
            .join(";");
        if let Some(fmtp_object) = fmtp.as_object_mut() {
            fmtp_object.insert("config".to_owned(), Value::String(config));
        }
    }
}

pub fn add_header_extension(
    offer_media_object: &mut Value,
    header_extension_uri: &str,
    header_extension_id: u8,
) {
    let Some(media) = offer_media_object.as_object_mut() else {
        return;
    };
    let extensions = media
        .entry("ext")
        .and_modify(|value| {
            if !value.is_array() {
                *value = Value::Array(Vec::new());
            }
        })
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(extensions) = extensions.as_array_mut() {
        extensions.push(json!({ "uri": header_extension_uri, "value": header_extension_id }));
    }
}
