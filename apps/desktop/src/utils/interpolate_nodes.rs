const TOKEN_MARK: char = '\u{2063}';

pub fn name_token(index: usize) -> String {
    format!("{TOKEN_MARK}{index}{TOKEN_MARK}")
}

#[derive(Debug, PartialEq, Eq)]
pub enum TemplatePart<'a> {
    Text(&'a str),
    Node(usize),
}

pub fn interpolate_nodes(template: &str) -> Vec<TemplatePart<'_>> {
    let mut parts = Vec::new();
    let mut text_start = 0;
    let mut search_from = 0;
    while let Some(offset) = template[search_from..].find(TOKEN_MARK) {
        let open = search_from + offset;
        let digits_start = open + TOKEN_MARK.len_utf8();
        let digits_length = template[digits_start..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let close = digits_start + digits_length;
        if digits_length == 0 || !template[close..].starts_with(TOKEN_MARK) {
            search_from = digits_start;
            continue;
        }
        if open > text_start {
            parts.push(TemplatePart::Text(&template[text_start..open]));
        }
        let index = template[digits_start..close].parse().unwrap_or(usize::MAX);
        parts.push(TemplatePart::Node(index));
        text_start = close + TOKEN_MARK.len_utf8();
        search_from = text_start;
    }
    if text_start < template.len() {
        parts.push(TemplatePart::Text(&template[text_start..]));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_text_around_tokens() {
        let template = format!("{}'s screen", name_token(0));
        assert_eq!(
            interpolate_nodes(&template),
            [TemplatePart::Node(0), TemplatePart::Text("'s screen")]
        );
        let template = format!("Bildschirm von {} und {}", name_token(0), name_token(1));
        assert_eq!(
            interpolate_nodes(&template),
            [
                TemplatePart::Text("Bildschirm von "),
                TemplatePart::Node(0),
                TemplatePart::Text(" und "),
                TemplatePart::Node(1),
            ]
        );
    }

    #[test]
    fn malformed_tokens_stay_text() {
        let template = format!("a{TOKEN_MARK}x{TOKEN_MARK}b");
        assert_eq!(
            interpolate_nodes(&template),
            [TemplatePart::Text(&template)]
        );
        assert_eq!(interpolate_nodes(""), []);
        assert_eq!(interpolate_nodes("plain"), [TemplatePart::Text("plain")]);
    }
}
