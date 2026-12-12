//! Nexus Mods: the account, signed in through Nexus's own OAuth sign-in in the browser, and the API requests made
//! with it. Stroma never asks for, accepts or stores a personal API key (docs/ROADMAP.md, #32).
//!
//! - [`config`]: Nexus's addresses, the scopes, and Stroma's client id (set at build time once Nexus registers it).
//! - [`pkce`]: the sign-in's one-time secrets (PKCE verifier and challenge, the state).
//! - [`loopback`]: the redirect back from the browser, received on `127.0.0.1` at a port picked for that sign-in.
//! - [`oauth`]: the sign-in's address, and the token requests (code exchange, refresh, revoke).
//! - [`tokens`]: the tokens and the account details, kept in Windows' credential store, never in Stroma's files.
//! - [`account`]: who is signed in (name, picture, Premium), from Nexus's userinfo.
//! - [`client`]: the HTTP client every request goes through: Nexus's application headers, rate limits, 429s.
//! - [`nxm`]: "Mod Manager Download" links (`nxm://`), read into what they point at.
//! - [`lookup`]: which Nexus Mods file an archive is (its MD5, or the notes and name a download left), no sign-in.
//!
//! Nothing here runs by itself: every request answers something the user did (signing in, a link, a download, an
//! update check they asked for).

// (the API requests, nxm links and downloads are used by the next part of #10; this goes once they are)
#![allow(dead_code, reason = "the framework's request, link and download parts are wired up next (#10)")]

pub mod account;
pub mod client;
pub mod config;
pub mod lookup;
pub mod loopback;
pub mod nxm;
pub mod oauth;
pub mod pkce;
pub mod tokens;

use std::sync::Mutex;

use serde::Serialize;
use tokio::sync::oneshot;

use crate::error::{Error, Result};
use account::Account;
use client::Client;
use tokens::Session;

/// How long a sign-in waits for the browser to come back before it gives up.
const SIGN_IN_TIMEOUT: std::time::Duration = std::time::Duration::from_mins(10);

/// The Nexus Mods state of this run, kept by Tauri.
pub struct Nexus {
    client: Client,
    /// The signed-in account and its tokens (read from the credential store at start; `None` when signed out).
    session: Mutex<Option<Session>>,
    /// Ends the sign-in in progress, if any (the user closed the browser tab, or pressed Cancel).
    cancel: Mutex<Option<oneshot::Sender<()>>>,
}

/// What the interface shows about the account.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    /// Whether this build can sign in at all (it has Stroma's client id).
    pub available: bool,
    /// The signed-in account, if any.
    pub account: Option<Account>,
    /// A sign-in is waiting for the browser.
    pub signing_in: bool,
}

impl Nexus {
    /// The state at start: the account kept from the last sign-in, if any.
    ///
    /// # Errors
    ///
    /// When the HTTP client can't be built (no TLS backend): nothing Nexus-related can work then.
    pub fn new() -> Result<Self> {
        let session = match tokens::load() {
            Ok(session) => session,
            Err(e) => {
                log::warn!("Nexus Mods: the saved sign-in couldn't be read, signed out: {e}");
                None
            }
        };
        Ok(Self { client: Client::new()?, session: Mutex::new(session), cancel: Mutex::new(None) })
    }

    /// What the interface shows.
    pub fn view(&self) -> AccountView {
        AccountView {
            available: config::client_id().is_some(),
            account: lock(&self.session).as_ref().map(|s| s.account.clone()),
            signing_in: lock(&self.cancel).is_some(),
        }
    }

    /// Signs in: opens Nexus's sign-in page in the browser (through `open`) and waits for it to send the user back.
    /// The tokens and account are kept in the credential store; any earlier sign-in is replaced.
    ///
    /// # Errors
    ///
    /// When this build has no client id, a sign-in is already waiting, the browser can't be opened, the user
    /// declines or cancels, the wait times out, or Nexus refuses the code.
    pub async fn sign_in(&self, open: impl FnOnce(&str) -> Result<()>) -> Result<AccountView> {
        let client_id = config::client_id().ok_or_else(|| Error::nexus("signing in", config::NOT_REGISTERED))?;
        let (cancel_tx, cancel_rx) = oneshot::channel();
        {
            let mut cancel = lock(&self.cancel);
            if cancel.is_some() {
                return Err(Error::nexus("signing in", "a sign-in is already waiting for the browser"));
            }
            *cancel = Some(cancel_tx);
        }
        let result = self.sign_in_with(client_id, open, cancel_rx).await;
        lock(&self.cancel).take();
        match &result {
            Ok(()) => log::info!("Nexus Mods: signed in"),
            Err(e) => log::warn!("Nexus Mods: sign-in ended: {e}"),
        }
        result.map(|()| self.view())
    }

    async fn sign_in_with(
        &self,
        client_id: &str,
        open: impl FnOnce(&str) -> Result<()>,
        cancel: oneshot::Receiver<()>,
    ) -> Result<()> {
        let pkce = pkce::Pkce::new()?;
        let state = pkce::random_token()?;
        let callback = loopback::Callback::bind().await?;
        let redirect = callback.redirect_uri();
        open(&oauth::authorize_url(client_id, &redirect, &pkce, &state))?;
        let code = tokio::select! {
            code = callback.wait(&state) => code?,
            _ = cancel => return Err(Error::nexus("signing in", "cancelled")),
            () = tokio::time::sleep(SIGN_IN_TIMEOUT) => {
                return Err(Error::nexus("signing in", "the browser didn't come back within 10 minutes"));
            }
        };
        let tokens = oauth::exchange(&self.client, client_id, &code, &redirect, &pkce.verifier).await?;
        let account = account::fetch(&self.client, &tokens.access).await?;
        let session = Session { tokens, account };
        tokens::save(&session)?;
        *lock(&self.session) = Some(session);
        Ok(())
    }

    /// Ends the sign-in waiting for the browser, if any.
    pub fn cancel_sign_in(&self) {
        if let Some(cancel) = lock(&self.cancel).take() {
            // (the sign-in may have just finished: then there is no one left to tell)
            let _ = cancel.send(());
        }
    }

    /// Signs out: the tokens are revoked at Nexus (best effort) and removed from the credential store.
    ///
    /// # Errors
    ///
    /// When the credential store refuses to remove them.
    pub async fn sign_out(&self) -> Result<AccountView> {
        let session = lock(&self.session).take();
        if let (Some(session), Some(client_id)) = (session, config::client_id()) {
            if let Err(e) = oauth::revoke(&self.client, client_id, &session.tokens.refresh).await {
                log::warn!("Nexus Mods: signed out here, but Nexus didn't confirm the revoke: {e}");
            }
        }
        tokens::delete()?;
        log::info!("Nexus Mods: signed out");
        Ok(self.view())
    }

    /// A valid access token for an API request: refreshed (and saved) first when it has expired or is about to.
    ///
    /// # Errors
    ///
    /// When no one is signed in, or the refresh fails (the user then has to sign in again).
    pub async fn access_token(&self) -> Result<String> {
        let current = lock(&self.session).clone().ok_or_else(|| Error::nexus("a request", "not signed in"))?;
        if !current.tokens.expiring() {
            return Ok(current.tokens.access);
        }
        let client_id = config::client_id().ok_or_else(|| Error::nexus("a request", config::NOT_REGISTERED))?;
        let tokens = oauth::refresh(&self.client, client_id, &current.tokens.refresh).await?;
        let access = tokens.access.clone();
        let session = Session { tokens, account: current.account };
        tokens::save(&session)?;
        *lock(&self.session) = Some(session);
        Ok(access)
    }

    /// The HTTP client (for API requests made with [`Nexus::access_token`]).
    pub fn client(&self) -> &Client {
        &self.client
    }
}

/// Locks a mutex; a poisoned one is used as it is (every change is a whole value swapped in).
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
