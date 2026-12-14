mod activity;
mod appeals;
mod applications;
mod changelogs;
mod child_safety;
mod discovery;
mod link_signals;
mod queues;
mod reports;
mod routes;
mod safety_review;
mod spaces;
mod support;
mod user;

use mutualzz_protocol::User;

pub use activity::*;
pub use appeals::*;
pub use applications::*;
pub use changelogs::*;
pub use child_safety::*;
pub use discovery::*;
pub use link_signals::*;
pub use queues::*;
pub use reports::*;
pub use routes::StaffPage;
pub use safety_review::*;
pub use spaces::*;
pub use support::*;
pub use user::*;

pub const USER_SEARCH_PAGE_LIMIT: usize = 25;
pub const USER_SEARCH_MAX_LENGTH: usize = 64;
pub const SPACE_SEARCH_MAX_LENGTH: usize = 100;
pub const USER_SEARCH_DEBOUNCE_MS: u64 = 400;
pub const ANY_FLAG: &str = "any";
pub const UNVERIFIED_FLAG: &str = "Unverified";

pub const USER_FLAGS: [(&str, u32); 15] = [
    ("Staff", 0),
    ("Verified", 1),
    ("System", 2),
    ("Disabled", 3),
    ("Deleted", 4),
    ("Founder", 5),
    ("Tester", 6),
    ("Employee", 30),
    ("Developer", 31),
    ("EarlySupporter", 40),
    ("BugHunter", 41),
    ("CommunityHelper", 42),
    ("Artist", 43),
    ("Creator", 44),
    ("AgeConfirmed18Plus", 60),
];

fn user_flag_bit(name: &str) -> Option<u32> {
    USER_FLAGS
        .iter()
        .find(|(flag_name, _bit)| *flag_name == name)
        .map(|(_flag_name, bit)| *bit)
}

pub fn has_user_flag(user: &User, name: &str) -> bool {
    user_flag_bit(name).is_some_and(|bit| user.has_flag(bit))
}

pub fn is_staff(user: &User) -> bool {
    has_user_flag(user, "Staff") || has_user_flag(user, "Founder")
}

pub fn is_developer(user: &User) -> bool {
    has_user_flag(user, "Developer") || has_user_flag(user, "Founder")
}

pub fn resolve_staff_page(user: &User, page: StaffPage) -> Option<StaffPage> {
    if !is_staff(user) {
        return None;
    }
    if page == StaffPage::Changelogs && !is_developer(user) {
        return Some(StaffPage::Home);
    }
    Some(page)
}

pub fn search_flag_options() -> Vec<&'static str> {
    std::iter::once(UNVERIFIED_FLAG)
        .chain(USER_FLAGS.iter().map(|(name, _bit)| *name))
        .collect()
}

pub fn is_snowflake_query(query: &str) -> bool {
    query.len() >= 5 && query.chars().all(|character| character.is_ascii_digit())
}

pub fn user_display_name(user: &User) -> &str {
    user.global_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(&user.username)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserSearchKey {
    pub query: String,
    pub flag: Option<String>,
}

impl UserSearchKey {
    pub fn new(query: &str, flag: &str) -> Self {
        Self {
            query: query.trim().to_owned(),
            flag: (flag != ANY_FLAG).then(|| flag.to_owned()),
        }
    }

    pub fn enabled(&self) -> bool {
        !self.query.is_empty() || self.flag.is_some()
    }

    pub fn is_snowflake(&self) -> bool {
        is_snowflake_query(&self.query)
    }
}

pub fn next_page_after(page: &[User]) -> Option<String> {
    (page.len() == USER_SEARCH_PAGE_LIMIT)
        .then(|| page.last().map(|user| user.username.clone()))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(username: &str, flags: u64) -> User {
        serde_json::from_value(serde_json::json!({
            "id": "1",
            "username": username,
            "flags": flags.to_string(),
        }))
        .expect("user")
    }

    #[test]
    fn staff_and_developer_include_founders() {
        assert!(is_staff(&user("staff", 1)));
        assert!(is_staff(&user("founder", 1 << 5)));
        assert!(!is_staff(&user("member", 1 << 1)));
        assert!(is_developer(&user("developer", 1 << 31)));
        assert!(is_developer(&user("founder", 1 << 5)));
        assert!(!is_developer(&user("staff", 1)));
    }

    #[test]
    fn changelogs_send_non_developers_home() {
        let staff = user("staff", 1);
        let developer = user("developer", 1 | (1 << 31));
        assert_eq!(
            resolve_staff_page(&user("member", 0), StaffPage::Home),
            None
        );
        assert_eq!(
            resolve_staff_page(&staff, StaffPage::Changelogs),
            Some(StaffPage::Home)
        );
        assert_eq!(
            resolve_staff_page(&developer, StaffPage::Changelogs),
            Some(StaffPage::Changelogs)
        );
    }

    #[test]
    fn flag_options_start_with_unverified_then_follow_the_bitfield_order() {
        let options = search_flag_options();
        assert_eq!(options.first(), Some(&"Unverified"));
        assert_eq!(options.get(1), Some(&"Staff"));
        assert_eq!(options.last(), Some(&"AgeConfirmed18Plus"));
        assert_eq!(options.len(), USER_FLAGS.len() + 1);
    }

    #[test]
    fn snowflakes_need_five_digits() {
        assert!(is_snowflake_query("12345"));
        assert!(!is_snowflake_query("1234"));
        assert!(!is_snowflake_query("12345a"));
        assert!(!is_snowflake_query(""));
    }

    #[test]
    fn search_key_trims_and_drops_any_flag() {
        let key = UserSearchKey::new("  bob ", ANY_FLAG);
        assert_eq!(key.query, "bob");
        assert_eq!(key.flag, None);
        assert!(key.enabled());
        assert!(!UserSearchKey::new("", ANY_FLAG).enabled());
        assert!(UserSearchKey::new("", "Staff").enabled());
    }

    #[test]
    fn next_page_uses_the_last_username_of_a_full_page() {
        let full: Vec<User> = (0..USER_SEARCH_PAGE_LIMIT)
            .map(|index| user(&format!("user{index}"), 0))
            .collect();
        assert_eq!(next_page_after(&full), Some("user24".to_owned()));
        assert_eq!(next_page_after(&full[..3]), None);
    }

    #[test]
    fn display_name_trims_the_global_name() {
        let mut named = user("bob", 0);
        named.global_name = Some("  ".to_owned());
        assert_eq!(user_display_name(&named), "bob");
        named.global_name = Some(" Bobby ".to_owned());
        assert_eq!(user_display_name(&named), "Bobby");
    }
}
