use serde_json::Value;

use super::{parse, parse_params, write};

const CHROME_OFFER: &str = include_str!("fixtures/chrome_offer.sdp");
const CHROME_OFFER_JSON: &str = include_str!("fixtures/chrome_offer.json");
const CHROME_OFFER_WRITTEN: &str = include_str!("fixtures/chrome_offer.written.sdp");
const PARAMS_JSON: &str = include_str!("fixtures/params.json");

#[test]
fn parse_matches_the_javascript_library() {
    let expected: Value = serde_json::from_str(CHROME_OFFER_JSON).expect("fixture json");
    assert_eq!(parse(CHROME_OFFER), expected);
}

#[test]
fn write_matches_the_javascript_library() {
    assert_eq!(write(&parse(CHROME_OFFER)), CHROME_OFFER_WRITTEN);
}

#[test]
fn written_sdp_parses_back_to_the_same_session() {
    let parsed = parse(CHROME_OFFER);
    assert_eq!(parse(&write(&parsed)), parsed);
}

#[test]
fn params_keep_non_canonical_numbers_as_strings() {
    let expected: Value = serde_json::from_str(PARAMS_JSON).expect("fixture json");
    let params = parse_params(
        "minptime=10;useinbandfec=1; profile-level-id=42e01f;flag;x=1.5;big=4611731400430051336",
    );
    let defined: serde_json::Map<String, Value> = params
        .into_iter()
        .filter(|(_key, value)| !value.is_null())
        .collect();
    assert_eq!(Value::Object(defined), expected);
}
