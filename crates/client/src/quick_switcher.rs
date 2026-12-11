use std::collections::{HashMap, HashSet};

use mutualzz_protocol::{
    Channel, ChannelType, RELATIONSHIP_BLOCKED, RELATIONSHIP_FRIEND, RELATIONSHIP_INCOMING_REQUEST,
    RELATIONSHIP_OUTGOING_REQUEST, User,
};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::{ClientState, MemberListRow};

const RESULT_LIMIT: usize = 25;
const RECENT_LIMIT: usize = 8;
const FRIEND_LIMIT: usize = 5;
const UNREAD_LIMIT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserRelation {
    Friend,
    Pending,
    Mutual,
    None,
}

#[derive(Debug, Clone)]
pub struct UserResult {
    pub user: User,
    pub channel_id: Option<String>,
    pub relation: UserRelation,
    pub nickname: Option<String>,
    pub mutual_spaces: usize,
}

#[derive(Debug, Clone)]
pub enum QuickSwitcherResult {
    User(Box<UserResult>),
    Channel(Box<Channel>),
}

impl QuickSwitcherResult {
    pub fn id(&self) -> &str {
        match self {
            Self::User(result) => &result.user.id,
            Self::Channel(channel) => &channel.id,
        }
    }

    pub fn channel_id(&self) -> Option<&str> {
        match self {
            Self::User(result) => result.channel_id.as_deref(),
            Self::Channel(channel) => Some(&channel.id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKind {
    Recent,
    Friends,
    Unread,
    Results,
}

#[derive(Debug, Clone)]
pub struct QuickSwitcherSection {
    pub kind: SectionKind,
    pub results: Vec<QuickSwitcherResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickSwitcherQuery<'query> {
    pub text: &'query str,
    pub show_people: bool,
    pub show_channels: bool,
}

pub fn parse_quick_switcher_query(raw_query: &str) -> QuickSwitcherQuery<'_> {
    let trimmed = raw_query.trim();
    let people_text = trimmed.strip_prefix('@');
    let channel_text = trimmed.strip_prefix('#');
    QuickSwitcherQuery {
        text: people_text.or(channel_text).unwrap_or(trimmed).trim(),
        show_people: channel_text.is_none(),
        show_channels: people_text.is_none(),
    }
}

fn normalize_name(name: &str) -> String {
    name.nfkd()
        .filter(|character| !is_combining_mark(*character))
        .collect::<String>()
        .trim()
        .to_lowercase()
}

fn score_name(name: &str, query: &str) -> i32 {
    let normalized = normalize_name(name);
    let is_separator =
        |character: char| character.is_whitespace() || matches!(character, '.' | '_' | '-');
    if normalized == query {
        200
    } else if normalized.starts_with(query) {
        120
    } else if normalized
        .split(is_separator)
        .any(|word| word.starts_with(query))
    {
        80
    } else if normalized.contains(query) {
        40
    } else {
        0
    }
}

fn score_user(user: &User, query: &str) -> i32 {
    score_name(user.display_name(), query).max(score_name(&user.username, query))
}

fn recency_bonus(index: usize) -> i32 {
    15 - index.min(15) as i32
}

struct Candidate<'state> {
    user: &'state User,
    channel: Option<&'state Channel>,
    recency: i32,
    nicknames: Vec<&'state str>,
    mutual_spaces: usize,
}

#[derive(Default)]
struct Candidates<'state> {
    entries: Vec<Candidate<'state>>,
    positions: HashMap<&'state str, usize>,
}

impl<'state> Candidates<'state> {
    fn contains(&self, user_id: &str) -> bool {
        self.positions.contains_key(user_id)
    }

    fn get(&self, user_id: &str) -> Option<&Candidate<'state>> {
        self.entries.get(*self.positions.get(user_id)?)
    }

    fn ensure(&mut self, user: &'state User) -> &mut Candidate<'state> {
        let position = *self.positions.entry(&user.id).or_insert_with(|| {
            self.entries.push(Candidate {
                user,
                channel: None,
                recency: 0,
                nicknames: Vec::new(),
                mutual_spaces: 0,
            });
            self.entries.len() - 1
        });
        &mut self.entries[position]
    }
}

struct Search<'state> {
    state: &'state ClientState,
    active_channel_id: Option<&'state str>,
    active_space_id: Option<&'state str>,
    direct_messages: Vec<&'state Channel>,
    relationship_types: HashMap<&'state str, u8>,
}

impl<'state> Search<'state> {
    fn own_id(&self) -> Option<&'state str> {
        self.state
            .current_user
            .as_ref()
            .map(|user| user.id.as_str())
    }

    fn recipients(&self, channel: &'state Channel) -> impl Iterator<Item = &'state User> {
        let own_id = self.own_id();
        let state = self.state;
        channel
            .recipients
            .iter()
            .flatten()
            .filter(move |user| Some(user.id.as_str()) != own_id)
            .map(move |user| state.users.get(&user.id).unwrap_or(user))
    }

    fn direct_recipient(&self, channel: &'state Channel) -> Option<&'state User> {
        (channel.channel_type == ChannelType::Dm)
            .then(|| self.recipients(channel).next())
            .flatten()
    }

    fn is_blocked(&self, user_id: &str) -> bool {
        self.relationship_types.get(user_id) == Some(&RELATIONSHIP_BLOCKED)
    }

    fn is_unread(&self, channel: &Channel) -> bool {
        let muted = self
            .state
            .read_states
            .get(&channel.id)
            .is_some_and(|read_state| read_state.is_muted());
        !muted && self.state.channel_is_unread(channel)
    }

    fn unread_bonus(&self, channel: &Channel) -> i32 {
        if self.is_unread(channel) { 10 } else { 0 }
    }

    fn space_members(
        &self,
        space: &'state mutualzz_protocol::Space,
    ) -> impl Iterator<Item = (&'state User, Option<&'state str>)> {
        let state = self.state;
        let own_id = self.own_id();
        let mut seen = HashSet::new();
        let listed = space
            .members
            .iter()
            .flatten()
            .map(|member| (member.user_id.as_str(), member.nickname.as_deref(), None));
        let searched = state
            .searched_members
            .get(&space.id)
            .into_iter()
            .flat_map(|members| members.values())
            .map(|member| {
                (
                    member.user_id.as_str(),
                    member.nickname.as_deref(),
                    member.user.as_ref(),
                )
            });
        let windowed = state
            .member_list_windows
            .get(&space.id)
            .into_iter()
            .flat_map(|window| window.rows.iter().flatten())
            .filter_map(|row| match row {
                MemberListRow::Member(member) => Some((
                    member.user_id.as_str(),
                    member.nickname.as_deref(),
                    member.user.as_ref(),
                )),
                MemberListRow::Group(_) => None,
            });
        listed
            .chain(searched)
            .chain(windowed)
            .filter(move |(user_id, _nickname, _user)| {
                Some(*user_id) != own_id && seen.insert(*user_id)
            })
            .filter_map(move |(user_id, nickname, user)| {
                Some((state.users.get(user_id).or(user)?, nickname))
            })
    }

    fn collect_users(&self, include_members: bool) -> Candidates<'state> {
        let mut candidates = Candidates::default();
        for (index, channel) in self.direct_messages.iter().copied().enumerate() {
            let Some(recipient) = self.direct_recipient(channel) else {
                continue;
            };
            let candidate = candidates.ensure(recipient);
            candidate.channel = Some(channel);
            candidate.recency = recency_bonus(index);
        }
        for relationship in &self.state.relationships {
            if relationship.relationship_type == RELATIONSHIP_BLOCKED {
                continue;
            }
            if let Some(user) = self.state.relationship_user(relationship) {
                candidates.ensure(user);
            }
        }
        if !include_members {
            return candidates;
        }
        for space in &self.state.spaces {
            for (user, nickname) in self.space_members(space) {
                if !candidates.contains(&user.id) && self.is_blocked(&user.id) {
                    continue;
                }
                let candidate = candidates.ensure(user);
                candidate.mutual_spaces += 1;
                candidate
                    .nicknames
                    .extend(nickname.filter(|nickname| !nickname.is_empty()));
            }
        }
        candidates
    }

    fn relation(&self, candidate: &Candidate) -> UserRelation {
        match self.relationship_types.get(candidate.user.id.as_str()) {
            Some(&RELATIONSHIP_FRIEND) => UserRelation::Friend,
            Some(&(RELATIONSHIP_INCOMING_REQUEST | RELATIONSHIP_OUTGOING_REQUEST)) => {
                UserRelation::Pending
            }
            _ if candidate.mutual_spaces > 0 => UserRelation::Mutual,
            _ => UserRelation::None,
        }
    }

    fn affinity(&self, candidate: &Candidate) -> i32 {
        let mut score = candidate.mutual_spaces.min(5) as i32 * 2;
        if let Some(channel) = candidate.channel {
            score += 25 + candidate.recency + self.unread_bonus(channel);
        }
        score += match self.relation(candidate) {
            UserRelation::Friend => 20,
            UserRelation::Pending => 5,
            UserRelation::Mutual | UserRelation::None => 0,
        };
        if self.is_blocked(&candidate.user.id) {
            score -= 60;
        }
        score
    }

    fn user_result(&self, candidate: &Candidate, nickname: Option<&str>) -> QuickSwitcherResult {
        QuickSwitcherResult::User(Box::new(UserResult {
            user: candidate.user.clone(),
            channel_id: candidate.channel.map(|channel| channel.id.clone()),
            relation: self.relation(candidate),
            nickname: nickname.map(str::to_owned),
            mutual_spaces: candidate.mutual_spaces,
        }))
    }

    fn channel_result(channel: &Channel) -> QuickSwitcherResult {
        QuickSwitcherResult::Channel(Box::new(channel.clone()))
    }

    fn space_channels(&self) -> Vec<&'state Channel> {
        self.state
            .spaces
            .iter()
            .flat_map(|space| self.state.navigable_space_channels(&space.id))
            .collect()
    }

    fn recent_conversations(&self, users: &Candidates) -> Vec<QuickSwitcherResult> {
        self.direct_messages
            .iter()
            .filter(|channel| Some(channel.id.as_str()) != self.active_channel_id)
            .filter_map(|channel| {
                if channel.channel_type == ChannelType::GroupDm {
                    return Some(Self::channel_result(channel));
                }
                let candidate = users.get(&self.direct_recipient(channel)?.id)?;
                Some(self.user_result(candidate, None))
            })
            .take(RECENT_LIMIT)
            .collect()
    }

    fn suggested_friends(
        &self,
        users: &Candidates,
        recent: &[QuickSwitcherResult],
    ) -> Vec<QuickSwitcherResult> {
        let mut shown: HashSet<&str> = recent.iter().map(QuickSwitcherResult::id).collect();
        self.state
            .online_friends()
            .into_iter()
            .chain(self.state.friends())
            .filter_map(|relationship| {
                let user_id = self.state.relationship_other_user_id(relationship)?;
                let candidate = users.get(user_id)?;
                let is_active = candidate
                    .channel
                    .is_some_and(|channel| Some(channel.id.as_str()) == self.active_channel_id);
                (!is_active && shown.insert(user_id)).then(|| self.user_result(candidate, None))
            })
            .take(FRIEND_LIMIT)
            .collect()
    }

    fn suggestions(&self, query: QuickSwitcherQuery) -> Vec<QuickSwitcherSection> {
        let mut sections = Vec::new();
        if query.show_people {
            let users = self.collect_users(false);
            let recent = self.recent_conversations(&users);
            let friends = self.suggested_friends(&users, &recent);
            sections.push(QuickSwitcherSection {
                kind: SectionKind::Recent,
                results: recent,
            });
            sections.push(QuickSwitcherSection {
                kind: SectionKind::Friends,
                results: friends,
            });
        }
        if query.show_channels {
            let (unread, read): (Vec<&Channel>, Vec<&Channel>) = self
                .space_channels()
                .into_iter()
                .partition(|channel| self.is_unread(channel));
            let (kind, channels, limit) = if query.show_people {
                (SectionKind::Unread, unread, UNREAD_LIMIT)
            } else {
                let channels = unread.into_iter().chain(read).collect();
                (SectionKind::Results, channels, RESULT_LIMIT)
            };
            sections.push(QuickSwitcherSection {
                kind,
                results: channels
                    .into_iter()
                    .take(limit)
                    .map(Self::channel_result)
                    .collect(),
            });
        }
        sections.retain(|section| !section.results.is_empty());
        sections
    }

    fn people_matches(&self, query: &str, matches: &mut Vec<(QuickSwitcherResult, i32)>) {
        for candidate in &self.collect_users(true).entries {
            let mut best = score_user(candidate.user, query);
            let mut matched_nickname = None;
            for nickname in &candidate.nicknames {
                let score = score_name(nickname, query);
                if score > best {
                    best = score;
                    matched_nickname = Some(*nickname);
                }
            }
            if best > 0 {
                matches.push((
                    self.user_result(candidate, matched_nickname),
                    best + self.affinity(candidate),
                ));
            }
        }
        for (index, channel) in self.direct_messages.iter().copied().enumerate() {
            if channel.channel_type != ChannelType::GroupDm {
                continue;
            }
            let member_score = self
                .recipients(channel)
                .map(|user| score_user(user, query))
                .max()
                .unwrap_or(0);
            let name_score = channel
                .name
                .as_deref()
                .map_or(0, |name| score_name(name, query));
            let best = name_score.max(member_score / 2);
            if best > 0 {
                matches.push((
                    Self::channel_result(channel),
                    best + 20 + recency_bonus(index) + self.unread_bonus(channel),
                ));
            }
        }
    }

    fn channel_matches(&self, query: &str, matches: &mut Vec<(QuickSwitcherResult, i32)>) {
        for channel in self.space_channels() {
            let best = channel.name.as_deref().map_or(0, |name| {
                score_name(
                    &crate::markdown::markdown_plain_text(
                        name,
                        crate::markdown::MarkdownRole::Label,
                    ),
                    query,
                )
            });
            if best == 0 {
                continue;
            }
            let in_active_space =
                channel.space_id.is_some() && channel.space_id.as_deref() == self.active_space_id;
            let space_bonus = if in_active_space { 10 } else { 0 };
            matches.push((
                Self::channel_result(channel),
                best + self.unread_bonus(channel) + space_bonus,
            ));
        }
    }
}

impl ClientState {
    pub fn quick_switcher_sections(
        &self,
        raw_query: &str,
        active_channel_id: Option<&str>,
        active_space_id: Option<&str>,
    ) -> Vec<QuickSwitcherSection> {
        let search = Search {
            state: self,
            active_channel_id,
            active_space_id,
            direct_messages: self.direct_message_channels(),
            relationship_types: self
                .relationships
                .iter()
                .filter_map(|relationship| {
                    Some((
                        self.relationship_other_user_id(relationship)?,
                        relationship.relationship_type,
                    ))
                })
                .collect(),
        };
        let parsed = parse_quick_switcher_query(raw_query);
        let query = normalize_name(parsed.text);
        if query.is_empty() {
            return search.suggestions(parsed);
        }
        let mut matches = Vec::new();
        if parsed.show_people {
            search.people_matches(&query, &mut matches);
        }
        if parsed.show_channels {
            search.channel_matches(&query, &mut matches);
        }
        if matches.is_empty() {
            return Vec::new();
        }
        matches.sort_by_key(|(_result, score)| std::cmp::Reverse(*score));
        vec![QuickSwitcherSection {
            kind: SectionKind::Results,
            results: matches
                .into_iter()
                .take(RESULT_LIMIT)
                .map(|(result, _score)| result)
                .collect(),
        }]
    }
}

#[cfg(test)]
mod tests {
    use mutualzz_protocol::Relationship;
    use serde_json::json;

    use super::*;

    fn user(id: &str, username: &str) -> User {
        serde_json::from_value(json!({ "id": id, "username": username })).unwrap()
    }

    fn relationship(other_user_id: &str, relationship_type: u8) -> Relationship {
        Relationship {
            id: format!("relationship-{other_user_id}"),
            user_id: "1".to_owned(),
            other_user_id: other_user_id.to_owned(),
            relationship_type,
        }
    }

    fn state() -> ClientState {
        let mut state = ClientState::default();
        state.current_user = Some(user("1", "me"));
        for (id, username) in [
            ("2", "samuel"),
            ("3", "sam"),
            ("4", "flotsam"),
            ("5", "carol"),
            ("6", "samblocked"),
        ] {
            state.users.insert(id.to_owned(), user(id, username));
        }
        for channel in [
            json!({
                "id": "100", "type": 3, "position": 0, "lastMessageId": "500",
                "recipients": [{ "id": "1", "username": "me" }, { "id": "4", "username": "flotsam" }]
            }),
            json!({
                "id": "200", "type": 4, "position": 0, "lastMessageId": "900",
                "recipients": [
                    { "id": "1", "username": "me" },
                    { "id": "3", "username": "sam" },
                    { "id": "5", "username": "carol" }
                ]
            }),
        ] {
            let channel: Channel = serde_json::from_value(channel).unwrap();
            state
                .read_states
                .insert(channel.id.clone(), Default::default());
            state.channels.insert(channel.id.clone(), channel);
        }
        state.relationships = vec![
            relationship("2", RELATIONSHIP_FRIEND),
            relationship("6", RELATIONSHIP_BLOCKED),
        ];
        state.spaces = vec![
            serde_json::from_value(json!({
                "id": "50", "name": "Guild", "ownerId": "1",
                "members": [
                    { "userId": "1", "spaceId": "50" },
                    { "userId": "3", "spaceId": "50" },
                    { "userId": "5", "spaceId": "50", "nickname": "Zoë" },
                    { "userId": "6", "spaceId": "50" }
                ]
            }))
            .unwrap(),
        ];
        state
    }

    fn ids(sections: &[QuickSwitcherSection]) -> Vec<&str> {
        sections
            .iter()
            .flat_map(|section| &section.results)
            .map(QuickSwitcherResult::id)
            .collect()
    }

    #[test]
    fn names_score_exact_then_prefix_then_word_then_substring() {
        assert_eq!(score_name("Zoë", "zoe"), 200);
        assert_eq!(score_name("samuel", "sam"), 120);
        assert_eq!(score_name("big_sam", "sam"), 80);
        assert_eq!(score_name("flotsam", "sam"), 40);
        assert_eq!(score_name("carol", "sam"), 0);
    }

    #[test]
    fn prefixes_limit_the_search() {
        assert_eq!(
            parse_quick_switcher_query(" @ sam "),
            QuickSwitcherQuery {
                text: "sam",
                show_people: true,
                show_channels: false,
            }
        );
        assert_eq!(
            parse_quick_switcher_query("#general"),
            QuickSwitcherQuery {
                text: "general",
                show_people: false,
                show_channels: true,
            }
        );
        let state = state();
        assert!(state.quick_switcher_sections("#sam", None, None).is_empty());
    }

    #[test]
    fn matches_rank_by_name_and_closeness_and_hide_blocked_strangers() {
        let state = state();
        let sections = state.quick_switcher_sections("sam", None, None);
        assert_eq!(ids(&sections), ["3", "200", "2", "4"]);
    }

    #[test]
    fn space_nicknames_match_and_are_shown() {
        let state = state();
        let sections = state.quick_switcher_sections("zoe", None, None);
        let QuickSwitcherResult::User(result) = &sections[0].results[0] else {
            panic!("expected a user");
        };
        assert_eq!(result.user.id, "5");
        assert_eq!(result.nickname.as_deref(), Some("Zoë"));
        assert_eq!(result.relation, UserRelation::Mutual);
        assert_eq!(result.mutual_spaces, 1);
        assert_eq!(result.channel_id, None);
    }

    #[test]
    fn an_empty_query_suggests_recent_conversations_then_friends() {
        let state = state();
        let sections = state.quick_switcher_sections("", Some("100"), None);
        let kinds: Vec<SectionKind> = sections.iter().map(|section| section.kind).collect();
        assert_eq!(kinds, [SectionKind::Recent, SectionKind::Friends]);
        assert_eq!(ids(&sections), ["200", "2"]);
    }
}
