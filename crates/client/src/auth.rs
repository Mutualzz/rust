use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::Result;
use chrono::Datelike;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::markdown::emoji_for_unicode;

static EMAIL_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-zA-Z0-9._-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,4}$").expect("valid email pattern")
});
static ZOD_EMAIL_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z0-9_'+\-.]*[A-Za-z0-9_+-]@([A-Za-z0-9][A-Za-z0-9\-]*\.)+[A-Za-z]{2,}$")
        .expect("valid zod email pattern")
});
static USERNAME_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9._]+$").expect("valid username pattern"));
static REPEATED_WHITESPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s{2,}").expect("valid whitespace pattern"));

const DISALLOWED_NAME_SUBSTRINGS: [&str; 4] = ["@", "#", ":", "```"];
const NOT_ALLOWED_NAMES: [&str; 3] = ["everyone", "here", "mutualzz"];
const MAX_EMOJI_CHARS: usize = 12;
const MINIMUM_AGE: i32 = 13;

pub fn is_email(value: &str) -> bool {
    EMAIL_REGEX.is_match(value)
}

fn is_zero_width(character: char) -> bool {
    matches!(character, '\u{200B}'..='\u{200D}' | '\u{FEFF}')
}

fn has_invisible_chars(value: &str) -> bool {
    value.chars().any(is_zero_width)
}

fn strip_unicode_emoji(input: &str) -> String {
    let characters: Vec<char> = input.chars().collect();
    let mut output = String::with_capacity(input.len());
    let mut index = 0;
    while index < characters.len() {
        let longest = (1..=MAX_EMOJI_CHARS.min(characters.len() - index))
            .rev()
            .find(|length| {
                let candidate: String = characters[index..index + length].iter().collect();
                emoji_for_unicode(&candidate).is_some()
            });
        match longest {
            Some(length) => index += length,
            None => {
                output.push(characters[index]);
                index += 1;
            }
        }
    }
    output
}

pub fn sanitize_name(input: &str) -> String {
    let without_emoji = strip_unicode_emoji(input);
    let visible: String = without_emoji
        .chars()
        .filter(|character| !is_zero_width(*character))
        .collect();
    REPEATED_WHITESPACE
        .replace_all(visible.trim(), " ")
        .to_lowercase()
}

pub fn sanitize_display_text(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .filter(|character| !is_zero_width(*character))
        .filter(|character| {
            !matches!(
                character,
                '\u{0000}'..='\u{001F}' | '\u{007F}' | '<' | '>' | '\\'
            )
        })
        .collect();
    REPEATED_WHITESPACE
        .replace_all(cleaned.trim(), " ")
        .into_owned()
}

fn is_strong_password(password: &str) -> bool {
    !password.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
        && password.chars().count() >= 8
        && password.chars().any(|character| character.is_ascii_digit())
        && password
            .chars()
            .any(|character| character.is_ascii_lowercase())
        && password
            .chars()
            .any(|character| character.is_ascii_uppercase())
}

fn is_zod_email(value: &str) -> bool {
    !value.starts_with('.') && !value.contains("..") && ZOD_EMAIL_REGEX.is_match(value)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegisterField {
    Email,
    Username,
    GlobalName,
    Password,
    ConfirmPassword,
    DateOfBirth,
}

impl RegisterField {
    pub fn from_path(path: &str) -> Option<Self> {
        Some(match path {
            "email" => Self::Email,
            "username" => Self::Username,
            "globalName" => Self::GlobalName,
            "password" => Self::Password,
            "confirmPassword" => Self::ConfirmPassword,
            "dateOfBirth" => Self::DateOfBirth,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegisterValues {
    pub email: String,
    pub username: String,
    pub global_name: Option<String>,
    pub password: String,
    pub confirm_password: String,
    pub date_of_birth: String,
}

fn username_error(raw: &str) -> Option<String> {
    let length = raw.chars().count();
    if length < 2 {
        return Some("Username must be at least 2 characters long".to_owned());
    }
    if length > 32 {
        return Some("Username must be at most 32 characters long".to_owned());
    }
    let value = sanitize_name(raw.to_lowercase().trim());
    if DISALLOWED_NAME_SUBSTRINGS
        .iter()
        .any(|substring| value.contains(substring))
        || !USERNAME_REGEX.is_match(&value)
    {
        return Some("Please only use numbers, letters, underscores, or periods".to_owned());
    }
    if NOT_ALLOWED_NAMES.contains(&value.as_str()) {
        return Some(format!("\"{raw}\" is not allowed"));
    }
    if has_invisible_chars(&value) {
        return Some("Username contains invisible or invalid characters".to_owned());
    }
    if is_email(&value) {
        return Some("Username cannot be an email".to_owned());
    }
    None
}

fn global_name_error(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let length = trimmed.chars().count();
    if length < 1 {
        return Some("Display name must be at least 1 character".to_owned());
    }
    if length > 32 {
        return Some("Display name must be at most 32 characters".to_owned());
    }
    if has_invisible_chars(&sanitize_display_text(trimmed)) {
        return Some("Display name contains invisible or invalid characters".to_owned());
    }
    None
}

fn parse_date_of_birth(value: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

fn is_old_enough(value: &str, today: chrono::NaiveDate) -> bool {
    let Some(date_of_birth) = parse_date_of_birth(value) else {
        return false;
    };
    let mut age = today.year() - date_of_birth.year();
    let month_difference = today.month() as i32 - date_of_birth.month() as i32;
    if month_difference < 0 || (month_difference == 0 && today.day() < date_of_birth.day()) {
        age -= 1;
    }
    age >= MINIMUM_AGE
}

pub fn validate_register(
    values: &RegisterValues,
    today: chrono::NaiveDate,
) -> Vec<(RegisterField, String)> {
    let mut errors = Vec::new();
    if let Some(error) = username_error(&values.username) {
        errors.push((RegisterField::Username, error));
    }
    if !is_zod_email(&values.email) {
        errors.push((RegisterField::Email, "Invalid email address".to_owned()));
    }
    if !is_strong_password(values.password.trim()) {
        errors.push((
            RegisterField::Password,
            "Password is too weak, must contain at least 8 characters, 1 uppercase, 1 lowercase, 1 number"
                .to_owned(),
        ));
    }
    if let Some(error) = values.global_name.as_deref().and_then(global_name_error) {
        errors.push((RegisterField::GlobalName, error));
    }
    if !errors.is_empty() {
        return errors;
    }
    if values.password.trim() != values.confirm_password.trim() {
        errors.push((
            RegisterField::ConfirmPassword,
            "Passwords do not match".to_owned(),
        ));
    }
    if !is_old_enough(&values.date_of_birth, today) {
        errors.push((
            RegisterField::DateOfBirth,
            "You must be at least 13 years old to register".to_owned(),
        ));
    }
    errors
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IdentifierRequest<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisterRequest<'a> {
    email: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    global_name: Option<&'a str>,
    username: &'a str,
    password: &'a str,
    confirm_password: &'a str,
    date_of_birth: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiscordCompleteRequest<'a> {
    pending_id: &'a str,
    username: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    global_name: Option<&'a str>,
    date_of_birth: &'a str,
    verifier: &'a str,
}

#[derive(Deserialize)]
struct TokenResponse {
    token: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OauthStart {
    pub url: String,
    pub state: String,
    pub verifier: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "result", rename_all = "lowercase")]
pub enum DiscordExchange {
    Token {
        token: String,
    },
    Pending {
        #[serde(rename = "pendingId")]
        pending_id: String,
    },
    Linked,
    Import {
        #[serde(rename = "guildId")]
        guild_id: String,
    },
    Error {
        error: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ConnectionCallback {
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iss: Option<String>,
    pub openid: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct CompleteConnectionRequest<'a> {
    #[serde(flatten)]
    callback: &'a ConnectionCallback,
    verifier: &'a str,
}

fn unauthenticated_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(crate::rest::USER_AGENT)
        .build()?)
}

pub async fn forgot_password(base_url: &str, identifier: &str) -> Result<()> {
    let request = if is_email(identifier) {
        IdentifierRequest {
            email: Some(identifier),
            username: None,
        }
    } else {
        IdentifierRequest {
            email: None,
            username: Some(identifier),
        }
    };
    let response = unauthenticated_client()?
        .post(format!("{base_url}/auth/forgot-password"))
        .json(&request)
        .send()
        .await?;
    crate::rest::ensure_success(response).await
}

pub fn reset_token(path: &str) -> Option<String> {
    let (route, query) = path.split_once('?')?;
    if route.trim_end_matches('/') != "/reset" {
        return None;
    }
    let query = query.split('#').next().unwrap_or_default();
    url::form_urlencoded::parse(query.as_bytes())
        .find(|(name, _value)| name == "token")
        .map(|(_name, value)| value.into_owned())
        .filter(|token| !token.is_empty())
}

pub async fn reset_password(
    base_url: &str,
    token: &str,
    password: &str,
    confirm_password: &str,
) -> Result<()> {
    let response = unauthenticated_client()?
        .post(format!("{base_url}/auth/reset-password"))
        .json(&serde_json::json!({
            "token": token,
            "password": password,
            "confirmPassword": confirm_password,
        }))
        .send()
        .await?;
    crate::rest::ensure_success(response).await
}

pub async fn register(base_url: &str, values: &RegisterValues) -> Result<String> {
    let response = unauthenticated_client()?
        .post(format!("{base_url}/auth/register"))
        .json(&RegisterRequest {
            email: &values.email,
            global_name: values.global_name.as_deref(),
            username: &values.username,
            password: &values.password,
            confirm_password: &values.confirm_password,
            date_of_birth: &values.date_of_birth,
        })
        .send()
        .await?;
    let token: TokenResponse = crate::rest::read_json(response).await?;
    Ok(token.token)
}

pub async fn discord_auth_url(base_url: &str) -> Result<OauthStart> {
    let response = unauthenticated_client()?
        .get(format!(
            "{base_url}/auth/discord/url?client=desktop&verify=1"
        ))
        .send()
        .await?;
    crate::rest::read_json(response).await
}

pub async fn exchange_discord_code(
    base_url: &str,
    code: &str,
    state: &str,
    verifier: &str,
) -> Result<DiscordExchange> {
    let response = unauthenticated_client()?
        .post(format!("{base_url}/auth/discord/exchange"))
        .json(&serde_json::json!({ "code": code, "state": state, "verifier": verifier }))
        .send()
        .await?;
    crate::rest::read_json(response).await
}

pub async fn complete_connection(
    base_url: &str,
    callback: &ConnectionCallback,
    verifier: &str,
) -> Result<()> {
    let response = unauthenticated_client()?
        .post(format!("{base_url}/oauth/connections/complete"))
        .json(&CompleteConnectionRequest { callback, verifier })
        .send()
        .await?;
    crate::rest::ensure_success(response).await
}

pub async fn complete_discord_signup(
    base_url: &str,
    pending_id: &str,
    username: &str,
    global_name: Option<&str>,
    date_of_birth: &str,
    verifier: &str,
) -> Result<String> {
    let response = unauthenticated_client()?
        .post(format!("{base_url}/auth/discord/complete"))
        .json(&DiscordCompleteRequest {
            pending_id,
            username,
            global_name,
            date_of_birth,
            verifier,
        })
        .send()
        .await?;
    let token: TokenResponse = crate::rest::read_json(response).await?;
    Ok(token.token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_links_need_the_reset_path_and_a_token() {
        assert_eq!(reset_token("/reset?token=abc"), Some("abc".to_owned()));
        assert_eq!(
            reset_token("/reset?x=1&token=a%2Bb#top"),
            Some("a+b".to_owned())
        );
        assert_eq!(reset_token("/reset"), None);
        assert_eq!(reset_token("/reset?token="), None);
        assert_eq!(reset_token("/feed?token=abc"), None);
    }

    #[test]
    fn discord_exchange_results_parse_like_the_server_sends_them() {
        let parse = |json: &str| serde_json::from_str::<DiscordExchange>(json).unwrap();
        assert_eq!(
            parse(r#"{"result":"token","token":"abc","client":"desktop"}"#),
            DiscordExchange::Token {
                token: "abc".to_owned()
            }
        );
        assert_eq!(
            parse(r#"{"result":"pending","pendingId":"p1","client":"desktop"}"#),
            DiscordExchange::Pending {
                pending_id: "p1".to_owned()
            }
        );
        assert_eq!(
            parse(r#"{"result":"linked","client":"desktop"}"#),
            DiscordExchange::Linked
        );
        assert_eq!(
            parse(r#"{"result":"import","guildId":"42","client":"desktop"}"#),
            DiscordExchange::Import {
                guild_id: "42".to_owned()
            }
        );
        assert_eq!(
            parse(
                r#"{"result":"error","error":"email_exists","email":"a@b.c","client":"desktop"}"#
            ),
            DiscordExchange::Error {
                error: "email_exists".to_owned()
            }
        );
    }

    #[test]
    fn connection_requests_put_the_verifier_next_to_the_callback() {
        let callback = ConnectionCallback {
            state: "app-1".to_owned(),
            openid: BTreeMap::from([("openid.sig".to_owned(), "a+b=".to_owned())]),
            ..ConnectionCallback::default()
        };
        let request = CompleteConnectionRequest {
            callback: &callback,
            verifier: "secret",
        };
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            serde_json::json!({
                "state": "app-1",
                "openid": { "openid.sig": "a+b=" },
                "verifier": "secret",
            })
        );
    }

    fn valid_values() -> RegisterValues {
        RegisterValues {
            email: "someone@example.com".to_owned(),
            username: "someone".to_owned(),
            global_name: None,
            password: "Password1".to_owned(),
            confirm_password: "Password1".to_owned(),
            date_of_birth: "2000-01-15".to_owned(),
        }
    }

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()
    }

    #[test]
    fn register_validation_follows_the_zod_schema() {
        assert!(validate_register(&valid_values(), today()).is_empty());
        let short = RegisterValues {
            username: "a".to_owned(),
            ..valid_values()
        };
        assert_eq!(
            validate_register(&short, today()),
            vec![(
                RegisterField::Username,
                "Username must be at least 2 characters long".to_owned()
            )]
        );
        let reserved = RegisterValues {
            username: "Everyone".to_owned(),
            ..valid_values()
        };
        assert_eq!(
            validate_register(&reserved, today())[0].1,
            "\"Everyone\" is not allowed"
        );
        let mismatched = RegisterValues {
            confirm_password: "Password2".to_owned(),
            date_of_birth: "2020-01-01".to_owned(),
            ..valid_values()
        };
        assert_eq!(
            validate_register(&mismatched, today()),
            vec![
                (
                    RegisterField::ConfirmPassword,
                    "Passwords do not match".to_owned()
                ),
                (
                    RegisterField::DateOfBirth,
                    "You must be at least 13 years old to register".to_owned()
                ),
            ]
        );
        let weak_and_young = RegisterValues {
            password: "weak".to_owned(),
            date_of_birth: "2020-01-01".to_owned(),
            ..valid_values()
        };
        assert_eq!(validate_register(&weak_and_young, today()).len(), 1);
    }

    #[test]
    fn names_are_sanitized_like_the_validators() {
        assert_eq!(sanitize_name("  Bob😀  Smith\u{200B} "), "bob smith");
        assert_eq!(sanitize_display_text(" a <b>  c\\ "), "a b c");
        assert!(is_email("me@site.io"));
        assert!(!is_email("me@site"));
    }
}
