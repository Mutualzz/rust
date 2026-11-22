#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichSegment {
    pub text: String,
    pub tag: Option<String>,
}

fn open_tag(text: &str) -> Option<(&str, usize)> {
    let start = text.find('<')?;
    let after = &text[start + 1..];
    let end = after.find('>')?;
    let name = &after[..end];
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');
    valid.then_some((name, start))
}

pub fn rich_segments(text: &str) -> Vec<RichSegment> {
    let mut segments = Vec::new();
    let mut rest = text;
    let mut plain = String::new();
    while let Some((name, start)) = open_tag(rest) {
        let open_len = name.len() + 2;
        let closing = format!("</{name}>");
        let body_start = start + open_len;
        let Some(close) = rest[body_start..].find(&closing) else {
            plain.push_str(&rest[..body_start]);
            rest = &rest[body_start..];
            continue;
        };
        plain.push_str(&rest[..start]);
        if !plain.is_empty() {
            segments.push(RichSegment {
                text: std::mem::take(&mut plain),
                tag: None,
            });
        }
        segments.push(RichSegment {
            text: rest[body_start..body_start + close].to_owned(),
            tag: Some(name.to_owned()),
        });
        rest = &rest[body_start + close + closing.len()..];
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        segments.push(RichSegment {
            text: plain,
            tag: None,
        });
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> RichSegment {
        RichSegment {
            text: text.to_owned(),
            tag: None,
        }
    }

    #[test]
    fn splits_tagged_runs() {
        assert_eq!(
            rich_segments("Click <bold>Remind me</bold> on a message."),
            vec![
                plain("Click "),
                RichSegment {
                    text: "Remind me".to_owned(),
                    tag: Some("bold".to_owned()),
                },
                plain(" on a message."),
            ]
        );
        assert_eq!(rich_segments("a < b > c"), vec![plain("a < b > c")]);
        assert_eq!(rich_segments("<bold>open"), vec![plain("<bold>open")]);
    }
}
