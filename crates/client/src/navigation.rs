use crate::avatar::AvatarEditorMethod;
use std::collections::{HashMap, HashSet};

use mutualzz_protocol::ChannelType;
use serde::{Deserialize, Serialize};

use crate::{ClientState, ModeKey};

pub const MAX_HISTORY_ENTRIES: usize = 15;
pub const DMS_SPACE_KEY: &str = "@me";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedTab {
    Explore,
    Friends,
    Saved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExploreTab {
    All,
    Featured,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRoute {
    Feed(FeedTab),
    Explore(ExploreTab),
    FeedPost(String),
    Changelog(String),
    DirectMessagesHome,
    Friends,
    DirectMessage(String),
    DirectMessageJump {
        channel_id: String,
        message_id: String,
    },
    SpacesList,
    SpaceHome(String),
    SpaceBrowse(String),
    SpaceGuide(String),
    SpaceChannel {
        space_id: String,
        channel_id: String,
    },
    SpaceChannelJump {
        space_id: String,
        channel_id: String,
        message_id: String,
    },
    SpaceBridge {
        space_id: String,
        bridge_id: String,
    },
    MeBridges(Option<String>),
    Avatar(AvatarEditorMethod),
    UserProfile(String, Option<String>),
    ProfileEditor(Option<String>),
    ThemeCreator,
    CosmeticCreator,
    Onboarding,
    Staff(crate::staff::StaffPage),
    Status,
    Support,
    SupportTickets,
    SupportNewTicket,
    SupportTicket(String),
}

pub fn normalize_path(pathname: &str) -> String {
    let mut collapsed = String::with_capacity(pathname.len());
    for character in pathname.chars() {
        if character == '/' && collapsed.ends_with('/') {
            continue;
        }
        collapsed.push(character);
    }
    let trimmed = collapsed.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else {
        trimmed.to_owned()
    }
}

impl AppRoute {
    pub fn to_path(&self) -> String {
        match self {
            Self::Feed(FeedTab::Explore) => "/feed".to_owned(),
            Self::Feed(FeedTab::Friends) => "/feed/friends".to_owned(),
            Self::Feed(FeedTab::Saved) => "/feed/saved".to_owned(),
            Self::FeedPost(post_id) => format!("/feed/posts/{post_id}"),
            Self::Explore(ExploreTab::All) => "/explore".to_owned(),
            Self::Explore(ExploreTab::Featured) => "/explore/featured".to_owned(),
            Self::Changelog(changelog_id) => format!("/changelogs/{changelog_id}"),
            Self::DirectMessagesHome => "/@me".to_owned(),
            Self::Friends => "/@me/friends".to_owned(),
            Self::DirectMessage(channel_id) => format!("/@me/{channel_id}"),
            Self::DirectMessageJump {
                channel_id,
                message_id,
            } => format!("/@me/{channel_id}/{message_id}"),
            Self::SpacesList => "/spaces".to_owned(),
            Self::SpaceHome(space_id) => format!("/spaces/{space_id}"),
            Self::SpaceBrowse(space_id) => format!("/spaces/{space_id}/browse"),
            Self::SpaceGuide(space_id) => format!("/spaces/{space_id}/guide"),
            Self::SpaceChannel {
                space_id,
                channel_id,
            } => format!("/spaces/{space_id}/{channel_id}"),
            Self::SpaceChannelJump {
                space_id,
                channel_id,
                message_id,
            } => format!("/spaces/{space_id}/{channel_id}/{message_id}"),
            Self::SpaceBridge {
                space_id,
                bridge_id,
            } => format!("/spaces/{space_id}/bridges/{bridge_id}"),
            Self::MeBridges(None) => "/@me/bridges".to_owned(),
            Self::MeBridges(Some(bridge_id)) => format!("/@me/bridges/{bridge_id}"),
            Self::Avatar(method) => format!("/avatar?method={}", method.as_query()),
            Self::UserProfile(username, None) => format!("/users/{}", username.to_lowercase()),
            Self::UserProfile(username, Some(space_id)) => {
                format!("/users/{}?spaceId={space_id}", username.to_lowercase())
            }
            Self::ProfileEditor(None) => "/profile".to_owned(),
            Self::ProfileEditor(Some(space_id)) => format!("/profile?spaceId={space_id}"),
            Self::ThemeCreator => "/theme-creator".to_owned(),
            Self::CosmeticCreator => "/cosmetic-creator".to_owned(),
            Self::Onboarding => "/onboarding".to_owned(),
            Self::Staff(page) => page.to_path(),
            Self::Status => "/status".to_owned(),
            Self::Support => "/support".to_owned(),
            Self::SupportTickets => "/support/tickets".to_owned(),
            Self::SupportNewTicket => "/support/tickets/new".to_owned(),
            Self::SupportTicket(ticket_id) => format!("/support/tickets/{ticket_id}"),
        }
    }

    pub fn parse(pathname: &str) -> Option<Self> {
        let normalized = normalize_path(pathname.split(['?', '#']).next().unwrap_or_default());
        let segments: Vec<&str> = normalized
            .trim_start_matches('/')
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect();
        match segments.as_slice() {
            ["feed", "friends", ..] => Some(Self::Feed(FeedTab::Friends)),
            ["feed", "saved", ..] => Some(Self::Feed(FeedTab::Saved)),
            ["feed", "posts", post_id] => Some(Self::FeedPost((*post_id).to_owned())),
            ["feed", ..] => Some(Self::Feed(FeedTab::Explore)),
            ["explore"] => Some(Self::Explore(ExploreTab::All)),
            ["explore", "featured"] => Some(Self::Explore(ExploreTab::Featured)),
            ["changelogs", changelog_id] => Some(Self::Changelog((*changelog_id).to_owned())),
            ["@me"] => Some(Self::DirectMessagesHome),
            ["@me", "friends"] => Some(Self::Friends),
            ["@me", "bridges"] => Some(Self::MeBridges(None)),
            ["@me", "bridges", bridge_id] => Some(Self::MeBridges(Some((*bridge_id).to_owned()))),
            ["@me", channel_id] => Some(Self::DirectMessage((*channel_id).to_owned())),
            ["@me", channel_id, message_id] => Some(Self::DirectMessageJump {
                channel_id: (*channel_id).to_owned(),
                message_id: (*message_id).to_owned(),
            }),
            ["spaces"] => Some(Self::SpacesList),
            ["spaces", space_id] => Some(Self::SpaceHome((*space_id).to_owned())),
            ["spaces", space_id, "bridges", bridge_id] => Some(Self::SpaceBridge {
                space_id: (*space_id).to_owned(),
                bridge_id: (*bridge_id).to_owned(),
            }),
            ["spaces", space_id, "browse"] => Some(Self::SpaceBrowse((*space_id).to_owned())),
            ["spaces", space_id, "guide"] => Some(Self::SpaceGuide((*space_id).to_owned())),
            ["spaces", space_id, channel_id] => Some(Self::SpaceChannel {
                space_id: (*space_id).to_owned(),
                channel_id: (*channel_id).to_owned(),
            }),
            ["spaces", space_id, channel_id, message_id] => Some(Self::SpaceChannelJump {
                space_id: (*space_id).to_owned(),
                channel_id: (*channel_id).to_owned(),
                message_id: (*message_id).to_owned(),
            }),
            ["avatar"] => Some(Self::Avatar(AvatarEditorMethod::from_query(query_value(
                pathname, "method",
            )))),
            ["users", username] => Some(Self::UserProfile(
                crate::app_url::decode_username(username)
                    .unwrap_or_else(|| (*username).to_owned())
                    .to_lowercase(),
                space_id_query(pathname),
            )),
            ["profile"] => Some(Self::ProfileEditor(space_id_query(pathname))),
            ["theme-creator"] => Some(Self::ThemeCreator),
            ["cosmetic-creator"] => Some(Self::CosmeticCreator),
            ["onboarding"] => Some(Self::Onboarding),
            ["staff", rest @ ..] => {
                crate::staff::StaffPage::parse(rest, query_value(pathname, "type")).map(Self::Staff)
            }
            ["status"] => Some(Self::Status),
            ["support"] => Some(Self::Support),
            ["support", "tickets"] => Some(Self::SupportTickets),
            ["support", "tickets", "new"] => Some(Self::SupportNewTicket),
            ["support", "tickets", ticket_id] => Some(Self::SupportTicket((*ticket_id).to_owned())),
            _ => None,
        }
    }
}

const MAX_SNOWFLAKE_DIGITS: usize = 20;

fn space_id_query(pathname: &str) -> Option<String> {
    query_value(pathname, "spaceId")
        .filter(|value| {
            !value.is_empty()
                && value.len() <= MAX_SNOWFLAKE_DIGITS
                && value.chars().all(|character| character.is_ascii_digit())
        })
        .map(str::to_owned)
}

fn query_value<'path>(pathname: &'path str, key: &str) -> Option<&'path str> {
    let query = pathname.split_once('?')?.1;
    let query = query.split('#').next().unwrap_or_default();
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then_some(value)
    })
}

pub fn mode_from_path(pathname: &str) -> Option<ModeKey> {
    if pathname.starts_with("/@me") {
        Some(ModeKey::Dms)
    } else if pathname.starts_with("/spaces") {
        Some(ModeKey::Spaces)
    } else if pathname.starts_with("/feed") {
        Some(ModeKey::Feed)
    } else {
        None
    }
}

pub fn is_resume_route_path(pathname: &str) -> bool {
    let normalized = normalize_path(pathname);
    if normalized == "/feed"
        || normalized.starts_with("/feed/")
        || normalized == "/@me"
        || normalized.starts_with("/@me/")
    {
        return true;
    }
    normalized.starts_with("/spaces") && !normalized.contains("/settings")
}

pub struct RouteMemory<'memory> {
    pub most_recent_space_id: Option<&'memory str>,
    pub most_recent_by_space: &'memory HashMap<String, String>,
}

fn is_navigable(channel_type: ChannelType) -> bool {
    !matches!(
        channel_type,
        ChannelType::Category | ChannelType::PublicThread | ChannelType::PrivateThread
    )
}

pub fn vanity_landing_channel(state: &ClientState, space_id: &str) -> Option<String> {
    state
        .spaces
        .iter()
        .find(|space| space.id == space_id)
        .and_then(|space| space.vanity_channel_id.clone())
        .filter(|channel_id| state.channels.contains_key(channel_id))
        .or_else(|| first_navigable_channel(state, space_id))
}

pub fn first_navigable_channel(state: &ClientState, space_id: &str) -> Option<String> {
    state
        .channel_list_channels(space_id, &HashSet::new(), None)
        .into_iter()
        .find(|channel| is_navigable(channel.channel_type))
        .map(|channel| channel.id.clone())
}

pub fn preferred_channel_for_space(
    state: &ClientState,
    memory: &RouteMemory,
    space_id: &str,
) -> Option<String> {
    if !state.spaces.iter().any(|space| space.id == space_id) {
        return None;
    }
    let most_recent = memory
        .most_recent_by_space
        .get(space_id)
        .and_then(|channel_id| state.channels.get(channel_id))
        .filter(|channel| {
            channel.space_id.as_deref() == Some(space_id)
                && is_navigable(channel.channel_type)
                && !state.is_channel_hidden_by_follows(space_id, &channel.id)
        });
    most_recent
        .map(|channel| channel.id.clone())
        .or_else(|| first_navigable_channel(state, space_id))
}

pub fn preferred_direct_message(state: &ClientState, memory: &RouteMemory) -> Option<String> {
    memory
        .most_recent_by_space
        .get(DMS_SPACE_KEY)
        .filter(|channel_id| state.channels.contains_key(channel_id.as_str()))
        .cloned()
        .or_else(|| {
            state
                .direct_message_channels()
                .first()
                .map(|channel| channel.id.clone())
        })
}

pub fn resolve_mode_route(state: &ClientState, memory: &RouteMemory, mode: ModeKey) -> AppRoute {
    match mode {
        ModeKey::Feed => AppRoute::Feed(FeedTab::Explore),
        ModeKey::Dms => match preferred_direct_message(state, memory) {
            Some(channel_id) => AppRoute::DirectMessage(channel_id),
            None => AppRoute::DirectMessagesHome,
        },
        ModeKey::Spaces => {
            let space = memory
                .most_recent_space_id
                .and_then(|space_id| state.spaces.iter().find(|space| space.id == space_id))
                .or_else(|| state.spaces.first());
            let Some(space) = space else {
                return AppRoute::SpacesList;
            };
            match preferred_channel_for_space(state, memory, &space.id) {
                Some(channel_id) => AppRoute::SpaceChannel {
                    space_id: space.id.clone(),
                    channel_id,
                },
                None => AppRoute::SpaceHome(space.id.clone()),
            }
        }
    }
}

pub fn resolve_resume_route(
    state: &ClientState,
    memory: &RouteMemory,
    last_route: Option<&str>,
) -> AppRoute {
    if let Some(route) = last_route
        .filter(|route| is_resume_route_path(route))
        .and_then(AppRoute::parse)
    {
        return route;
    }
    let mode = last_route
        .and_then(mode_from_path)
        .unwrap_or(ModeKey::Spaces);
    resolve_mode_route(state, memory, mode)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationEntry {
    pub href: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NavigationHistory {
    pub entries: Vec<NavigationEntry>,
    pub index: i64,
    pub last_route: Option<String>,
    #[serde(skip)]
    suppress_record: bool,
}

impl Default for NavigationHistory {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            index: -1,
            last_route: None,
            suppress_record: false,
        }
    }
}

fn href_key(href: &str) -> String {
    let (path, search) = match href.split_once('?') {
        Some((path, search)) => (path, format!("?{search}")),
        None => (href, String::new()),
    };
    let segments: Vec<&str> = path.split('/').collect();
    let path = match segments.as_slice() {
        ["", users, user_id] if users.eq_ignore_ascii_case("users") => {
            format!("/users/{}", user_id.to_lowercase())
        }
        _ => path.to_owned(),
    };
    format!("{path}{search}")
}

impl NavigationHistory {
    pub fn track_route(&mut self, pathname: &str) {
        let normalized = normalize_path(pathname);
        if is_resume_route_path(&normalized) {
            self.last_route = Some(normalized);
        }
    }

    fn entry_index(&self) -> Option<usize> {
        usize::try_from(self.index)
            .ok()
            .filter(|index| *index < self.entries.len())
    }

    pub fn current(&self) -> Option<&NavigationEntry> {
        self.entry_index().map(|index| &self.entries[index])
    }

    fn current_key(&self, from_index: i64) -> Option<String> {
        usize::try_from(from_index)
            .ok()
            .and_then(|index| self.entries.get(index))
            .map(|entry| href_key(&entry.href))
    }

    fn previous_index(&self, from_index: i64) -> Option<usize> {
        let current_key = self.current_key(from_index);
        let start = usize::try_from(from_index).ok()?;
        (0..start.min(self.entries.len())).rev().find(|index| {
            current_key.as_deref() != Some(href_key(&self.entries[*index].href).as_str())
        })
    }

    fn next_index(&self, from_index: i64) -> Option<usize> {
        let current_key = self.current_key(from_index);
        let start = usize::try_from(from_index + 1).unwrap_or(0);
        (start..self.entries.len()).find(|index| {
            current_key.as_deref() != Some(href_key(&self.entries[*index].href).as_str())
        })
    }

    pub fn can_back(&self) -> bool {
        self.previous_index(self.index).is_some()
    }

    pub fn can_forward(&self) -> bool {
        self.next_index(self.index).is_some()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn record(&mut self, href: &str, timestamp: i64) {
        let key = href_key(href);
        if self.suppress_record {
            self.suppress_record = false;
            if let Some(index) = self.entry_index()
                && href_key(&self.entries[index].href) != key
            {
                self.entries[index] = NavigationEntry {
                    href: href.to_owned(),
                    timestamp,
                };
            }
            return;
        }
        if self
            .current()
            .is_some_and(|current| href_key(&current.href) == key)
        {
            return;
        }
        let keep = usize::try_from(self.index + 1).unwrap_or(0);
        if keep < self.entries.len() {
            self.entries.truncate(keep);
        }
        self.entries.push(NavigationEntry {
            href: href.to_owned(),
            timestamp,
        });
        self.index = self.entries.len() as i64 - 1;
        if self.entries.len() > MAX_HISTORY_ENTRIES {
            let overflow = self.entries.len() - MAX_HISTORY_ENTRIES;
            self.entries.drain(..overflow);
            self.index = (self.index - overflow as i64).max(0);
        }
    }

    pub fn replace_next_record(&mut self) {
        self.suppress_record = true;
    }

    pub fn back(&mut self) -> Option<String> {
        let previous = self.previous_index(self.index)?;
        self.index = previous as i64;
        self.suppress_record = true;
        Some(self.entries[previous].href.clone())
    }

    pub fn forward(&mut self) -> Option<String> {
        let next = self.next_index(self.index)?;
        self.index = next as i64;
        self.suppress_record = true;
        Some(self.entries[next].href.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_profile_routes_are_lowercased() {
        assert_eq!(
            AppRoute::parse("/users/SomeOne"),
            Some(AppRoute::UserProfile("someone".to_owned(), None))
        );
        assert_eq!(
            AppRoute::UserProfile("SomeOne".to_owned(), None).to_path(),
            "/users/someone"
        );
        assert_eq!(
            AppRoute::parse("/profile"),
            Some(AppRoute::ProfileEditor(None))
        );
        assert_eq!(AppRoute::ProfileEditor(None).to_path(), "/profile");
    }

    #[test]
    fn profile_routes_keep_a_numeric_space_id() {
        assert_eq!(
            AppRoute::parse("/profile?spaceId=123"),
            Some(AppRoute::ProfileEditor(Some("123".to_owned())))
        );
        assert_eq!(
            AppRoute::parse("/profile?spaceId=abc"),
            Some(AppRoute::ProfileEditor(None))
        );
        let route = AppRoute::UserProfile("me".to_owned(), Some("42".to_owned()));
        assert_eq!(route.to_path(), "/users/me?spaceId=42");
        assert_eq!(AppRoute::parse(&route.to_path()), Some(route));
        assert_eq!(
            AppRoute::parse("/theme-creator"),
            Some(AppRoute::ThemeCreator)
        );
        assert_eq!(AppRoute::ThemeCreator.to_path(), "/theme-creator");
        assert_eq!(
            AppRoute::parse("/cosmetic-creator"),
            Some(AppRoute::CosmeticCreator)
        );
        assert_eq!(AppRoute::parse("/onboarding"), Some(AppRoute::Onboarding));
        assert_eq!(AppRoute::Onboarding.to_path(), "/onboarding");
    }

    #[test]
    fn bridge_routes_round_trip() {
        let routes = [
            AppRoute::SpaceBridge {
                space_id: "1".to_owned(),
                bridge_id: "2".to_owned(),
            },
            AppRoute::MeBridges(None),
            AppRoute::MeBridges(Some("2".to_owned())),
            AppRoute::SpaceBrowse("1".to_owned()),
            AppRoute::SpaceGuide("1".to_owned()),
        ];
        for route in routes {
            assert_eq!(AppRoute::parse(&route.to_path()), Some(route));
        }
        assert!(is_resume_route_path("/spaces/1/bridges/2"));
    }

    #[test]
    fn a_replaced_record_takes_the_current_entry() {
        let mut history = NavigationHistory::default();
        history.record("/support", 1);
        history.record("/support/tickets", 2);
        history.replace_next_record();
        history.record("/support/tickets/7", 3);
        assert_eq!(history.entries.len(), 2);
        assert_eq!(history.back().as_deref(), Some("/support"));
    }

    #[test]
    fn support_routes_round_trip() {
        let routes = [
            AppRoute::Support,
            AppRoute::SupportTickets,
            AppRoute::SupportNewTicket,
            AppRoute::SupportTicket("123".to_owned()),
        ];
        for route in routes {
            assert_eq!(AppRoute::parse(&route.to_path()), Some(route));
        }
        assert_eq!(
            AppRoute::parse("/support/tickets?new=true"),
            Some(AppRoute::SupportTickets)
        );
        assert!(!is_resume_route_path("/support/tickets"));
    }

    #[test]
    fn avatar_route_keeps_its_method_and_is_never_resumed() {
        for method in AvatarEditorMethod::ALL {
            let route = AppRoute::Avatar(method);
            assert_eq!(AppRoute::parse(&route.to_path()), Some(route));
        }
        assert_eq!(
            AppRoute::parse("/avatar"),
            Some(AppRoute::Avatar(AvatarEditorMethod::Upload))
        );
        assert_eq!(
            AppRoute::parse("/avatar?method=nope"),
            Some(AppRoute::Avatar(AvatarEditorMethod::Upload))
        );
        assert!(!is_resume_route_path("/avatar"));
    }

    #[test]
    fn routes_round_trip_through_paths() {
        let routes = [
            AppRoute::Feed(FeedTab::Explore),
            AppRoute::Feed(FeedTab::Friends),
            AppRoute::Feed(FeedTab::Saved),
            AppRoute::FeedPost("9".to_owned()),
            AppRoute::Explore(ExploreTab::All),
            AppRoute::Explore(ExploreTab::Featured),
            AppRoute::Changelog("12".to_owned()),
            AppRoute::DirectMessagesHome,
            AppRoute::Friends,
            AppRoute::DirectMessage("1".to_owned()),
            AppRoute::SpaceHome("2".to_owned()),
            AppRoute::SpaceChannel {
                space_id: "2".to_owned(),
                channel_id: "3".to_owned(),
            },
        ];
        for route in routes {
            assert_eq!(AppRoute::parse(&route.to_path()), Some(route));
        }
        assert_eq!(
            AppRoute::parse("//spaces/2//3/"),
            Some(AppRoute::SpaceChannel {
                space_id: "2".to_owned(),
                channel_id: "3".to_owned()
            })
        );
    }

    #[test]
    fn settings_routes_are_not_resumed() {
        assert!(is_resume_route_path("/spaces/1/2"));
        assert!(is_resume_route_path("/@me"));
        assert!(!is_resume_route_path("/spaces/1/settings"));
        assert!(!is_resume_route_path("/login"));
    }

    #[test]
    fn history_back_and_forward_skip_duplicates_like_electron() {
        let mut history = NavigationHistory::default();
        history.record("/@me/1", 0);
        history.record("/@me/1", 1);
        history.record("/spaces/2/3", 2);
        assert_eq!(history.entries.len(), 2);
        assert!(history.can_back());
        assert_eq!(history.back().as_deref(), Some("/@me/1"));
        history.record("/@me/1", 3);
        assert_eq!(history.entries.len(), 2);
        assert!(history.can_forward());
        assert_eq!(history.forward().as_deref(), Some("/spaces/2/3"));
        history.record("/spaces/2/3", 4);
        history.back();
        history.record("/@me/1", 5);
        history.record("/feed", 6);
        assert_eq!(history.entries.len(), 2);
        assert_eq!(history.entries[1].href, "/feed");
    }

    #[test]
    fn history_keeps_the_newest_fifteen_entries() {
        let mut history = NavigationHistory::default();
        for index in 0..20 {
            history.record(&format!("/@me/{index}"), index);
        }
        assert_eq!(history.entries.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(history.index, MAX_HISTORY_ENTRIES as i64 - 1);
        assert_eq!(history.entries[0].href, "/@me/5");
    }

    #[test]
    fn last_route_ignores_non_resume_paths() {
        let mut history = NavigationHistory::default();
        history.track_route("/spaces/1/2/");
        history.track_route("/login");
        assert_eq!(history.last_route.as_deref(), Some("/spaces/1/2"));
    }
}
