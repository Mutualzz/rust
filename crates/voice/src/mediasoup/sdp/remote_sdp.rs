use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::remote_media_section::{
    AnswerMediaSectionOptions, OfferMediaSectionOptions, RemoteMediaSection,
};
use crate::mediasoup::types::{
    DtlsParameters, DtlsRole, IceCandidate, IceParameters, MediaKind, PlainRtpParameters,
    ProducerCodecOptions, RtpEncodingParameters, RtpParameters,
};
use crate::mediasoup::{MediasoupError, MediasoupResult, VERSION};
use crate::sdp_transform;

const DEPENDENCY_DESCRIPTOR_CODECS: [&str; 2] = ["av1", "h264"];
const DEPENDENCY_DESCRIPTOR_URI: &str =
    "https://aomediacodec.github.io/av1-rtp-spec/#dependency-descriptor-rtp-header-extension";

#[derive(Clone, Debug, Default)]
pub struct RemoteSdpOptions {
    pub ice_parameters: Option<IceParameters>,
    pub ice_candidates: Option<Vec<IceCandidate>>,
    pub dtls_parameters: Option<DtlsParameters>,
    pub plain_rtp_parameters: Option<PlainRtpParameters>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaSectionIndex {
    pub index: usize,
    pub reuse_mid: Option<String>,
}

pub struct RemoteSdpSendOptions<'options> {
    pub offer_media_object: &'options Value,
    pub reuse_mid: Option<&'options str>,
    pub offer_rtp_parameters: &'options mut RtpParameters,
    pub answer_rtp_parameters: &'options RtpParameters,
    pub codec_options: Option<&'options ProducerCodecOptions>,
}

pub struct RemoteSdpReceiveOptions<'options> {
    pub mid: &'options str,
    pub kind: MediaKind,
    pub offer_rtp_parameters: &'options RtpParameters,
    pub stream_id: Option<&'options str>,
    pub track_id: Option<&'options str>,
}

#[derive(Clone, Debug)]
pub struct RemoteSdp {
    ice_parameters: Option<IceParameters>,
    ice_candidates: Option<Vec<IceCandidate>>,
    dtls_parameters: Option<DtlsParameters>,
    plain_rtp_parameters: Option<PlainRtpParameters>,
    media_sections: Vec<RemoteMediaSection>,
    mid_to_index: HashMap<String, usize>,
    first_mid: Option<String>,
    sdp_object: Map<String, Value>,
}

impl RemoteSdp {
    pub fn new(options: RemoteSdpOptions) -> MediasoupResult<Self> {
        let RemoteSdpOptions {
            ice_parameters,
            ice_candidates,
            dtls_parameters,
            plain_rtp_parameters,
        } = options;
        let mut sdp_object = Map::new();
        sdp_object.insert("version".to_owned(), Value::from(0));
        sdp_object.insert(
            "origin".to_owned(),
            json!({
                "address": "0.0.0.0",
                "ipVer": 4,
                "netType": "IN",
                "sessionId": "10000",
                "sessionVersion": 0,
                "username": format!("mediasoup-client-v{VERSION}"),
            }),
        );
        sdp_object.insert("name".to_owned(), Value::String("-".to_owned()));
        sdp_object.insert("timing".to_owned(), json!({ "start": 0, "stop": 0 }));
        sdp_object.insert("iceOptions".to_owned(), Value::String("ice2".to_owned()));
        if ice_parameters
            .as_ref()
            .is_some_and(|parameters| parameters.ice_lite == Some(true))
        {
            sdp_object.insert("icelite".to_owned(), Value::String("ice-lite".to_owned()));
        }
        if let Some(dtls_parameters) = &dtls_parameters {
            sdp_object.insert(
                "msidSemantic".to_owned(),
                json!({ "semantic": "WMS", "token": "*" }),
            );
            let fingerprint = dtls_parameters.fingerprints.last().ok_or_else(|| {
                MediasoupError::type_error("dtlsParameters.fingerprints is empty")
            })?;
            sdp_object.insert(
                "fingerprint".to_owned(),
                json!({ "type": fingerprint.algorithm, "hash": fingerprint.value }),
            );
            sdp_object.insert(
                "groups".to_owned(),
                json!([{ "type": "BUNDLE", "mids": "" }]),
            );
        }
        if let Some(plain) = &plain_rtp_parameters
            && let Some(origin) = sdp_object.get_mut("origin").and_then(Value::as_object_mut)
        {
            origin.insert("address".to_owned(), Value::String(plain.ip.clone()));
            origin.insert("ipVer".to_owned(), Value::from(plain.ip_version));
        }
        Ok(Self {
            ice_parameters,
            ice_candidates,
            dtls_parameters,
            plain_rtp_parameters,
            media_sections: Vec::new(),
            mid_to_index: HashMap::new(),
            first_mid: None,
            sdp_object,
        })
    }

    pub fn update_ice_parameters(&mut self, ice_parameters: IceParameters) {
        if ice_parameters.ice_lite == Some(true) {
            self.sdp_object
                .insert("icelite".to_owned(), Value::String("ice-lite".to_owned()));
        } else {
            self.sdp_object.remove("icelite");
        }
        for media_section in &mut self.media_sections {
            media_section.set_ice_parameters(&ice_parameters);
        }
        self.ice_parameters = Some(ice_parameters);
    }

    pub fn update_dtls_role(&mut self, role: DtlsRole) {
        if let Some(dtls_parameters) = &mut self.dtls_parameters {
            dtls_parameters.role = Some(role);
        }
        for media_section in &mut self.media_sections {
            media_section.set_dtls_role(Some(role));
        }
    }

    pub fn set_session_extmap_allow_mixed(&mut self) {
        self.sdp_object.insert(
            "extmapAllowMixed".to_owned(),
            Value::String("extmap-allow-mixed".to_owned()),
        );
    }

    pub fn get_next_media_section_idx(&self) -> MediaSectionIndex {
        for (index, media_section) in self.media_sections.iter().enumerate() {
            if media_section.closed() {
                return MediaSectionIndex {
                    index,
                    reuse_mid: Some(media_section.mid()),
                };
            }
        }
        MediaSectionIndex {
            index: self.media_sections.len(),
            reuse_mid: None,
        }
    }

    fn dtls_role(&self) -> Option<Option<DtlsRole>> {
        self.dtls_parameters
            .as_ref()
            .map(|dtls_parameters| dtls_parameters.role)
    }

    pub fn send(&mut self, options: RemoteSdpSendOptions<'_>) -> MediasoupResult<()> {
        let RemoteSdpSendOptions {
            offer_media_object,
            reuse_mid,
            offer_rtp_parameters,
            answer_rtp_parameters,
            codec_options,
        } = options;
        let mut media_section = RemoteMediaSection::new_answer(AnswerMediaSectionOptions {
            ice_parameters: self.ice_parameters.as_ref(),
            ice_candidates: self.ice_candidates.as_deref(),
            dtls_role: self.dtls_role(),
            plain_rtp_parameters: self.plain_rtp_parameters.as_ref(),
            offer_media_object,
            offer_rtp_parameters,
            answer_rtp_parameters,
            codec_options,
        })?;

        let media_object = media_section.object_mut();
        let has_dependency_descriptor_codec = media_object
            .get("rtp")
            .and_then(Value::as_array)
            .is_some_and(|rtp_lines| {
                rtp_lines.iter().any(|rtp| {
                    rtp.get("codec")
                        .and_then(Value::as_str)
                        .is_some_and(|codec| {
                            DEPENDENCY_DESCRIPTOR_CODECS.contains(&codec.to_lowercase().as_str())
                        })
                })
            });
        if !has_dependency_descriptor_codec
            && let Some(extensions) = media_object.get_mut("ext").and_then(Value::as_array_mut)
        {
            extensions.retain(|extension| {
                extension.get("uri").and_then(Value::as_str) != Some(DEPENDENCY_DESCRIPTOR_URI)
            });
        }

        if let Some(reuse_mid) = reuse_mid.filter(|mid| !mid.is_empty()) {
            self.replace_media_section(media_section, Some(reuse_mid))
        } else if !self.mid_to_index.contains_key(&media_section.mid()) {
            self.add_media_section(media_section);
            Ok(())
        } else {
            self.replace_media_section(media_section, None)
        }
    }

    pub fn receive(&mut self, options: RemoteSdpReceiveOptions<'_>) -> MediasoupResult<()> {
        self.set_session_extmap_allow_mixed();
        let media_section = RemoteMediaSection::new_offer(OfferMediaSectionOptions {
            ice_parameters: self.ice_parameters.as_ref(),
            ice_candidates: self.ice_candidates.as_deref(),
            dtls_role: self.dtls_role(),
            plain_rtp_parameters: self.plain_rtp_parameters.as_ref(),
            mid: options.mid,
            kind: options.kind,
            offer_rtp_parameters: options.offer_rtp_parameters,
            stream_id: options.stream_id,
            track_id: options.track_id,
        })?;
        let reusable_mid = self
            .media_sections
            .iter()
            .find(|existing| {
                existing.closed()
                    && existing.object().get("type").and_then(Value::as_str)
                        == Some(options.kind.as_str())
            })
            .map(RemoteMediaSection::mid);
        match reusable_mid {
            Some(mid) => self.replace_media_section(media_section, Some(&mid)),
            None => {
                self.add_media_section(media_section);
                Ok(())
            }
        }
    }

    pub fn pause_media_section(&mut self, mid: &str) -> MediasoupResult<()> {
        self.find_media_section(mid)?.pause();
        Ok(())
    }

    pub fn resume_sending_media_section(&mut self, mid: &str) -> MediasoupResult<()> {
        self.find_media_section(mid)?.resume();
        Ok(())
    }

    pub fn resume_receiving_media_section(&mut self, mid: &str) -> MediasoupResult<()> {
        self.find_media_section(mid)?.resume();
        Ok(())
    }

    pub fn disable_media_section(&mut self, mid: &str) -> MediasoupResult<()> {
        self.find_media_section(mid)?.disable();
        Ok(())
    }

    pub fn close_media_section(&mut self, mid: &str) -> MediasoupResult<bool> {
        self.find_media_section(mid)?;
        if self.first_mid.as_deref() == Some(mid) {
            self.disable_media_section(mid)?;
            return Ok(false);
        }
        self.find_media_section(mid)?.close();
        self.regenerate_bundle_mids();
        Ok(true)
    }

    pub fn mux_media_section_simulcast(
        &mut self,
        mid: &str,
        encodings: &[RtpEncodingParameters],
    ) -> MediasoupResult<()> {
        self.find_media_section(mid)?
            .mux_simulcast_streams(encodings)
    }

    pub fn get_sdp(&mut self) -> String {
        if let Some(origin) = self
            .sdp_object
            .get_mut("origin")
            .and_then(Value::as_object_mut)
        {
            let next_version = origin
                .get("sessionVersion")
                .and_then(Value::as_u64)
                .unwrap_or_default()
                + 1;
            origin.insert("sessionVersion".to_owned(), Value::from(next_version));
        }
        let mut session = self.sdp_object.clone();
        session.insert(
            "media".to_owned(),
            Value::Array(
                self.media_sections
                    .iter()
                    .map(|media_section| Value::Object(media_section.object().clone()))
                    .collect(),
            ),
        );
        sdp_transform::write(&Value::Object(session))
    }

    pub fn media_sections(&self) -> &[RemoteMediaSection] {
        &self.media_sections
    }

    fn add_media_section(&mut self, media_section: RemoteMediaSection) {
        if self.first_mid.as_deref().is_none_or(str::is_empty) {
            self.first_mid = Some(media_section.mid());
        }
        self.mid_to_index
            .insert(media_section.mid(), self.media_sections.len());
        self.media_sections.push(media_section);
        self.regenerate_bundle_mids();
    }

    fn replace_media_section(
        &mut self,
        media_section: RemoteMediaSection,
        reuse_mid: Option<&str>,
    ) -> MediasoupResult<()> {
        match reuse_mid {
            Some(reuse_mid) => {
                let index = *self.mid_to_index.get(reuse_mid).ok_or_else(|| {
                    MediasoupError::invalid(format!(
                        "no media section found for reuseMid '{reuse_mid}'"
                    ))
                })?;
                let old_mid = self.media_sections[index].mid();
                self.mid_to_index.remove(&old_mid);
                self.mid_to_index.insert(media_section.mid(), index);
                self.media_sections[index] = media_section;
                self.regenerate_bundle_mids();
            }
            None => {
                let mid = media_section.mid();
                let index = *self.mid_to_index.get(&mid).ok_or_else(|| {
                    MediasoupError::invalid(format!("no media section found with mid '{mid}'"))
                })?;
                self.media_sections[index] = media_section;
            }
        }
        Ok(())
    }

    fn find_media_section(&mut self, mid: &str) -> MediasoupResult<&mut RemoteMediaSection> {
        let index = *self.mid_to_index.get(mid).ok_or_else(|| {
            MediasoupError::invalid(format!("no media section found with mid '{mid}'"))
        })?;
        Ok(&mut self.media_sections[index])
    }

    fn regenerate_bundle_mids(&mut self) {
        if self.dtls_parameters.is_none() {
            return;
        }
        let mids = self
            .media_sections
            .iter()
            .filter(|media_section| !media_section.closed())
            .map(RemoteMediaSection::mid)
            .collect::<Vec<_>>()
            .join(" ");
        if let Some(group) = self
            .sdp_object
            .get_mut("groups")
            .and_then(Value::as_array_mut)
            .and_then(|groups| groups.first_mut())
            .and_then(Value::as_object_mut)
        {
            group.insert("mids".to_owned(), Value::String(mids));
        }
    }
}
