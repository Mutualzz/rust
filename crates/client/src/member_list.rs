use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use mutualzz_protocol::{
    MAX_MEMBER_LIST_WINDOW_CHUNKS, MEMBER_LIST_CHUNK_SIZE, MemberListGroupSummary,
    MemberListWindowItem, MemberListWindowOperation, MemberListWindowPayload, SpaceMemberPayload,
};

#[derive(Debug, Clone)]
pub enum MemberListRow {
    Group(String),
    Member(Box<SpaceMemberPayload>),
}

#[derive(Debug, Clone, Default)]
pub struct SpaceMemberWindow {
    pub list_id: Option<String>,
    pub channel_id: Option<String>,
    pub member_count: usize,
    pub groups: Vec<MemberListGroupSummary>,
    pub chunks: Vec<usize>,
    pub rows: Vec<Option<MemberListRow>>,
}

fn to_row(item: Option<MemberListWindowItem>) -> Option<MemberListRow> {
    match item? {
        MemberListWindowItem::Group { group } => Some(MemberListRow::Group(group.id)),
        MemberListWindowItem::Member { member } => Some(MemberListRow::Member(member)),
    }
}

pub fn member_list_group_name(group: &MemberListGroupSummary) -> String {
    match group.id.as_str() {
        "online" => "Online".to_owned(),
        "offline" => "Offline".to_owned(),
        _ => group.name.clone(),
    }
}

impl SpaceMemberWindow {
    pub fn apply(&mut self, payload: MemberListWindowPayload) {
        let mut rows = if payload.reset {
            Vec::new()
        } else {
            self.rows.clone()
        };

        for operation in payload.ops {
            match operation {
                MemberListWindowOperation::Insert { index, item } => {
                    if index > rows.len() {
                        rows.resize(index, None);
                    }
                    rows.insert(index, to_row(item));
                }
                MemberListWindowOperation::Delete { index } => {
                    if index < rows.len() {
                        rows.remove(index);
                    }
                }
                MemberListWindowOperation::Update { index, item } => {
                    if index >= rows.len() {
                        rows.resize(index + 1, None);
                    }
                    rows[index] = to_row(item);
                }
                MemberListWindowOperation::Sync { range, items } => {
                    let (start, _) = range;
                    for (offset, item) in items.into_iter().enumerate() {
                        let index = start + offset;
                        if index >= rows.len() {
                            rows.resize(index + 1, None);
                        }
                        rows[index] = to_row(item);
                    }
                }
            }
        }

        let mut windowed = vec![None; payload.member_count];
        for chunk in &payload.chunks {
            let start = chunk * MEMBER_LIST_CHUNK_SIZE;
            let end = ((chunk + 1) * MEMBER_LIST_CHUNK_SIZE).min(payload.member_count);
            for (index, slot) in windowed.iter_mut().enumerate().take(end).skip(start) {
                *slot = rows.get(index).cloned().flatten();
            }
        }

        self.list_id = Some(payload.list_id);
        self.channel_id = Some(payload.channel_id);
        self.member_count = payload.member_count;
        self.groups = payload.groups;
        self.chunks = payload.chunks;
        self.rows = windowed;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberListSegment {
    pub group: MemberListGroupSummary,
    pub open: bool,
    pub visible_start: usize,
    pub visible_count: usize,
    pub absolute_start: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VisibleMemberRow {
    Header(usize),
    Member {
        absolute_index: usize,
        is_first_in_section: bool,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemberListSegments {
    pub segments: Vec<MemberListSegment>,
    pub visible_total: usize,
    pub absolute_total: usize,
}

pub fn build_member_list_segments(
    groups: &[MemberListGroupSummary],
    collapsed_group_ids: &HashSet<String>,
) -> MemberListSegments {
    let mut segments = Vec::new();
    let mut visible_start = 0;
    let mut absolute_start = 0;
    for group in groups {
        let open = !collapsed_group_ids.contains(&group.id);
        let visible_count = 1 + if open { group.count } else { 0 };
        segments.push(MemberListSegment {
            group: group.clone(),
            open,
            visible_start,
            visible_count,
            absolute_start,
        });
        visible_start += visible_count;
        absolute_start += 1 + group.count;
    }
    MemberListSegments {
        segments,
        visible_total: visible_start,
        absolute_total: absolute_start,
    }
}

impl MemberListSegments {
    pub fn resolve_row(&self, visible_index: usize) -> Option<VisibleMemberRow> {
        self.segments
            .iter()
            .enumerate()
            .find_map(|(segment_index, segment)| {
                let offset = visible_index.checked_sub(segment.visible_start)?;
                if offset >= segment.visible_count {
                    return None;
                }
                Some(if offset == 0 {
                    VisibleMemberRow::Header(segment_index)
                } else {
                    VisibleMemberRow::Member {
                        absolute_index: segment.absolute_start + offset,
                        is_first_in_section: offset == 1,
                    }
                })
            })
    }

    pub fn chunks_for_range(&self, range: Range<usize>) -> Vec<usize> {
        let visible_chunks: BTreeSet<usize> = range
            .filter_map(|visible_index| match self.resolve_row(visible_index) {
                Some(VisibleMemberRow::Member { absolute_index, .. }) => {
                    Some(absolute_index / MEMBER_LIST_CHUNK_SIZE)
                }
                _ => None,
            })
            .collect();
        let (Some(&first_chunk), Some(&last_chunk)) =
            (visible_chunks.first(), visible_chunks.last())
        else {
            return vec![0];
        };
        let mut chunks = visible_chunks;
        let last_available_chunk = self
            .absolute_total
            .div_ceil(MEMBER_LIST_CHUNK_SIZE)
            .saturating_sub(1);
        if chunks.len() < MAX_MEMBER_LIST_WINDOW_CHUNKS && first_chunk > 0 {
            chunks.insert(first_chunk - 1);
        }
        if chunks.len() < MAX_MEMBER_LIST_WINDOW_CHUNKS && last_chunk < last_available_chunk {
            chunks.insert(last_chunk + 1);
        }
        chunks
            .into_iter()
            .take(MAX_MEMBER_LIST_WINDOW_CHUNKS)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;

    fn payload(value: serde_json::Value) -> MemberListWindowPayload {
        MemberListWindowPayload::deserialize(value).unwrap()
    }

    #[test]
    fn sync_then_update_and_delete_follow_electron_ops() {
        let mut window = SpaceMemberWindow::default();
        window.apply(payload(json!({
            "spaceId": "1", "listId": "everyone", "channelId": "2",
            "memberCount": 3,
            "groups": [{ "id": "online", "name": "online", "count": 2 }],
            "chunks": [0], "reset": true,
            "ops": [{ "op": "SYNC", "range": [0, 2], "items": [
                { "group": { "id": "online", "name": "online", "count": 2 } },
                { "member": { "spaceId": "1", "userId": "10", "user": { "id": "10", "username": "alice" } } },
                { "member": { "spaceId": "1", "userId": "11", "user": { "id": "11", "username": "bob" } } }
            ]}]
        })));
        assert_eq!(window.rows.len(), 3);
        assert!(matches!(&window.rows[0], Some(MemberListRow::Group(id)) if id == "online"));

        window.apply(payload(json!({
            "spaceId": "1", "listId": "everyone", "channelId": "2",
            "memberCount": 2,
            "groups": [{ "id": "online", "name": "online", "count": 1 }],
            "chunks": [0], "reset": false,
            "ops": [{ "op": "DELETE", "index": 1 }]
        })));
        assert_eq!(window.rows.len(), 2);
        assert!(
            matches!(&window.rows[1], Some(MemberListRow::Member(member)) if member.user_id == "11")
        );
        assert_eq!(member_list_group_name(&window.groups[0]), "Online");
    }

    fn group(id: &str, count: usize) -> MemberListGroupSummary {
        MemberListGroupSummary {
            id: id.to_owned(),
            name: id.to_owned(),
            count,
        }
    }

    #[test]
    fn segments_map_visible_rows_like_electron() {
        let groups = [
            group("admin", 2),
            group("online", 150),
            group("offline", 300),
        ];
        let collapsed = HashSet::from(["online".to_owned()]);
        let segments = build_member_list_segments(&groups, &collapsed);
        assert_eq!(segments.visible_total, 3 + 1 + 301);
        assert_eq!(segments.absolute_total, 3 + 151 + 301);
        assert_eq!(segments.resolve_row(0), Some(VisibleMemberRow::Header(0)));
        assert_eq!(
            segments.resolve_row(1),
            Some(VisibleMemberRow::Member {
                absolute_index: 1,
                is_first_in_section: true
            })
        );
        assert_eq!(segments.resolve_row(3), Some(VisibleMemberRow::Header(1)));
        assert_eq!(segments.resolve_row(4), Some(VisibleMemberRow::Header(2)));
        assert_eq!(
            segments.resolve_row(5),
            Some(VisibleMemberRow::Member {
                absolute_index: 155,
                is_first_in_section: true
            })
        );
        assert_eq!(segments.resolve_row(10_000), None);
    }

    #[test]
    fn chunks_cover_the_visible_rows_plus_neighbours() {
        let groups = [group("online", 1000)];
        let segments = build_member_list_segments(&groups, &HashSet::new());
        assert_eq!(segments.chunks_for_range(0..30), vec![0, 1]);
        assert_eq!(segments.chunks_for_range(250..290), vec![1, 2, 3]);
        assert_eq!(segments.chunks_for_range(980..1001), vec![8, 9, 10]);
        assert_eq!(segments.chunks_for_range(0..0), vec![0]);
        let collapsed = build_member_list_segments(&groups, &HashSet::from(["online".to_owned()]));
        assert_eq!(collapsed.chunks_for_range(0..1), vec![0]);
    }
}
