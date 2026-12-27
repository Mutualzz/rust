use std::collections::HashSet;

use serde::Deserialize;

use super::{BridgeDetail, BridgeOnlinePlayer};

pub const KNOWN_PLAYERS_PAGE_SIZE: usize = 50;
const TPS_SUCCESS: f64 = 19.0;
const TPS_WARNING: f64 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TpsLevel {
    Success,
    Warning,
    Danger,
}

pub fn tps_level(tps: f64) -> TpsLevel {
    if tps >= TPS_SUCCESS {
        TpsLevel::Success
    } else if tps >= TPS_WARNING {
        TpsLevel::Warning
    } else {
        TpsLevel::Danger
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeKnownPlayer {
    pub minecraft_uuid: String,
    pub minecraft_name: String,
    #[serde(default)]
    pub servers: Vec<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default)]
    pub online: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeKnownPlayersPage {
    pub players: Vec<BridgeKnownPlayer>,
    pub has_more: bool,
    pub total: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BridgeKnownPlayers {
    pub pages: Vec<BridgeKnownPlayersPage>,
}

impl BridgeKnownPlayers {
    pub fn next_offset(&self) -> Option<usize> {
        self.pages
            .last()
            .filter(|page| page.has_more)
            .map(|_page| self.pages.len() * KNOWN_PLAYERS_PAGE_SIZE)
    }

    pub fn total(&self) -> usize {
        self.pages.first().map_or(0, |page| page.total)
    }
}

pub fn bridge_server_label(detail: Option<&BridgeDetail>, server_id: &str) -> String {
    detail
        .and_then(|detail| {
            detail
                .servers
                .iter()
                .find(|server| server.server_id == server_id)
        })
        .and_then(|server| server.display_name.as_deref())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| server_id.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgePlayerRow {
    OnlineHeading(usize),
    Empty,
    Online(BridgeOnlinePlayer),
    OfflineHeading(usize),
    Offline(BridgeKnownPlayer),
}

pub fn build_player_rows(
    players: &[BridgeOnlinePlayer],
    known: Option<&BridgeKnownPlayers>,
    search: &str,
) -> Vec<BridgePlayerRow> {
    let mut sorted: Vec<&BridgeOnlinePlayer> = players.iter().collect();
    sorted.sort_by(|first, second| first.name.cmp(&second.name));
    let needle = search.to_lowercase();
    let visible: Vec<&BridgeOnlinePlayer> = sorted
        .into_iter()
        .filter(|player| needle.is_empty() || player.name.to_lowercase().contains(&needle))
        .collect();

    let mut rows = vec![BridgePlayerRow::OnlineHeading(visible.len())];
    if visible.is_empty() && !search.is_empty() {
        rows.push(BridgePlayerRow::Empty);
    }
    rows.extend(
        visible
            .into_iter()
            .map(|player| BridgePlayerRow::Online(player.clone())),
    );

    let online_uuids: HashSet<String> = players
        .iter()
        .map(|player| player.uuid.to_lowercase())
        .collect();
    let offline: Vec<&BridgeKnownPlayer> = known
        .map(|known| {
            known
                .pages
                .iter()
                .flat_map(|page| page.players.iter())
                .filter(|player| !online_uuids.contains(&player.minecraft_uuid.to_lowercase()))
                .collect()
        })
        .unwrap_or_default();
    if !offline.is_empty() {
        rows.push(BridgePlayerRow::OfflineHeading(
            known.map_or(0, BridgeKnownPlayers::total),
        ));
        rows.extend(
            offline
                .into_iter()
                .map(|player| BridgePlayerRow::Offline(player.clone())),
        );
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn online(uuid: &str, name: &str) -> BridgeOnlinePlayer {
        BridgeOnlinePlayer {
            uuid: uuid.to_owned(),
            name: name.to_owned(),
            server_id: "survival".to_owned(),
            linked_user: None,
        }
    }

    fn known(uuid: &str, name: &str) -> BridgeKnownPlayer {
        BridgeKnownPlayer {
            minecraft_uuid: uuid.to_owned(),
            minecraft_name: name.to_owned(),
            servers: vec!["survival".to_owned()],
            last_seen_at: None,
            online: false,
        }
    }

    #[test]
    fn tps_levels_match_the_electron_thresholds() {
        assert_eq!(tps_level(20.0), TpsLevel::Success);
        assert_eq!(tps_level(19.0), TpsLevel::Success);
        assert_eq!(tps_level(16.0), TpsLevel::Warning);
        assert_eq!(tps_level(14.9), TpsLevel::Danger);
    }

    #[test]
    fn online_players_sort_by_name_and_filter_by_search() {
        let players = [online("b", "Zed"), online("a", "Alex")];
        let rows = build_player_rows(&players, None, "");
        assert_eq!(rows[0], BridgePlayerRow::OnlineHeading(2));
        assert_eq!(rows[1], BridgePlayerRow::Online(online("a", "Alex")));

        let rows = build_player_rows(&players, None, "ze");
        assert_eq!(
            rows,
            vec![
                BridgePlayerRow::OnlineHeading(1),
                BridgePlayerRow::Online(online("b", "Zed"))
            ]
        );

        let rows = build_player_rows(&players, None, "nobody");
        assert_eq!(rows[1], BridgePlayerRow::Empty);

        assert_eq!(
            build_player_rows(&[], None, ""),
            vec![BridgePlayerRow::OnlineHeading(0)]
        );
    }

    #[test]
    fn offline_players_skip_anyone_online_and_use_the_page_total() {
        let players = [online("A", "Alex")];
        let pages = BridgeKnownPlayers {
            pages: vec![BridgeKnownPlayersPage {
                players: vec![known("a", "Alex"), known("c", "Steve")],
                has_more: true,
                total: 7,
            }],
        };
        let rows = build_player_rows(&players, Some(&pages), "");
        assert_eq!(
            &rows[2..],
            &[
                BridgePlayerRow::OfflineHeading(7),
                BridgePlayerRow::Offline(known("c", "Steve"))
            ]
        );
        assert_eq!(pages.next_offset(), Some(KNOWN_PLAYERS_PAGE_SIZE));
    }

    #[test]
    fn server_label_prefers_a_trimmed_display_name() {
        assert_eq!(bridge_server_label(None, "survival"), "survival");
    }
}
