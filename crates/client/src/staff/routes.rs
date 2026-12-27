#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaffPage {
    Home,
    Reports,
    Report(String),
    ChildSafety,
    ChildSafetyIncident(String),
    SafetyReview,
    LinkSignals,
    Discovery,
    SpaceLookup,
    Space(String),
    Applications,
    Activity,
    Appeals,
    Support,
    SupportTicket(String),
    Changelogs,
    Status,
    Playground,
    User(String),
}

impl StaffPage {
    pub fn to_path(&self) -> String {
        match self {
            Self::Home => "/staff".to_owned(),
            Self::Reports => "/staff/reports".to_owned(),
            Self::Report(report_id) => format!("/staff/reports/{report_id}"),
            Self::ChildSafety => "/staff/child-safety".to_owned(),
            Self::ChildSafetyIncident(incident_id) => {
                format!("/staff/child-safety/{incident_id}")
            }
            Self::SafetyReview => "/staff/safety-review".to_owned(),
            Self::LinkSignals => "/staff/link-signals".to_owned(),
            Self::Discovery => "/staff/discovery".to_owned(),
            Self::SpaceLookup => "/staff?type=spaces".to_owned(),
            Self::Space(space_id) => format!("/staff/spaces/{space_id}"),
            Self::Applications => "/staff/applications".to_owned(),
            Self::Activity => "/staff/activity".to_owned(),
            Self::Appeals => "/staff/appeals".to_owned(),
            Self::Support => "/staff/support".to_owned(),
            Self::SupportTicket(ticket_id) => format!("/staff/support/{ticket_id}"),
            Self::Changelogs => "/staff/changelogs".to_owned(),
            Self::Status => "/staff/status".to_owned(),
            Self::Playground => "/staff/playground".to_owned(),
            Self::User(user_id) => format!("/staff/users/{user_id}"),
        }
    }

    pub fn is_lookup(&self) -> bool {
        matches!(
            self,
            Self::Home | Self::SpaceLookup | Self::Space(_) | Self::User(_)
        )
    }

    pub fn parse(segments: &[&str], lookup_type: Option<&str>) -> Option<Self> {
        match segments {
            [] if lookup_type == Some("spaces") => Some(Self::SpaceLookup),
            [] => Some(Self::Home),
            ["reports"] => Some(Self::Reports),
            ["reports", report_id] => Some(Self::Report((*report_id).to_owned())),
            ["child-safety"] => Some(Self::ChildSafety),
            ["child-safety", incident_id] => {
                Some(Self::ChildSafetyIncident((*incident_id).to_owned()))
            }
            ["safety-review"] => Some(Self::SafetyReview),
            ["link-signals"] => Some(Self::LinkSignals),
            ["discovery"] => Some(Self::Discovery),
            ["spaces", space_id] => Some(Self::Space((*space_id).to_owned())),
            ["applications"] => Some(Self::Applications),
            ["activity"] => Some(Self::Activity),
            ["appeals"] => Some(Self::Appeals),
            ["support"] => Some(Self::Support),
            ["support", ticket_id] => Some(Self::SupportTicket((*ticket_id).to_owned())),
            ["changelogs"] => Some(Self::Changelogs),
            ["status"] => Some(Self::Status),
            ["playground"] => Some(Self::Playground),
            ["users", user_id] => Some(Self::User((*user_id).to_owned())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staff_paths_round_trip() {
        let pages = [
            StaffPage::Home,
            StaffPage::Reports,
            StaffPage::Report("42".to_owned()),
            StaffPage::ChildSafety,
            StaffPage::ChildSafetyIncident("11".to_owned()),
            StaffPage::SafetyReview,
            StaffPage::LinkSignals,
            StaffPage::Discovery,
            StaffPage::SpaceLookup,
            StaffPage::Space("5".to_owned()),
            StaffPage::Applications,
            StaffPage::Activity,
            StaffPage::Appeals,
            StaffPage::Support,
            StaffPage::SupportTicket("9".to_owned()),
            StaffPage::Changelogs,
            StaffPage::Playground,
            StaffPage::User("7".to_owned()),
        ];
        for page in pages {
            let path = page.to_path();
            let (pathname, query) = path.split_once('?').unwrap_or((&path, ""));
            let segments: Vec<&str> = pathname
                .trim_start_matches('/')
                .split('/')
                .skip(1)
                .collect();
            assert_eq!(
                StaffPage::parse(&segments, query.strip_prefix("type=")),
                Some(page)
            );
        }
    }
}
