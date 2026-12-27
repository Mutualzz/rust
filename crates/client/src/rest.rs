use crate::auth::OauthStart;
use anyhow::{Result, bail};
use mutualzz_protocol::{Channel, Expression, Message, ReactionEmoji, Relationship, Space, User};
use std::path::PathBuf;

use crate::applications::{Application, description_patch};
use crate::messages::HISTORY_PAGE_SIZE;
use crate::settings::connections::{
    ConnectionProvider, ConnectionsHealth, ProviderConnection, UserConnections,
};
use reqwest::Response;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

mod automod;
mod bridges;
mod changelogs;
pub mod cosmetics;
mod discovery;
mod expressions;
mod fonts;
mod role_members;
mod soundboard;
pub mod space_audit_log;
mod space_events;
mod space_guide;
pub mod space_insights;
mod space_onboarding;
pub mod space_rules;
mod staff;
mod support;
pub mod theme_library;

pub use support::NewSupportTicket;

pub(crate) const USER_AGENT: &str = concat!("Mutualzz-Desktop/", env!("CARGO_PKG_VERSION"));

#[derive(Clone)]
pub struct RestClient {
    http: reqwest::Client,
    base_url: String,
    cdn_url: String,
}

const READ_STATE_TYPE_MESSAGES: u8 = 0;
const CHANNEL_TYPE_CATEGORY: u8 = 2;

pub struct CreateChannelRequest {
    pub space_id: String,
    pub name: String,
    pub channel_type: u8,
    pub parent_id: Option<String>,
    pub icon: Option<ChannelIconUpdate>,
    pub is_private: bool,
}

pub struct ChannelIconUpload {
    pub file: AvatarFile,
    pub crop: Option<crate::avatar::CroppedAreaPixels>,
    pub rounded: bool,
}

impl ChannelIconUpload {
    fn append_to(self, form: reqwest::multipart::Form) -> Result<reqwest::multipart::Form> {
        let part = reqwest::multipart::Part::bytes(self.file.bytes)
            .file_name(self.file.filename)
            .mime_str(&self.file.content_type)?;
        let mut form = form.part("icon", part);
        if let Some(crop) = self.crop {
            form = form.text("crop", serde_json::to_string(&crop)?);
        }
        if self.rounded {
            form = form.text("rounded", "true");
        }
        Ok(form)
    }
}

pub enum ChannelIconUpdate {
    Upload(ChannelIconUpload),
    UnicodeEmoji(String),
    CustomEmoji(String),
    Remove,
}

const UPLOAD_CHUNK_SIZE: usize = 64 * 1024;

#[derive(Debug, Default)]
pub struct UploadProgress {
    sent: std::sync::atomic::AtomicU64,
    total: std::sync::atomic::AtomicU64,
}

impl UploadProgress {
    pub fn percent(&self) -> u8 {
        use std::sync::atomic::Ordering::Relaxed;
        let total = self.total.load(Relaxed);
        if total == 0 {
            return 0;
        }
        let sent = self.sent.load(Relaxed).min(total);
        ((sent as f64 / total as f64) * 100.0).round() as u8
    }
}

fn counted_part(
    bytes: Vec<u8>,
    progress: Option<std::sync::Arc<UploadProgress>>,
) -> reqwest::multipart::Part {
    use std::sync::atomic::Ordering::Relaxed;
    let Some(progress) = progress else {
        return reqwest::multipart::Part::bytes(bytes);
    };
    let length = bytes.len() as u64;
    progress.total.fetch_add(length, Relaxed);
    let chunks: Vec<Vec<u8>> = bytes
        .chunks(UPLOAD_CHUNK_SIZE)
        .map(<[u8]>::to_vec)
        .collect();
    let stream = futures_util::stream::iter(chunks.into_iter().map(move |chunk| {
        progress.sent.fetch_add(chunk.len() as u64, Relaxed);
        Ok::<_, std::io::Error>(chunk)
    }));
    reqwest::multipart::Part::stream_with_length(reqwest::Body::wrap_stream(stream), length)
}

pub struct ScheduledMessageRequest {
    pub content: String,
    pub scheduled_for: String,
    pub expression_ids: Vec<String>,
    pub replied_to_id: Option<String>,
    pub mention_reply: bool,
    pub files: Vec<(PathBuf, bool)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SendMessageRequest<'a> {
    content: &'a str,
    nonce: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    replied_to_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mention_reply: Option<bool>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    expression_ids: &'a [String],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendRequestError {
    UnknownUsername,
    Other(String),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changelog {
    pub id: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub desktop_version: Option<String>,
    #[serde(default)]
    pub desktop_rust_version: Option<String>,
    #[serde(default)]
    pub mobile_version: Option<String>,
    pub published_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    #[serde(default)]
    pub space_id: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub max_uses: Option<u32>,
    #[serde(default)]
    pub edit_session_id: Option<String>,
    #[serde(default)]
    pub uses: Option<u32>,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub inviter_id: Option<String>,
    #[serde(default)]
    pub inviter: Option<mutualzz_protocol::User>,
}

#[derive(Serialize)]
struct FriendRequestBody<'a> {
    identifier: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenDirectMessageRequest<'a> {
    recipient_id: &'a str,
}

#[derive(Serialize)]
struct UpdateMessageRequest<'a> {
    content: &'a str,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum ReactionRequest<'a> {
    #[serde(rename = "unicode")]
    Unicode { value: &'a str },
    #[serde(rename = "expression")]
    Expression { id: &'a str },
}

#[derive(Serialize)]
struct ReactionBody<'a> {
    emoji: ReactionRequest<'a>,
}

impl ReactionBody<'_> {
    fn from_emoji(emoji: &ReactionEmoji) -> ReactionBody<'_> {
        let emoji = match emoji {
            ReactionEmoji::Unicode { value } => ReactionRequest::Unicode { value },
            ReactionEmoji::Expression { expression } => {
                ReactionRequest::Expression { id: &expression.id }
            }
        };
        ReactionBody { emoji }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultAvatarVersion {
    Dark,
    Light,
}

impl DefaultAvatarVersion {
    fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

impl RestClient {
    pub fn new(base_url: String, cdn_url: String, token: &str) -> Result<Self> {
        let mut authorization = HeaderValue::from_str(&format!("Bearer {token}"))?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, authorization);

        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .default_headers(headers)
            .build()?;

        Ok(Self {
            http,
            base_url,
            cdn_url,
        })
    }

    pub fn channel_icon_url(&self, channel: &Channel) -> Option<String> {
        let icon = channel.icon.as_deref()?;
        let animated_query = if icon.starts_with("a_") {
            "&animated=true"
        } else {
            ""
        };
        Some(format!(
            "{}/channels/{}/icons/{icon}.webp?format=webp&size=128{animated_query}",
            self.cdn_url, channel.id
        ))
    }

    pub fn role_icon_url(&self, role_id: &str, icon: &str) -> String {
        let animated_query = if icon.starts_with("a_") {
            "&animated=true"
        } else {
            ""
        };
        format!(
            "{}/roles/{role_id}/icons/{icon}.webp?format=webp&size=64{animated_query}",
            self.cdn_url
        )
    }

    pub fn role_icon_source(&self, role: &mutualzz_protocol::Role) -> Option<String> {
        if let Some(icon) = role.icon.as_deref() {
            return Some(self.role_icon_url(&role.id, icon));
        }
        crate::roles::role_unicode_icon_url(role)
    }

    pub fn space_icon_url(&self, space: &Space) -> Option<String> {
        self.space_icon_url_for(&space.id, space.icon.as_deref())
    }

    pub fn invite_space_icon_url(&self, space: &mutualzz_protocol::InviteSpace) -> Option<String> {
        self.space_icon_url_for(&space.id, space.icon.as_deref())
    }

    pub fn space_icon_url_for(&self, space_id: &str, icon: Option<&str>) -> Option<String> {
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

    pub fn space_banner_url_for(&self, space_id: &str, banner: Option<&str>) -> Option<String> {
        self.space_banner_url_sized(space_id, banner, 1024)
    }

    pub fn space_banner_url_sized(
        &self,
        space_id: &str,
        banner: Option<&str>,
        size: u32,
    ) -> Option<String> {
        self.space_wide_image_url("banners", space_id, banner?, Some(size))
    }

    pub fn space_invite_background_url_for(
        &self,
        space_id: &str,
        background: Option<&str>,
    ) -> Option<String> {
        self.space_wide_image_url("invite-backgrounds", space_id, background?, None)
    }

    fn space_wide_image_url(
        &self,
        folder: &str,
        space_id: &str,
        hash: &str,
        size: Option<u32>,
    ) -> Option<String> {
        let size_query = size.map(|size| format!("&size={size}")).unwrap_or_default();
        let animated_query = if hash.starts_with("a_") {
            "&animated=true"
        } else {
            ""
        };
        Some(format!(
            "{}/spaces/{space_id}/{folder}/{hash}.webp?format=webp{size_query}{animated_query}",
            self.cdn_url
        ))
    }

    pub fn theme_background_url(&self, theme_id: &str, hash: &str) -> String {
        if hash.starts_with("a_") {
            format!(
                "{}/themes/{theme_id}/background/{hash}.gif?format=gif&size=1024&animated=true",
                self.cdn_url
            )
        } else {
            format!(
                "{}/themes/{theme_id}/background/{hash}.webp?format=webp&size=1024",
                self.cdn_url
            )
        }
    }

    pub fn typing_emoji_url(
        &self,
        expression_id: &str,
        animated: bool,
        asset_hash: &str,
    ) -> String {
        let animated_query = if animated { "&animated=true" } else { "" };
        format!(
            "{}/expressions/{expression_id}/{asset_hash}.webp?format=webp&size=64{animated_query}",
            self.cdn_url
        )
    }

    pub fn sound_url(&self, sound_id: &str, asset_hash: &str) -> String {
        format!("{}/expressions/{sound_id}/{asset_hash}.mp3", self.cdn_url)
    }

    pub fn expression_url(&self, expression: &Expression) -> String {
        let animated_query = if expression.animated {
            "&animated=true"
        } else {
            ""
        };
        format!(
            "{}/expressions/{}/{}.webp?format=webp&size=128{animated_query}",
            self.cdn_url, expression.id, expression.asset_hash
        )
    }

    pub fn default_avatar_url(
        &self,
        avatar_type: u8,
        version: DefaultAvatarVersion,
        size: u32,
    ) -> String {
        format!(
            "{}/defaultAvatars/{avatar_type}.png?format=webp&size={size}&version={}",
            self.cdn_url,
            version.as_str()
        )
    }

    pub fn previous_avatar_url(&self, user_id: &str, hash: &str) -> String {
        let format = if hash.starts_with("a_") { "gif" } else { "png" };
        format!(
            "{}/avatars/{user_id}/{hash}.{format}?format={format}&size=128",
            self.cdn_url
        )
    }

    pub fn user_avatar_url(
        &self,
        user: &User,
        version: DefaultAvatarVersion,
        size: u32,
        animated: bool,
    ) -> String {
        let Some(avatar) = user.avatar.as_deref() else {
            let avatar_type = user
                .default_avatar
                .as_ref()
                .map_or(0, |default_avatar| default_avatar.avatar_type);
            return format!(
                "{}/defaultAvatars/{avatar_type}.png?format=webp&size={size}&version={}",
                self.cdn_url,
                version.as_str()
            );
        };
        let animated_query = if animated && avatar.starts_with("a_") {
            "&animated=true"
        } else {
            ""
        };
        format!(
            "{}/avatars/{}/{avatar}.webp?format=webp&size={size}{animated_query}",
            self.cdn_url, user.id
        )
    }

    pub async fn channel_messages(
        &self,
        channel_id: &str,
        before_message_id: Option<&str>,
    ) -> Result<Vec<Message>> {
        let mut url = format!(
            "{}/channels/{channel_id}/messages?limit={HISTORY_PAGE_SIZE}&includeBlocked=true",
            self.base_url
        );
        if let Some(before_message_id) = before_message_id {
            url.push_str(&format!("&before={before_message_id}"));
        }
        let response = self.http.get(url).send().await?;
        let mut messages: Vec<Message> = read_json(response).await?;
        messages.reverse();
        Ok(messages)
    }

    pub async fn send_message_reply(
        &self,
        channel_id: &str,
        content: &str,
        nonce: &str,
        replied_to_id: Option<&str>,
        mention_reply: bool,
        expression_ids: &[String],
    ) -> Result<Message> {
        let response = self
            .http
            .post(format!("{}/channels/{channel_id}/messages", self.base_url))
            .json(&SendMessageRequest {
                content,
                nonce,
                replied_to_id,
                mention_reply: replied_to_id.map(|_| mention_reply),
                expression_ids,
            })
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn send_friend_request(&self, identifier: &str) -> Result<(), FriendRequestError> {
        let response = self
            .http
            .post(format!("{}/@me/relationships", self.base_url))
            .json(&FriendRequestBody { identifier })
            .send()
            .await
            .map_err(|error| FriendRequestError::Other(error.to_string()))?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(FriendRequestError::UnknownUsername);
        }
        if !status.is_success() {
            let message = response
                .json::<ApiError>()
                .await
                .map(|error| error.message)
                .unwrap_or_else(|_| status.to_string());
            return Err(FriendRequestError::Other(message));
        }
        Ok(())
    }

    pub async fn friend_invite(&self) -> Result<Option<Invite>> {
        let response = self
            .http
            .get(format!("{}/@me/invites/friend", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_space_invite(
        &self,
        space_id: &str,
        channel_id: Option<&str>,
    ) -> Result<Invite> {
        let response = self
            .http
            .post(format!("{}/spaces/{space_id}/invites", self.base_url))
            .json(&serde_json::json!({ "channelId": channel_id }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn send_coded_links(
        &self,
        channel_id: &str,
        nonce: &str,
        links: &[(u8, &str)],
    ) -> Result<Message> {
        let coded_links: Vec<serde_json::Value> = links
            .iter()
            .map(|(link_type, code)| serde_json::json!({ "type": link_type, "code": code }))
            .collect();
        let response = self
            .http
            .post(format!("{}/channels/{channel_id}/messages", self.base_url))
            .json(&serde_json::json!({
                "content": "",
                "nonce": nonce,
                "codedLinks": coded_links,
            }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_member_voice(
        &self,
        space_id: &str,
        user_id: &str,
        patch: &serde_json::Value,
    ) -> Result<()> {
        let response = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/members/{user_id}/voice",
                self.base_url
            ))
            .json(patch)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn add_member_role(
        &self,
        space_id: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/spaces/{space_id}/members/{user_id}/roles/{role_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn remove_member_role(
        &self,
        space_id: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/members/{user_id}/roles/{role_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn create_space_role(&self, space_id: &str) -> Result<mutualzz_protocol::Role> {
        let response = self
            .http
            .put(format!("{}/spaces/{space_id}/roles", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_space_role(
        &self,
        space_id: &str,
        role_id: &str,
        patch: &serde_json::Value,
    ) -> Result<mutualzz_protocol::Role> {
        let response = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/roles/{role_id}",
                self.base_url
            ))
            .json(patch)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn set_space_role_icon(
        &self,
        space_id: &str,
        role_id: &str,
        icon: RoleIconUpdate,
    ) -> Result<mutualzz_protocol::Role> {
        let url = format!("{}/spaces/{space_id}/roles/{role_id}/icon", self.base_url);
        let request = match icon {
            RoleIconUpdate::Upload(file) => {
                let part = reqwest::multipart::Part::bytes(file.bytes)
                    .file_name(file.filename)
                    .mime_str(&file.content_type)?;
                self.http
                    .put(url)
                    .multipart(reqwest::multipart::Form::new().part("icon", part))
            }
            RoleIconUpdate::Unicode(emoji) => self
                .http
                .put(url)
                .json(&serde_json::json!({ "unicodeEmoji": emoji })),
            RoleIconUpdate::Custom(emoji_id) => self
                .http
                .put(url)
                .json(&serde_json::json!({ "emojiId": emoji_id })),
        };
        read_json(request.send().await?).await
    }

    pub async fn remove_space_role_icon(
        &self,
        space_id: &str,
        role_id: &str,
    ) -> Result<mutualzz_protocol::Role> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/roles/{role_id}/icon",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_space_role(&self, space_id: &str, role_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/roles/{role_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn add_role_members(
        &self,
        space_id: &str,
        role_id: &str,
        user_ids: &[String],
    ) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/spaces/{space_id}/members/roles/{role_id}",
                self.base_url
            ))
            .json(&serde_json::json!({ "userIds": user_ids }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn kick_member(
        &self,
        space_id: &str,
        user_id: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        let mut request = self
            .http
            .post(format!(
                "{}/spaces/{space_id}/members/{user_id}/kick",
                self.base_url
            ))
            .json(&serde_json::json!({}));
        if let Some(reason) = reason.map(str::trim).filter(|reason| !reason.is_empty()) {
            request = request.header(
                space_audit_log::AUDIT_LOG_REASON_HEADER,
                space_audit_log::encode_audit_reason(reason),
            );
        }
        let response = request.send().await?;
        ensure_success(response).await
    }

    pub async fn timeout_member(
        &self,
        space_id: &str,
        user_id: &str,
        timeout_until: Option<String>,
        reason: Option<&str>,
    ) -> Result<mutualzz_protocol::SpaceMember> {
        let mut request = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/members/{user_id}/timeout",
                self.base_url
            ))
            .json(&serde_json::json!({ "timeoutUntil": timeout_until }));
        if let Some(reason) = reason.map(str::trim).filter(|reason| !reason.is_empty()) {
            request = request.header(
                space_audit_log::AUDIT_LOG_REASON_HEADER,
                space_audit_log::encode_audit_reason(reason),
            );
        }
        let response = request.send().await?;
        read_json(response).await
    }

    pub async fn ban_member(
        &self,
        space_id: &str,
        user_id: &str,
        reason: Option<&str>,
        delete_message_timeframe: i64,
    ) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/spaces/{space_id}/members/{user_id}/ban",
                self.base_url
            ))
            .json(&serde_json::json!({
                "reason": reason,
                "deleteMessageTimeframe": delete_message_timeframe,
            }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn create_friend_invite(&self) -> Result<Invite> {
        let response = self
            .http
            .post(format!("{}/@me/invites/friend", self.base_url))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn accept_friend_request(&self, user_id: &str) -> Result<()> {
        self.http
            .patch(format!(
                "{}/@me/relationships/{user_id}/accept",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn decline_friend_request(&self, user_id: &str) -> Result<()> {
        self.http
            .patch(format!(
                "{}/@me/relationships/{user_id}/decline",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn block_user(&self, user_id: &str) -> Result<()> {
        self.http
            .put(format!(
                "{}/@me/relationships/{user_id}/block",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn close_direct_message(&self, channel_id: &str) -> Result<()> {
        self.http
            .delete(format!("{}/channels/@me/{channel_id}", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn reopen_direct_message(&self, channel_id: &str) -> Result<Channel> {
        let response = self
            .http
            .post(format!("{}/channels/@me/{channel_id}/open", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn resolve_links(
        &self,
        post_ids: &[String],
        usernames: &[String],
    ) -> Result<crate::link_resolver::ResolvedLinks> {
        let response = self
            .http
            .post(format!("{}/links/resolve", self.base_url))
            .json(&serde_json::json!({ "postIds": post_ids, "usernames": usernames }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn remove_group_recipient(&self, channel_id: &str, user_id: &str) -> Result<()> {
        self.http
            .delete(format!(
                "{}/channels/@me/group/{channel_id}/recipients/{user_id}",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn unblock_user(&self, user_id: &str) -> Result<()> {
        self.http
            .delete(format!(
                "{}/@me/relationships/{user_id}/block",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn cancel_friend_request(&self, user_id: &str) -> Result<()> {
        self.http
            .delete(format!("{}/@me/relationships/{user_id}", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn open_direct_message(&self, recipient_id: &str) -> Result<Channel> {
        let response = self
            .http
            .post(format!("{}/channels/@me", self.base_url))
            .json(&OpenDirectMessageRequest { recipient_id })
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn open_group_direct_message(
        &self,
        recipient_ids: &[String],
        name: Option<String>,
        icon: Option<AvatarFile>,
        rounded: bool,
    ) -> Result<Channel> {
        let mut form = reqwest::multipart::Form::new()
            .text("recipientIds", serde_json::to_string(recipient_ids)?);
        if let Some(name) = name {
            form = form.text("name", name);
        }
        if let Some(icon) = icon {
            let part = reqwest::multipart::Part::bytes(icon.bytes)
                .file_name(icon.filename)
                .mime_str(&icon.content_type)?;
            form = form.part("icon", part);
        }
        if rounded {
            form = form.text("rounded", "true");
        }
        let response = self
            .http
            .post(format!("{}/channels/@me/group", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn expression(&self, expression_id: &str) -> Result<Expression> {
        let response = self
            .http
            .get(format!("{}/expressions/{expression_id}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_expression(&self, expression_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/expressions/{expression_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn create_expression(
        &self,
        file: AvatarFile,
        name: &str,
        expression_type: u8,
        space_id: Option<&str>,
        crop: Option<crate::avatar::CroppedAreaPixels>,
    ) -> Result<()> {
        let part = reqwest::multipart::Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.content_type)?;
        let mut form = reqwest::multipart::Form::new()
            .part("expression", part)
            .text("name", name.to_owned())
            .text("type", expression_type.to_string());
        if let Some(space_id) = space_id {
            form = form.text("spaceId", space_id.to_owned());
        }
        if let Some(crop) = crop {
            form = form.text("crop", serde_json::to_string(&crop)?);
        }
        let response = self
            .http
            .put(format!("{}/expressions", self.base_url))
            .multipart(form)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn update_expression(
        &self,
        expression_id: &str,
        patch: &serde_json::Value,
    ) -> Result<()> {
        let response = self
            .http
            .patch(format!("{}/expressions/{expression_id}", self.base_url))
            .json(patch)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn upload_expression(
        &self,
        file: AvatarFile,
        fields: Vec<(&'static str, String)>,
    ) -> Result<()> {
        let part = reqwest::multipart::Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.content_type)?;
        let mut form = reqwest::multipart::Form::new().part("expression", part);
        for (key, value) in fields {
            form = form.text(key, value);
        }
        let response = self
            .http
            .put(format!("{}/expressions", self.base_url))
            .multipart(form)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn invite(&self, code: &str) -> Result<Option<mutualzz_protocol::InviteDetails>> {
        let response = self
            .http
            .get(format!("{}/invites/{code}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn join_space(
        &self,
        space_id: &str,
        channel_id: Option<&str>,
        code: &str,
    ) -> Result<()> {
        self.http
            .put(format!("{}/spaces/{space_id}/members", self.base_url))
            .json(&serde_json::json!({ "channelId": channel_id, "code": code }))
            .send()
            .await
            .map(ensure_success)?
            .await
    }

    pub async fn accept_friend_invite(&self, code: &str) -> Result<Relationship> {
        let response = self
            .http
            .put(format!("{}/invites/{code}/friend", self.base_url))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn trigger_typing(&self, channel_id: &str) -> Result<()> {
        self.http
            .post(format!("{}/channels/{channel_id}/typing", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn public_application_name(&self, application_id: &str) -> Result<Option<String>> {
        #[derive(serde::Deserialize)]
        struct PublicApplication {
            name: Option<String>,
        }
        let response = self
            .http
            .get(format!("{}/applications/{application_id}", self.base_url))
            .send()
            .await?;
        if !response.status().is_success() {
            return Ok(None);
        }
        let application: PublicApplication = read_json(response).await?;
        Ok(application.name)
    }

    pub async fn user_by_identifier(&self, identifier: &str) -> Result<Option<User>> {
        let normalized = identifier.trim().to_lowercase();
        let response = self
            .http
            .get(format!(
                "{}/users/{}",
                self.base_url,
                url_segment(&normalized)
            ))
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            let me = self.me().await?;
            return Ok(
                (me.username.to_lowercase() == normalized || me.id == normalized).then_some(me),
            );
        }
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        Ok(Some(response.json::<User>().await?))
    }

    pub async fn viewer_can_dm(&self, user_id: &str) -> Result<Option<bool>> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct ViewerDmAccess {
            viewer_can_dm: Option<bool>,
        }
        let response = self
            .http
            .get(format!("{}/users/{}", self.base_url, url_segment(user_id)))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        let access: ViewerDmAccess = read_json(response).await?;
        Ok(access.viewer_can_dm)
    }

    pub async fn own_profile(&self) -> Result<Option<mutualzz_protocol::UserProfile>> {
        let response = self
            .http
            .get(format!("{}/@me/profile", self.base_url))
            .send()
            .await?;
        if !response.status().is_success() {
            return Ok(None);
        }
        Ok(response.json().await.ok())
    }

    pub async fn save_own_profile<Payload: Serialize + ?Sized>(
        &self,
        payload: &Payload,
    ) -> Result<mutualzz_protocol::UserProfile> {
        let response = self
            .http
            .put(format!("{}/@me/profile", self.base_url))
            .json(payload)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn send_shared_post(
        &self,
        channel_id: &str,
        post_id: &str,
        nonce: &str,
    ) -> Result<()> {
        let response = self
            .http
            .post(format!(
                "{}/channels/{}/messages",
                self.base_url,
                url_segment(channel_id)
            ))
            .json(&serde_json::json!({ "content": "", "nonce": nonce, "sharedPostId": post_id }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn create_report(
        &self,
        target_type: &str,
        target_id: &str,
        reason: &str,
        description: &str,
    ) -> Result<()> {
        let mut body = serde_json::json!({
            "targetType": target_type,
            "targetId": target_id,
            "reason": reason,
        });
        if !description.is_empty() {
            body["description"] = serde_json::Value::String(description.to_owned());
        }
        let response = self
            .http
            .post(format!("{}/reports", self.base_url))
            .json(&body)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn feed_posts(
        &self,
        variant: crate::posts::FeedVariant,
        cursor: Option<&crate::posts::FeedCursor>,
    ) -> Result<Vec<mutualzz_protocol::Post>> {
        let limit = crate::posts::FEED_PAGE_LIMIT.to_string();
        let mut params: Vec<(&str, String)> = Vec::new();
        match cursor {
            Some(crate::posts::FeedCursor::Page(page)) => params.push(("page", page.to_string())),
            Some(crate::posts::FeedCursor::Before(before)) => {
                params.push(("before", before.clone()))
            }
            None => {}
        }
        params.push(("limit", limit));
        let url = reqwest::Url::parse_with_params(
            &format!("{}/posts/{}", self.base_url, variant.key()),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn post(&self, post_id: &str) -> Result<mutualzz_protocol::Post> {
        let response = self
            .http
            .get(format!("{}/posts/{}", self.base_url, url_segment(post_id)))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn set_post_reaction(
        &self,
        post_id: &str,
        reaction: &str,
        active: bool,
        create_with_post: bool,
    ) -> Result<()> {
        let url = format!(
            "{}/posts/{}/{reaction}/@me",
            self.base_url,
            url_segment(post_id)
        );
        let request = match (active, create_with_post) {
            (false, _) => self.http.delete(url),
            (true, true) => self.http.post(url),
            (true, false) => self.http.put(url),
        };
        ensure_success(request.send().await?).await
    }

    pub async fn post_comments(
        &self,
        post_id: &str,
        before: Option<&str>,
        limit: usize,
    ) -> Result<Vec<mutualzz_protocol::PostComment>> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(before) = before {
            params.push(("before", before.to_owned()));
        }
        params.push(("limit", limit.to_string()));
        let url = reqwest::Url::parse_with_params(
            &format!("{}/posts/{}/comments", self.base_url, url_segment(post_id)),
            params,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn create_post_comment(
        &self,
        post_id: &str,
        content: &str,
        expression_ids: &[String],
        replied_to_id: Option<&str>,
    ) -> Result<mutualzz_protocol::PostComment> {
        let mut body = serde_json::json!({ "expressionIds": expression_ids });
        if !content.is_empty() {
            body["content"] = serde_json::Value::String(content.to_owned());
        }
        if let Some(replied_to_id) = replied_to_id {
            body["repliedToId"] = serde_json::Value::String(replied_to_id.to_owned());
        }
        let response = self
            .http
            .post(format!(
                "{}/posts/{}/comments",
                self.base_url,
                url_segment(post_id)
            ))
            .json(&body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_post_comment(&self, post_id: &str, comment_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/posts/{}/comments/{}",
                self.base_url,
                url_segment(post_id),
                url_segment(comment_id)
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn create_post(
        &self,
        content: &str,
        paths: Vec<PathBuf>,
        scheduled_for: Option<&str>,
        expression_ids: &[String],
        nsfw: bool,
    ) -> Result<mutualzz_protocol::Post> {
        let url = format!("{}/posts", self.base_url);
        if !paths.is_empty() {
            let mut form = reqwest::multipart::Form::new();
            if !content.is_empty() {
                form = form.text("content", content.to_owned());
            }
            if nsfw {
                form = form.text("nsfw", "true");
            }
            if let Some(scheduled_for) = scheduled_for {
                form = form.text("scheduledFor", scheduled_for.to_owned());
            }
            for path in paths {
                let filename = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("attachment")
                    .to_owned();
                let bytes = tokio::fs::read(&path).await?;
                let content_type = mime_guess::from_path(&path).first_or_octet_stream();
                let part = reqwest::multipart::Part::bytes(bytes)
                    .file_name(filename)
                    .mime_str(content_type.as_ref())?;
                form = form.part("attachments", part);
            }
            for expression_id in expression_ids {
                form = form.text("expressionIds[]", expression_id.clone());
            }
            let response = self.http.post(url).multipart(form).send().await?;
            return read_json(response).await;
        }
        let mut body = serde_json::json!({ "content": content });
        if let Some(scheduled_for) = scheduled_for {
            body["scheduledFor"] = serde_json::Value::String(scheduled_for.to_owned());
        }
        if !expression_ids.is_empty() {
            body["expressionIds"] = serde_json::json!(expression_ids);
        }
        if nsfw {
            body["nsfw"] = serde_json::Value::Bool(true);
        }
        let response = self.http.post(url).json(&body).send().await?;
        read_json(response).await
    }

    pub async fn set_post_nsfw(
        &self,
        post_id: &str,
        nsfw: bool,
    ) -> Result<mutualzz_protocol::Post> {
        let response = self
            .http
            .patch(format!("{}/posts/{}", self.base_url, url_segment(post_id)))
            .json(&serde_json::json!({ "nsfw": nsfw }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn scheduled_posts(&self) -> Result<Vec<mutualzz_protocol::Post>> {
        let response = self
            .http
            .get(format!("{}/posts/scheduled", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_post_schedule(
        &self,
        post_id: &str,
        scheduled_for: Option<&str>,
    ) -> Result<mutualzz_protocol::Post> {
        let response = self
            .http
            .patch(format!("{}/posts/{}", self.base_url, url_segment(post_id)))
            .json(&serde_json::json!({ "scheduledFor": scheduled_for }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_post(&self, post_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/posts/{}", self.base_url, url_segment(post_id)))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn profile_versions(&self) -> Result<Vec<ProfileVersion>> {
        let response = self
            .http
            .get(format!("{}/@me/profile/versions", self.base_url))
            .send()
            .await?;
        let versions: Option<Vec<ProfileVersion>> = read_json(response).await?;
        Ok(versions.unwrap_or_default())
    }

    pub async fn delete_profile_version(&self, version_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/@me/profile/versions/{}",
                self.base_url,
                url_segment(version_id)
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn own_space_profile(
        &self,
        space_id: &str,
    ) -> Result<mutualzz_protocol::SpaceMemberProfile> {
        let response = self
            .http
            .get(format!(
                "{}/@me/profile/spaces/{}",
                self.base_url,
                url_segment(space_id)
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn space_member(
        &self,
        space_id: &str,
        user_id: &str,
    ) -> Result<mutualzz_protocol::SpaceMember> {
        let response = self
            .http
            .get(format!(
                "{}/spaces/{}/members/{}",
                self.base_url,
                url_segment(space_id),
                url_segment(user_id)
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn member_space_profile(
        &self,
        space_id: &str,
        user_id: &str,
    ) -> Result<mutualzz_protocol::SpaceMemberProfile> {
        let response = self
            .http
            .get(format!(
                "{}/spaces/{}/members/{}/profile",
                self.base_url,
                url_segment(space_id),
                url_segment(user_id)
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn save_space_profile<Payload: Serialize + ?Sized>(
        &self,
        space_id: &str,
        payload: &Payload,
    ) -> Result<mutualzz_protocol::SpaceMemberProfileSaveResult> {
        let response = self
            .http
            .put(format!(
                "{}/@me/profile/spaces/{}",
                self.base_url,
                url_segment(space_id)
            ))
            .json(payload)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn space_profile_versions(&self, space_id: &str) -> Result<Vec<ProfileVersion>> {
        let response = self
            .http
            .get(format!(
                "{}/@me/profile/spaces/{}/versions",
                self.base_url,
                url_segment(space_id)
            ))
            .send()
            .await?;
        let versions: Option<Vec<ProfileVersion>> = read_json(response).await?;
        Ok(versions.unwrap_or_default())
    }

    pub async fn delete_space_profile_version(
        &self,
        space_id: &str,
        version_id: &str,
    ) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/@me/profile/spaces/{}/versions/{}",
                self.base_url,
                url_segment(space_id),
                url_segment(version_id)
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn user_profile(&self, user_id: &str) -> Result<ProfileFetch> {
        let response = self
            .http
            .get(format!("{}/users/{user_id}/profile", self.base_url))
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(ProfileFetch::Restricted);
        }
        let profile: Option<mutualzz_protocol::UserProfile> = read_json(response).await?;
        Ok(profile.map_or(ProfileFetch::Restricted, |profile| {
            ProfileFetch::Found(Box::new(profile))
        }))
    }

    pub async fn user_connections(
        &self,
        user_id: &str,
    ) -> Result<Vec<mutualzz_protocol::ProfileConnection>> {
        let response = self
            .http
            .get(format!("{}/users/{user_id}/connections", self.base_url))
            .send()
            .await?;
        let connections: mutualzz_protocol::ProfileConnections = read_json(response).await?;
        Ok(connections.connections)
    }

    pub async fn recent_activities(
        &self,
        user_id: &str,
    ) -> Result<Vec<crate::recent_activity::RecentActivity>> {
        let response = self
            .http
            .get(format!(
                "{}/users/{user_id}/recent-activities",
                self.base_url
            ))
            .send()
            .await?;
        let recent: crate::recent_activity::RecentActivities = read_json(response).await?;
        Ok(recent.activities)
    }

    pub fn profile_font_url(&self, user_id: &str, hash: &str, extension: &str) -> String {
        format!(
            "{}/profiles/{user_id}/fonts/{hash}.{extension}",
            self.cdn_url
        )
    }

    pub fn font_url(&self, font_id: &str) -> String {
        format!("{}/fonts/{font_id}", self.cdn_url)
    }

    pub async fn game_icon(&self, name: &str) -> Result<Option<GameIcon>> {
        let response = self
            .http
            .get(format!(
                "{}/games/icon?q={}",
                self.base_url,
                url::form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>()
            ))
            .send()
            .await?;
        if !response.status().is_success() {
            return Ok(None);
        }
        read_json(response).await
    }

    pub fn badge_url(&self, badge: &str) -> String {
        format!("{}/badges/{badge}", self.cdn_url)
    }

    pub fn profile_block_image_url(&self, user_id: &str, hash: &str, animated: bool) -> String {
        let animated_query = if animated { "&animated=true" } else { "" };
        format!(
            "{}/profiles/{user_id}/image/{hash}.webp?format=webp&size=512{animated_query}",
            self.cdn_url
        )
    }

    pub fn sticker_url(&self, expression: &Expression, size: u32) -> String {
        let (format, animated_query) = if expression.animated {
            ("gif", "&animated=true")
        } else {
            ("webp", "")
        };
        format!(
            "{}/expressions/{}/{}.{format}?format={format}&size={size}{animated_query}",
            self.cdn_url, expression.id, expression.asset_hash
        )
    }

    pub fn profile_image_url(&self, user_id: &str, hash: &str, animated: bool) -> String {
        let animated_query = if animated && hash.starts_with("a_") {
            "&animated=true"
        } else {
            ""
        };
        format!(
            "{}/profiles/{user_id}/image/{hash}.webp?format=webp&size=128{animated_query}",
            self.cdn_url
        )
    }

    pub async fn upload_profile_font_path(&self, path: std::path::PathBuf) -> Result<UploadedFont> {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("font")
            .to_owned();
        let bytes = tokio::fs::read(&path).await?;
        let content_type = mime_guess::from_path(&path)
            .first_or_octet_stream()
            .to_string();
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(filename)
            .mime_str(&content_type)?;
        let response = self
            .http
            .post(format!("{}/@me/profile/assets?type=font", self.base_url))
            .multipart(reqwest::multipart::Form::new().part("file", part))
            .send()
            .await?;
        let uploaded: UploadedFont = read_json(response).await?;
        if uploaded.font_family.is_empty() {
            bail!("No font reference returned");
        }
        Ok(uploaded)
    }

    pub async fn upload_profile_asset_path(
        &self,
        path: std::path::PathBuf,
        asset_type: &str,
    ) -> Result<String> {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file")
            .to_owned();
        let bytes = tokio::fs::read(&path).await?;
        let content_type = mime_guess::from_path(&path)
            .first_or_octet_stream()
            .to_string();
        self.upload_profile_asset(
            AvatarFile {
                bytes,
                filename,
                content_type,
            },
            asset_type,
        )
        .await
    }

    pub async fn upload_profile_asset(&self, file: AvatarFile, asset_type: &str) -> Result<String> {
        #[derive(Deserialize)]
        struct UploadedAsset {
            hash: String,
        }
        let part = reqwest::multipart::Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.content_type)?;
        let response = self
            .http
            .post(format!(
                "{}/@me/profile/assets?type={}",
                self.base_url,
                url_segment(asset_type)
            ))
            .multipart(reqwest::multipart::Form::new().part("file", part))
            .send()
            .await?;
        let uploaded: UploadedAsset = read_json(response).await?;
        if uploaded.hash.is_empty() {
            bail!("missing asset hash");
        }
        Ok(uploaded.hash)
    }

    pub fn profile_music_audio_url(&self, user_id: &str, hash: &str) -> String {
        format!("{}/profiles/{user_id}/music/{hash}.mp3", self.cdn_url)
    }

    pub async fn gif_tags(&self) -> Result<Vec<GifTag>> {
        #[derive(Deserialize)]
        struct TagsResponse {
            #[serde(default)]
            tags: Vec<GifTag>,
        }
        let response = self
            .http
            .get(format!("{}/gifs/tags", self.base_url))
            .send()
            .await?;
        let tags: TagsResponse = read_json(response).await?;
        Ok(tags.tags)
    }

    pub async fn search_gifs(&self, query: &str, next: Option<&str>) -> Result<GifPage> {
        let mut params = vec![("q", query)];
        if let Some(next) = next {
            params.push(("next", next));
        }
        let url =
            reqwest::Url::parse_with_params(&format!("{}/gifs/search", self.base_url), params)?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn search_profile_music(
        &self,
        query: &str,
    ) -> Result<crate::profile::music::MusicSearchResults> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/@me/profile/music/search", self.base_url),
            [("q", query), ("limit", "20")],
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn profile_music_artist_tracks(
        &self,
        artist_id: &str,
    ) -> Result<Vec<crate::profile::music::MusicTrack>> {
        #[derive(Deserialize)]
        struct ArtistTracks {
            #[serde(default)]
            tracks: Vec<crate::profile::music::MusicTrack>,
        }
        let mut url = reqwest::Url::parse(&format!("{}/@me/profile/music/artists", self.base_url))?;
        url.path_segments_mut()
            .map_err(|_| anyhow::anyhow!("invalid base url"))?
            .push(artist_id)
            .push("tracks");
        let response = self.http.get(url).send().await?;
        let result: ArtistTracks = read_json(response).await?;
        Ok(result.tracks)
    }

    pub async fn profile_link_title(&self, link_url: &str) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct LinkTitle {
            #[serde(default)]
            title: Option<String>,
        }
        let url = reqwest::Url::parse_with_params(
            &format!("{}/@me/profile/link-title", self.base_url),
            [("url", link_url)],
        )?;
        let response = self.http.get(url).send().await?;
        let result: LinkTitle = read_json(response).await?;
        Ok(result.title)
    }

    pub async fn profile_music_preview(&self, source: &str, id: &str) -> Result<String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Preview {
            preview_url: String,
        }
        let url = reqwest::Url::parse_with_params(
            &format!("{}/@me/profile/music/preview", self.base_url),
            [("source", source), ("id", id)],
        )?;
        let response = self.http.get(url).send().await?;
        let preview: Preview = read_json(response).await?;
        Ok(preview.preview_url)
    }

    pub fn profile_banner_url(
        &self,
        user_id: &str,
        hash: &str,
        size: u32,
        animated: bool,
    ) -> String {
        let animated_query = if animated && hash.starts_with("a_") {
            "&animated=true"
        } else {
            ""
        };
        format!(
            "{}/profiles/{user_id}/banner/{hash}.webp?format=webp&size={size}{animated_query}",
            self.cdn_url
        )
    }

    pub fn profile_background_url(&self, user_id: &str, hash: &str, animated: bool) -> String {
        let animated_query = if animated && hash.starts_with("a_") {
            "&animated=true"
        } else {
            ""
        };
        format!(
            "{}/profiles/{user_id}/background/{hash}.webp?format=webp&size=1024{animated_query}",
            self.cdn_url
        )
    }

    pub fn app_icon_url(&self, application_id: &str, size: u32) -> String {
        format!(
            "{}/app-icons/{application_id}.png?size={size}",
            self.cdn_url
        )
    }

    pub async fn game_catalog(&self) -> Result<crate::games::RemoteGameCatalog> {
        let response = self
            .http
            .get(format!("{}/games/catalog", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn me(&self) -> Result<User> {
        let response = self
            .http
            .get(format!("{}/@me", self.base_url))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        Ok(response.json::<User>().await?)
    }

    pub async fn connections(&self) -> Result<Vec<ProviderConnection>> {
        let response = self
            .http
            .get(format!("{}/@me/connections", self.base_url))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        Ok(response.json::<UserConnections>().await?.providers)
    }

    pub async fn connections_health(&self) -> Result<ConnectionsHealth> {
        let response = self
            .http
            .get(format!("{}/@me/connections/health", self.base_url))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        Ok(response.json::<ConnectionsHealth>().await?)
    }

    pub async fn connection_oauth_url(
        &self,
        provider: ConnectionProvider,
        return_to: &str,
    ) -> Result<OauthStart> {
        let response = self
            .http
            .post(format!(
                "{}/@me/connections/{}/oauth",
                self.base_url,
                provider.as_str()
            ))
            .json(&serde_json::json!({ "returnTo": return_to, "verify": true }))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        Ok(response.json().await?)
    }

    pub async fn disconnect_connection(&self, provider: ConnectionProvider) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/@me/connections/{}",
                self.base_url,
                provider.as_str()
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn share_connection(
        &self,
        provider: ConnectionProvider,
        share_on_profile: bool,
    ) -> Result<()> {
        let response = self
            .http
            .patch(format!(
                "{}/@me/connections/{}",
                self.base_url,
                provider.as_str()
            ))
            .json(&serde_json::json!({ "shareOnProfile": share_on_profile }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn discord_link_url(&self) -> Result<OauthStart> {
        let response = self
            .http
            .get(format!(
                "{}/@me/discord/link?client=desktop&verify=1",
                self.base_url
            ))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        Ok(response.json().await?)
    }

    pub async fn discord_import_url(&self) -> Result<OauthStart> {
        let response = self
            .http
            .get(format!(
                "{}/@me/discord/import?client=desktop&verify=1",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn discord_import_preview(
        &self,
        guild_id: &str,
    ) -> Result<crate::discord_import::ImportPreview> {
        let response = self
            .http
            .post(format!("{}/@me/discord-import/preview", self.base_url))
            .json(&serde_json::json!({ "guildId": guild_id }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn unlink_discord(&self) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/discord", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn me_sessions(&self) -> Result<Vec<MeSession>> {
        let response = self
            .http
            .get(format!("{}/@me/sessions", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn revoke_session(&self, session_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/sessions/{session_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn update_me(&self, patch: serde_json::Value) -> Result<()> {
        let response = self
            .http
            .patch(format!("{}/@me", self.base_url))
            .json(&patch)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn delete_previous_avatar(&self, avatar: &str) -> Result<String> {
        #[derive(Deserialize)]
        struct DeletedAvatar {
            avatar: String,
        }
        let response = self
            .http
            .delete(format!("{}/@me/previousAvatar", self.base_url))
            .json(&serde_json::json!({ "avatar": avatar }))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        Ok(response.json::<DeletedAvatar>().await?.avatar)
    }

    async fn post_me(&self, path: &str, body: serde_json::Value) -> Result<()> {
        let response = self
            .http
            .post(format!("{}/@me/{path}", self.base_url))
            .json(&body)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn send_email_code(&self) -> Result<()> {
        self.post_me("send-email-code", serde_json::json!({})).await
    }

    pub async fn confirm_email(&self) -> Result<()> {
        self.post_me("confirm-email", serde_json::json!({})).await
    }

    pub async fn verify_email(&self, code: &str) -> Result<()> {
        self.post_me("verify-email", serde_json::json!({ "code": code }))
            .await
    }

    pub async fn change_email(&self, code: &str, email: &str) -> Result<()> {
        self.post_me(
            "change-email",
            serde_json::json!({ "code": code, "email": email }),
        )
        .await
    }

    pub async fn change_email_unverified(&self, email: &str) -> Result<()> {
        self.post_me(
            "change-email-unverified",
            serde_json::json!({ "email": email }),
        )
        .await
    }

    pub async fn change_username(&self, username: &str, password: &str) -> Result<()> {
        self.post_me(
            "change-username",
            serde_json::json!({ "username": username, "password": password }),
        )
        .await
    }

    pub async fn change_password(
        &self,
        current_password: &str,
        new_password: &str,
        confirm_new_password: &str,
    ) -> Result<()> {
        self.post_me(
            "change-password",
            serde_json::json!({
                "currentPassword": current_password,
                "newPassword": new_password,
                "confirmNewPassword": confirm_new_password,
            }),
        )
        .await
    }

    pub async fn delete_account(&self, confirm_username: &str, password: &str) -> Result<()> {
        self.post_me(
            "delete",
            serde_json::json!({ "confirmUsername": confirm_username, "password": password }),
        )
        .await
    }

    pub async fn revoke_other_sessions(&self) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/sessions", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn clear_activity_history(&self) -> Result<()> {
        self.http
            .delete(format!("{}/@me/activity-history", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn delete_message(&self, channel_id: &str, message_id: &str) -> Result<()> {
        self.http
            .delete(format!(
                "{}/channels/{channel_id}/messages/{message_id}",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn update_message(
        &self,
        channel_id: &str,
        message_id: &str,
        content: &str,
    ) -> Result<Message> {
        let response = self
            .http
            .patch(format!(
                "{}/channels/{channel_id}/messages/{message_id}",
                self.base_url
            ))
            .json(&UpdateMessageRequest { content })
            .send()
            .await?;
        read_json(response).await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn send_message_with_files(
        &self,
        channel_id: &str,
        content: &str,
        nonce: &str,
        replied_to_id: Option<&str>,
        mention_reply: bool,
        expression_ids: &[String],
        files: Vec<(PathBuf, bool)>,
        progress: Option<std::sync::Arc<UploadProgress>>,
    ) -> Result<Message> {
        let mut form = reqwest::multipart::Form::new();
        if !content.is_empty() {
            form = form.text("content", content.to_owned());
        }
        form = form.text("nonce", nonce.to_owned());
        for expression_id in expression_ids {
            form = form.text("expressionIds[]", expression_id.clone());
        }
        if let Some(replied_to_id) = replied_to_id {
            form = form
                .text("repliedToId", replied_to_id.to_owned())
                .text("mentionReply", mention_reply.to_string());
        }
        for (path, spoiler) in files {
            let filename = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("attachment")
                .to_owned();
            let bytes = tokio::fs::read(&path).await?;
            let content_type = mime_guess::from_path(&path).first_or_octet_stream();
            let part = counted_part(bytes, progress.clone())
                .file_name(filename)
                .mime_str(content_type.as_ref())?;
            form = form
                .part("attachments", part)
                .text("attachmentSpoilers[]", spoiler.to_string());
        }

        let response = self
            .http
            .post(format!("{}/channels/{channel_id}/messages", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_scheduled_message(
        &self,
        channel_id: &str,
        request: ScheduledMessageRequest,
    ) -> Result<mutualzz_protocol::ScheduledMessage> {
        let path = format!("{}/channels/{channel_id}/scheduled-messages", self.base_url);
        let ScheduledMessageRequest {
            content,
            scheduled_for,
            expression_ids,
            replied_to_id,
            mention_reply,
            files,
        } = request;
        let response = if files.is_empty() {
            let mut body = serde_json::json!({
                "content": content,
                "scheduledFor": scheduled_for,
            });
            if !expression_ids.is_empty() {
                body["expressionIds"] = serde_json::json!(expression_ids);
            }
            if let Some(replied_to_id) = replied_to_id {
                body["repliedToId"] = serde_json::Value::String(replied_to_id);
                body["mentionReply"] = serde_json::Value::Bool(mention_reply);
            }
            self.http.post(path).json(&body).send().await?
        } else {
            let mut form = reqwest::multipart::Form::new();
            if !content.is_empty() {
                form = form.text("content", content);
            }
            form = form.text("scheduledFor", scheduled_for);
            for expression_id in expression_ids {
                form = form.text("expressionIds[]", expression_id);
            }
            if let Some(replied_to_id) = replied_to_id {
                form = form
                    .text("repliedToId", replied_to_id)
                    .text("mentionReply", mention_reply.to_string());
            }
            for (path, spoiler) in files {
                let filename = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("attachment")
                    .to_owned();
                let bytes = tokio::fs::read(&path).await?;
                let content_type = mime_guess::from_path(&path).first_or_octet_stream();
                let part = reqwest::multipart::Part::bytes(bytes)
                    .file_name(filename)
                    .mime_str(content_type.as_ref())?;
                form = form
                    .part("attachments", part)
                    .text("attachmentSpoilers[]", spoiler.to_string());
            }
            self.http.post(path).multipart(form).send().await?
        };
        read_json(response).await
    }

    pub async fn create_space(
        &self,
        name: &str,
        icon: Option<AvatarFile>,
        crop: Option<crate::avatar::CroppedAreaPixels>,
    ) -> Result<mutualzz_protocol::Space> {
        let mut form = reqwest::multipart::Form::new().text("name", name.to_owned());
        if let Some(icon) = icon {
            let part = reqwest::multipart::Part::bytes(icon.bytes)
                .file_name(icon.filename)
                .mime_str(&icon.content_type)?;
            form = form.part("icon", part);
        }
        if let Some(crop) = crop {
            form = form.text("crop", serde_json::to_string(&crop)?);
        }
        let response = self
            .http
            .post(format!("{}/spaces", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_avatar(
        &self,
        file: AvatarFile,
        crop: Option<crate::avatar::CroppedAreaPixels>,
    ) -> Result<()> {
        let part = reqwest::multipart::Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.content_type)?;
        let mut form = reqwest::multipart::Form::new().part("avatar", part);
        if let Some(crop) = crop {
            form = form.text("crop", serde_json::to_string(&crop)?);
        }
        let response = self
            .http
            .patch(format!("{}/@me", self.base_url))
            .multipart(form)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub fn application_icon_url(&self, application_id: &str, hash: &str) -> String {
        format!(
            "{}/applications/{application_id}/{hash}.webp?format=webp&size=128",
            self.cdn_url
        )
    }

    pub async fn applications(&self) -> Result<Vec<Application>> {
        let response = self
            .http
            .get(format!("{}/applications/@me", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_application(&self, name: &str) -> Result<Application> {
        let response = self
            .http
            .post(format!("{}/applications", self.base_url))
            .json(&serde_json::json!({ "name": name }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_application(
        &self,
        application_id: &str,
        name: &str,
        description: &str,
    ) -> Result<Application> {
        let response = self
            .http
            .patch(format!("{}/applications/{application_id}", self.base_url))
            .json(&serde_json::json!({
                "name": name,
                "description": description_patch(description),
            }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn upload_application_icon(
        &self,
        application_id: &str,
        file: AvatarFile,
    ) -> Result<Application> {
        let part = reqwest::multipart::Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.content_type)?;
        let response = self
            .http
            .put(format!(
                "{}/applications/{application_id}/icon",
                self.base_url
            ))
            .multipart(reqwest::multipart::Form::new().part("icon", part))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn remove_application_icon(&self, application_id: &str) -> Result<Application> {
        let response = self
            .http
            .delete(format!(
                "{}/applications/{application_id}/icon",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_application(&self, application_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/applications/{application_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn add_reaction(
        &self,
        channel_id: &str,
        message_id: &str,
        emoji: &ReactionEmoji,
    ) -> Result<()> {
        self.http
            .put(format!(
                "{}/channels/{channel_id}/messages/{message_id}/reactions/@me",
                self.base_url
            ))
            .json(&ReactionBody::from_emoji(emoji))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn remove_reaction(
        &self,
        channel_id: &str,
        message_id: &str,
        emoji: &ReactionEmoji,
    ) -> Result<()> {
        self.http
            .delete(format!(
                "{}/channels/{channel_id}/messages/{message_id}/reactions/@me",
                self.base_url
            ))
            .json(&ReactionBody::from_emoji(emoji))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn reaction_users(
        &self,
        channel_id: &str,
        message_id: &str,
        emoji: &ReactionEmoji,
        limit: u32,
    ) -> Result<Vec<User>> {
        let limit = limit.to_string();
        let (emoji_type, emoji_param) = match emoji {
            ReactionEmoji::Unicode { value } => ("unicode", ("value", value.as_str())),
            ReactionEmoji::Expression { expression } => {
                ("expression", ("id", expression.id.as_str()))
            }
        };
        let url = reqwest::Url::parse_with_params(
            &format!(
                "{}/channels/{channel_id}/messages/{message_id}/reactions",
                self.base_url
            ),
            [("type", emoji_type), emoji_param, ("limit", limit.as_str())],
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn space_message_search(
        &self,
        space_id: &str,
        query: &str,
    ) -> Result<Vec<mutualzz_protocol::Message>> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/spaces/{space_id}/messages/search", self.base_url),
            [("q", query)],
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn upload_quota(
        &self,
        channel_id: Option<&str>,
    ) -> Result<crate::upload_quota::UploadQuota> {
        let mut url = reqwest::Url::parse(&format!("{}/@me/upload-quota", self.base_url))?;
        if let Some(channel_id) = channel_id {
            url.query_pairs_mut().append_pair("channelId", channel_id);
        }
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn channel_message_search(
        &self,
        channel_id: &str,
        query: &str,
    ) -> Result<Vec<mutualzz_protocol::Message>> {
        let url = reqwest::Url::parse_with_params(
            &format!("{}/channels/{channel_id}/messages/search", self.base_url),
            [("q", query)],
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn get_channel(&self, channel_id: &str) -> Result<mutualzz_protocol::Channel> {
        let response = self
            .http
            .get(format!("{}/channels/{channel_id}", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_channel(
        &self,
        channel_id: &str,
        patch: &serde_json::Value,
    ) -> Result<mutualzz_protocol::Channel> {
        let response = self
            .http
            .patch(format!("{}/channels/{channel_id}", self.base_url))
            .json(patch)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn upload_channel_icon(
        &self,
        channel_id: &str,
        upload: ChannelIconUpload,
    ) -> Result<mutualzz_protocol::Channel> {
        let form = upload.append_to(reqwest::multipart::Form::new())?;
        let response = self
            .http
            .patch(format!("{}/channels/{channel_id}", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn reorder_channels(
        &self,
        space_id: &str,
        channels: &[crate::channel_order::ChannelOrderUpdate],
    ) -> Result<()> {
        self.http
            .patch(format!("{}/channels/bulk", self.base_url))
            .json(&serde_json::json!({ "spaceId": space_id, "channels": channels }))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn replace_channel_overwrites(
        &self,
        channel_id: &str,
        drafts: &crate::channel_overwrites::OverwriteDraftMap,
    ) -> Result<mutualzz_protocol::Channel> {
        let overwrites: Vec<serde_json::Value> = drafts
            .iter()
            .map(|(key, draft)| {
                let (id, kind) = crate::channel_overwrites::parse_overwrite_key(key);
                serde_json::json!({
                    "id": id,
                    "type": kind.query_value(),
                    "allow": draft.allow.to_string(),
                    "deny": draft.deny.to_string(),
                })
            })
            .collect();
        let response = self
            .http
            .put(format!(
                "{}/channels/{channel_id}/permissions",
                self.base_url
            ))
            .json(&serde_json::json!({ "overwrites": overwrites }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn space_invites(&self, space_id: &str) -> Result<Vec<Invite>> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/invites", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_all_space_invites(&self, space_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/spaces/{space_id}/invites", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn space_bans(&self, space_id: &str) -> Result<Vec<mutualzz_protocol::SpaceBan>> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/bans", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn unban_member(&self, space_id: &str, user_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/members/{user_id}/unban",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn update_group_dm(
        &self,
        channel_id: &str,
        name: Option<String>,
        icon: GroupDmIconChange,
        rounded: bool,
    ) -> Result<mutualzz_protocol::Channel> {
        let mut form = reqwest::multipart::Form::new();
        if let Some(name) = name {
            form = form.text("name", name);
        }
        match icon {
            GroupDmIconChange::Keep => {}
            GroupDmIconChange::Remove => form = form.text("removeIcon", "true"),
            GroupDmIconChange::Upload { file, crop } => {
                let part = reqwest::multipart::Part::bytes(file.bytes)
                    .file_name(file.filename)
                    .mime_str(&file.content_type)?;
                form = form.part("icon", part);
                if let Some(crop) = crop {
                    form = form.text("crop", serde_json::to_string(&crop)?);
                }
            }
        }
        form = form.text("rounded", if rounded { "true" } else { "false" });
        let response = self
            .http
            .patch(format!("{}/channels/{channel_id}", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn leave_group_dm(&self, channel_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/channels/@me/group/{channel_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn delete_group_dm(&self, channel_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/channels/@me/group/{channel_id}/delete",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn add_group_dm_recipient(&self, channel_id: &str, recipient_id: &str) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/channels/@me/group/{channel_id}/recipients",
                self.base_url
            ))
            .json(&serde_json::json!({ "recipientId": recipient_id }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn delete_user_theme(&self, theme_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/@me/themes/{theme_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    fn themes_url(&self, space_id: Option<&str>) -> String {
        match space_id {
            Some(space_id) => format!("{}/spaces/{space_id}/themes", self.base_url),
            None => format!("{}/@me/themes", self.base_url),
        }
    }

    pub async fn create_theme(
        &self,
        space_id: Option<&str>,
        body: &serde_json::Value,
    ) -> Result<mutualzz_protocol::ApiTheme> {
        let response = self
            .http
            .post(self.themes_url(space_id))
            .json(body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_theme(
        &self,
        space_id: Option<&str>,
        theme_id: &str,
        body: &serde_json::Value,
    ) -> Result<mutualzz_protocol::ApiTheme> {
        let response = self
            .http
            .patch(format!("{}/{theme_id}", self.themes_url(space_id)))
            .json(body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_theme(&self, space_id: Option<&str>, theme_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/{theme_id}", self.themes_url(space_id)))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn put_theme_background(
        &self,
        space_id: Option<&str>,
        theme_id: &str,
        file: AvatarFile,
    ) -> Result<mutualzz_protocol::ApiTheme> {
        let part = reqwest::multipart::Part::bytes(file.bytes)
            .file_name(file.filename)
            .mime_str(&file.content_type)?;
        let form = reqwest::multipart::Form::new().part("backgroundImage", part);
        let response = self
            .http
            .put(format!(
                "{}/{theme_id}/background",
                self.themes_url(space_id)
            ))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_theme_background(
        &self,
        space_id: Option<&str>,
        theme_id: &str,
    ) -> Result<mutualzz_protocol::ApiTheme> {
        let response = self
            .http
            .delete(format!(
                "{}/{theme_id}/background",
                self.themes_url(space_id)
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn space_themes(&self, space_id: &str) -> Result<Vec<mutualzz_protocol::ApiTheme>> {
        let response = self
            .http
            .get(format!("{}/spaces/{space_id}/themes", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn set_space_theme(
        &self,
        space_id: &str,
        theme_id: Option<&str>,
    ) -> Result<mutualzz_protocol::Space> {
        let form = reqwest::multipart::Form::new()
            .text("themeId", theme_id.unwrap_or_default().to_owned());
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn set_space_vanity(
        &self,
        space_id: &str,
        vanity_code: &str,
    ) -> Result<mutualzz_protocol::Space> {
        self.patch_space_field(space_id, "vanityCode", vanity_code)
            .await
    }

    pub async fn set_space_vanity_channel(
        &self,
        space_id: &str,
        channel_id: &str,
    ) -> Result<mutualzz_protocol::Space> {
        self.patch_space_field(space_id, "vanityChannelId", channel_id)
            .await
    }

    async fn patch_space_field(
        &self,
        space_id: &str,
        field: &'static str,
        value: &str,
    ) -> Result<mutualzz_protocol::Space> {
        let form = reqwest::multipart::Form::new().text(field, value.to_owned());
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn set_space_nsfw(
        &self,
        space_id: &str,
        nsfw: bool,
    ) -> Result<mutualzz_protocol::Space> {
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}", self.base_url))
            .json(&serde_json::json!({ "nsfw": nsfw }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn set_space_verification_level(
        &self,
        space_id: &str,
        verification_level: u8,
    ) -> Result<mutualzz_protocol::Space> {
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}", self.base_url))
            .json(&serde_json::json!({ "verificationLevel": verification_level }))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_space(&self, space_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/spaces/{space_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn update_space_profile(
        &self,
        space_id: &str,
        request: UpdateSpaceProfileRequest,
    ) -> Result<mutualzz_protocol::Space> {
        let UpdateSpaceProfileRequest {
            name,
            icon,
            system_channel_id,
            system_channel_flags,
            default_notification_level,
        } = request;
        let mut form = reqwest::multipart::Form::new().text("name", name);
        if let Some(system_channel_id) = system_channel_id {
            form = form.text("systemChannelId", system_channel_id.unwrap_or_default());
        }
        if let Some(system_channel_flags) = system_channel_flags {
            form = form.text("systemChannelFlags", system_channel_flags.to_string());
        }
        if let Some(default_notification_level) = default_notification_level {
            form = form.text(
                "defaultNotificationLevel",
                default_notification_level.to_string(),
            );
        }
        match icon {
            SpaceIconChange::Keep => {}
            SpaceIconChange::Remove => form = form.text("icon", ""),
            SpaceIconChange::Upload { file, crop } => {
                let part = reqwest::multipart::Part::bytes(file.bytes)
                    .file_name(file.filename)
                    .mime_str(&file.content_type)?;
                form = form.part("icon", part);
                if let Some(crop) = crop {
                    form = form.text("crop", serde_json::to_string(&crop)?);
                }
            }
        }
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_space_profile_fields(
        &self,
        space_id: &str,
        request: UpdateSpaceProfileFieldsRequest,
    ) -> Result<mutualzz_protocol::Space> {
        let UpdateSpaceProfileFieldsRequest {
            banner,
            invite_background,
            banner_color,
            traits,
            game_ids,
            links,
            show_links,
        } = request;
        let mut form = reqwest::multipart::Form::new();
        for (field, change) in [("banner", banner), ("inviteBackground", invite_background)] {
            match change {
                SpaceImageChange::Keep => {}
                SpaceImageChange::Remove => form = form.text(field, ""),
                SpaceImageChange::Upload(file) => {
                    let part = reqwest::multipart::Part::bytes(file.bytes)
                        .file_name(file.filename)
                        .mime_str(&file.content_type)?;
                    form = form.part(field, part);
                }
            }
        }
        if let Some(banner_color) = banner_color {
            form = form.text("bannerColor", banner_color.unwrap_or_default());
        }
        if let Some(traits) = traits {
            form = form.text("traits", serde_json::to_string(&traits)?);
        }
        if let Some(game_ids) = game_ids {
            form = form.text("gameIds", serde_json::to_string(&game_ids)?);
        }
        if let Some(links) = links {
            form = form.text("links", serde_json::to_string(&links)?);
        }
        if let Some(show_links) = show_links {
            form = form.text("showLinks", show_links.to_string());
        }
        let response = self
            .http
            .patch(format!("{}/spaces/{space_id}", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn delete_space_invite(&self, space_id: &str, code: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/spaces/{space_id}/invites/{code}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn client_versions(&self) -> Result<crate::client_version::ClientVersions> {
        let response = self
            .http
            .get(format!("{}/client-versions", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn channel_pins(&self, channel_id: &str) -> Result<Vec<mutualzz_protocol::Message>> {
        let response = self
            .http
            .get(format!(
                "{}/channels/{channel_id}/messages/pins",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn set_message_pinned(
        &self,
        channel_id: &str,
        message_id: &str,
        pinned: bool,
    ) -> Result<()> {
        let url = format!(
            "{}/channels/{channel_id}/messages/{message_id}/pin",
            self.base_url
        );
        let request = if pinned {
            self.http.put(url).json(&serde_json::json!({}))
        } else {
            self.http.delete(url)
        };
        let response = request.send().await?;
        ensure_success(response).await
    }

    pub async fn update_space_invite(
        &self,
        space_id: &str,
        code: &str,
        max_uses: u32,
        expires_after: Option<u64>,
        edit_session_id: Option<&str>,
    ) -> Result<Invite> {
        let mut request = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/invites/{code}",
                self.base_url
            ))
            .json(&serde_json::json!({ "maxUses": max_uses, "expiresAt": expires_after }));
        if let Some(edit_session_id) = edit_session_id {
            request = request.header("x-invite-edit-session", edit_session_id);
        }
        read_json(request.send().await?).await
    }

    pub async fn keep_invite_alive(
        &self,
        space_id: &str,
        code: &str,
        edit_session_id: &str,
    ) -> Result<()> {
        let response = self
            .http
            .post(format!(
                "{}/spaces/{space_id}/invites/{code}/keepalive",
                self.base_url
            ))
            .header("x-invite-edit-session", edit_session_id)
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn patch_read_state(
        &self,
        channel_id: &str,
        body: serde_json::Value,
    ) -> Result<mutualzz_protocol::ReadStatePayload> {
        let response = self
            .http
            .patch(format!(
                "{}/channels/{channel_id}/read-state",
                self.base_url
            ))
            .json(&body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn patch_space_notification_settings(
        &self,
        space_id: &str,
        body: serde_json::Value,
    ) -> Result<mutualzz_protocol::SpaceNotificationSettings> {
        let response = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/notification-settings",
                self.base_url
            ))
            .json(&body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn patch_space_channel_follows(
        &self,
        space_id: &str,
        body: serde_json::Value,
    ) -> Result<mutualzz_protocol::SpaceChannelFollows> {
        let response = self
            .http
            .patch(format!(
                "{}/spaces/{space_id}/members/@me/channel-follows",
                self.base_url
            ))
            .json(&body)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn threads(
        &self,
        parent_id: &str,
        archived: bool,
        before: Option<&str>,
        tag_ids: &[String],
    ) -> Result<ThreadListResponse> {
        let mut query = vec![("archived", archived.to_string())];
        if let Some(before) = before {
            query.push(("before", before.to_owned()));
        }
        if !tag_ids.is_empty() {
            query.push(("tagIds", tag_ids.join(",")));
        }
        let url = reqwest::Url::parse_with_params(
            &format!("{}/channels/{parent_id}/threads", self.base_url),
            query,
        )?;
        let response = self.http.get(url).send().await?;
        read_json(response).await
    }

    pub async fn create_thread(
        &self,
        parent_id: &str,
        request: &CreateThreadRequest,
    ) -> Result<mutualzz_protocol::Channel> {
        let response = self
            .http
            .post(format!("{}/channels/{parent_id}/threads", self.base_url))
            .json(request)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_thread(
        &self,
        thread_id: &str,
        patch: &serde_json::Value,
    ) -> Result<mutualzz_protocol::Channel> {
        let response = self
            .http
            .patch(format!("{}/channels/{thread_id}/thread", self.base_url))
            .json(patch)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn forum(&self, forum_id: &str) -> Result<mutualzz_protocol::Forum> {
        let response = self
            .http
            .get(format!("{}/channels/{forum_id}/forum", self.base_url))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn update_forum(
        &self,
        forum_id: &str,
        patch: &serde_json::Value,
    ) -> Result<mutualzz_protocol::Forum> {
        let response = self
            .http
            .patch(format!("{}/channels/{forum_id}/forum", self.base_url))
            .json(patch)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_forum_post(
        &self,
        forum_id: &str,
        request: ForumPostRequest,
    ) -> Result<ForumPostCreated> {
        let ForumPostRequest {
            name,
            content,
            applied_tag_ids,
            files,
        } = request;
        let mut form = reqwest::multipart::Form::new().text("name", name);
        if !content.is_empty() {
            form = form.text("content", content);
        }
        form = form.text("appliedTagIds", serde_json::to_string(&applied_tag_ids)?);
        for (path, spoiler) in files {
            let filename = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("attachment")
                .to_owned();
            let bytes = tokio::fs::read(&path).await?;
            let content_type = mime_guess::from_path(&path).first_or_octet_stream();
            let part = reqwest::multipart::Part::bytes(bytes)
                .file_name(filename)
                .mime_str(content_type.as_ref())?;
            form = form
                .part("attachments", part)
                .text("attachmentSpoilers[]", spoiler.to_string());
        }
        let response = self
            .http
            .post(format!("{}/channels/{forum_id}/forum-posts", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn join_thread(&self, thread_id: &str) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/channels/{thread_id}/thread-members/@me",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn add_thread_member(&self, thread_id: &str, user_id: &str) -> Result<()> {
        let response = self
            .http
            .put(format!(
                "{}/channels/{thread_id}/thread-members/{user_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn remove_thread_member(&self, thread_id: &str, user_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/channels/{thread_id}/thread-members/{user_id}",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn thread_members(
        &self,
        thread_id: &str,
    ) -> Result<Vec<mutualzz_protocol::ThreadMember>> {
        let response = self
            .http
            .get(format!(
                "{}/channels/{thread_id}/thread-members",
                self.base_url
            ))
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn leave_thread(&self, thread_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!(
                "{}/channels/{thread_id}/thread-members/@me",
                self.base_url
            ))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn delete_thread(&self, thread_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/channels/{thread_id}", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn delete_channel(
        &self,
        channel_id: &str,
        parent_only: bool,
        space_id: Option<&str>,
    ) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/channels/{channel_id}", self.base_url))
            .json(&serde_json::json!({ "parentOnly": parent_only, "spaceId": space_id }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn create_channel(
        &self,
        request: CreateChannelRequest,
    ) -> Result<mutualzz_protocol::Channel> {
        let CreateChannelRequest {
            space_id,
            name,
            channel_type,
            parent_id,
            icon,
            is_private,
        } = request;
        let mut form = reqwest::multipart::Form::new()
            .text("name", name)
            .text("type", channel_type.to_string());
        if let Some(parent_id) = parent_id {
            form = form.text("parentId", parent_id);
        }
        form = form.text("spaceId", space_id);
        if is_private {
            form = form.text("private", "true");
        }
        form = match icon {
            Some(ChannelIconUpdate::Upload(upload)) => upload.append_to(form)?,
            Some(ChannelIconUpdate::UnicodeEmoji(emoji)) => form.text("iconEmojiName", emoji),
            Some(ChannelIconUpdate::CustomEmoji(emoji_id)) => form.text("iconEmojiId", emoji_id),
            Some(ChannelIconUpdate::Remove) | None => form,
        };
        let response = self
            .http
            .post(format!("{}/channels", self.base_url))
            .multipart(form)
            .send()
            .await?;
        read_json(response).await
    }

    pub async fn create_category(
        &self,
        space_id: String,
        name: String,
        icon: Option<ChannelIconUpdate>,
        is_private: bool,
    ) -> Result<mutualzz_protocol::Channel> {
        self.create_channel(CreateChannelRequest {
            space_id,
            name,
            channel_type: CHANNEL_TYPE_CATEGORY,
            parent_id: None,
            icon,
            is_private,
        })
        .await
    }

    pub async fn leave_space(&self, space_id: &str) -> Result<()> {
        let response = self
            .http
            .delete(format!("{}/spaces/{space_id}/members/@me", self.base_url))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn ack_bulk(&self, read_states: &[(String, String)]) -> Result<()> {
        let read_states: Vec<serde_json::Value> = read_states
            .iter()
            .map(|(channel_id, last_message_id)| {
                serde_json::json!({
                    "channelId": channel_id,
                    "lastMessageId": last_message_id,
                    "type": READ_STATE_TYPE_MESSAGES,
                })
            })
            .collect();
        let response = self
            .http
            .post(format!("{}/channels/ack-bulk", self.base_url))
            .json(&serde_json::json!({ "readStates": read_states }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn ack_message(&self, channel_id: &str, message_id: &str) -> Result<()> {
        self.http
            .post(format!(
                "{}/channels/{channel_id}/messages/{message_id}/ack",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn logout(&self) -> Result<()> {
        self.http
            .post(format!("{}/auth/logout", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn patch_settings(&self, patch: &serde_json::Value) -> Result<()> {
        self.http
            .patch(format!("{}/@me/settings", self.base_url))
            .json(patch)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn set_nsfw_enabled(&self, nsfw_enabled: bool) -> Result<()> {
        let response = self
            .http
            .patch(format!("{}/@me/settings", self.base_url))
            .json(&serde_json::json!({ "nsfwEnabled": nsfw_enabled }))
            .send()
            .await?;
        ensure_success(response).await
    }

    pub async fn start_age_verification(&self) -> Result<AgeVerificationStart> {
        let response = self
            .http
            .post(format!("{}/@me/age-verification", self.base_url))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        read_json(response).await
    }

    pub async fn check_age_verification(&self) -> Result<AgeVerificationCheck> {
        let response = self
            .http
            .post(format!("{}/@me/age-verification/check", self.base_url))
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(rest_failure(response).await);
        }
        read_json(response).await
    }

    pub async fn update_current_theme(&self, theme_id: Option<&str>) -> Result<()> {
        self.patch_settings(&serde_json::json!({ "currentTheme": theme_id }))
            .await
    }

    pub async fn dismiss_tour(&self) -> Result<()> {
        self.patch_settings(&serde_json::json!({ "showTour": false }))
            .await
    }

    pub async fn mark_profile_editor_tour_seen(&self) -> Result<()> {
        self.patch_settings(&serde_json::json!({ "profileEditorTourSeen": true }))
            .await
    }

    pub async fn update_prefer_embossed(&self, prefer_embossed: bool) -> Result<()> {
        self.patch_settings(&serde_json::json!({ "preferEmbossed": prefer_embossed }))
            .await
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AgeVerificationStart {
    pub status: String,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AgeVerificationCheck {
    pub status: String,
}

#[derive(Serialize)]
struct LoginRequest<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<&'a str>,
    password: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginResponse {
    token: String,
    #[serde(default)]
    deletion_cancelled: bool,
}

#[derive(Debug, Clone)]
pub struct LoginOutcome {
    pub token: String,
    pub deletion_cancelled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RestFieldError {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct RestError {
    pub message: String,
    pub errors: Vec<RestFieldError>,
    pub status: Option<u16>,
}

impl std::fmt::Display for RestError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for RestError {}

impl RestError {
    pub fn field(&self, path: &str) -> Option<&str> {
        self.errors
            .iter()
            .find(|error| error.path == path)
            .map(|error| error.message.as_str())
    }
}

pub fn rest_error(error: &anyhow::Error) -> Option<&RestError> {
    error.downcast_ref::<RestError>()
}

pub fn rest_status(error: &anyhow::Error) -> Option<u16> {
    rest_error(error).and_then(|rest_error| rest_error.status)
}

pub fn rest_message(error: &anyhow::Error) -> String {
    rest_error(error)
        .map(|rest_error| rest_error.message.clone())
        .unwrap_or_else(|| format!("{error:#}"))
}

pub fn format_rest_error(error: &anyhow::Error, fallback: &str) -> String {
    let message = rest_message(error);
    if message.trim().is_empty() {
        fallback.to_owned()
    } else {
        message
    }
}

#[derive(Deserialize)]
struct ApiError {
    message: String,
    #[serde(default)]
    errors: Vec<RestFieldError>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    quota: Option<ApiErrorQuota>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiErrorQuota {
    #[serde(default)]
    resets_at: Option<String>,
}

const SAFETY_FILTER_CODES: [(&str, &str); 3] = [
    ("SAFETY_BLOCKED", "blocked"),
    ("SAFETY_REVIEW", "review"),
    ("SAFETY_UNAVAILABLE", "unavailable"),
];

pub fn safety_filter_outcome(code: Option<&str>) -> Option<&'static str> {
    let code = code?;
    SAFETY_FILTER_CODES
        .iter()
        .find(|(known, _outcome)| *known == code)
        .map(|(_code, outcome)| *outcome)
}

pub fn safety_filter_message(outcome: &str) -> String {
    mutualzz_i18n::t(&format!("common:errors.safetyFilter.{outcome}"))
}

pub fn safety_outcome_for_message(message: &str) -> Option<&'static str> {
    SAFETY_FILTER_CODES
        .iter()
        .map(|(_code, outcome)| *outcome)
        .find(|outcome| safety_filter_message(outcome) == message)
}

impl ApiError {
    fn shown_message(&self) -> String {
        if let Some(outcome) = safety_filter_outcome(self.code.as_deref()) {
            return safety_filter_message(outcome);
        }
        crate::upload_quota::upload_limit_message(
            self.code.as_deref(),
            self.quota
                .as_ref()
                .and_then(|quota| quota.resets_at.as_deref()),
        )
        .unwrap_or_else(|| self.message.clone())
    }
}

pub async fn login(
    base_url: &str,
    username_or_email: &str,
    password: &str,
) -> Result<LoginOutcome> {
    let is_email = crate::auth::is_email(username_or_email);
    let request = LoginRequest {
        username: (!is_email).then_some(username_or_email),
        email: is_email.then_some(username_or_email),
        password,
    };

    let response = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()?
        .post(format!("{base_url}/auth/login"))
        .json(&request)
        .send()
        .await?;

    let login_response: LoginResponse = read_json(response).await?;
    Ok(LoginOutcome {
        token: login_response.token,
        deletion_cancelled: login_response.deletion_cancelled,
    })
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameIcon {
    pub icon_image_id: String,
    pub icon_url: String,
}

#[derive(Debug, Clone)]
pub enum ProfileFetch {
    Found(Box<mutualzz_protocol::UserProfile>),
    Restricted,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileVersion {
    pub id: String,
    pub saved_at: String,
    #[serde(default)]
    pub profile: serde_json::Value,
}

impl ProfileVersion {
    pub fn block_count(&self) -> usize {
        self.profile
            .get("blocks")
            .and_then(|blocks| blocks.as_array())
            .map_or(0, Vec::len)
    }

    pub fn space_snapshot(&self) -> Option<mutualzz_protocol::SpaceMemberProfileSnapshot> {
        serde_json::from_value(self.profile.clone()).ok()
    }

    pub fn uses_main_layout(&self) -> bool {
        self.profile
            .get("blocks")
            .is_none_or(serde_json::Value::is_null)
    }

    pub fn profile_for(&self, user_id: &str) -> Option<mutualzz_protocol::UserProfile> {
        let mut value = self.profile.clone();
        let object = value.as_object_mut()?;
        object.insert(
            "userId".to_owned(),
            serde_json::Value::String(user_id.to_owned()),
        );
        serde_json::from_value(value).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadedFont {
    #[serde(default)]
    pub font_family: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GifResult {
    pub id: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GifPage {
    #[serde(default)]
    pub results: Vec<GifResult>,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GifTag {
    pub name: String,
    #[serde(default)]
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeSession {
    pub session_id: String,
    pub last_used_at: i64,
    pub current: bool,
}

async fn rest_failure(response: Response) -> anyhow::Error {
    let status = response.status();
    let error = match response.json::<ApiError>().await {
        Ok(error) => RestError {
            message: error.shown_message(),
            errors: error.errors,
            status: Some(status.as_u16()),
        },
        Err(_) => RestError {
            message: status.to_string(),
            errors: Vec::new(),
            status: Some(status.as_u16()),
        },
    };
    error.into()
}

fn url_segment(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

pub(crate) async fn ensure_success(response: Response) -> Result<()> {
    if !response.status().is_success() {
        return Err(rest_failure(response).await);
    }
    Ok(())
}

pub(crate) async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T> {
    let status = response.status();
    if !status.is_success() {
        let message = response
            .json::<ApiError>()
            .await
            .map(|error| error.shown_message())
            .unwrap_or_else(|_| status.to_string());
        bail!(message);
    }
    let url = response.url().clone();
    let body = response.bytes().await?;
    let mut deserializer = serde_json::Deserializer::from_slice(&body);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        anyhow::anyhow!(
            "invalid response from {url} at `{}`: {}",
            error.path(),
            error.inner()
        )
    })
}

pub enum GroupDmIconChange {
    Keep,
    Remove,
    Upload {
        file: AvatarFile,
        crop: Option<crate::avatar::CroppedAreaPixels>,
    },
}

pub enum SpaceIconChange {
    Keep,
    Remove,
    Upload {
        file: AvatarFile,
        crop: Option<crate::avatar::CroppedAreaPixels>,
    },
}

pub enum RoleIconUpdate {
    Upload(AvatarFile),
    Unicode(String),
    Custom(String),
}

pub struct UpdateSpaceProfileRequest {
    pub name: String,
    pub icon: SpaceIconChange,
    pub system_channel_id: Option<Option<String>>,
    pub system_channel_flags: Option<u32>,
    pub default_notification_level: Option<u8>,
}

pub enum SpaceImageChange {
    Keep,
    Remove,
    Upload(AvatarFile),
}

pub struct UpdateSpaceProfileFieldsRequest {
    pub banner: SpaceImageChange,
    pub invite_background: SpaceImageChange,
    pub banner_color: Option<Option<String>>,
    pub traits: Option<Vec<mutualzz_protocol::SpaceTrait>>,
    pub game_ids: Option<Vec<String>>,
    pub links: Option<Vec<mutualzz_protocol::SpaceLink>>,
    pub show_links: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct AvatarFile {
    pub bytes: Vec<u8>,
    pub filename: String,
    pub content_type: String,
}

#[cfg(test)]
mod tests {
    #[test]
    fn upload_progress_rounds_like_the_xhr_handler() {
        use std::sync::atomic::Ordering::Relaxed;
        let progress = super::UploadProgress::default();
        assert_eq!(progress.percent(), 0);
        progress.total.store(3, Relaxed);
        progress.sent.store(1, Relaxed);
        assert_eq!(progress.percent(), 33);
        progress.sent.store(2, Relaxed);
        assert_eq!(progress.percent(), 67);
        progress.sent.store(5, Relaxed);
        assert_eq!(progress.percent(), 100);
    }

    use super::*;

    #[test]
    fn profile_versions_become_profiles_for_the_owner() {
        let version: ProfileVersion = serde_json::from_value(serde_json::json!({
            "id": "1",
            "savedAt": "2026-11-19T10:00:00.000Z",
            "profile": { "bio": "hi", "blocks": [] }
        }))
        .unwrap();
        assert_eq!(version.block_count(), 0);
        let profile = version.profile_for("42").unwrap();
        assert_eq!(profile.user_id, "42");
        assert_eq!(profile.bio.as_deref(), Some("hi"));
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadListResponse {
    #[serde(default)]
    pub threads: Vec<mutualzz_protocol::Channel>,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub first_messages: Vec<Message>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumPostCreated {
    pub thread: mutualzz_protocol::Channel,
    pub message: Message,
}

#[derive(Debug, Clone, Default)]
pub struct ForumPostRequest {
    pub name: String,
    pub content: String,
    pub applied_tag_ids: Vec<String>,
    pub files: Vec<(PathBuf, bool)>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateThreadRequest {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    pub auto_archive_minutes: u32,
}
