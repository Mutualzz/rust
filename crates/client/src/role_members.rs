use std::collections::HashMap;
use std::time::Instant;

use mutualzz_protocol::SpaceMemberPayload;
use serde::Deserialize;

pub const ROLE_MEMBERS_PAGE_SIZE: usize = 50;

pub type RoleMemberCounts = HashMap<String, u64>;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleMembersPage {
    pub members: Vec<SpaceMemberPayload>,
    pub has_more: bool,
}

#[derive(Debug, Clone)]
pub struct RoleMembers {
    pub pages: Vec<RoleMembersPage>,
    fetched_at: Instant,
}

impl Default for RoleMembers {
    fn default() -> Self {
        Self::new()
    }
}

impl RoleMembers {
    pub fn new() -> Self {
        Self {
            pages: Vec::new(),
            fetched_at: Instant::now(),
        }
    }

    pub fn version(&self) -> (Instant, usize) {
        (self.fetched_at, self.pages.len())
    }

    pub fn next_offset(&self) -> Option<usize> {
        match self.pages.last() {
            Some(page) => page
                .has_more
                .then_some(self.pages.len() * ROLE_MEMBERS_PAGE_SIZE),
            None => Some(0),
        }
    }

    pub fn members(&self) -> impl Iterator<Item = &SpaceMemberPayload> {
        self.pages.iter().flat_map(|page| page.members.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_read_until_the_server_has_no_more() {
        let page: RoleMembersPage = serde_json::from_value(serde_json::json!({
            "members": [{
                "spaceId": "1",
                "userId": "2",
                "user": null,
                "nickname": null,
                "avatar": null,
                "presence": null,
                "roles": [{ "roleId": "3" }]
            }],
            "hasMore": true
        }))
        .expect("page");
        let mut members = RoleMembers::new();
        assert_eq!(members.next_offset(), Some(0));
        members.pages.push(page.clone());
        assert_eq!(members.next_offset(), Some(ROLE_MEMBERS_PAGE_SIZE));
        members.pages.push(RoleMembersPage {
            has_more: false,
            ..page
        });
        assert_eq!(members.next_offset(), None);
        assert_eq!(members.members().count(), 2);
    }
}
