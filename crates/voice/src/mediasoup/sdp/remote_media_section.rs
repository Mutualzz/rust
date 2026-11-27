use serde_json::{Map, Value, json};

use crate::mediasoup::js::{is_truthy, mime_type_parts, number_equals, template_string};
use crate::mediasoup::types::{
    DtlsRole, IceCandidate, IceParameters, MediaKind, Parameters, PlainRtpParameters,
    ProducerCodecOptions, RtcpFeedback, RtpCodecParameters, RtpEncodingParameters, RtpParameters,
};
use crate::mediasoup::{MediasoupError, MediasoupResult};
use crate::sdp_transform::{string_of, to_int_if_int};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaSectionRole {
    Answer,
    Offer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RemoteMediaSection {
    role: MediaSectionRole,
    media_object: Map<String, Value>,
}

pub struct AnswerMediaSectionOptions<'options> {
    pub ice_parameters: Option<&'options IceParameters>,
    pub ice_candidates: Option<&'options [IceCandidate]>,
    pub dtls_role: Option<Option<DtlsRole>>,
    pub plain_rtp_parameters: Option<&'options PlainRtpParameters>,
    pub offer_media_object: &'options Value,
    pub offer_rtp_parameters: &'options mut RtpParameters,
    pub answer_rtp_parameters: &'options RtpParameters,
    pub codec_options: Option<&'options ProducerCodecOptions>,
}

pub struct OfferMediaSectionOptions<'options> {
    pub ice_parameters: Option<&'options IceParameters>,
    pub ice_candidates: Option<&'options [IceCandidate]>,
    pub dtls_role: Option<Option<DtlsRole>>,
    pub plain_rtp_parameters: Option<&'options PlainRtpParameters>,
    pub mid: &'options str,
    pub kind: MediaKind,
    pub offer_rtp_parameters: &'options RtpParameters,
    pub stream_id: Option<&'options str>,
    pub track_id: Option<&'options str>,
}

fn get_codec_name(codec: &RtpCodecParameters) -> MediasoupResult<String> {
    mime_type_parts(&codec.mime_type)
        .map(|(_, name)| name)
        .ok_or_else(|| MediasoupError::type_error("invalid codec.mimeType"))
}

fn fmtp_config(parameters: &Parameters) -> String {
    parameters
        .iter()
        .map(|(key, value)| format!("{key}={}", template_string(Some(value))))
        .collect::<Vec<_>>()
        .join(";")
}

fn rtcp_feedback_line(payload_type: u8, feedback: &RtcpFeedback) -> Value {
    let mut line = Map::new();
    line.insert("payload".to_owned(), Value::from(payload_type));
    line.insert(
        "type".to_owned(),
        Value::String(feedback.feedback_type.clone()),
    );
    if let Some(parameter) = &feedback.parameter {
        line.insert("subtype".to_owned(), Value::String(parameter.clone()));
    }
    Value::Object(line)
}

fn rtp_line(codec: &RtpCodecParameters) -> MediasoupResult<Value> {
    let mut rtp = Map::new();
    rtp.insert("payload".to_owned(), Value::from(codec.payload_type));
    rtp.insert("codec".to_owned(), Value::String(get_codec_name(codec)?));
    rtp.insert("rate".to_owned(), Value::from(codec.clock_rate));
    if let Some(channels) = codec.channels.filter(|channels| *channels > 1) {
        rtp.insert("encoding".to_owned(), Value::from(channels));
    }
    Ok(Value::Object(rtp))
}

fn flag(enabled: bool) -> Value {
    Value::from(u8::from(enabled))
}

impl RemoteMediaSection {
    fn base(
        role: MediaSectionRole,
        ice_parameters: Option<&IceParameters>,
        ice_candidates: Option<&[IceCandidate]>,
        dtls_role: Option<Option<DtlsRole>>,
    ) -> Self {
        let mut media_object = Map::new();
        media_object.insert("type".to_owned(), Value::String(String::new()));
        media_object.insert("port".to_owned(), Value::from(0));
        media_object.insert("protocol".to_owned(), Value::String(String::new()));
        media_object.insert("payloads".to_owned(), Value::String(String::new()));
        media_object.insert("rtp".to_owned(), Value::Array(Vec::new()));
        media_object.insert("fmtp".to_owned(), Value::Array(Vec::new()));
        let mut section = Self { role, media_object };
        if let Some(ice_parameters) = ice_parameters {
            section.set_ice_parameters(ice_parameters);
        }
        if let Some(ice_candidates) = ice_candidates {
            let candidates = ice_candidates
                .iter()
                .map(|candidate| {
                    let mut candidate_object = Map::new();
                    candidate_object.insert(
                        "foundation".to_owned(),
                        Value::String(candidate.foundation.clone()),
                    );
                    candidate_object.insert("component".to_owned(), Value::from(1));
                    if let Some(address) = candidate.address.as_ref().or(candidate.ip.as_ref()) {
                        candidate_object.insert("ip".to_owned(), Value::String(address.clone()));
                    }
                    candidate_object.insert("port".to_owned(), Value::from(candidate.port));
                    candidate_object.insert("priority".to_owned(), Value::from(candidate.priority));
                    candidate_object.insert(
                        "transport".to_owned(),
                        Value::String(candidate.protocol.as_str().to_owned()),
                    );
                    candidate_object.insert(
                        "type".to_owned(),
                        Value::String(candidate.candidate_type.as_str().to_owned()),
                    );
                    if let Some(tcp_type) = candidate.tcp_type {
                        candidate_object.insert(
                            "tcptype".to_owned(),
                            Value::String(tcp_type.as_str().to_owned()),
                        );
                    }
                    Value::Object(candidate_object)
                })
                .collect();
            section
                .media_object
                .insert("candidates".to_owned(), Value::Array(candidates));
            section.media_object.insert(
                "endOfCandidates".to_owned(),
                Value::String("end-of-candidates".to_owned()),
            );
            section.media_object.insert(
                "iceOptions".to_owned(),
                Value::String("renomination".to_owned()),
            );
        }
        if let Some(role) = dtls_role {
            section.set_dtls_role(role);
        }
        section
    }

    fn set_connection(&mut self, plain_rtp_parameters: Option<&PlainRtpParameters>) {
        match plain_rtp_parameters {
            None => {
                self.media_object.insert(
                    "connection".to_owned(),
                    json!({ "ip": "127.0.0.1", "version": 4 }),
                );
                self.media_object.insert("port".to_owned(), Value::from(7));
            }
            Some(plain) => {
                self.media_object.insert(
                    "connection".to_owned(),
                    json!({ "ip": plain.ip, "version": plain.ip_version }),
                );
                self.media_object
                    .insert("port".to_owned(), Value::from(plain.port));
            }
        }
    }

    pub fn new_answer(options: AnswerMediaSectionOptions<'_>) -> MediasoupResult<Self> {
        let AnswerMediaSectionOptions {
            ice_parameters,
            ice_candidates,
            dtls_role,
            plain_rtp_parameters,
            offer_media_object,
            offer_rtp_parameters,
            answer_rtp_parameters,
            codec_options,
        } = options;
        let mut section = Self::base(
            MediaSectionRole::Answer,
            ice_parameters,
            ice_candidates,
            dtls_role,
        );
        section.media_object.insert(
            "mid".to_owned(),
            Value::String(template_string(offer_media_object.get("mid"))),
        );
        for key in ["type", "protocol"] {
            match offer_media_object.get(key) {
                Some(value) => {
                    section.media_object.insert(key.to_owned(), value.clone());
                }
                None => {
                    section.media_object.remove(key);
                }
            }
        }
        section.set_connection(plain_rtp_parameters);

        let offer_type = offer_media_object.get("type").and_then(Value::as_str);
        if !matches!(offer_type, Some("audio" | "video")) {
            return Ok(section);
        }

        let mut rtp_lines = Vec::new();
        let mut rtcp_feedback_lines = Vec::new();
        let mut fmtp_lines = Vec::new();
        for codec in &answer_rtp_parameters.codecs {
            rtp_lines.push(rtp_line(codec)?);
            let mut codec_parameters = codec.parameters.clone();
            let mut codec_rtcp_feedback = codec.rtcp_feedback.clone();
            if let Some(codec_options) = codec_options {
                apply_codec_options(
                    codec_options,
                    codec,
                    offer_rtp_parameters,
                    &mut codec_parameters,
                    &mut codec_rtcp_feedback,
                )?;
            }
            let config = fmtp_config(&codec_parameters);
            if !config.is_empty() {
                fmtp_lines.push(json!({ "payload": codec.payload_type, "config": config }));
            }
            for feedback in &codec_rtcp_feedback {
                rtcp_feedback_lines.push(rtcp_feedback_line(codec.payload_type, feedback));
            }
        }

        let media = &mut section.media_object;
        media.insert("direction".to_owned(), Value::String("recvonly".to_owned()));
        media.insert("rtp".to_owned(), Value::Array(rtp_lines));
        media.insert("rtcpFb".to_owned(), Value::Array(rtcp_feedback_lines));
        media.insert("fmtp".to_owned(), Value::Array(fmtp_lines));
        media.insert(
            "payloads".to_owned(),
            Value::String(
                answer_rtp_parameters
                    .codecs
                    .iter()
                    .map(|codec| codec.payload_type.to_string())
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        );

        let offer_extensions = offer_media_object
            .get("ext")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        let extensions = answer_rtp_parameters
            .header_extensions
            .iter()
            .filter(|extension| {
                offer_extensions.iter().any(|local_extension| {
                    local_extension.get("uri").and_then(Value::as_str)
                        == Some(extension.uri.as_str())
                })
            })
            .map(|extension| json!({ "uri": extension.uri, "value": extension.id }))
            .collect();
        media.insert("ext".to_owned(), Value::Array(extensions));

        if offer_media_object
            .get("extmapAllowMixed")
            .and_then(Value::as_str)
            == Some("extmap-allow-mixed")
        {
            media.insert(
                "extmapAllowMixed".to_owned(),
                Value::String("extmap-allow-mixed".to_owned()),
            );
        }

        let receiving_rids = || {
            offer_media_object
                .get("rids")
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .filter(|rid| rid.get("direction").and_then(Value::as_str) == Some("send"))
                .map(|rid| {
                    let mut receiving = Map::new();
                    if let Some(id) = rid.get("id") {
                        receiving.insert("id".to_owned(), id.clone());
                    }
                    receiving.insert("direction".to_owned(), Value::String("recv".to_owned()));
                    Value::Object(receiving)
                })
                .collect::<Vec<_>>()
        };
        if let Some(simulcast) = offer_media_object
            .get("simulcast")
            .filter(|value| is_truthy(Some(value)))
        {
            let mut answer_simulcast = Map::new();
            answer_simulcast.insert("dir1".to_owned(), Value::String("recv".to_owned()));
            if let Some(list) = simulcast.get("list1") {
                answer_simulcast.insert("list1".to_owned(), list.clone());
            }
            media.insert("simulcast".to_owned(), Value::Object(answer_simulcast));
            media.insert("rids".to_owned(), Value::Array(receiving_rids()));
        } else if let Some(simulcast) = offer_media_object
            .get("simulcast_03")
            .filter(|value| is_truthy(Some(value)))
        {
            let value = template_string(simulcast.get("value")).replace("send", "recv");
            media.insert("simulcast_03".to_owned(), json!({ "value": value }));
            media.insert("rids".to_owned(), Value::Array(receiving_rids()));
        }

        media.insert("rtcpMux".to_owned(), Value::String("rtcp-mux".to_owned()));
        media.insert(
            "rtcpRsize".to_owned(),
            Value::String("rtcp-rsize".to_owned()),
        );
        Ok(section)
    }

    pub fn new_offer(options: OfferMediaSectionOptions<'_>) -> MediasoupResult<Self> {
        let OfferMediaSectionOptions {
            ice_parameters,
            ice_candidates,
            dtls_role,
            plain_rtp_parameters,
            mid,
            kind,
            offer_rtp_parameters,
            stream_id,
            track_id,
        } = options;
        let mut section = Self::base(
            MediaSectionRole::Offer,
            ice_parameters,
            ice_candidates,
            dtls_role,
        );
        let media = &mut section.media_object;
        media.insert("mid".to_owned(), Value::String(mid.to_owned()));
        media.insert("type".to_owned(), Value::String(kind.as_str().to_owned()));
        match plain_rtp_parameters {
            None => {
                media.insert(
                    "connection".to_owned(),
                    json!({ "ip": "127.0.0.1", "version": 4 }),
                );
                media.insert(
                    "protocol".to_owned(),
                    Value::String("UDP/TLS/RTP/SAVPF".to_owned()),
                );
                media.insert("port".to_owned(), Value::from(7));
            }
            Some(plain) => {
                media.insert(
                    "connection".to_owned(),
                    json!({ "ip": plain.ip, "version": plain.ip_version }),
                );
                media.insert("protocol".to_owned(), Value::String("RTP/AVP".to_owned()));
                media.insert("port".to_owned(), Value::from(plain.port));
            }
        }
        media.insert(
            "extmapAllowMixed".to_owned(),
            Value::String("extmap-allow-mixed".to_owned()),
        );
        media.insert("direction".to_owned(), Value::String("sendonly".to_owned()));

        let mut msid = Map::new();
        if let Some(stream_id) = stream_id {
            msid.insert("id".to_owned(), Value::String(stream_id.to_owned()));
        }
        if let Some(track_id) = track_id {
            msid.insert("appdata".to_owned(), Value::String(track_id.to_owned()));
        }
        media.insert("msid".to_owned(), Value::Array(vec![Value::Object(msid)]));

        let mut rtp_lines = Vec::new();
        let mut rtcp_feedback_lines = Vec::new();
        let mut fmtp_lines = Vec::new();
        for codec in &offer_rtp_parameters.codecs {
            rtp_lines.push(rtp_line(codec)?);
            let config = fmtp_config(&codec.parameters);
            if !config.is_empty() {
                fmtp_lines.push(json!({ "payload": codec.payload_type, "config": config }));
            }
            for feedback in &codec.rtcp_feedback {
                rtcp_feedback_lines.push(rtcp_feedback_line(codec.payload_type, feedback));
            }
        }
        media.insert("rtp".to_owned(), Value::Array(rtp_lines));
        media.insert("rtcpFb".to_owned(), Value::Array(rtcp_feedback_lines));
        media.insert("fmtp".to_owned(), Value::Array(fmtp_lines));
        media.insert(
            "payloads".to_owned(),
            Value::String(
                offer_rtp_parameters
                    .codecs
                    .iter()
                    .map(|codec| codec.payload_type.to_string())
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        );
        media.insert(
            "ext".to_owned(),
            Value::Array(
                offer_rtp_parameters
                    .header_extensions
                    .iter()
                    .map(|extension| json!({ "uri": extension.uri, "value": extension.id }))
                    .collect(),
            ),
        );
        media.insert("rtcpMux".to_owned(), Value::String("rtcp-mux".to_owned()));
        media.insert(
            "rtcpRsize".to_owned(),
            Value::String("rtcp-rsize".to_owned()),
        );

        let encoding = offer_rtp_parameters
            .encodings
            .first()
            .ok_or_else(|| MediasoupError::type_error("missing offerRtpParameters.encodings[0]"))?;
        let ssrc = encoding.ssrc.filter(|ssrc| *ssrc != 0);
        let rtx_ssrc = encoding.rtx.map(|rtx| rtx.ssrc).filter(|ssrc| *ssrc != 0);
        let cname = offer_rtp_parameters
            .rtcp
            .cname
            .as_deref()
            .filter(|cname| !cname.is_empty());
        let mut ssrc_lines = Vec::new();
        let mut ssrc_groups = Vec::new();
        if let (Some(ssrc), Some(cname)) = (ssrc, cname) {
            ssrc_lines.push(json!({ "id": ssrc, "attribute": "cname", "value": cname }));
        }
        if let Some(rtx_ssrc) = rtx_ssrc {
            if let Some(cname) = cname {
                ssrc_lines.push(json!({ "id": rtx_ssrc, "attribute": "cname", "value": cname }));
            }
            if let Some(ssrc) = ssrc {
                ssrc_groups
                    .push(json!({ "semantics": "FID", "ssrcs": format!("{ssrc} {rtx_ssrc}") }));
            }
        }
        media.insert("ssrcs".to_owned(), Value::Array(ssrc_lines));
        media.insert("ssrcGroups".to_owned(), Value::Array(ssrc_groups));
        Ok(section)
    }

    pub fn role(&self) -> MediaSectionRole {
        self.role
    }

    pub fn mid(&self) -> String {
        template_string(self.media_object.get("mid"))
    }

    pub fn closed(&self) -> bool {
        number_equals(self.media_object.get("port"), 0.0)
    }

    pub fn object(&self) -> &Map<String, Value> {
        &self.media_object
    }

    pub fn object_mut(&mut self) -> &mut Map<String, Value> {
        &mut self.media_object
    }

    pub fn set_ice_parameters(&mut self, ice_parameters: &IceParameters) {
        self.media_object.insert(
            "iceUfrag".to_owned(),
            Value::String(ice_parameters.username_fragment.clone()),
        );
        self.media_object.insert(
            "icePwd".to_owned(),
            Value::String(ice_parameters.password.clone()),
        );
    }

    pub fn set_dtls_role(&mut self, role: Option<DtlsRole>) {
        let setup = match self.role {
            MediaSectionRole::Offer => Some("actpass"),
            MediaSectionRole::Answer => match role {
                Some(DtlsRole::Client) => Some("active"),
                Some(DtlsRole::Server) => Some("passive"),
                Some(DtlsRole::Auto) => Some("actpass"),
                None => None,
            },
        };
        if let Some(setup) = setup {
            self.media_object
                .insert("setup".to_owned(), Value::String(setup.to_owned()));
        }
    }

    pub fn pause(&mut self) {
        self.media_object
            .insert("direction".to_owned(), Value::String("inactive".to_owned()));
    }

    pub fn resume(&mut self) {
        let direction = match self.role {
            MediaSectionRole::Answer => "recvonly",
            MediaSectionRole::Offer => "sendonly",
        };
        self.media_object
            .insert("direction".to_owned(), Value::String(direction.to_owned()));
    }

    pub fn disable(&mut self) {
        self.pause();
    }

    pub fn close(&mut self) {
        self.disable();
        self.media_object.insert("port".to_owned(), Value::from(0));
        for key in [
            "candidates",
            "endOfCandidates",
            "iceUfrag",
            "icePwd",
            "iceOptions",
            "rtcp",
            "rtcpFb",
            "ssrcs",
            "ssrcGroups",
            "simulcast",
            "simulcast_03",
            "rids",
            "extmapAllowMixed",
        ] {
            self.media_object.remove(key);
        }
        self.media_object
            .insert("rtp".to_owned(), Value::Array(Vec::new()));
        self.media_object
            .insert("fmtp".to_owned(), Value::Array(Vec::new()));
    }

    pub fn mux_simulcast_streams(
        &mut self,
        encodings: &[RtpEncodingParameters],
    ) -> MediasoupResult<()> {
        if self.role == MediaSectionRole::Offer {
            return Err(MediasoupError::type_error(
                "mediaSection.muxSimulcastStreams is not a function",
            ));
        }
        let Some(simulcast) = self
            .media_object
            .get_mut("simulcast")
            .and_then(Value::as_object_mut)
        else {
            return Ok(());
        };
        let Some(raw) = simulcast
            .get("list1")
            .filter(|value| is_truthy(Some(value)))
            .map(|value| string_of(Some(value)))
        else {
            return Ok(());
        };
        let mut active_by_rid: Vec<(&str, bool)> = Vec::new();
        for encoding in encodings {
            if let Some(rid) = encoding.rid.as_deref().filter(|rid| !rid.is_empty()) {
                let active = encoding.active == Some(true);
                match active_by_rid
                    .iter_mut()
                    .find(|(existing, _)| *existing == rid)
                {
                    Some(entry) => entry.1 = active,
                    None => active_by_rid.push((rid, active)),
                }
            }
        }
        let list = raw
            .split(';')
            .map(|stream| {
                stream
                    .split(',')
                    .map(|format| {
                        let scid_text = format.strip_prefix('~').unwrap_or(format);
                        let scid = template_string(Some(&to_int_if_int(scid_text)));
                        let active = active_by_rid
                            .iter()
                            .find(|(rid, _)| *rid == scid)
                            .is_some_and(|(_, active)| *active);
                        format!("{}{scid}", if active { "" } else { "~" })
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect::<Vec<_>>()
            .join(";");
        simulcast.insert("list1".to_owned(), Value::String(list));
        Ok(())
    }
}

fn apply_codec_options(
    codec_options: &ProducerCodecOptions,
    codec: &RtpCodecParameters,
    offer_rtp_parameters: &mut RtpParameters,
    codec_parameters: &mut Parameters,
    codec_rtcp_feedback: &mut Vec<RtcpFeedback>,
) -> MediasoupResult<()> {
    match codec.mime_type.to_lowercase().as_str() {
        "audio/opus" | "audio/multiopus" => {
            let offer_codec = offer_rtp_parameters
                .codecs
                .iter_mut()
                .find(|offer_codec| offer_codec.payload_type == codec.payload_type)
                .ok_or_else(|| MediasoupError::type_error("offer codec not found"))?;
            if let Some(opus_stereo) = codec_options.opus_stereo {
                offer_codec
                    .parameters
                    .insert("sprop-stereo".to_owned(), flag(opus_stereo));
                codec_parameters.insert("stereo".to_owned(), flag(opus_stereo));
            }
            if let Some(opus_fec) = codec_options.opus_fec {
                offer_codec
                    .parameters
                    .insert("useinbandfec".to_owned(), flag(opus_fec));
                codec_parameters.insert("useinbandfec".to_owned(), flag(opus_fec));
            }
            if let Some(opus_dtx) = codec_options.opus_dtx {
                offer_codec
                    .parameters
                    .insert("usedtx".to_owned(), flag(opus_dtx));
                codec_parameters.insert("usedtx".to_owned(), flag(opus_dtx));
            }
            if let Some(max_playback_rate) = codec_options.opus_max_playback_rate {
                codec_parameters
                    .insert("maxplaybackrate".to_owned(), Value::from(max_playback_rate));
            }
            if let Some(max_average_bitrate) = codec_options.opus_max_average_bitrate {
                codec_parameters.insert(
                    "maxaveragebitrate".to_owned(),
                    Value::from(max_average_bitrate),
                );
            }
            if let Some(ptime) = codec_options.opus_ptime {
                offer_codec
                    .parameters
                    .insert("ptime".to_owned(), Value::from(ptime));
                codec_parameters.insert("ptime".to_owned(), Value::from(ptime));
            }
            if codec_options.opus_nack != Some(true) {
                let keep = |feedback: &RtcpFeedback| {
                    feedback.feedback_type != "nack"
                        || feedback
                            .parameter
                            .as_deref()
                            .is_some_and(|parameter| !parameter.is_empty())
                };
                offer_codec.rtcp_feedback.retain(keep);
                codec_rtcp_feedback.retain(keep);
            }
        }
        "video/vp8" | "video/vp9" | "video/h264" | "video/h265" | "video/av1" => {
            if let Some(start_bitrate) = codec_options.video_google_start_bitrate {
                codec_parameters.insert(
                    "x-google-start-bitrate".to_owned(),
                    Value::from(start_bitrate),
                );
            }
            if let Some(max_bitrate) = codec_options.video_google_max_bitrate {
                codec_parameters
                    .insert("x-google-max-bitrate".to_owned(), Value::from(max_bitrate));
            }
            if let Some(min_bitrate) = codec_options.video_google_min_bitrate {
                codec_parameters
                    .insert("x-google-min-bitrate".to_owned(), Value::from(min_bitrate));
            }
        }
        _ => {}
    }
    Ok(())
}
