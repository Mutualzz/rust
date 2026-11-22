use gpui::{AnyElement, ObjectFit, img, prelude::*, px};
use mutualzz_client::RestClient;
use mutualzz_protocol::ReactionEmoji;

const TWEMOJI_URL: &str = "https://cdnjs.cloudflare.com/ajax/libs/twemoji/16.0.1/svg";
const VARIATION_SELECTOR: &str = "fe0f";
const ZERO_WIDTH_JOINER: &str = "200d";

fn emoji_value_to_unified(value: &str) -> String {
    value
        .chars()
        .map(|character| format!("{:x}", u32::from(character)))
        .collect::<Vec<_>>()
        .join("-")
}

pub fn twemoji_url(value: &str) -> String {
    let unified = emoji_value_to_unified(value);
    let file_name = if unified.contains(ZERO_WIDTH_JOINER) {
        unified
    } else {
        unified
            .split('-')
            .filter(|code_point| *code_point != VARIATION_SELECTOR)
            .collect::<Vec<_>>()
            .join("-")
    };
    format!("{TWEMOJI_URL}/{file_name}.svg")
}

pub fn message_reaction_emoji(emoji: &ReactionEmoji, size: f32, rest: &RestClient) -> AnyElement {
    let url = match emoji {
        ReactionEmoji::Unicode { value } => twemoji_url(value),
        ReactionEmoji::Expression { expression } => rest.expression_url(expression),
    };
    img(url)
        .flex_none()
        .size(px(size))
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twemoji_names_drop_the_variation_selector_outside_sequences() {
        assert!(twemoji_url("👍").ends_with("/1f44d.svg"));
        assert!(twemoji_url("❤️").ends_with("/2764.svg"));
        assert!(twemoji_url("👩‍💻").ends_with("/1f469-200d-1f4bb.svg"));
    }
}
