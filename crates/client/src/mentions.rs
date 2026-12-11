use std::ops::Range;

pub const MAX_MENTION_CANDIDATES: usize = 8;
pub const MENTION_QUERY_MAX_LENGTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionQuery {
    pub range: Range<usize>,
    pub search: String,
}

fn breaks_mention(character: char) -> bool {
    character.is_whitespace() || "*_`~|<>".contains(character)
}

pub fn mention_query(text: &str, cursor: usize) -> Option<MentionQuery> {
    let cursor = cursor.min(text.len());
    if !text.is_char_boundary(cursor) {
        return None;
    }
    let before = &text[..cursor];
    for (index, character) in before.char_indices().rev() {
        if character == '@' {
            if before[..index].ends_with('<') || crate::markdown::is_escaped_at(text, index) {
                return None;
            }
            return Some(MentionQuery {
                range: index..cursor,
                search: before[index + 1..].to_owned(),
            });
        }
        if breaks_mention(character) {
            return None;
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MentionKind {
    User,
    Role,
    Everyone,
    Here,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionCandidate {
    pub kind: MentionKind,
    pub id: String,
    pub display_name: String,
    pub username: Option<String>,
}

impl MentionCandidate {
    pub fn token(&self) -> String {
        match self.kind {
            MentionKind::User => format!("<@{}>", self.id),
            MentionKind::Role => format!("<@&{}>", self.id),
            MentionKind::Everyone => "@everyone".to_owned(),
            MentionKind::Here => "@here".to_owned(),
        }
    }
}

pub struct MentionSources {
    pub users: Vec<MentionCandidate>,
    pub roles: Vec<MentionCandidate>,
    pub in_space: bool,
    pub can_mention_everyone: bool,
}

pub fn mention_candidates(search: &str, sources: MentionSources) -> Vec<MentionCandidate> {
    let needle = search.to_lowercase();
    let mut special = Vec::new();
    if sources.can_mention_everyone && sources.in_space {
        if needle.contains("everyone") {
            special.push(MentionCandidate {
                kind: MentionKind::Everyone,
                id: "everyone".to_owned(),
                display_name: "@everyone".to_owned(),
                username: None,
            });
        }
        if needle.contains("here") {
            special.push(MentionCandidate {
                kind: MentionKind::Here,
                id: "here".to_owned(),
                display_name: "@here".to_owned(),
                username: None,
            });
        }
    }
    let regular = sources
        .users
        .into_iter()
        .chain(sources.roles)
        .filter(|candidate| candidate.display_name.to_lowercase().contains(&needle));
    special
        .into_iter()
        .chain(regular)
        .take(MAX_MENTION_CANDIDATES)
        .collect()
}

pub fn apply_mention(
    text: &str,
    query: &MentionQuery,
    candidate: &MentionCandidate,
) -> (String, usize) {
    let inserted = format!("{} ", candidate.token());
    let mut next = String::with_capacity(text.len() + inserted.len());
    next.push_str(&text[..query.range.start]);
    next.push_str(&inserted);
    next.push_str(&text[query.range.end..]);
    (next, query.range.start + inserted.len())
}

pub fn normalize_member_query(query: &str) -> Option<String> {
    let normalized: String = query
        .trim()
        .to_lowercase()
        .chars()
        .take(MENTION_QUERY_MAX_LENGTH)
        .collect();
    (!normalized.is_empty()).then_some(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str, name: &str) -> MentionCandidate {
        MentionCandidate {
            kind: MentionKind::User,
            id: id.to_owned(),
            display_name: name.to_owned(),
            username: Some(name.to_lowercase()),
        }
    }

    #[test]
    fn detects_the_query_before_the_caret_like_the_composer() {
        assert_eq!(
            mention_query("hi @al", 6),
            Some(MentionQuery {
                range: 3..6,
                search: "al".to_owned()
            })
        );
        assert_eq!(
            mention_query("hi @", 4).map(|query| query.search),
            Some(String::new())
        );
        assert_eq!(mention_query("hi @al ice", 10), None);
        assert_eq!(
            mention_query("**@al", 5).map(|query| query.range),
            Some(2..5)
        );
        assert_eq!(mention_query("x*al", 4), None);
        assert_eq!(mention_query("<@123>", 6), None);
        assert_eq!(mention_query("<@12", 4), None);
        assert_eq!(mention_query("no at", 5), None);
    }

    #[test]
    fn candidates_put_special_mentions_first_and_cap_at_eight() {
        let users: Vec<MentionCandidate> = (0..10)
            .map(|index| user(&index.to_string(), &format!("Here{index}")))
            .collect();
        let candidates = mention_candidates(
            "here",
            MentionSources {
                users,
                roles: Vec::new(),
                in_space: true,
                can_mention_everyone: true,
            },
        );
        assert_eq!(candidates.len(), MAX_MENTION_CANDIDATES);
        assert_eq!(candidates[0].kind, MentionKind::Here);
        let without_permission = mention_candidates(
            "every",
            MentionSources {
                users: vec![user("1", "Everyday")],
                roles: Vec::new(),
                in_space: true,
                can_mention_everyone: false,
            },
        );
        assert_eq!(without_permission, vec![user("1", "Everyday")]);
    }

    #[test]
    fn applying_replaces_the_query_and_adds_a_space() {
        let query = mention_query("hey @al there", 7).unwrap();
        let (text, caret) = apply_mention("hey @al there", &query, &user("5", "Alice"));
        assert_eq!(text, "hey <@5>  there");
        assert_eq!(caret, 9);
        assert_eq!(normalize_member_query("  AliCE "), Some("alice".to_owned()));
        assert_eq!(normalize_member_query("   "), None);
    }
}
