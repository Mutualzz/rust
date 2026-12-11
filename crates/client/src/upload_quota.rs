use std::time::Duration;

use chrono::{DateTime, Local};
use mutualzz_i18n::t_args;
use serde::Deserialize;

use crate::posts::format_bytes;
use crate::query::QueryKey;

pub const UPLOAD_QUOTA_QUERY: &str = "uploadQuota";
pub const UPLOAD_QUOTA_STALE_TIME: Duration = Duration::from_secs(30);
pub const UPLOAD_LIMIT_CODE: &str = "UPLOAD_LIMIT";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadQuota {
    pub used: u64,
    pub limit: u64,
    pub remaining: u64,
    pub resets_at: String,
    pub exempt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadQuotaLine {
    pub text: String,
    pub over: bool,
}

impl UploadQuota {
    pub fn is_over(&self, selected_bytes: u64) -> bool {
        !self.exempt && selected_bytes > self.remaining
    }

    pub fn over_text(&self) -> String {
        t_args(
            "chat:composer.uploadQuotaOver",
            &[
                ("remaining", &format_bytes(self.remaining)),
                ("time", &format_reset_time(&self.resets_at)),
            ],
        )
    }

    pub fn composer_line(&self, selected_bytes: u64) -> Option<UploadQuotaLine> {
        if self.exempt {
            return None;
        }
        if self.is_over(selected_bytes) {
            return Some(UploadQuotaLine {
                text: self.over_text(),
                over: true,
            });
        }
        Some(UploadQuotaLine {
            text: t_args(
                "chat:composer.uploadQuotaLeft",
                &[
                    ("remaining", &format_bytes(self.remaining)),
                    ("limit", &format_bytes(self.limit)),
                ],
            ),
            over: false,
        })
    }

    pub fn staff_usage(&self) -> String {
        if self.exempt {
            return t_args(
                "staff:user.info.uploadedTodayExempt",
                &[("used", &format_bytes(self.used))],
            );
        }
        t_args(
            "staff:user.info.uploadedTodayValue",
            &[
                ("used", &format_bytes(self.used)),
                ("limit", &format_bytes(self.limit)),
            ],
        )
    }
}

pub fn upload_quota_key(channel_id: Option<&str>) -> QueryKey {
    QueryKey::new([UPLOAD_QUOTA_QUERY, channel_id.unwrap_or("null")])
}

pub fn format_reset_time(resets_at: &str) -> String {
    DateTime::parse_from_rfc3339(resets_at)
        .map(|time| crate::date_format::format_date("h:mm A", &time.with_timezone(&Local)))
        .unwrap_or_else(|_| resets_at.to_owned())
}

pub fn upload_limit_message(code: Option<&str>, resets_at: Option<&str>) -> Option<String> {
    if code != Some(UPLOAD_LIMIT_CODE) {
        return None;
    }
    let resets_at = resets_at?;
    Some(t_args(
        "chat:composer.uploadLimitReached",
        &[("time", &format_reset_time(resets_at))],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quota(remaining: u64, exempt: bool) -> UploadQuota {
        UploadQuota {
            used: 5_000 - remaining,
            limit: 5_000,
            remaining,
            resets_at: "2026-12-11T00:00:00.000Z".to_owned(),
            exempt,
        }
    }

    #[test]
    fn files_over_what_is_left_are_over_the_quota() {
        assert!(quota(1_000, false).is_over(1_001));
        assert!(!quota(1_000, false).is_over(1_000));
        assert!(!quota(0, true).is_over(1_000_000));
    }

    #[test]
    fn exempt_users_see_no_composer_line() {
        assert_eq!(quota(0, true).composer_line(10), None);
        assert!(
            quota(100, false)
                .composer_line(10)
                .is_some_and(|line| !line.over)
        );
        assert!(
            quota(100, false)
                .composer_line(200)
                .is_some_and(|line| line.over)
        );
    }

    #[test]
    fn only_the_upload_limit_code_gets_the_limit_message() {
        let resets_at = Some("2026-12-11T00:00:00.000Z");
        assert!(upload_limit_message(Some(UPLOAD_LIMIT_CODE), resets_at).is_some());
        assert_eq!(upload_limit_message(Some("OTHER"), resets_at), None);
        assert_eq!(upload_limit_message(None, resets_at), None);
        assert_eq!(upload_limit_message(Some(UPLOAD_LIMIT_CODE), None), None);
    }

    #[test]
    fn quota_keys_match_electron() {
        assert_eq!(
            upload_quota_key(Some("12")),
            QueryKey::new(["uploadQuota", "12"])
        );
        assert_eq!(
            upload_quota_key(None),
            QueryKey::new(["uploadQuota", "null"])
        );
    }

    #[test]
    fn quota_reads_the_server_response() {
        let quota: UploadQuota = serde_json::from_str(
            r#"{"used":1,"limit":2,"remaining":1,"resetsAt":"2026-12-11T00:00:00.000Z","exempt":false}"#,
        )
        .unwrap();
        assert_eq!(quota.remaining, 1);
    }
}
