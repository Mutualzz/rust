use std::ops::Range;

use mutualzz_protocol::ChannelType;

use crate::ClientState;
use crate::markdown::is_inside_inline_code;
use crate::markdown::is_line_inside_code_block;

pub const MAX_CHANNEL_SUGGESTIONS: usize = 8;

const QUERY_PREFIX_CHARACTERS: &str = "*_~|(";
const QUERY_BREAKING_CHARACTERS: &str = "#*~|`<>@[]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelQuery {
    pub range: Range<usize>,
    pub search: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSuggestion {
    pub id: String,
    pub name: String,
    pub channel_type: ChannelType,
    pub parent_name: Option<String>,
}

pub fn channel_query(text: &str, cursor: usize) -> Option<ChannelQuery> {
    let before = text.get(..cursor)?;
    let start = before.rfind('#')?;
    let search = &before[start + 1..];
    let is_query = search.chars().all(|character| {
        !character.is_whitespace() && !QUERY_BREAKING_CHARACTERS.contains(character)
    });
    let starts_word = before[..start].chars().next_back().is_none_or(|character| {
        character.is_whitespace() || QUERY_PREFIX_CHARACTERS.contains(character)
    });
    if !is_query || !starts_word || crate::markdown::is_escaped_at(text, start) {
        return None;
    }
    let line_start = before[..start].rfind('\n').map_or(0, |index| index + 1);
    if is_inside_inline_code(&before[line_start..start]) || is_line_inside_code_block(text, start) {
        return None;
    }
    Some(ChannelQuery {
        range: start..cursor,
        search: search.to_owned(),
    })
}

fn match_rank(name: &str, search: &str) -> Option<u8> {
    let name = name.to_lowercase();
    if name.starts_with(search) {
        Some(0)
    } else {
        name.contains(search).then_some(1)
    }
}

pub fn channel_suggestions(
    state: &ClientState,
    space_id: &str,
    search: &str,
) -> Vec<ChannelSuggestion> {
    let search = search.to_lowercase();
    let mut ranked: Vec<(u8, ChannelSuggestion)> = state
        .flattened_space_channels(space_id, &Default::default())
        .into_iter()
        .filter(|channel| channel.channel_type != ChannelType::Category)
        .filter(|channel| state.can_view_channel(&channel.id))
        .filter_map(|channel| {
            let name = channel.name.clone().unwrap_or_default();
            let rank = match_rank(
                &crate::markdown::markdown_plain_text(&name, crate::markdown::MarkdownRole::Label),
                &search,
            )?;
            let parent_name = channel
                .parent_id
                .as_ref()
                .and_then(|parent_id| state.channels.get(parent_id))
                .and_then(|parent| parent.name.clone());
            Some((
                rank,
                ChannelSuggestion {
                    id: channel.id.clone(),
                    name,
                    channel_type: channel.channel_type,
                    parent_name,
                },
            ))
        })
        .collect();
    ranked.sort_by_key(|(rank, _suggestion)| *rank);
    ranked
        .into_iter()
        .take(MAX_CHANNEL_SUGGESTIONS)
        .map(|(_rank, suggestion)| suggestion)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(text: &str) -> Option<String> {
        channel_query(text, text.len()).map(|query| query.search)
    }

    #[test]
    fn queries_start_at_a_word_edge_outside_code() {
        assert_eq!(search("see #gen"), Some("gen".to_owned()));
        assert_eq!(search("#"), Some(String::new()));
        assert_eq!(search("**#gen"), Some("gen".to_owned()));
        assert_eq!(search("a#gen"), None);
        assert_eq!(search("<#12"), None);
        assert_eq!(search("#gen eral"), None);
        assert_eq!(search("`#gen"), None);
        assert_eq!(search("```\n#gen"), None);
        assert_eq!(search("## "), None);
    }
}
