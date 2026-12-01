use anyhow::Result;

use super::{RestClient, read_json};
use crate::staff::StaffPerson;
use crate::support::{SUPPORT_PAGE_LIMIT, SUPPORT_PLATFORM, SupportTicket, SupportTicketDetail};

pub struct NewSupportTicket<'ticket> {
    pub category: &'ticket str,
    pub subject: &'ticket str,
    pub message: &'ticket str,
}

impl RestClient {
    pub fn support_avatar_url(&self, person: &StaffPerson) -> Option<String> {
        let avatar = person.avatar.as_deref()?;
        Some(format!(
            "{}/avatars/{}/{avatar}.webp?format=webp&size=128",
            self.cdn_url, person.id
        ))
    }

    pub async fn support_tickets(&self, before: Option<&str>) -> Result<Vec<SupportTicket>> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", SUPPORT_PAGE_LIMIT.to_string()));
        let url = reqwest::Url::parse_with_params(&format!("{}/support", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn support_ticket(&self, ticket_id: &str) -> Result<SupportTicketDetail> {
        let response = self
            .http
            .get(format!("{}/support/{ticket_id}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_support_ticket(
        &self,
        ticket: NewSupportTicket<'_>,
    ) -> Result<SupportTicketDetail> {
        let response = self
            .http
            .post(format!("{}/support", self.base_url))
            .json(&serde_json::json!({
                "category": ticket.category,
                "subject": ticket.subject,
                "message": ticket.message,
                "platform": SUPPORT_PLATFORM,
                "appVersion": env!("CARGO_PKG_VERSION"),
            }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn reply_support_ticket(
        &self,
        ticket_id: &str,
        message: &str,
    ) -> Result<SupportTicketDetail> {
        let response = self
            .http
            .post(format!("{}/support/{ticket_id}/messages", self.base_url))
            .json(&serde_json::json!({ "message": message }))
            .send()
            .await?;
        read_json(response).await
    }
}
