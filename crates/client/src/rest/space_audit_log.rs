use anyhow::Result;

use super::{RestClient, read_json};
use crate::space_audit_log::{SpaceAuditLogFilters, SpaceAuditLogPage};

pub const AUDIT_LOG_REASON_HEADER: &str = "X-Audit-Log-Reason";

pub fn encode_audit_reason(reason: &str) -> String {
    url::form_urlencoded::byte_serialize(reason.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

impl RestClient {
    pub async fn space_audit_log(
        &self,
        space_id: &str,
        filters: &SpaceAuditLogFilters,
        before: Option<&str>,
    ) -> Result<SpaceAuditLogPage> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/spaces/{space_id}/audit-log", self.base_url),
            filters.params(before),
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_encode_like_encode_uri_component() {
        assert_eq!(encode_audit_reason("Spam + raids"), "Spam%20%2B%20raids");
        assert_eq!(encode_audit_reason("Zu laut"), "Zu%20laut");
    }
}
