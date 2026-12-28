//! The HTTP client every Nexus request goes through. It sends the application headers Nexus asks for
//! (`Application-Name`, `Application-Version`), reads the rate limits from each API answer, and sends nothing
//! while a 429 asked to wait.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{Error, Result};

/// Why a request was refused (401): signed out at Nexus, or a wrong or old key. Checking a key typed in says it its
/// own way (`Nexus::use_api_key`).
pub const REFUSED: &str = "Nexus Mods didn't accept the sign-in or the API key";

/// The name Nexus sees.
const APP_NAME: &str = "Stroma";
/// How long an API request may take before it is given up (a file's download has no such limit: [`Client::get_stream`]).
const TIMEOUT: Duration = Duration::from_secs(30);

/// What a request is signed with.
pub enum Credential {
    /// An OAuth access token (`Authorization: Bearer`).
    Bearer(String),
    /// A personal API key (Nexus's `apikey` header): the fallback until Nexus registers Stroma.
    ApiKey(String),
}

/// The rate limits as the last API answer gave them (its `x-rl-*` headers; none known before the first answer).
/// Nexus allows a number of requests a day and, once those are used, a number an hour.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    /// Requests left this hour, if known.
    pub hourly_remaining: Option<u32>,
    /// Requests an hour allows.
    pub hourly_limit: Option<u32>,
    /// When the hour's count starts again, as Nexus writes it.
    pub hourly_reset: Option<String>,
    /// Requests left today, if known.
    pub daily_remaining: Option<u32>,
    /// Requests a day allows.
    pub daily_limit: Option<u32>,
    /// When the day's count starts again, as Nexus writes it.
    pub daily_reset: Option<String>,
}

/// Told the limits each time an answer changes them (the interface's status bar item).
type LimitsWatch = Box<dyn Fn(&Limits) + Send + Sync>;

/// Told whether Nexus refuses the sign-in each time that changes (the account's badge).
type RefusedWatch = Box<dyn Fn(bool) + Send + Sync>;

/// The client.
pub struct Client {
    http: reqwest::Client,
    /// The one for files from download servers: no time limit on the whole, only on silence.
    files: reqwest::Client,
    limits: Mutex<Limits>,
    on_limits: std::sync::OnceLock<LimitsWatch>,
    /// The last signed request was refused (401), until one is accepted.
    refused: std::sync::atomic::AtomicBool,
    on_refused: std::sync::OnceLock<RefusedWatch>,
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
        let files = crate::net::client().map_err(|e| Error::nexus("starting", e.to_string()))?;
        Ok(Self {
            http,
            files,
            limits: Mutex::new(Limits::default()),
            on_limits: std::sync::OnceLock::new(),
            refused: std::sync::atomic::AtomicBool::new(false),
            on_refused: std::sync::OnceLock::new(),
            wait_until: Mutex::new(None),
        })
    }

    /// The rate limits as last seen.
    pub fn limits(&self) -> Limits {
        lock(&self.limits).clone()
    }

    /// Calls `watch` with the limits each time an answer changes them (one watch; a second is ignored).
    pub fn watch_limits(&self, watch: impl Fn(&Limits) + Send + Sync + 'static) {
        let _ = self.on_limits.set(Box::new(watch));
    }

    /// Whether Nexus refused the last signed request (a replaced or revoked key, an ended session).
    pub fn refused(&self) -> bool {
        self.refused.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Calls `watch` each time [`Client::refused`] changes (one watch; a second is ignored).
    pub fn watch_refused(&self, watch: impl Fn(bool) + Send + Sync + 'static) {
        let _ = self.on_refused.set(Box::new(watch));
    }

    /// Notes whether the sign-in was refused (a 401) or accepted (a signed request answered; signing out too).
    pub fn note_refused(&self, refused: bool) {
        if self.refused.swap(refused, std::sync::atomic::Ordering::Relaxed) != refused {
            if let Some(watch) = self.on_refused.get() {
                watch(refused);
            }
        }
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
        if credential.is_some() && !trusted(url) {
            return Err(Error::nexus(action, "a link to a server other than Nexus Mods' own"));
        }
        let request = signed(self.http.get(url), credential);
        let response = self.send(action, request).await?;
        if credential.is_some() {
            self.note_refused(false);
        }
        response.json().await.map_err(|e| Error::nexus(action, e.to_string()))
    }

    /// A signed request with a form, whose answer's body doesn't matter (tracking a mod: POST, untracking: DELETE).
    ///
    /// # Errors
    ///
    /// As [`Client::get_json`].
    pub async fn send_form(
        &self,
        action: &'static str,
        method: reqwest::Method,
        url: &str,
        credential: &Credential,
        form: &[(&str, &str)],
    ) -> Result<()> {
        if !trusted(url) {
            return Err(Error::nexus(action, "a link to a server other than Nexus Mods' own"));
        }
        self.send(action, signed(self.http.request(method, url), Some(credential)).form(form)).await?;
        self.note_refused(false);
        Ok(())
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
        credential: Option<&Credential>,
    ) -> Result<T> {
        if credential.is_some() && !trusted(url) {
            return Err(Error::nexus(action, "a link to a server other than Nexus Mods' own"));
        }
        self.send(action, signed(self.http.post(url), credential).json(body))
            .await?
            .json()
            .await
            .map_err(|e| Error::nexus(action, e.to_string()))
    }

    /// A query to Nexus's GraphQL API (`config::GRAPHQL`): its `data`, or its first error. Signed when a credential is
    /// given: the `viewer...` fields answer for that account.
    ///
    /// # Errors
    ///
    /// As [`Client::get_json`], and the query's own error.
    pub async fn graphql(
        &self,
        action: &'static str,
        query: &str,
        variables: serde_json::Value,
        credential: Option<&Credential>,
    ) -> Result<serde_json::Value> {
        let body = serde_json::json!({ "query": query, "variables": variables });
        let mut answer: serde_json::Value = self.post_json(action, super::config::GRAPHQL, &body, credential).await?;
        if let Some(message) = answer.pointer("/errors/0/message").and_then(|m| m.as_str()) {
            return Err(Error::nexus(action, message));
        }
        Ok(answer["data"].take())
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

    /// A streamed GET of a file from a download server, from byte `from` on (an HTTP range: the rest of a download cut
    /// short; a server that can't do ranges answers 200 with the whole file). It takes as long as the connection needs
    /// and is given up only when the server goes silent (`net::client`); it is no API request, so it doesn't touch the
    /// rate limits.
    ///
    /// # Errors
    ///
    /// When the server can't be reached or doesn't answer with the file.
    pub async fn get_stream(&self, action: &'static str, url: &str, from: u64) -> Result<Response> {
        let mut request = self.files.get(url);
        if from > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={from}-"));
        }
        let response = request.send().await.map_err(|e| Error::nexus(action, without_url(&e)))?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::nexus(action, format!("the download server answered {status}")));
        }
        Ok(response)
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
        log::debug!("Nexus Mods is asked: {action}");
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
            self.note_refused(true);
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
        let count = |name| header_u64(response, name).and_then(|v| u32::try_from(v).ok());
        let text = |name| response.headers().get(name).and_then(|v| v.to_str().ok()).map(|v| v.trim().to_owned());
        let limits = Limits {
            hourly_remaining: count("x-rl-hourly-remaining"),
            hourly_limit: count("x-rl-hourly-limit"),
            hourly_reset: text("x-rl-hourly-reset"),
            daily_remaining: count("x-rl-daily-remaining"),
            daily_limit: count("x-rl-daily-limit"),
            daily_reset: text("x-rl-daily-reset"),
        };
        if limits.hourly_remaining.is_none() && limits.daily_remaining.is_none() {
            return;
        }
        let changed = {
            let mut kept = lock(&self.limits);
            let changed = *kept != limits;
            *kept = limits.clone();
            changed
        };
        if let Some(watch) = self.on_limits.get().filter(|_| changed) {
            watch(&limits);
        }
    }
}

/// Whether a request signed with the account's credential may go to `url`: Nexus's API and account servers, over
/// HTTPS. A link built from an answer that names another server (or hides one behind `user@`) never gets it.
fn trusted(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && matches!(u.host_str(), Some("api.nexusmods.com" | "users.nexusmods.com"))
    })
}

/// A request signed with `credential` (an access token, or the personal key in Nexus's `apikey` header).
fn signed(request: RequestBuilder, credential: Option<&Credential>) -> RequestBuilder {
    match credential {
        Some(Credential::Bearer(token)) => request.bearer_auth(token),
        Some(Credential::ApiKey(key)) => request.header("apikey", key),
        None => request,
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

#[cfg(test)]
mod tests {
    #[test]
    fn signs_only_requests_to_nexus_own_servers() {
        use super::trusted;
        assert!(trusted("https://api.nexusmods.com/v1/users/validate.json"));
        assert!(trusted(super::super::config::USERINFO));
        assert!(!trusted("https://api.nexusmods.com@evil.example/v1"));
        assert!(!trusted("https://api.nexusmods.com.evil.example/v1"));
        assert!(!trusted("http://api.nexusmods.com/v1"));
        assert!(!trusted("https://cf-files.nexusmods.com/file.zip"));
    }

    use super::*;
    use std::sync::{Arc, Mutex as StdMutex};

    #[test]
    fn a_refusal_is_told_once_and_cleared_by_an_accepted_request() {
        let client = Client::new().unwrap();
        let told = Arc::new(StdMutex::new(Vec::new()));
        let seen = told.clone();
        client.watch_refused(move |refused| seen.lock().unwrap().push(refused));
        client.note_refused(true);
        client.note_refused(true);
        assert!(client.refused());
        client.note_refused(false);
        client.note_refused(false);
        assert!(!client.refused());
        assert_eq!(*told.lock().unwrap(), [true, false]);
    }
}
