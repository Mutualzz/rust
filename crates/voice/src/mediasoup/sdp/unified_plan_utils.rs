use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use crate::mediasoup::js::{is_truthy, string_to_number, template_string, to_number};
use crate::mediasoup::types::{RtpCodecParameters, RtpEncodingParameters, RtxParameters};
use crate::mediasoup::{MediasoupError, MediasoupResult};

static WHITESPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+").expect("valid whitespace regex"));

fn lines_of<'value>(media: &'value Value, key: &str) -> &'value [Value] {
    media
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn fid_ssrcs(line: &Value) -> Option<Vec<f64>> {
    if line.get("semantics").and_then(Value::as_str) != Some("FID") {
        return None;
    }
    let ssrcs = template_string(line.get("ssrcs"));
    Some(WHITESPACE.split(&ssrcs).map(string_to_number).collect())
}

fn as_ssrc(number: f64) -> Option<u32> {
    (number.fract() == 0.0 && number > 0.0 && number <= f64::from(u32::MAX))
        .then_some(number as u32)
}

pub fn get_rtp_encodings(
    offer_media_object: &Value,
    codecs: &[RtpCodecParameters],
) -> MediasoupResult<Vec<RtpEncodingParameters>> {
    let mut ssrcs: Vec<f64> = Vec::new();
    for line in lines_of(offer_media_object, "ssrcs") {
        let ssrc = line.get("id");
        if is_truthy(ssrc) {
            let number = to_number(ssrc);
            if !ssrcs.contains(&number) {
                ssrcs.push(number);
            }
        }
    }
    if ssrcs.is_empty() {
        return Err(MediasoupError::invalid("no a=ssrc lines found"));
    }

    let mut ssrc_to_rtx_ssrc: Vec<(f64, Option<f64>)> = Vec::new();
    for line in lines_of(offer_media_object, "ssrcGroups") {
        let Some(group) = fid_ssrcs(line) else {
            continue;
        };
        let ssrc = group.first().copied().unwrap_or(f64::NAN);
        let rtx_ssrc = group.get(1).copied().unwrap_or(f64::NAN);
        if ssrcs.contains(&ssrc) {
            ssrcs.retain(|existing| *existing != ssrc && *existing != rtx_ssrc);
            match ssrc_to_rtx_ssrc
                .iter_mut()
                .find(|(existing, _)| *existing == ssrc)
            {
                Some(entry) => entry.1 = Some(rtx_ssrc),
                None => ssrc_to_rtx_ssrc.push((ssrc, Some(rtx_ssrc))),
            }
        }
    }
    for ssrc in ssrcs {
        match ssrc_to_rtx_ssrc
            .iter_mut()
            .find(|(existing, _)| *existing == ssrc)
        {
            Some(entry) => entry.1 = None,
            None => ssrc_to_rtx_ssrc.push((ssrc, None)),
        }
    }

    Ok(ssrc_to_rtx_ssrc
        .into_iter()
        .map(|(ssrc, rtx_ssrc)| RtpEncodingParameters {
            ssrc: as_ssrc(ssrc),
            rtx: rtx_ssrc
                .filter(|rtx| *rtx != 0.0 && !rtx.is_nan() && codecs.len() > 1)
                .and_then(as_ssrc)
                .map(|ssrc| RtxParameters { ssrc }),
            ..RtpEncodingParameters::default()
        })
        .collect())
}

pub fn add_legacy_simulcast(
    offer_media_object: &mut Value,
    num_streams: u32,
) -> MediasoupResult<()> {
    if num_streams <= 1 {
        return Err(MediasoupError::type_error(
            "numStreams must be greater than 1",
        ));
    }
    let ssrc_msid_line = lines_of(offer_media_object, "ssrcs")
        .iter()
        .find(|line| line.get("attribute").and_then(Value::as_str) == Some("msid"))
        .ok_or_else(|| MediasoupError::invalid("a=ssrc line with msid information not found"))?;
    let msid_value = template_string(ssrc_msid_line.get("value"));
    let mut msid_parts = msid_value.split(' ');
    let stream_id = msid_parts.next().unwrap_or_default().to_owned();
    let track_id = msid_parts.next().unwrap_or("undefined").to_owned();
    let first_ssrc = to_number(ssrc_msid_line.get("id"));

    let first_rtx_ssrc = lines_of(offer_media_object, "ssrcGroups")
        .iter()
        .filter_map(fid_ssrcs)
        .find(|group| group.first().copied().unwrap_or(f64::NAN) == first_ssrc)
        .map(|group| group.get(1).copied().unwrap_or(f64::NAN));

    let cname = lines_of(offer_media_object, "ssrcs")
        .iter()
        .find(|line| line.get("attribute").and_then(Value::as_str) == Some("cname"))
        .ok_or_else(|| MediasoupError::invalid("a=ssrc line with cname information not found"))?
        .get("value")
        .cloned()
        .unwrap_or(Value::Null);

    let has_rtx = first_rtx_ssrc.is_some_and(|rtx| rtx != 0.0 && !rtx.is_nan());
    let ssrcs: Vec<f64> = (0..num_streams)
        .map(|index| first_ssrc + f64::from(index))
        .collect();
    let rtx_ssrcs: Vec<f64> = if has_rtx {
        let first_rtx = first_rtx_ssrc.unwrap_or_default();
        (0..num_streams)
            .map(|index| first_rtx + f64::from(index))
            .collect()
    } else {
        Vec::new()
    };

    let msid = format!("{stream_id} {track_id}");
    let number = |value: f64| json!(value as u64);
    let ssrc_list = ssrcs
        .iter()
        .map(|ssrc| template_string(Some(&number(*ssrc))))
        .collect::<Vec<_>>()
        .join(" ");
    let mut ssrc_groups = vec![json!({ "semantics": "SIM", "ssrcs": ssrc_list })];
    let mut ssrc_lines = Vec::new();
    for ssrc in &ssrcs {
        ssrc_lines.push(json!({ "id": number(*ssrc), "attribute": "cname", "value": cname }));
        ssrc_lines.push(json!({ "id": number(*ssrc), "attribute": "msid", "value": msid }));
    }
    for (ssrc, rtx_ssrc) in ssrcs.iter().zip(&rtx_ssrcs) {
        ssrc_lines.push(json!({ "id": number(*rtx_ssrc), "attribute": "cname", "value": cname }));
        ssrc_lines.push(json!({ "id": number(*rtx_ssrc), "attribute": "msid", "value": msid }));
        ssrc_groups.push(json!({
            "semantics": "FID",
            "ssrcs": format!("{} {}", template_string(Some(&number(*ssrc))), template_string(Some(&number(*rtx_ssrc)))),
        }));
    }
    if let Some(media) = offer_media_object.as_object_mut() {
        media.insert("ssrcGroups".to_owned(), Value::Array(ssrc_groups));
        media.insert("ssrcs".to_owned(), Value::Array(ssrc_lines));
    }
    Ok(())
}
