use anyhow::Result;
use mutualzz_protocol::User;
use reqwest::Response;
use serde::de::DeserializeOwned;

use super::{Changelog, RestClient, ensure_success, read_json, rest_failure};
use crate::staff::{
    Appeal, CHANGELOG_PAGE_LIMIT, CHILD_SAFETY_PAGE_LIMIT, ChangelogDraft, ChildSafetyIncident,
    ChildSafetyIncidentDetail, DeleteMode, DeleteOutcome, LINK_SIGNAL_PAGE_LIMIT, LinkSignal,
    Report, ReportDetail, ReportFilters, ReportMediaRemoval, SAFETY_REVIEW_PAGE_LIMIT,
    STAFF_PAGE_LIMIT, SafetyReviewDecision, SafetyReviewItem, StaffAction, StaffNote, StaffSession,
    StaffSpaceNsfw, StaffTicketFilter, StaffTicketUpdate, StaffUser, SupportTicket,
    SupportTicketDetail, TakedownOutcome, USER_SEARCH_PAGE_LIMIT, UserSearchKey, WarnOutcome,
};
use crate::support::SUPPORT_PAGE_LIMIT;

async fn read_json_with_fields<T: DeserializeOwned>(response: Response) -> Result<T> {
    if !response.status().is_success() {
        return Err(rest_failure(response).await);
    }
    read_json(response).await
}

fn with_reason(mut body: serde_json::Value, reason: Option<&str>) -> serde_json::Value {
    if let (Some(reason), Some(object)) = (reason, body.as_object_mut()) {
        object.insert("reason".to_owned(), reason.into());
    }
    body
}

impl RestClient {
    fn staff_user_url(&self, user_id: &str, path: &str) -> String {
        format!("{}/staff/users/{user_id}{path}", self.base_url)
    }

    fn staff_page_url(
        &self,
        user_id: &str,
        path: &str,
        before: Option<&str>,
    ) -> Result<reqwest::Url> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", STAFF_PAGE_LIMIT.to_string()));
        Ok(reqwest::Url::parse_with_params(
            &self.staff_user_url(user_id, path),
            params,
        )?)
    }

    pub async fn staff_users(&self, key: &UserSearchKey, after: Option<&str>) -> Result<Vec<User>> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if !key.query.is_empty() {
            params.push(("query", key.query.clone()));
        }
        if let Some(flag) = &key.flag {
            params.push(("flag", flag.clone()));
        }
        if let Some(after) = after {
            params.push(("after", after.to_owned()));
        }
        params.push(("limit", USER_SEARCH_PAGE_LIMIT.to_string()));
        let url =
            reqwest::Url::parse_with_params(&format!("{}/staff/users", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_user(&self, user_id: &str) -> Result<StaffUser> {
        let response = self
            .http
            .get(self.staff_user_url(user_id, ""))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_update_profile(
        &self,
        user_id: &str,
        patch: serde_json::Value,
    ) -> Result<StaffUser> {
        let response = self
            .http
            .patch(self.staff_user_url(user_id, "/profile"))
            .json(&patch)
            .send()
            .await?;
        read_json_with_fields(response).await
    }

    pub async fn staff_send_verify_reminder(&self, user_id: &str) -> Result<()> {
        let response = self
            .http
            .post(self.staff_user_url(user_id, "/verify-reminder"))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_set_flag(
        &self,
        user_id: &str,
        flag: &str,
        enabled: bool,
    ) -> Result<StaffUser> {
        let response = self
            .http
            .patch(self.staff_user_url(user_id, &format!("/flags/{flag}")))
            .json(&serde_json::json!({ "enabled": enabled }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_set_disabled(
        &self,
        user_id: &str,
        disabled: bool,
        reason: Option<&str>,
    ) -> Result<StaffUser> {
        let response = self
            .http
            .patch(self.staff_user_url(user_id, "/disabled"))
            .json(&with_reason(
                serde_json::json!({ "disabled": disabled }),
                reason,
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_force_logout(&self, user_id: &str, reason: Option<&str>) -> Result<()> {
        let response = self
            .http
            .post(self.staff_user_url(user_id, "/force-logout"))
            .json(&with_reason(serde_json::json!({}), reason))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_warn(&self, user_id: &str, reason: &str) -> Result<WarnOutcome> {
        let response = self
            .http
            .post(self.staff_user_url(user_id, "/warn"))
            .json(&serde_json::json!({ "reason": reason }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_restrict(
        &self,
        user_id: &str,
        hours: u32,
        reason: &str,
    ) -> Result<StaffUser> {
        let response = self
            .http
            .patch(self.staff_user_url(user_id, "/restrict"))
            .json(&serde_json::json!({ "hours": hours, "reason": reason }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_lift_restriction(&self, user_id: &str) -> Result<StaffUser> {
        let response = self
            .http
            .delete(self.staff_user_url(user_id, "/restrict"))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_delete_user(
        &self,
        user_id: &str,
        mode: DeleteMode,
        reason: &str,
        confirm_username: &str,
    ) -> Result<DeleteOutcome> {
        let response = self
            .http
            .post(self.staff_user_url(user_id, "/delete"))
            .json(&serde_json::json!({
                "mode": mode.as_str(),
                "reason": reason,
                "confirmUsername": confirm_username,
            }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_set_password(
        &self,
        user_id: &str,
        password: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        let response = self
            .http
            .post(self.staff_user_url(user_id, "/password"))
            .json(&with_reason(
                serde_json::json!({ "password": password }),
                reason,
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_sessions(&self, user_id: &str) -> Result<Vec<StaffSession>> {
        let response = self
            .http
            .get(self.staff_user_url(user_id, "/sessions"))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_revoke_session(&self, user_id: &str, session_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(self.staff_user_url(user_id, &format!("/sessions/{session_id}")))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_notes(&self, user_id: &str, before: Option<&str>) -> Result<Vec<StaffNote>> {
        let url = self.staff_page_url(user_id, "/notes", before)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_add_note(&self, user_id: &str, content: &str) -> Result<StaffNote> {
        let response = self
            .http
            .post(self.staff_user_url(user_id, "/notes"))
            .json(&serde_json::json!({ "content": content }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_appeals(
        &self,
        status: Option<&str>,
        before: Option<&str>,
    ) -> Result<Vec<Appeal>> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(status) = status {
            params.push(("status", status.to_owned()));
        }
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", STAFF_PAGE_LIMIT.to_string()));
        let url =
            reqwest::Url::parse_with_params(&format!("{}/staff/appeals", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_decide_appeal(
        &self,
        appeal_id: &str,
        status: &str,
        staff_response: Option<&str>,
    ) -> Result<()> {
        let mut body = serde_json::json!({ "status": status });
        if let (Some(staff_response), Some(object)) = (staff_response, body.as_object_mut()) {
            object.insert("staffResponse".to_owned(), staff_response.into());
        }
        let response = self
            .http
            .patch(format!("{}/staff/appeals/{appeal_id}", self.base_url))
            .json(&body)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_support_tickets(
        &self,
        filter: &StaffTicketFilter,
        before: Option<&str>,
    ) -> Result<Vec<SupportTicket>> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(status) = &filter.status {
            params.push(("status", status.clone()));
        }
        if let Some(category) = &filter.category {
            params.push(("category", category.clone()));
        }
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", SUPPORT_PAGE_LIMIT.to_string()));
        let url =
            reqwest::Url::parse_with_params(&format!("{}/staff/support", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_support_ticket(&self, ticket_id: &str) -> Result<SupportTicketDetail> {
        let response = self
            .http
            .get(format!("{}/staff/support/{ticket_id}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_support_reply(
        &self,
        ticket_id: &str,
        message: &str,
    ) -> Result<SupportTicketDetail> {
        let response = self
            .http
            .post(format!(
                "{}/staff/support/{ticket_id}/messages",
                self.base_url
            ))
            .json(&serde_json::json!({ "message": message }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_support_update(
        &self,
        ticket_id: &str,
        update: &StaffTicketUpdate,
    ) -> Result<SupportTicketDetail> {
        let response = self
            .http
            .patch(format!("{}/staff/support/{ticket_id}", self.base_url))
            .json(update)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_changelogs(&self, before: Option<&str>) -> Result<Vec<Changelog>> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", CHANGELOG_PAGE_LIMIT.to_string()));
        let url = reqwest::Url::parse_with_params(
            &format!("{}/staff/changelogs", self.base_url),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_publish_changelog(&self, draft: &ChangelogDraft) -> Result<Changelog> {
        let mut form = reqwest::multipart::Form::new();
        for (name, value) in draft.publish_fields() {
            form = form.text(name, value);
        }
        if let Some(path) = &draft.image_path {
            let image = crate::theme_creator::background_file(path)?;
            form = form.part(
                "image",
                reqwest::multipart::Part::bytes(image.bytes)
                    .file_name(image.filename)
                    .mime_str(&image.content_type)?,
            );
        }
        let response = self
            .http
            .post(format!("{}/staff/changelogs", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_delete_changelog(&self, changelog_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/staff/changelogs/{changelog_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_actions(
        &self,
        user_id: &str,
        before: Option<&str>,
    ) -> Result<Vec<StaffAction>> {
        let url = self.staff_page_url(user_id, "/actions", before)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_reports(
        &self,
        filters: &ReportFilters,
        before: Option<&str>,
    ) -> Result<Vec<Report>> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(status) = &filters.status {
            params.push(("status", status.clone()));
        }
        if let Some(target_type) = &filters.target_type {
            params.push(("targetType", target_type.clone()));
        }
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", STAFF_PAGE_LIMIT.to_string()));
        let url =
            reqwest::Url::parse_with_params(&format!("{}/staff/reports", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_child_safety_incidents(
        &self,
        status: Option<&str>,
        before: Option<&str>,
    ) -> Result<Vec<ChildSafetyIncident>> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(status) = status {
            params.push(("status", status.to_owned()));
        }
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", CHILD_SAFETY_PAGE_LIMIT.to_string()));
        let url = reqwest::Url::parse_with_params(
            &format!("{}/staff/child-safety", self.base_url),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_safety_review(
        &self,
        status: &str,
        before: Option<&str>,
    ) -> Result<Vec<SafetyReviewItem>> {
        let mut params: Vec<(&str, String)> = vec![("status", status.to_owned())];
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", SAFETY_REVIEW_PAGE_LIMIT.to_string()));
        let url = reqwest::Url::parse_with_params(
            &format!("{}/staff/safety-review", self.base_url),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_safety_review_media(&self, scan_id: &str) -> Result<Vec<u8>> {
        let response = self
            .http
            .get(format!(
                "{}/staff/safety-review/{scan_id}/media",
                self.base_url
            ))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        Ok(response.bytes().await?.to_vec())
    }

    pub async fn staff_safety_review_decide(
        &self,
        scan_id: &str,
        decision: SafetyReviewDecision,
    ) -> Result<SafetyReviewItem> {
        let response = self
            .http
            .post(format!(
                "{}/staff/safety-review/{scan_id}/{}",
                self.base_url,
                decision.path()
            ))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        read_json_with_fields(response).await
    }

    pub async fn staff_child_safety_incident(
        &self,
        incident_id: &str,
    ) -> Result<ChildSafetyIncidentDetail> {
        let response = self
            .http
            .get(format!(
                "{}/staff/child-safety/{incident_id}",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_child_safety_legal_hold(
        &self,
        incident_id: &str,
        legal_hold: bool,
        reason: &str,
    ) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/staff/child-safety/{incident_id}/legal-hold",
                self.base_url
            ))
            .json(&serde_json::json!({ "legalHold": legal_hold, "reason": reason }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_link_signals(
        &self,
        subject_type: &str,
        offset: usize,
    ) -> Result<Vec<LinkSignal>> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/staff/child-safety/link-signals", self.base_url),
            [
                ("type", subject_type.to_owned()),
                ("offset", offset.to_string()),
                ("limit", LINK_SIGNAL_PAGE_LIMIT.to_string()),
            ],
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn staff_link_signal(
        &self,
        subject_type: &str,
        subject_id: &str,
    ) -> Result<Option<LinkSignal>> {
        let response = self
            .http
            .get(format!(
                "{}/staff/child-safety/link-signals/{subject_type}/{subject_id}",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_link_signal_review(
        &self,
        subject_type: &str,
        subject_id: &str,
    ) -> Result<LinkSignal> {
        let response = self
            .http
            .put(format!(
                "{}/staff/child-safety/link-signals/{subject_type}/{subject_id}/review",
                self.base_url
            ))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_child_safety_retry(&self, incident_id: &str) -> Result<()> {
        let response = self
            .http
            .post(format!(
                "{}/staff/child-safety/{incident_id}/retry",
                self.base_url
            ))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_report(&self, report_id: &str) -> Result<ReportDetail> {
        let response = self
            .http
            .get(format!("{}/staff/reports/{report_id}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_update_report_status(&self, report_id: &str, status: &str) -> Result<()> {
        let response = self
            .http
            .patch(format!("{}/staff/reports/{report_id}", self.base_url))
            .json(&serde_json::json!({ "status": status }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_report_takedown(&self, report_id: &str) -> Result<TakedownOutcome> {
        let response = self
            .http
            .post(format!(
                "{}/staff/reports/{report_id}/takedown",
                self.base_url
            ))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn staff_report_lockdown(&self, report_id: &str) -> Result<()> {
        let response = self
            .http
            .post(format!(
                "{}/staff/reports/{report_id}/lockdown",
                self.base_url
            ))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_report_set_nsfw(
        &self,
        report_id: &str,
        nsfw: bool,
        locked: bool,
    ) -> Result<()> {
        let response = self
            .http
            .post(format!("{}/staff/reports/{report_id}/nsfw", self.base_url))
            .json(&serde_json::json!({ "nsfw": nsfw, "locked": locked }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_report_remove_media(
        &self,
        report_id: &str,
        removal: &ReportMediaRemoval,
    ) -> Result<()> {
        let response = self
            .http
            .post(format!(
                "{}/staff/reports/{report_id}/remove-media",
                self.base_url
            ))
            .json(&removal.body())
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_set_space_nsfw(
        &self,
        space_id: &str,
        nsfw: bool,
        locked: bool,
    ) -> Result<StaffSpaceNsfw> {
        let response = self
            .http
            .put(format!("{}/staff/spaces/{space_id}/nsfw", self.base_url))
            .json(&serde_json::json!({ "nsfw": nsfw, "locked": locked }))
            .send()
            .await?;
        read_json(response).await
    }

    pub fn staff_space_icon_url(&self, space_id: &str, icon: Option<&str>) -> Option<String> {
        let icon = icon?;
        let animated_query = if icon.starts_with("a_") {
            "&animated=true"
        } else {
            ""
        };
        Some(format!(
            "{}/spaces/{space_id}/icons/{icon}.webp?format=webp&size=128{animated_query}",
            self.cdn_url
        ))
    }
}

impl RestClient {
    pub async fn staff_start_maintenance(
        &self,
        request: &crate::status::MaintenanceRequest,
    ) -> Result<()> {
        let response = self
            .http
            .post(format!("{}/staff/status/maintenance", self.base_url))
            .json(request)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_end_maintenance(&self) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/staff/status/maintenance", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_post_incident(
        &self,
        request: &crate::status::IncidentRequest,
    ) -> Result<()> {
        let response = self
            .http
            .post(format!("{}/staff/status/incidents", self.base_url))
            .json(request)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_post_incident_update(
        &self,
        incident_id: i64,
        request: &crate::status::IncidentUpdateRequest,
    ) -> Result<()> {
        let response = self
            .http
            .post(format!(
                "{}/staff/status/incidents/{incident_id}/updates",
                self.base_url
            ))
            .json(request)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn staff_delete_incident(&self, incident_id: i64) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/staff/status/incidents/{incident_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }
}
