mod loopback;
mod minecraft;
mod oauth;
mod session;
mod xbox;

use std::time::Duration;

use serde::Serialize;
use ts_rs::TS;

pub use loopback::LoginPage;
pub use session::{
    BrowserLoginInfo, DeviceCodeInfo, LoginEvent, LoginListener, LoginStatus, MicrosoftAuth,
};

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub oauth: String,
    pub xbl: String,
    pub xsts: String,
    pub minecraft: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            oauth: "https://login.microsoftonline.com/consumers/oauth2/v2.0".into(),
            xbl: "https://user.auth.xboxlive.com/user/authenticate".into(),
            xsts: "https://xsts.auth.xboxlive.com/xsts/authorize".into(),
            minecraft: "https://api.minecraftservices.com".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AuthFailure {
    NotConfigured,
    Declined,
    Expired,
    NoXboxAccount,
    XboxBanned,
    XboxTermsNotAccepted,
    OnlinePlayRestricted,
    ChildAccount,
    RegionUnavailable,
    AdultVerificationRequired,
    AppNotApproved,
    NoMinecraftProfile,
    SessionExpired,
    FixedAccountMissing,
    MultiplayerNotAllowed,
    MultiplayerBanned,
    RateLimited,
    Service,
}

impl AuthFailure {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotConfigured => "auth_not_configured",
            Self::Declined => "auth_declined",
            Self::Expired => "auth_expired",
            Self::NoXboxAccount => "auth_no_xbox_account",
            Self::XboxBanned => "auth_xbox_banned",
            Self::XboxTermsNotAccepted => "auth_xbox_terms",
            Self::OnlinePlayRestricted => "auth_online_restricted",
            Self::ChildAccount => "auth_child_account",
            Self::RegionUnavailable => "auth_region_unavailable",
            Self::AdultVerificationRequired => "auth_adult_verification",
            Self::AppNotApproved => "auth_app_not_approved",
            Self::NoMinecraftProfile => "auth_no_minecraft_profile",
            Self::SessionExpired => "auth_session_expired",
            Self::FixedAccountMissing => "auth_fixed_account_missing",
            Self::MultiplayerNotAllowed => "auth_multiplayer_disabled",
            Self::MultiplayerBanned => "auth_multiplayer_banned",
            Self::RateLimited => "auth_rate_limited",
            Self::Service => "auth_service",
        }
    }

    pub fn error(self, message: impl Into<String>) -> crate::CoreError {
        crate::CoreError::Auth {
            reason: self,
            message: message.into(),
        }
    }
}

const MAX_RETRY_AFTER: Duration = Duration::from_secs(10);
const SERVER_ERROR_RETRY: Duration = Duration::from_secs(1);

async fn send_with_retry(
    url: &str,
    request: impl Fn() -> reqwest::RequestBuilder,
) -> crate::CoreResult<(u16, Vec<u8>)> {
    let response = request()
        .send()
        .await
        .map_err(|source| crate::net::http_error(url, source))?;
    let Some(wait) = retry_delay(&response) else {
        return read_body(url, response).await;
    };
    tracing::warn!(
        %url,
        status = response.status().as_u16(),
        wait_secs = wait.as_secs(),
        "retrying a sign-in request once"
    );
    drop(response);
    tokio::time::sleep(wait).await;
    let response = request()
        .send()
        .await
        .map_err(|source| crate::net::http_error(url, source))?;
    read_body(url, response).await
}

fn retry_delay(response: &reqwest::Response) -> Option<Duration> {
    let status = response.status();
    if status.is_server_error() {
        return Some(SERVER_ERROR_RETRY);
    }
    if status != reqwest::StatusCode::TOO_MANY_REQUESTS {
        return None;
    }
    response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(Duration::from_secs)
        .filter(|wait| *wait <= MAX_RETRY_AFTER)
}

fn rate_limited(service: &str) -> crate::CoreError {
    AuthFailure::RateLimited.error(format!(
        "{service} answered with HTTP 429 (too many requests)"
    ))
}

async fn read_body(url: &str, response: reqwest::Response) -> crate::CoreResult<(u16, Vec<u8>)> {
    let status = response.status().as_u16();
    let body = response
        .bytes()
        .await
        .map_err(|source| crate::net::http_error(url, source))?;
    Ok((status, body.to_vec()))
}

fn parse<T: serde::de::DeserializeOwned>(url: &str, body: &[u8]) -> crate::CoreResult<T> {
    serde_json::from_slice(body)
        .map_err(|err| AuthFailure::Service.error(format!("unexpected response from {url}: {err}")))
}
