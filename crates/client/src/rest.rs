use anyhow::{Result, bail};
use mutualzz_protocol::Message;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde::{Deserialize, Serialize};

const USER_AGENT: &str = "MutualzzDesktop/0.1";

#[derive(Clone)]
pub struct RestClient {
    http: reqwest::Client,
    base_url: String,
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

    pub async fn channel_messages(&self, channel_id: &str) -> Result<Vec<Message>> {
        let mut messages: Vec<Message> = self
            .http
            .get(format!(
                "{}/channels/{channel_id}/messages?limit=50",
                self.base_url
            ))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        messages.reverse();
        Ok(messages)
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

    let status = response.status();
    if !status.is_success() {
        let message = response
            .json::<ApiError>()
            .await
            .map(|error| error.message)
            .unwrap_or_else(|_| status.to_string());
        bail!(message);
    }

    Ok(response.json::<LoginResponse>().await?.token)
}
