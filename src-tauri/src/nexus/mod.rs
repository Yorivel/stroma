//! Nexus Mods: the account, signed in through Nexus's own OAuth sign-in in the browser, and the API requests made
//! with it. Until Nexus registers Stroma (and so OAuth works), a personal API key the user enters stands in for the
//! sign-in: kept in the credential store like the tokens, never shown again (docs/ROADMAP.md, #32).
//!
//! - [`config`]: Nexus's addresses, the scopes, and Stroma's client id (set at build time once Nexus registers it).
//! - [`pkce`]: the sign-in's one-time secrets (PKCE verifier and challenge, the state).
//! - [`loopback`]: the redirect back from the browser, received on `127.0.0.1` at a port picked for that sign-in.
//! - [`oauth`]: the sign-in's address, and the token requests (code exchange, refresh, revoke).
//! - [`tokens`]: the tokens and the account details, kept in Windows' credential store, never in Stroma's files.
//! - [`account`]: who is signed in (name, picture, Premium), from Nexus's userinfo.
//! - [`adult`]: whether the account shows adult content on Nexus Mods; Stroma hides it otherwise.
//! - [`client`]: the HTTP client every request goes through: Nexus's application headers, rate limits, 429s.
//! - [`nxm`]: "Mod Manager Download" links (`nxm://`), read into what they point at.
//! - [`lookup`]: which Nexus Mods file an archive is (its MD5, or the notes and name a download left), no sign-in.
//! - [`pages`]: mod pages' names, summaries and pictures for the Downloads view, no sign-in.
//! - [`files`]: mod pages' files (changelogs) and whether an installed file has an update, no sign-in.
//! - [`tracked`]: the account's tracked mods, and tracking or untracking one.
//! - [`endorsements`]: the account's endorsements, and endorsing or abstaining.
//! - [`browse`]: the Nexus Mods tab's lists of a game's mods, a page at a time (#87).
//! - [`history`]: what the account downloaded for each game, kept by Stroma (#108).
//!
//! Nothing here runs by itself: every request answers something the user did (signing in, a link, a download, an
//! update check they asked for).

pub mod account;
pub mod adult;
pub mod browse;
pub mod client;
pub mod collections;
pub mod config;
pub mod download;
pub mod endorsements;
pub mod files;
pub mod games;
pub mod history;
pub mod lookup;
pub mod loopback;
pub mod nxm;
pub mod oauth;
pub mod pages;
pub mod pictures;
pub mod pkce;
pub mod tokens;
pub mod tracked;

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Serialize;
use tokio::sync::oneshot;

use crate::error::{Error, Result};
use account::Account;
use client::{Client, Credential};
use tokens::{Auth, Session};

/// How long a sign-in waits for the browser to come back before it gives up.
const SIGN_IN_TIMEOUT: std::time::Duration = std::time::Duration::from_mins(10);
/// Why a sign-in ended when its Cancel was chosen (not an error: the account stays as it was).
const CANCELLED: &str = "cancelled";

/// The Nexus Mods state of this run, kept by Tauri.
pub struct Nexus {
    client: Client,
    /// The signed-in account and its tokens (read from the credential store at start; `None` when signed out).
    session: Mutex<Option<Session>>,
    /// Ends the sign-in in progress, if any (the user closed the browser tab, or pressed Cancel).
    cancel: Mutex<Option<oneshot::Sender<()>>>,
    /// The mod pages read this run, by game and page id.
    pages: Mutex<HashMap<(String, u64), pages::Page>>,
    /// Their files read this run, by Nexus's game number and page id.
    files: Mutex<HashMap<(u64, u64), Vec<files::ModFile>>>,
    /// The account's tracked mods and endorsements, read once a run: each read is a request of the account's own
    /// allowance (#47). Stroma's own track / endorse change them here; they are read again only when asked.
    lists: Mutex<Lists>,
    /// Whoever wants a list that is being read waits for that read instead of asking for it too.
    reading: Reading,
    /// The pages' small pictures on their way.
    pictures: pictures::Loading,
}

/// One read of each of the account's lists at a time.
#[derive(Default)]
struct Reading {
    tracked: tokio::sync::Mutex<()>,
    endorsements: tokio::sync::Mutex<()>,
}

/// The account's lists as read this run (None: not read yet).
#[derive(Default)]
struct Lists {
    /// Counts up with each account: a read that began for another one isn't kept.
    account: u64,
    tracked: Option<Vec<tracked::Tracked>>,
    endorsements: Option<Vec<endorsements::Endorsement>>,
}

/// What the interface shows about the account.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // (four separate facts the interface shows, not one state)
pub struct AccountView {
    /// Whether this build can sign in at all (it has Stroma's client id).
    pub available: bool,
    /// The signed-in account, if any.
    pub account: Option<Account>,
    /// A sign-in is waiting for the browser.
    pub signing_in: bool,
    /// The account was added with a personal API key (not Nexus's sign-in).
    pub api_key: bool,
    /// Nexus refused the kept sign-in (a replaced or revoked key, an ended session): the account's badge asks to sign
    /// in again. It stays kept until the user does, or signs out.
    pub refused: bool,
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
        Ok(Self {
            client: Client::new()?,
            session: Mutex::new(session),
            cancel: Mutex::new(None),
            pages: Mutex::new(HashMap::new()),
            files: Mutex::new(HashMap::new()),
            lists: Mutex::new(Lists::default()),
            reading: Reading::default(),
            pictures: pictures::Loading::default(),
        })
    }

    /// The API's limits as the last answer gave them.
    pub fn limits(&self) -> client::Limits {
        self.client.limits()
    }

    /// Calls `watch` each time Nexus starts or stops refusing the sign-in.
    pub fn watch_refused(&self, watch: impl Fn(bool) + Send + Sync + 'static) {
        self.client.watch_refused(watch);
    }

    /// Calls `watch` with the API's limits each time an answer changes them.
    pub fn watch_limits(&self, watch: impl Fn(&client::Limits) + Send + Sync + 'static) {
        self.client.watch_limits(watch);
    }

    /// What the interface shows about the account.
    pub fn view(&self) -> AccountView {
        // (the session read once: a second lock while the first is held would wait forever)
        let (account, api_key) = lock(&self.session)
            .as_ref()
            .map_or((None, false), |s| (Some(s.account.clone()), matches!(s.auth, Auth::ApiKey { .. })));
        AccountView {
            available: config::client_id().is_some(),
            refused: account.is_some() && self.client.refused(),
            account,
            signing_in: lock(&self.cancel).is_some(),
            api_key,
        }
    }

    /// Signs in with a personal API key: Nexus checks it and says whose it is, then it is kept in the credential store
    /// (any earlier sign-in is replaced).
    ///
    /// # Errors
    ///
    /// When the key is empty, Nexus refuses it or can't be reached, or the credential store refuses it.
    pub async fn use_api_key(&self, key: &str) -> Result<AccountView> {
        let key = key.trim();
        if key.is_empty() {
            return Err(Error::nexus("checking the API key", "no key was entered"));
        }
        let account = account::fetch_with_key(&self.client, key).await.map_err(|e| match e {
            Error::Nexus { action, reason } if reason == client::REFUSED => {
                Error::nexus(action, "this key wasn't accepted; copy the whole Personal API Key and paste it again")
            }
            e => e,
        })?;
        let session = Session { auth: Auth::ApiKey { key: key.to_owned() }, account };
        tokens::save(&session)?;
        *lock(&self.session) = Some(session);
        self.forget_lists(); // (another account's, maybe)
        log::info!("Nexus Mods: signed in with a personal API key");
        Ok(self.view())
    }

    /// Checks the kept sign-in with Nexus (at start, once): the account as Nexus has it now (its name, Premium or not)
    /// replaces the kept one, and the answer brings the API's limits.
    ///
    /// # Errors
    ///
    /// When no one is signed in, Nexus can't be reached, or it refuses the sign-in ([`client::REFUSED`]: a replaced
    /// or revoked key, an ended session; the sign-in stays kept until the user signs in again or out).
    pub async fn refresh(&self) -> Result<AccountView> {
        let account = match self.credential().await? {
            Credential::ApiKey(key) => account::fetch_with_key(&self.client, &key).await?,
            Credential::Bearer(token) => account::fetch(&self.client, &token).await?,
        };
        let changed = {
            let mut session = lock(&self.session);
            match session.as_mut() {
                Some(s) if s.account != account => {
                    s.account = account;
                    Some(s.clone())
                }
                _ => None,
            }
        };
        if let Some(session) = changed {
            tokens::save(&session)?;
            log::info!("Nexus Mods: the account changed since the sign-in (name or Premium)");
        }
        Ok(self.view())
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
        match result {
            Ok(()) => log::info!("Nexus Mods: signed in"),
            Err(Error::Nexus { reason, .. }) if reason == CANCELLED => log::info!("Nexus Mods: sign-in cancelled"),
            Err(e) => {
                log::warn!("Nexus Mods: sign-in ended: {e}");
                return Err(e);
            }
        }
        Ok(self.view())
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
            _ = cancel => return Err(Error::nexus("signing in", CANCELLED)),
            () = tokio::time::sleep(SIGN_IN_TIMEOUT) => {
                return Err(Error::nexus("signing in", "the browser didn't come back within 10 minutes"));
            }
        };
        let tokens = oauth::exchange(&self.client, client_id, &code, &redirect, &pkce.verifier).await?;
        let account = account::fetch(&self.client, &tokens.access).await?;
        let session = Session { auth: Auth::OAuth(tokens), account };
        tokens::save(&session)?;
        *lock(&self.session) = Some(session);
        self.forget_lists(); // (another account's, maybe)
        Ok(())
    }

    /// Ends the sign-in waiting for the browser, if any.
    pub fn cancel_sign_in(&self) {
        if let Some(cancel) = lock(&self.cancel).take() {
            // (the sign-in may have just finished: then there is no one left to tell)
            let _ = cancel.send(());
        }
    }

    /// Signs out: the tokens are revoked at Nexus (best effort; a personal key can't be) and removed from the
    /// credential store.
    ///
    /// # Errors
    ///
    /// When the credential store refuses to remove them.
    pub async fn sign_out(&self) -> Result<AccountView> {
        let session = lock(&self.session).take();
        if let (Some(Session { auth: Auth::OAuth(tokens), .. }), Some(client_id)) = (session, config::client_id()) {
            if let Err(e) = oauth::revoke(&self.client, client_id, &tokens.refresh).await {
                log::warn!("Nexus Mods: signed out here, but Nexus didn't confirm the revoke: {e}");
            }
        }
        tokens::delete()?;
        self.forget_lists();
        self.client.note_refused(false);
        log::info!("Nexus Mods: signed out");
        Ok(self.view())
    }

    /// What an API request is signed with: the personal key, or a valid access token (refreshed and saved first
    /// when it has expired or is about to).
    ///
    /// # Errors
    ///
    /// When no one is signed in, or the refresh fails (the user then has to sign in again).
    pub async fn credential(&self) -> Result<Credential> {
        let current = lock(&self.session).clone().ok_or_else(|| Error::nexus("a request", "not signed in"))?;
        let tokens = match current.auth {
            Auth::ApiKey { key } => return Ok(Credential::ApiKey(key)),
            Auth::OAuth(tokens) if !tokens.expiring() => return Ok(Credential::Bearer(tokens.access)),
            Auth::OAuth(tokens) => tokens,
        };
        let client_id = config::client_id().ok_or_else(|| Error::nexus("a request", config::NOT_REGISTERED))?;
        let tokens = oauth::refresh(&self.client, client_id, &tokens.refresh).await?;
        let access = tokens.access.clone();
        let session = Session { auth: Auth::OAuth(tokens), account: current.account };
        tokens::save(&session)?;
        *lock(&self.session) = Some(session);
        Ok(Credential::Bearer(access))
    }

    /// The signed-in account's number on Nexus Mods; none: no one is signed in. A sign-in kept by Stroma 0.65 or before
    /// doesn't have it yet: Nexus is asked once.
    ///
    /// # Errors
    ///
    /// When Nexus has to be asked and can't be reached or refuses.
    pub async fn account_id(&self) -> Result<Option<String>> {
        let known = || lock(&self.session).as_ref().map(|s| s.account.id.clone());
        match known() {
            None => Ok(None),
            Some(Some(id)) => Ok(Some(id)),
            Some(None) => {
                self.refresh().await?;
                Ok(known().flatten())
            }
        }
    }

    /// The name of a page read this run, without asking Nexus.
    pub fn page_name(&self, domain: &str, id: u64) -> Option<String> {
        lock(&self.pages).get(&(domain.to_owned(), id)).map(|p| p.name.clone())
    }

    /// The pages of `ids` on `domain`'s game: those read this run as they were, the rest (all of them when `fresh`)
    /// asked of Nexus. Pages Nexus doesn't know are left out.
    ///
    /// # Errors
    ///
    /// When Nexus can't be reached or refuses (the pages read before stay).
    pub async fn pages(&self, domain: &str, ids: &[u64], fresh: bool) -> Result<Vec<pages::Page>> {
        let key = |id: u64| (domain.to_owned(), id);
        let wanted: Vec<u64> = {
            let known = lock(&self.pages);
            ids.iter().copied().filter(|&id| fresh || !known.contains_key(&key(id))).collect()
        };
        if !wanted.is_empty() {
            let read = pages::fetch(&self.client, domain, &wanted).await?;
            let mut known = lock(&self.pages);
            known.extend(read.into_iter().map(|page| (key(page.mod_id), page)));
        }
        let known = lock(&self.pages);
        Ok(ids.iter().filter_map(|&id| known.get(&key(id)).cloned()).collect())
    }

    /// The files of each page in `ids` on Nexus's game `game_id`: those read this run as they were, the rest (all
    /// of them when `fresh`) asked of Nexus.
    ///
    /// # Errors
    ///
    /// When Nexus can't be reached or refuses (the files read before stay).
    pub async fn files(&self, game_id: u64, ids: &[u64], fresh: bool) -> Result<HashMap<u64, Vec<files::ModFile>>> {
        let wanted: Vec<u64> = {
            let known = lock(&self.files);
            ids.iter().copied().filter(|&id| fresh || !known.contains_key(&(game_id, id))).collect()
        };
        if !wanted.is_empty() {
            let read = files::fetch(&self.client, game_id, &wanted).await?;
            lock(&self.files).extend(read.into_iter().map(|(id, files)| ((game_id, id), files)));
        }
        let known = lock(&self.files);
        Ok(ids.iter().filter_map(|&id| known.get(&(game_id, id)).map(|f| (id, f.clone()))).collect())
    }

    /// Someone else is signed in, or no one.
    fn forget_lists(&self) {
        let mut lists = lock(&self.lists);
        *lists = Lists { account: lists.account + 1, ..Lists::default() };
    }

    /// The account's tracked mods: as read earlier this run, else (or when `fresh`) asked of Nexus.
    ///
    /// # Errors
    ///
    /// When no one is signed in, or Nexus can't be reached or refuses.
    pub async fn tracked(&self, fresh: bool) -> Result<Vec<tracked::Tracked>> {
        let _turn = self.reading.tracked.lock().await;
        if let Some(known) = lock(&self.lists).tracked.clone().filter(|_| !fresh) {
            return Ok(known);
        }
        let account = lock(&self.lists).account;
        let read = tracked::fetch(&self.client, &self.credential().await?).await?;
        let mut lists = lock(&self.lists);
        if lists.account == account {
            lists.tracked = Some(read.clone());
        }
        Ok(read)
    }

    /// Tracks or untracks a mod, and the list read this run follows (no request to read it again).
    ///
    /// # Errors
    ///
    /// When no one is signed in, or Nexus can't be reached or refuses.
    pub async fn track(&self, domain: &str, mod_id: u64, track: bool) -> Result<()> {
        tracked::set(&self.client, &self.credential().await?, domain, mod_id, track).await?;
        if let Some(list) = &mut lock(&self.lists).tracked {
            list.retain(|t| !(t.mod_id == mod_id && t.domain_name == domain));
            if track {
                list.push(tracked::Tracked { mod_id, domain_name: domain.to_owned() });
            }
        }
        Ok(())
    }

    /// The account's endorsements: as read earlier this run, else (or when `fresh`) asked of Nexus.
    ///
    /// # Errors
    ///
    /// When no one is signed in, or Nexus can't be reached or refuses.
    pub async fn endorsements(&self, fresh: bool) -> Result<Vec<endorsements::Endorsement>> {
        let _turn = self.reading.endorsements.lock().await;
        if let Some(known) = lock(&self.lists).endorsements.clone().filter(|_| !fresh) {
            return Ok(known);
        }
        let account = lock(&self.lists).account;
        let read = endorsements::fetch(&self.client, &self.credential().await?).await?;
        let mut lists = lock(&self.lists);
        if lists.account == account {
            lists.endorsements = Some(read.clone());
        }
        Ok(read)
    }

    /// Endorses a mod (or abstains), and the list read this run follows.
    ///
    /// # Errors
    ///
    /// When no one is signed in, or Nexus can't be reached or refuses.
    pub async fn endorse(&self, domain: &str, mod_id: u64, version: Option<&str>, endorse: bool) -> Result<()> {
        endorsements::set(&self.client, &self.credential().await?, domain, mod_id, version, endorse).await?;
        if let Some(list) = &mut lock(&self.lists).endorsements {
            list.retain(|e| !(e.mod_id == mod_id && e.domain_name == domain));
            let status = if endorse { "Endorsed" } else { "Abstained" };
            list.push(endorsements::Endorsement { mod_id, domain_name: domain.to_owned(), status: status.into() });
        }
        Ok(())
    }

    /// The HTTP client (for API requests made with [`Nexus::credential`]).
    pub fn client(&self) -> &Client {
        &self.client
    }
}

/// Locks a mutex; a poisoned one is used as it is (every change is a whole value swapped in).
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Forgets the saved sign-in without asking Nexus (the uninstaller's "Remove Settings and Sign-In": no network then).
///
/// # Errors
///
/// When the credential store refuses to remove it.
pub fn forget_sign_in() -> Result<()> {
    tokens::delete()
}
