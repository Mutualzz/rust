use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

pub(super) enum Format {
    Fixed(&'static str),
    Dynamic(fn(&Value) -> String),
}

pub(super) struct Rule {
    pub name: Option<&'static str>,
    pub push: Option<&'static str>,
    pub reg: Regex,
    pub names: &'static [&'static str],
    pub format: Format,
}

struct RuleSpec {
    name: Option<&'static str>,
    push: Option<&'static str>,
    reg: Option<&'static str>,
    names: &'static [&'static str],
    format: Option<Format>,
}

const fn named(name: &'static str) -> RuleSpec {
    RuleSpec {
        name: Some(name),
        push: None,
        reg: None,
        names: &[],
        format: None,
    }
}

fn is_set(object: &Value, key: &str) -> bool {
    object.get(key).is_some_and(|value| !value.is_null())
}

fn is_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number
            .as_f64()
            .is_some_and(|float| float != 0.0 && !float.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

fn truthy(object: &Value, key: &str) -> bool {
    is_truthy(object.get(key))
}

fn specs(line_type: char) -> Vec<RuleSpec> {
    match line_type {
        'v' => vec![RuleSpec {
            reg: Some(r"^(\d*)$"),
            ..named("version")
        }],
        'o' => vec![RuleSpec {
            reg: Some(r"^(\S*) (\d*) (\d*) (\S*) IP(\d) (\S*)"),
            names: &[
                "username",
                "sessionId",
                "sessionVersion",
                "netType",
                "ipVer",
                "address",
            ],
            format: Some(Format::Fixed("%s %s %d %s IP%d %s")),
            ..named("origin")
        }],
        's' => vec![named("name")],
        'i' => vec![named("description")],
        'u' => vec![named("uri")],
        'e' => vec![named("email")],
        'p' => vec![named("phone")],
        'z' => vec![named("timezones")],
        'r' => vec![named("repeats")],
        't' => vec![RuleSpec {
            reg: Some(r"^(\d*) (\d*)"),
            names: &["start", "stop"],
            format: Some(Format::Fixed("%d %d")),
            ..named("timing")
        }],
        'c' => vec![RuleSpec {
            reg: Some(r"^IN IP(\d) (\S*)"),
            names: &["version", "ip"],
            format: Some(Format::Fixed("IN IP%d %s")),
            ..named("connection")
        }],
        'b' => vec![RuleSpec {
            name: None,
            push: Some("bandwidth"),
            reg: Some(r"^(TIAS|AS|CT|RR|RS):(\d*)"),
            names: &["type", "limit"],
            format: Some(Format::Fixed("%s:%s")),
        }],
        'm' => vec![RuleSpec {
            name: None,
            push: None,
            reg: Some(r"^(\w*) (\d*) ([\w/]*)(?: (.*))?"),
            names: &["type", "port", "protocol", "payloads"],
            format: Some(Format::Fixed("%s %d %s %s")),
        }],
        'a' => attribute_specs(),
        _ => Vec::new(),
    }
}

fn pushed(
    push: &'static str,
    reg: &'static str,
    names: &'static [&'static str],
    format: Format,
) -> RuleSpec {
    RuleSpec {
        name: None,
        push: Some(push),
        reg: Some(reg),
        names,
        format: Some(format),
    }
}

fn single(name: &'static str, reg: &'static str, format: Option<&'static str>) -> RuleSpec {
    RuleSpec {
        reg: Some(reg),
        format: format.map(Format::Fixed),
        ..named(name)
    }
}

fn grouped(
    name: &'static str,
    reg: &'static str,
    names: &'static [&'static str],
    format: Format,
) -> RuleSpec {
    RuleSpec {
        reg: Some(reg),
        names,
        format: Some(format),
        ..named(name)
    }
}

fn attribute_specs() -> Vec<RuleSpec> {
    vec![
        pushed(
            "rtp",
            r"^rtpmap:(\d*) ([\w\-.]*)(?:\s*/(\d*)(?:\s*/(\S*))?)?",
            &["payload", "codec", "rate", "encoding"],
            Format::Dynamic(|object| {
                if truthy(object, "encoding") {
                    "rtpmap:%d %s/%s/%s"
                } else if truthy(object, "rate") {
                    "rtpmap:%d %s/%s"
                } else {
                    "rtpmap:%d %s"
                }
                .to_owned()
            }),
        ),
        pushed(
            "fmtp",
            r"^fmtp:(\d*) ([\S| ]*)",
            &["payload", "config"],
            Format::Fixed("fmtp:%d %s"),
        ),
        single("control", r"^control:(.*)", Some("control:%s")),
        grouped(
            "rtcp",
            r"^rtcp:(\d*)(?: (\S*) IP(\d) (\S*))?",
            &["port", "netType", "ipVer", "address"],
            Format::Dynamic(|object| {
                if is_set(object, "address") {
                    "rtcp:%d %s IP%d %s"
                } else {
                    "rtcp:%d"
                }
                .to_owned()
            }),
        ),
        pushed(
            "rtcpFbTrrInt",
            r"^rtcp-fb:(\*|\d*) trr-int (\d*)",
            &["payload", "value"],
            Format::Fixed("rtcp-fb:%s trr-int %d"),
        ),
        pushed(
            "rtcpFb",
            r"^rtcp-fb:(\*|\d*) ([\w\-_]*)(?: ([\w\-_]*))?",
            &["payload", "type", "subtype"],
            Format::Dynamic(|object| {
                if is_set(object, "subtype") {
                    "rtcp-fb:%s %s %s"
                } else {
                    "rtcp-fb:%s %s"
                }
                .to_owned()
            }),
        ),
        pushed(
            "ext",
            r"^extmap:(\d+)(?:/(\w+))?(?: (urn:ietf:params:rtp-hdrext:encrypt))? (\S*)(?: (\S*))?",
            &["value", "direction", "encrypt-uri", "uri", "config"],
            Format::Dynamic(|object| {
                let mut format = String::from("extmap:%d");
                format.push_str(if truthy(object, "direction") {
                    "/%s"
                } else {
                    "%v"
                });
                format.push_str(if truthy(object, "encrypt-uri") {
                    " %s"
                } else {
                    "%v"
                });
                format.push_str(" %s");
                if truthy(object, "config") {
                    format.push_str(" %s");
                }
                format
            }),
        ),
        single("extmapAllowMixed", r"^(extmap-allow-mixed)", None),
        pushed(
            "crypto",
            r"^crypto:(\d*) ([\w_]*) (\S*)(?: (\S*))?",
            &["id", "suite", "config", "sessionConfig"],
            Format::Dynamic(|object| {
                if is_set(object, "sessionConfig") {
                    "crypto:%d %s %s %s"
                } else {
                    "crypto:%d %s %s"
                }
                .to_owned()
            }),
        ),
        single("setup", r"^setup:(\w*)", Some("setup:%s")),
        single(
            "connectionType",
            r"^connection:(new|existing)",
            Some("connection:%s"),
        ),
        single("mid", r"^mid:([^\s]*)", Some("mid:%s")),
        pushed(
            "msid",
            r"^msid:([\w-]+)(?: ([\w-]+))?",
            &["id", "appdata"],
            Format::Fixed("msid:%s %s"),
        ),
        single("ptime", r"^ptime:(\d*(?:\.\d*)*)", Some("ptime:%d")),
        single(
            "maxptime",
            r"^maxptime:(\d*(?:\.\d*)*)",
            Some("maxptime:%d"),
        ),
        single("direction", r"^(sendrecv|recvonly|sendonly|inactive)", None),
        single("icelite", r"^(ice-lite)", None),
        single("iceUfrag", r"^ice-ufrag:(\S*)", Some("ice-ufrag:%s")),
        single("icePwd", r"^ice-pwd:(\S*)", Some("ice-pwd:%s")),
        grouped(
            "fingerprint",
            r"^fingerprint:(\S*) (\S*)",
            &["type", "hash"],
            Format::Fixed("fingerprint:%s %s"),
        ),
        pushed(
            "candidates",
            r"^candidate:(\S*) (\d*) (\S*) (\d*) (\S*) (\d*) typ (\S*)(?: raddr (\S*) rport (\d*))?(?: tcptype (\S*))?(?: generation (\d*))?(?: network-id (\d*))?(?: network-cost (\d*))?",
            &[
                "foundation",
                "component",
                "transport",
                "priority",
                "ip",
                "port",
                "type",
                "raddr",
                "rport",
                "tcptype",
                "generation",
                "network-id",
                "network-cost",
            ],
            Format::Dynamic(|object| {
                let mut format = String::from("candidate:%s %d %s %d %s %d typ %s");
                format.push_str(if is_set(object, "raddr") {
                    " raddr %s rport %d"
                } else {
                    "%v%v"
                });
                format.push_str(if is_set(object, "tcptype") {
                    " tcptype %s"
                } else {
                    "%v"
                });
                if is_set(object, "generation") {
                    format.push_str(" generation %d");
                }
                format.push_str(if is_set(object, "network-id") {
                    " network-id %d"
                } else {
                    "%v"
                });
                format.push_str(if is_set(object, "network-cost") {
                    " network-cost %d"
                } else {
                    "%v"
                });
                format
            }),
        ),
        single("endOfCandidates", r"^(end-of-candidates)", None),
        single(
            "remoteCandidates",
            r"^remote-candidates:(.*)",
            Some("remote-candidates:%s"),
        ),
        single("iceOptions", r"^ice-options:(\S*)", Some("ice-options:%s")),
        pushed(
            "ssrcs",
            r"^ssrc:(\d*) ([\w_-]*)(?::(.*))?",
            &["id", "attribute", "value"],
            Format::Dynamic(|object| {
                let mut format = String::from("ssrc:%d");
                if is_set(object, "attribute") {
                    format.push_str(" %s");
                    if is_set(object, "value") {
                        format.push_str(":%s");
                    }
                }
                format
            }),
        ),
        pushed(
            "ssrcGroups",
            r"^ssrc-group:([\x21\x23\x24\x25\x26\x27\x2A\x2B\x2D\x2E\w]*) (.*)",
            &["semantics", "ssrcs"],
            Format::Fixed("ssrc-group:%s %s"),
        ),
        grouped(
            "msidSemantic",
            r"^msid-semantic:\s?(\w*) (\S*)",
            &["semantic", "token"],
            Format::Fixed("msid-semantic: %s %s"),
        ),
        pushed(
            "groups",
            r"^group:(\w*) (.*)",
            &["type", "mids"],
            Format::Fixed("group:%s %s"),
        ),
        single("rtcpMux", r"^(rtcp-mux)", None),
        single("rtcpRsize", r"^(rtcp-rsize)", None),
        grouped(
            "sctpmap",
            r"^sctpmap:([\w_/]*) (\S*)(?: (\S*))?",
            &["sctpmapNumber", "app", "maxMessageSize"],
            Format::Dynamic(|object| {
                if is_set(object, "maxMessageSize") {
                    "sctpmap:%s %s %s"
                } else {
                    "sctpmap:%s %s"
                }
                .to_owned()
            }),
        ),
        single(
            "xGoogleFlag",
            r"^x-google-flag:([^\s]*)",
            Some("x-google-flag:%s"),
        ),
        pushed(
            "rids",
            r"^rid:([\d\w]+) (\w+)(?: ([\S| ]*))?",
            &["id", "direction", "params"],
            Format::Dynamic(|object| {
                if truthy(object, "params") {
                    "rid:%s %s %s"
                } else {
                    "rid:%s %s"
                }
                .to_owned()
            }),
        ),
        pushed(
            "imageattrs",
            r"^imageattr:(\d+|\*)[\s\t]+(send|recv)[\s\t]+(\*|\[\S+\](?:[\s\t]+\[\S+\])*)(?:[\s\t]+(recv|send)[\s\t]+(\*|\[\S+\](?:[\s\t]+\[\S+\])*))?",
            &["pt", "dir1", "attrs1", "dir2", "attrs2"],
            Format::Dynamic(|object| {
                let mut format = String::from("imageattr:%s %s %s");
                if truthy(object, "dir2") {
                    format.push_str(" %s %s");
                }
                format
            }),
        ),
        grouped(
            "simulcast",
            r"^simulcast:(send|recv) ([a-zA-Z0-9\-_~;,]+)(?:\s?(send|recv) ([a-zA-Z0-9\-_~;,]+))?$",
            &["dir1", "list1", "dir2", "list2"],
            Format::Dynamic(|object| {
                let mut format = String::from("simulcast:%s %s");
                if truthy(object, "dir2") {
                    format.push_str(" %s %s");
                }
                format
            }),
        ),
        grouped(
            "simulcast_03",
            r"^simulcast:[\s\t]+([\S+\s\t]+)$",
            &["value"],
            Format::Fixed("simulcast: %s"),
        ),
        single(
            "framerate",
            r"^framerate:(\d+(?:$|\.\d+))",
            Some("framerate:%s"),
        ),
        grouped(
            "sourceFilter",
            r"^source-filter: *(excl|incl) (\S*) (IP4|IP6|\*) (\S*) (.*)",
            &[
                "filterMode",
                "netType",
                "addressTypes",
                "destAddress",
                "srcList",
            ],
            Format::Fixed("source-filter: %s %s %s %s %s"),
        ),
        single("bundleOnly", r"^(bundle-only)", None),
        single("label", r"^label:(.+)", Some("label:%s")),
        single("sctpPort", r"^sctp-port:(\d+)$", Some("sctp-port:%s")),
        single(
            "maxMessageSize",
            r"^max-message-size:(\d+)$",
            Some("max-message-size:%s"),
        ),
        pushed(
            "tsRefClocks",
            r"^ts-refclk:([^\s=]*)(?:=(\S*))?",
            &["clksrc", "clksrcExt"],
            Format::Dynamic(|object| {
                let mut format = String::from("ts-refclk:%s");
                if is_set(object, "clksrcExt") {
                    format.push_str("=%s");
                }
                format
            }),
        ),
        grouped(
            "mediaClk",
            r"^mediaclk:(?:id=(\S*))? *([^\s=]*)(?:=(\S*))?(?: *rate=(\d+)/(\d+))?",
            &[
                "id",
                "mediaClockName",
                "mediaClockValue",
                "rateNumerator",
                "rateDenominator",
            ],
            Format::Dynamic(|object| {
                let mut format = String::from("mediaclk:");
                format.push_str(if is_set(object, "id") {
                    "id=%s %s"
                } else {
                    "%v%s"
                });
                if is_set(object, "mediaClockValue") {
                    format.push_str("=%s");
                }
                if is_set(object, "rateNumerator") {
                    format.push_str(" rate=%s");
                }
                if is_set(object, "rateDenominator") {
                    format.push_str("/%s");
                }
                format
            }),
        ),
        single("keywords", r"^keywds:(.+)$", Some("keywds:%s")),
        single("content", r"^content:(.+)", Some("content:%s")),
        single(
            "bfcpFloorCtrl",
            r"^floorctrl:(c-only|s-only|c-s)",
            Some("floorctrl:%s"),
        ),
        single("bfcpConfId", r"^confid:(\d+)", Some("confid:%s")),
        single("bfcpUserId", r"^userid:(\d+)", Some("userid:%s")),
        grouped(
            "bfcpFloorId",
            r"^floorid:(.+) (?:m-stream|mstrm):(.+)",
            &["id", "mStream"],
            Format::Fixed("floorid:%s mstrm:%s"),
        ),
        RuleSpec {
            name: None,
            push: Some("invalid"),
            reg: None,
            names: &["value"],
            format: None,
        },
    ]
}

pub(super) const LINE_TYPES: &str = "vosiuepztrcbma";

static GRAMMAR: LazyLock<Vec<(char, Vec<Rule>)>> = LazyLock::new(|| {
    LINE_TYPES
        .chars()
        .map(|line_type| {
            let rules = specs(line_type)
                .into_iter()
                .map(|spec| Rule {
                    name: spec.name,
                    push: spec.push,
                    reg: Regex::new(spec.reg.unwrap_or("(.*)")).expect("valid sdp grammar regex"),
                    names: spec.names,
                    format: spec.format.unwrap_or(Format::Fixed("%s")),
                })
                .collect();
            (line_type, rules)
        })
        .collect()
});

pub(super) fn rules(line_type: char) -> &'static [Rule] {
    GRAMMAR
        .iter()
        .find(|(candidate, _rules)| *candidate == line_type)
        .map(|(_line_type, rules)| rules.as_slice())
        .unwrap_or(&[])
}
