use std::collections::HashSet;

use super::types::{ExtraHeaderExtension, RtcpFeedback, RtpCapabilities, RtpHeaderExtension};

pub fn add_nack_support_for_opus(rtp_capabilities: &mut RtpCapabilities) {
    for codec in &mut rtp_capabilities.codecs {
        let mime_type = codec.mime_type.to_lowercase();
        if (mime_type == "audio/opus" || mime_type == "audio/multiopus")
            && !codec.rtcp_feedback.iter().any(|feedback| {
                feedback.feedback_type == "nack"
                    && feedback.parameter.as_deref().is_none_or(str::is_empty)
            })
        {
            codec.rtcp_feedback.push(RtcpFeedback::new("nack", None));
        }
    }
}

pub fn add_header_extension_support(
    rtp_capabilities: &mut RtpCapabilities,
    header_extension: &ExtraHeaderExtension,
) {
    let mut preferred_id = None;
    if let Some(existing) = rtp_capabilities
        .header_extensions
        .iter()
        .find(|extension| extension.uri == header_extension.uri)
    {
        if existing.kind == header_extension.kind {
            return;
        }
        preferred_id = Some(existing.preferred_id);
    }
    let preferred_id = preferred_id.unwrap_or_else(|| {
        let used_ids: HashSet<u8> = rtp_capabilities
            .header_extensions
            .iter()
            .map(|extension| extension.preferred_id)
            .collect();
        let mut candidate = 1;
        while used_ids.contains(&candidate) {
            candidate += 1;
        }
        candidate
    });
    rtp_capabilities.header_extensions.push(RtpHeaderExtension {
        kind: header_extension.kind,
        uri: header_extension.uri.clone(),
        preferred_id,
        preferred_encrypt: Some(false),
        direction: header_extension.direction,
    });
}
