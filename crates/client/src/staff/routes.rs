#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaffPage {
    Home,
    Reports,
    Report(String),
    Activity,
    Appeals,
    Support,
    Changelogs,
    Playground,
    User(String),
}

impl StaffPage {
    pub fn to_path(&self) -> String {
        match self {
            Self::Home => "/staff".to_owned(),
            Self::Reports => "/staff/reports".to_owned(),
            Self::Report(report_id) => format!("/staff/reports/{report_id}"),
            Self::Activity => "/staff/activity".to_owned(),
            Self::Appeals => "/staff/appeals".to_owned(),
            Self::Support => "/staff/support".to_owned(),
            Self::Changelogs => "/staff/changelogs".to_owned(),
            Self::Playground => "/staff/playground".to_owned(),
            Self::User(user_id) => format!("/staff/users/{user_id}"),
        }
    }

    pub fn parse(segments: &[&str]) -> Option<Self> {
        match segments {
            [] => Some(Self::Home),
            ["reports"] => Some(Self::Reports),
            ["reports", report_id] => Some(Self::Report((*report_id).to_owned())),
            ["activity"] => Some(Self::Activity),
            ["appeals"] => Some(Self::Appeals),
            ["support"] => Some(Self::Support),
            ["changelogs"] => Some(Self::Changelogs),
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
            StaffPage::Activity,
            StaffPage::Appeals,
            StaffPage::Support,
            StaffPage::Changelogs,
            StaffPage::Playground,
            StaffPage::User("7".to_owned()),
        ];
        for page in pages {
            let path = page.to_path();
            let segments: Vec<&str> = path.trim_start_matches('/').split('/').skip(1).collect();
            assert_eq!(StaffPage::parse(&segments), Some(page));
        }
    }
}
