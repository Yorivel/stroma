//! The HTTP client every Nexus request goes through. It sends the application headers Nexus asks for
//! (`Application-Name`, `Application-Version`), reads the rate limits from each API answer, and sends nothing
//! while a 429 asked to wait.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};

/// Why a request was refused (401): signed out at Nexus, or a wrong or old key. Checking a key typed in says it its
/// own way (`Nexus::use_api_key`).
pub const REFUSED: &str = "Nexus Mods didn't accept the sign-in or the API key";

/// The name Nexus sees.
const APP_NAME: &str = "Stroma";
/// How long a request may take before it is given up.
const TIMEOUT: Duration = Duration::from_secs(30);

/// What a request is signed with.
pub enum Credential {
    /// An OAuth access token (`Authorization: Bearer`).
    Bearer(String),
    /// A personal API key (Nexus's `apikey` header): the fallback until Nexus registers Stroma.
    ApiKey(String),
}

/// The rate limits as the last API answer gave them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Limits {
    /// Requests left this hour, if known.
    pub hourly_remaining: Option<u32>,
    /// Requests left today, if known.
    pub daily_remaining: Option<u32>,
}

/// The client.
pub struct Client {
    http: reqwest::Client,
    limits: Mutex<Limits>,
    /// No request before this (a 429's Retry-After).
    wait_until: Mutex<Option<Instant>>,
}

impl Client {
    /// A client with Stroma's headers.
    ///
    /// # Errors
    ///
    /// When the HTTP client can't be built.
    pub fn new() -> Result<Self> {
        let version = env!("CARGO_PKG_VERSION");
        let mut headers = HeaderMap::new();
        headers.insert("Application-Name", HeaderValue::from_static(APP_NAME));
        headers.insert("Application-Version", HeaderValue::from_static(version));
        let http = reqwest::Client::builder()
            .user_agent(format!("{APP_NAME}/{version} (Windows)"))
            .default_headers(headers)
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| Error::nexus("starting", e.to_string()))?;
        Ok(Self { http, limits: Mutex::new(Limits::default()), wait_until: Mutex::new(None) })
    }

    /// The rate limits as last seen.
    pub fn limits(&self) -> Limits {
        *lock(&self.limits)
    }

    /// GET, answered with JSON (signed when a credential is given).
    ///
    /// # Errors
    ///
    /// When the request can't be sent, waits for a limit, or is refused.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        action: &'static str,
        url: &str,
        credential: Option<&Credential>,
    ) -> Result<T> {
        let mut request = self.http.get(url);
        match credential {
            Some(Credential::Bearer(token)) => request = request.bearer_auth(token),
            Some(Credential::ApiKey(key)) => request = request.header("apikey", key),
            None => {}
        }
        self.send(action, request).await?.json().await.map_err(|e| Error::nexus(action, e.to_string()))
    }

    /// POST of JSON, answered with JSON (GraphQL).
    ///
    /// # Errors
    ///
    /// As [`Client::get_json`].
    pub async fn post_json<T: DeserializeOwned>(
        &self,
        action: &'static str,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<T> {
        self.send(action, self.http.post(url).json(body))
            .await?
            .json()
            .await
            .map_err(|e| Error::nexus(action, e.to_string()))
    }

    /// POST of a form, answered with JSON (the token endpoint).
    ///
    /// # Errors
    ///
    /// As [`Client::get_json`].
    pub async fn post_form<T: DeserializeOwned>(
        &self,
        action: &'static str,
        url: &str,
        form: &[(&str, &str)],
    ) -> Result<T> {
        self.send(action, self.http.post(url).form(form))
            .await?
            .json()
            .await
            .map_err(|e| Error::nexus(action, e.to_string()))
    }

    /// POST of a form whose answer has no body that matters (the revoke).
    ///
    /// # Errors
    ///
    /// As [`Client::get_json`].
    pub async fn post_form_empty(&self, action: &'static str, url: &str, form: &[(&str, &str)]) -> Result<()> {
        self.send(action, self.http.post(url).form(form)).await.map(drop)
    }

    /// A streamed GET (a file download; the caller reads the body in chunks).
    ///
    /// # Errors
    ///
    /// As [`Client::get_json`].
    pub async fn get_stream(&self, action: &'static str, url: &str) -> Result<Response> {
        self.send(action, self.http.get(url)).await
    }

    async fn send(&self, action: &'static str, request: RequestBuilder) -> Result<Response> {
        if let Some(until) = *lock(&self.wait_until) {
            let left = until.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                return Err(Error::nexus(
                    action,
                    format!("Nexus Mods asked to wait {} more minute(s)", left.as_secs().div_ceil(60)),
                ));
            }
        }
        let response = request.send().await.map_err(|e| Error::nexus(action, without_url(&e)))?;
        self.note_limits(&response);
        let status = response.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            // (held only as long as Nexus says; without a Retry-After, the next request finds out again)
            if let Some(secs) = header_u64(&response, "retry-after") {
                *lock(&self.wait_until) = Some(Instant::now() + Duration::from_secs(secs));
            }
            log::warn!("Nexus Mods: rate limit reached");
            return Err(Error::nexus(action, "Nexus Mods' request limit is reached; try again later"));
        }
        if status == StatusCode::UNAUTHORIZED {
            return Err(Error::nexus(action, REFUSED));
        }
        if !status.is_success() {
            return Err(Error::nexus(action, format!("Nexus Mods answered {status}")));
        }
        Ok(response)
    }

    /// Keeps the limits an API answer gives (`x-rl-hourly-remaining`, `x-rl-daily-remaining`), for the interface to
    /// show. Stroma doesn't predict the resets: a request past a limit gets Nexus's 429, whose Retry-After holds the
    /// next requests ([`Client::send`]).
    fn note_limits(&self, response: &Response) {
        let hourly = header_u64(response, "x-rl-hourly-remaining").and_then(|v| u32::try_from(v).ok());
        let daily = header_u64(response, "x-rl-daily-remaining").and_then(|v| u32::try_from(v).ok());
        if hourly.is_some() || daily.is_some() {
            *lock(&self.limits) = Limits { hourly_remaining: hourly, daily_remaining: daily };
        }
    }
}

fn header_u64(response: &Response, name: &str) -> Option<u64> {
    response.headers().get(name)?.to_str().ok()?.trim().parse().ok()
}

/// A request error's text without its address (download links carry keys in their query).
fn without_url(e: &reqwest::Error) -> String {
    let kind = if e.is_timeout() {
        "timed out"
    } else if e.is_connect() {
        "couldn't connect"
    } else {
        "the request failed"
    };
    kind.to_owned()
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
