use anyhow::{Result, bail};
use mutualzz_protocol::Message;

use crate::messages::HISTORY_PAGE_SIZE;
use reqwest::Response;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const USER_AGENT: &str = "MutualzzDesktop/0.1";

#[derive(Clone)]
pub struct RestClient {
    http: reqwest::Client,
    base_url: String,
}

#[derive(Serialize)]
struct SendMessageRequest<'a> {
    content: &'a str,
}

impl RestClient {
    pub fn new(base_url: String, token: &str) -> Result<Self> {
        let mut authorization = HeaderValue::from_str(&format!("Bearer {token}"))?;
        authorization.set_sensitive(true);

        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, authorization);

        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .default_headers(headers)
            .build()?;

        Ok(Self { http, base_url })
    }

    pub async fn channel_messages(
        &self,
        channel_id: &str,
        before_message_id: Option<&str>,
    ) -> Result<Vec<Message>> {
        let mut url = format!(
            "{}/channels/{channel_id}/messages?limit={HISTORY_PAGE_SIZE}",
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

    pub async fn send_message(&self, channel_id: &str, content: &str) -> Result<Message> {
        let response = self
            .http
            .post(format!("{}/channels/{channel_id}/messages", self.base_url))
            .json(&SendMessageRequest { content })
            .send()
            .await?;
        read_json(response).await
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
struct LoginResponse {
    token: String,
}

#[derive(Deserialize)]
struct ApiError {
    message: String,
}

pub async fn login(base_url: &str, username_or_email: &str, password: &str) -> Result<String> {
    let is_email = username_or_email.contains('@');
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
    Ok(login_response.token)
}

async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T> {
    let status = response.status();
    if !status.is_success() {
        let message = response
            .json::<ApiError>()
            .await
            .map(|error| error.message)
            .unwrap_or_else(|_| status.to_string());
        bail!(message);
    }
    Ok(response.json::<T>().await?)
}
