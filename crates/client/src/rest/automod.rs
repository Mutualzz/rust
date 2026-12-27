use anyhow::Result;

use super::{RestClient, ensure_success, read_json};
use crate::automod::{AutoModRule, AutoModRuleBody};

impl RestClient {
    pub async fn automod_rules(&self, space_id: &str) -> Result<Vec<AutoModRule>> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/automod/rules", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_automod_rule(
        &self,
        space_id: &str,
        trigger_type: u8,
        body: &AutoModRuleBody,
    ) -> Result<AutoModRule> {
        let mut payload = serde_json::to_value(body)?;
        payload["triggerType"] = serde_json::json!(trigger_type);
        payload["enabled"] = serde_json::json!(true);
        let response = self
            .http
            .post(format!("{}/spaces/{space_id}/automod/rules", self.base_url))
            .json(&payload)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_automod_rule(
        &self,
        space_id: &str,
        rule_id: &str,
        body: &AutoModRuleBody,
    ) -> Result<AutoModRule> {
        let response = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/automod/rules/{rule_id}",
                self.base_url
            ))
            .json(body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn set_automod_rule_enabled(
        &self,
        space_id: &str,
        rule_id: &str,
        enabled: bool,
    ) -> Result<AutoModRule> {
        let response = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/automod/rules/{rule_id}",
                self.base_url
            ))
            .json(&serde_json::json!({ "enabled": enabled }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_automod_rule(&self, space_id: &str, rule_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/automod/rules/{rule_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }
}
