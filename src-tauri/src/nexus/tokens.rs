//! The sign-in kept between runs: the tokens (or the personal API key standing in for them until Nexus registers
//! Stroma) and the account details, as one entry in Windows' credential store (Credential Manager, "Stroma: Nexus
//! Mods"), which Windows encrypts for this Windows account. They never go into Stroma's files, so a workspace copied
//! or shared carries no sign-in, they are never logged or shown again, and they are sent nowhere but Nexus.

use serde::{Deserialize, Serialize};

use super::account::Account;
use crate::error::{Error, Result};

/// The credential store entry's service and user names.
const SERVICE: &str = "Stroma";
const ENTRY: &str = "Nexus Mods";

/// Renew the access token this long before it expires, so a request never goes out with one about to lapse.
const RENEW_BEFORE_SECS: u64 = 60;

/// The OAuth tokens.
#[derive(Clone, Serialize, Deserialize)]
pub struct Tokens {
    /// Sent with every API request.
    pub access: String,
    /// Gets a new access token when it expires.
    pub refresh: String,
    /// When the access token expires (seconds since 1970); 0 when Nexus didn't say.
    pub expires_at: u64,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokens").field("expires_at", &self.expires_at).finish_non_exhaustive()
        // (never the tokens)
    }
}

impl Tokens {
    /// Tokens from a token answer, expiring `expires_in` seconds from now.
    pub fn new(access: String, refresh: String, expires_in: Option<u64>) -> Self {
        Self { access, refresh, expires_at: expires_in.map_or(0, |secs| now() + secs) }
    }

    /// Whether the access token has expired or is about to (one with no known expiry is used until refused).
    pub fn expiring(&self) -> bool {
        self.expires_at != 0 && now() + RENEW_BEFORE_SECS >= self.expires_at
    }
}

/// How requests show Nexus who is asking.
#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Auth {
    /// Nexus's sign-in (OAuth): the tokens.
    #[serde(rename = "oauth")]
    OAuth(Tokens),
    /// A personal API key the user entered: the fallback until Nexus registers Stroma (docs/ROADMAP.md).
    ApiKey {
        /// The key.
        key: String,
    },
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OAuth(tokens) => f.debug_tuple("OAuth").field(tokens).finish(),
            Self::ApiKey { .. } => f.write_str("ApiKey"), // (never the key)
        }
    }
}

/// The sign-in: how requests are made, and who for.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// The tokens or the key.
    pub auth: Auth,
    /// The account, as read at sign-in.
    pub account: Account,
}

/// The kept sign-in, if any.
///
/// # Errors
///
/// When the credential store can't be read, or holds something that isn't a sign-in.
pub fn load() -> Result<Option<Session>> {
    match entry()?.get_password() {
        Ok(text) => {
            serde_json::from_str(&text).map(Some).map_err(|e| Error::nexus("reading the sign-in", e.to_string()))
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(store_error("reading the sign-in", &e)),
    }
}

/// Keeps the sign-in (replacing any before it).
///
/// # Errors
///
/// When the credential store refuses it.
pub fn save(session: &Session) -> Result<()> {
    let text = serde_json::to_string(session).map_err(|e| Error::nexus("keeping the sign-in", e.to_string()))?;
    entry()?.set_password(&text).map_err(|e| store_error("keeping the sign-in", &e))
}

/// Removes the kept sign-in (none is fine).
///
/// # Errors
///
/// When the credential store refuses.
pub fn delete() -> Result<()> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(store_error("removing the sign-in", &e)),
    }
}

fn entry() -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, ENTRY).map_err(|e| store_error("opening the credential store", &e))
}

fn store_error(action: &'static str, e: &keyring::Error) -> Error {
    Error::nexus(action, format!("Windows' credential store: {e}"))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry() {
        assert!(!Tokens::new("a".into(), "r".into(), Some(3600)).expiring());
        assert!(Tokens::new("a".into(), "r".into(), Some(30)).expiring());
        assert!(!Tokens::new("a".into(), "r".into(), None).expiring());
    }

    #[test]
    fn debug_never_shows_the_tokens() {
        let shown = format!("{:?}", Tokens::new("SECRET-A".into(), "SECRET-R".into(), Some(10)));
        assert!(!shown.contains("SECRET"));
        let key = Auth::ApiKey { key: "SECRET-K".into() };
        assert!(!format!("{key:?}").contains("SECRET"));
    }

    #[test]
    fn auth_round_trip() {
        let key = Auth::ApiKey { key: "k".into() };
        let text = serde_json::to_string(&key).expect("written");
        assert_eq!(text, r#"{"kind":"api-key","key":"k"}"#);
        assert!(matches!(serde_json::from_str(&text).expect("read"), Auth::ApiKey { key } if key == "k"));
        let oauth = serde_json::to_string(&Auth::OAuth(Tokens::new("a".into(), "r".into(), None))).expect("written");
        assert!(matches!(serde_json::from_str(&oauth).expect("read"), Auth::OAuth(t) if t.refresh == "r"));
    }
}
