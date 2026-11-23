use mutualzz_i18n::t;
use mutualzz_protocol::{Channel, ChannelType, Space};

use crate::ClientState;

const MAX_CHANNEL_ROWS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewPersonKey {
    Alice,
    Bob,
    Charlie,
    Dana,
}

impl PreviewPersonKey {
    fn name_key(self) -> &'static str {
        match self {
            Self::Alice => "settings:themeCreator.mock.names.alice",
            Self::Bob => "settings:themeCreator.mock.names.bob",
            Self::Charlie => "settings:themeCreator.mock.names.charlie",
            Self::Dana => "settings:themeCreator.mock.names.dana",
        }
    }

    fn mock_status(self) -> &'static str {
        match self {
            Self::Alice => "online",
            Self::Bob => "idle",
            Self::Charlie => "dnd",
            Self::Dana => "offline",
        }
    }

    pub fn mock_avatar_type(self) -> u8 {
        match self {
            Self::Alice => 0,
            Self::Bob => 1,
            Self::Charlie => 2,
            Self::Dana => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewPerson {
    pub key: PreviewPersonKey,
    pub name: String,
    pub status: String,
    pub user_id: Option<String>,
    pub role_color: Option<String>,
    pub accent_color: Option<String>,
    pub is_owner: bool,
}

impl PreviewPerson {
    pub fn is_online(&self) -> bool {
        self.status != "offline" && self.status != "invisible"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewVoiceMember {
    pub person: PreviewPersonKey,
    pub speaking: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewChannelRow {
    pub id: String,
    pub name: String,
    pub channel_type: ChannelType,
    pub category: bool,
    pub nested: bool,
    pub active: bool,
    pub unread: bool,
    pub mention_count: u32,
    pub voice_members: Vec<PreviewVoiceMember>,
}

impl PreviewChannelRow {
    fn new(id: &str, name: String, channel_type: ChannelType) -> Self {
        Self {
            id: id.to_owned(),
            name,
            category: channel_type == ChannelType::Category,
            channel_type,
            nested: false,
            active: false,
            unread: false,
            mention_count: 0,
            voice_members: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewData {
    pub space_id: Option<String>,
    pub rail_space_ids: Vec<String>,
    pub space_name: String,
    pub channel_name: String,
    pub topic: String,
    pub channel_rows: Vec<PreviewChannelRow>,
    pub people: [PreviewPerson; 4],
}

impl PreviewData {
    pub fn person(&self, key: PreviewPersonKey) -> &PreviewPerson {
        &self.people[key as usize]
    }
}

fn mock_person(key: PreviewPersonKey) -> PreviewPerson {
    PreviewPerson {
        key,
        name: t(key.name_key()),
        status: key.mock_status().to_owned(),
        user_id: None,
        role_color: None,
        accent_color: None,
        is_owner: false,
    }
}

fn ordered_space_channels(space: &Space) -> Vec<&Channel> {
    let channels = space.channels.as_deref().unwrap_or_default();
    let mut top_level: Vec<&Channel> = channels
        .iter()
        .filter(|channel| channel.parent_id.is_none())
        .collect();
    top_level.sort_by_key(|channel| channel.position);
    let mut ordered = Vec::new();
    for channel in top_level {
        ordered.push(channel);
        if channel.channel_type == ChannelType::Category {
            let mut children: Vec<&Channel> = channels
                .iter()
                .filter(|child| child.parent_id.as_deref() == Some(channel.id.as_str()))
                .collect();
            children.sort_by_key(|child| child.position);
            ordered.extend(children);
        }
    }
    ordered
}

fn space_channel_rows(
    space: &Space,
    voice_members: &[PreviewVoiceMember],
) -> Vec<PreviewChannelRow> {
    let mut rows = Vec::new();
    let mut text_index = 0;
    let mut voice_members_placed = false;
    for channel in ordered_space_channels(space) {
        if rows.len() >= MAX_CHANNEL_ROWS {
            break;
        }
        let is_text = channel.channel_type == ChannelType::Text;
        let is_voice = channel.channel_type == ChannelType::Voice;
        if !is_text && !is_voice && channel.channel_type != ChannelType::Category {
            continue;
        }
        let place_voice_members = is_voice && !voice_members_placed;
        if place_voice_members {
            voice_members_placed = true;
        }
        let mut row = PreviewChannelRow::new(
            &channel.id,
            channel.name.clone().unwrap_or_default(),
            channel.channel_type,
        );
        row.nested = channel.parent_id.is_some();
        row.active = is_text && text_index == 0;
        row.unread = is_text && (text_index == 1 || text_index == 2);
        row.mention_count = if is_text && text_index == 2 { 3 } else { 0 };
        if place_voice_members {
            row.voice_members = voice_members.to_vec();
        }
        rows.push(row);
        if is_text {
            text_index += 1;
        }
    }
    rows
}

fn mock_channel_rows(voice_members: &[PreviewVoiceMember]) -> Vec<PreviewChannelRow> {
    let nested = |id: &str, key: &str, channel_type: ChannelType| {
        let mut row = PreviewChannelRow::new(id, t(key), channel_type);
        row.nested = true;
        row
    };
    let mut general = nested(
        "mock-general",
        "settings:themeCreator.mock.channels.general",
        ChannelType::Text,
    );
    general.active = true;
    let mut announcements = nested(
        "mock-announcements",
        "settings:themeCreator.mock.channels.announcements",
        ChannelType::Text,
    );
    announcements.unread = true;
    let mut memes = nested(
        "mock-memes",
        "settings:themeCreator.mock.channels.memes",
        ChannelType::Text,
    );
    memes.unread = true;
    memes.mention_count = 3;
    let mut lounge = nested(
        "mock-lounge",
        "settings:themeCreator.mock.channels.lounge",
        ChannelType::Voice,
    );
    lounge.voice_members = voice_members.to_vec();
    vec![
        PreviewChannelRow::new(
            "mock-text-category",
            t("settings:themeCreator.mock.categories.text"),
            ChannelType::Category,
        ),
        general,
        announcements,
        memes,
        nested(
            "mock-music",
            "settings:themeCreator.mock.channels.music",
            ChannelType::Text,
        ),
        PreviewChannelRow::new(
            "mock-voice-category",
            t("settings:themeCreator.mock.categories.voice"),
            ChannelType::Category,
        ),
        lounge,
    ]
}

fn member_person(
    state: &ClientState,
    space: &Space,
    key: PreviewPersonKey,
    user_id: &str,
    default_status: &str,
) -> Option<PreviewPerson> {
    let user = state.users.get(user_id)?;
    let member = space
        .members
        .as_deref()
        .unwrap_or_default()
        .iter()
        .find(|member| member.user_id == user_id);
    let name = member
        .and_then(|member| member.nickname.clone())
        .filter(|nickname| !nickname.is_empty())
        .unwrap_or_else(|| user.display_name().to_owned());
    let role_color = member.and_then(|member| {
        let role_ids = member.role_ids();
        crate::highest_role(space, role_ids.iter().map(String::as_str))
            .and_then(|role| role.color.clone())
    });
    Some(PreviewPerson {
        key,
        name,
        status: state
            .presences
            .get(user_id)
            .map(|presence| presence.status.clone())
            .unwrap_or_else(|| default_status.to_owned()),
        user_id: Some(user_id.to_owned()),
        role_color,
        accent_color: user.accent_color.clone(),
        is_owner: space.owner_id.as_deref() == Some(user_id),
    })
}

pub fn preview_data(
    state: &ClientState,
    creator_space_id: Option<&str>,
    active_space_id: Option<&str>,
) -> PreviewData {
    let positioned = state.positioned_spaces();
    let find = |space_id: &str| {
        positioned
            .iter()
            .copied()
            .find(|space| space.id == space_id)
    };
    let space = creator_space_id
        .and_then(find)
        .or_else(|| active_space_id.and_then(find))
        .or_else(|| positioned.first().copied());
    let rail_space_ids: Vec<String> = match space {
        Some(space) => std::iter::once(space.id.clone())
            .chain(
                positioned
                    .iter()
                    .filter(|other| other.id != space.id)
                    .map(|other| other.id.clone()),
            )
            .take(3)
            .collect(),
        None => Vec::new(),
    };
    let account_id = state.current_user.as_ref().map(|user| user.id.clone());
    let you = match (&account_id, space) {
        (Some(account_id), Some(space)) => {
            member_person(state, space, PreviewPersonKey::Alice, account_id, "online")
        }
        _ => None,
    }
    .or_else(|| {
        let user = state.current_user.as_ref()?;
        Some(PreviewPerson {
            key: PreviewPersonKey::Alice,
            name: user.display_name().to_owned(),
            status: state
                .presences
                .get(&user.id)
                .map(|presence| presence.status.clone())
                .unwrap_or_else(|| "online".to_owned()),
            user_id: Some(user.id.clone()),
            role_color: None,
            accent_color: user.accent_color.clone(),
            is_owner: false,
        })
    })
    .unwrap_or_else(|| mock_person(PreviewPersonKey::Alice));
    let other_ids: Vec<String> = space
        .and_then(|space| space.members.as_deref())
        .unwrap_or_default()
        .iter()
        .map(|member| member.user_id.clone())
        .filter(|user_id| Some(user_id) != account_id.as_ref() && state.users.contains_key(user_id))
        .collect();
    let other = |index: usize, key: PreviewPersonKey| {
        space
            .zip(other_ids.get(index))
            .and_then(|(space, user_id)| member_person(state, space, key, user_id, "offline"))
            .unwrap_or_else(|| mock_person(key))
    };
    let people = [
        you,
        other(0, PreviewPersonKey::Bob),
        other(1, PreviewPersonKey::Charlie),
        other(2, PreviewPersonKey::Dana),
    ];
    let voice_members = [
        PreviewVoiceMember {
            person: PreviewPersonKey::Bob,
            speaking: true,
        },
        PreviewVoiceMember {
            person: PreviewPersonKey::Charlie,
            speaking: false,
        },
    ];
    let space_rows = space
        .map(|space| space_channel_rows(space, &voice_members))
        .unwrap_or_default();
    let channel_rows = if space_rows
        .iter()
        .any(|row| row.channel_type == ChannelType::Text)
    {
        space_rows
    } else {
        mock_channel_rows(&voice_members)
    };
    let active_row = channel_rows.iter().find(|row| row.active);
    let active_topic = active_row.and_then(|row| {
        space?
            .channels
            .as_deref()?
            .iter()
            .find(|channel| channel.id == row.id)?
            .topic
            .clone()
            .filter(|topic| !topic.is_empty())
    });
    PreviewData {
        space_id: space.map(|space| space.id.clone()),
        rail_space_ids,
        space_name: space
            .map(|space| space.name.clone())
            .unwrap_or_else(|| t("settings:themeCreator.mock.spaceName")),
        channel_name: active_row
            .map(|row| row.name.clone())
            .unwrap_or_else(|| t("settings:themeCreator.mock.channels.general")),
        topic: active_topic.unwrap_or_else(|| t("settings:themeCreator.mock.topic")),
        channel_rows,
        people,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_spaces_the_preview_uses_mock_people_and_channels() {
        let state = ClientState::default();
        let data = preview_data(&state, None, None);
        assert_eq!(data.space_id, None);
        assert!(data.rail_space_ids.is_empty());
        assert_eq!(data.people[0].key, PreviewPersonKey::Alice);
        assert_eq!(data.person(PreviewPersonKey::Dana).status, "offline");
        let active: Vec<&PreviewChannelRow> =
            data.channel_rows.iter().filter(|row| row.active).collect();
        assert_eq!(active.len(), 1);
        assert_eq!(data.channel_name, active[0].name);
        let lounge = data
            .channel_rows
            .iter()
            .find(|row| row.channel_type == ChannelType::Voice)
            .expect("voice row");
        assert_eq!(lounge.voice_members.len(), 2);
        assert!(data.channel_rows.iter().any(|row| row.mention_count == 3));
    }
}
