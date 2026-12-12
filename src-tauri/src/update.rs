//! Updates, as VS Code's (issue #27; `platform/update/electron-main/abstractUpdateService.ts`, `updateService.win32.ts`,
//! `contrib/update/browser/update.ts`), for a Stroma.exe that is its own installer:
//!
//! - **When:** `update-mode` in Settings.toml (VS Code's `update.mode`): `default` checks 30 s after start-up and then
//!   every hour, `start` once 30 s after start-up, `manual` only on "Check for Updates...", `none` never.
//! - **What:** the release's `latest.json` (written by `tools/release/release.py`): its version, the exe's
//!   address and the exe's signature. A newer version is downloaded in the background into `Stroma\System\Updates\`
//!   (as VS Code's Windows background updates), and its signature checked against [`PUBLIC_KEY`] (the minisign key
//!   Tauri's signer made; its private half never leaves the release PC): an exe that doesn't match is deleted.
//! - **Restart to Update:** the running exe is renamed to `<name>.old.exe` (Windows lets a running exe be renamed),
//!   the new one put in its place, the window closed as usual, and the new exe started once this one has quit. Its
//!   start-up removes the old copy ([`clean_up`]).
//!
//! The interface follows the state through `update-state` events ([`UpdateState`]).
//!
//! Development builds look for no updates unless [`ENDPOINT_VAR`] names a `latest.json` (the release test does).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{Error, Result};
use crate::workspace::settings::UpdateMode;

/// Where releases are announced: the newest release's `latest.json`.
const ENDPOINT: &str = "https://github.com/Yorivel/stroma/releases/latest/download/latest.json";

/// Another `latest.json` to read (the release test's local server); also lets development builds look for updates.
pub const ENDPOINT_VAR: &str = "STROMA_UPDATE_URL";

/// The public half of the key updates are signed with (Tauri's signer: base64 of a minisign public key file).
const PUBLIC_KEY: &str = include_str!("../update-key.pub");

/// How long after start-up the first check waits, and between checks in `default` mode (VS Code's 30 s and 1 h).
const FIRST_CHECK: Duration = Duration::from_secs(30);
const EVERY: Duration = Duration::from_hours(1);

/// Where updates stand, as the interface shows them (VS Code's `StateType`, the ones Stroma has).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum UpdateState {
    /// Nothing to do (no update, or updates are off).
    None,
    /// Looking for one ("Checking for Updates...").
    Checking,
    /// A newer version exists, not downloaded yet (its download failed, or was never started).
    Available {
        /// Its version.
        version: String,
    },
    /// Downloading it.
    Downloading {
        /// Its version.
        version: String,
        /// How far, 0 to 100.
        progress: u8,
    },
    /// Downloaded and checked: "Restart to Update".
    Ready {
        /// Its version.
        version: String,
    },
    /// Putting it in place and restarting.
    Restarting,
}

/// A release's `latest.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Manifest {
    /// Its version, `major.minor.patch`.
    pub version: String,
    /// The exe's address.
    pub url: String,
    /// The exe's signature (Tauri's signer: base64 of a minisign signature file).
    pub signature: String,
}

/// The update service: its state, where things go, and the exe to start after quitting.
pub struct Updater {
    state: Mutex<UpdateState>,
    /// What the newest check found.
    found: Mutex<Option<Manifest>>,
    /// `latest.json`'s address; None: no updates in this build.
    endpoint: Option<String>,
    /// `Stroma\System\Updates\`.
    folder: PathBuf,
    /// The exe to start once this one has quit (set by Restart to Update).
    relaunch: Mutex<Option<PathBuf>>,
    http: reqwest::Client,
}

impl Updater {
    /// The service for a workspace whose updates go into `folder`.
    pub fn new(folder: PathBuf) -> Result<Self> {
        let endpoint =
            std::env::var(ENDPOINT_VAR).ok().or_else(|| (!cfg!(debug_assertions)).then(|| ENDPOINT.to_owned()));
        let http = reqwest::Client::builder()
            .user_agent(format!("Stroma/{} (Windows)", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_mins(10))
            .build()
            .map_err(|e| Error::update("starting", e.to_string()))?;
        Ok(Self {
            state: Mutex::new(UpdateState::None),
            found: Mutex::new(None),
            endpoint,
            folder,
            relaunch: Mutex::new(None),
            http,
        })
    }

    /// The state now.
    pub fn state(&self) -> UpdateState {
        lock(&self.state).clone()
    }

    /// Whether this build looks for updates at all.
    pub fn enabled(&self) -> bool {
        self.endpoint.is_some()
    }

    fn set(&self, app: &AppHandle, state: UpdateState) {
        *lock(&self.state) = state.clone();
        let _ = app.emit("update-state", state);
    }

    /// Looks for a newer version; found, downloads it (in the background, as VS Code's on Windows). Whether one was
    /// found. Does nothing while an update is already on its way.
    pub async fn check(&self, app: &AppHandle) -> Result<bool> {
        let Some(endpoint) = &self.endpoint else { return Ok(false) };
        if !matches!(self.state(), UpdateState::None) {
            return Ok(true);
        }
        self.set(app, UpdateState::Checking);
        let manifest = match self.fetch(endpoint).await {
            Ok(m) => m,
            Err(e) => {
                self.set(app, UpdateState::None);
                return Err(e);
            }
        };
        if !is_newer(&manifest.version, env!("CARGO_PKG_VERSION")) {
            log::info!("no update: {} is the newest", manifest.version);
            self.set(app, UpdateState::None);
            return Ok(false);
        }
        log::info!("update available: {}", manifest.version);
        let version = manifest.version.clone();
        *lock(&self.found) = Some(manifest);
        self.set(app, UpdateState::Available { version });
        if let Err(e) = self.download(app).await {
            log::warn!("{}", e.log_line());
        }
        Ok(true)
    }

    async fn fetch(&self, endpoint: &str) -> Result<Manifest> {
        let fail = |e: reqwest::Error| Error::update("checking", e.without_url().to_string());
        let response = self.http.get(endpoint).send().await.map_err(fail)?.error_for_status().map_err(fail)?;
        response.json::<Manifest>().await.map_err(fail)
    }

    /// Downloads the version found into `Stroma\System\Updates\` and checks its signature: then Ready. One already
    /// there (an earlier run's) is only checked again.
    pub async fn download(&self, app: &AppHandle) -> Result<()> {
        let Some(manifest) = lock(&self.found).clone() else { return Ok(()) };
        let version = manifest.version.clone();
        let target = self.folder.join(format!("Stroma-{version}.exe"));
        let result = self.fetch_exe(app, &manifest, &target).await;
        self.set(app, if result.is_ok() { UpdateState::Ready { version } } else { UpdateState::Available { version } });
        result
    }

    async fn fetch_exe(&self, app: &AppHandle, manifest: &Manifest, target: &Path) -> Result<()> {
        use futures_util::StreamExt;

        let version = manifest.version.clone();
        if let Ok(bytes) = std::fs::read(target) {
            if verify(&bytes, &manifest.signature).is_ok() {
                log::info!("update {version} already downloaded");
                return Ok(());
            }
        }
        std::fs::create_dir_all(&self.folder).map_err(crate::error::io("create", &self.folder))?;
        self.set(app, UpdateState::Downloading { version: version.clone(), progress: 0 });
        let fail = |e: reqwest::Error| Error::update("downloading", e.without_url().to_string());
        let response = self.http.get(&manifest.url).send().await.map_err(fail)?.error_for_status().map_err(fail)?;
        let total = response.content_length().unwrap_or(0);
        let mut bytes = Vec::with_capacity(usize::try_from(total).unwrap_or(0));
        let mut stream = response.bytes_stream();
        let mut shown = 0;
        while let Some(chunk) = stream.next().await {
            bytes.extend_from_slice(&chunk.map_err(fail)?);
            let progress = percent(bytes.len() as u64, total);
            if progress != shown {
                shown = progress;
                self.set(app, UpdateState::Downloading { version: version.clone(), progress });
            }
        }
        verify(&bytes, &manifest.signature)?;
        crate::files::write_atomic(target, &bytes)?;
        log::info!("update {version} downloaded and its signature checked");
        Ok(())
    }

    /// Restart to Update: the downloaded exe takes the running one's place (which is renamed aside), and starts once
    /// this one has quit ([`Self::relaunch_after_exit`]). The caller closes the window.
    pub fn apply(&self, app: &AppHandle) -> Result<()> {
        let UpdateState::Ready { version } = self.state() else {
            return Err(Error::update("restarting", "no update is ready"));
        };
        let new = self.folder.join(format!("Stroma-{version}.exe"));
        let exe = std::env::current_exe().map_err(crate::error::io("find", "Stroma.exe"))?;
        self.set(app, UpdateState::Restarting);
        if let Err(e) = swap(&exe, &new, false) {
            self.set(app, UpdateState::Ready { version });
            return Err(e);
        }
        log::info!("update {version} in place: restarting");
        *lock(&self.relaunch) = Some(exe);
        Ok(())
    }

    /// Starts the new exe, if Restart to Update put one in place. Called as the app exits.
    pub fn relaunch_after_exit(&self) {
        if let Some(exe) = lock(&self.relaunch).take() {
            let dir = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
            if let Err(e) = std::process::Command::new(&exe).current_dir(dir).spawn() {
                log::error!("couldn't start the updated Stroma: {e}");
            }
        }
    }
}

/// Starts updates for this run: what an earlier update left is removed, the service managed, and checks scheduled by
/// `update-mode` (read through `mode`).
pub fn start(app: &tauri::App, folder: PathBuf, mode: impl Fn(&AppHandle) -> UpdateMode + Send + 'static) {
    clean_up(&folder);
    match Updater::new(folder) {
        Ok(updater) => {
            let on = updater.enabled();
            app.manage(updater);
            if on {
                let handle = app.handle().clone();
                schedule(app.handle().clone(), move || mode(&handle));
            }
        }
        Err(e) => log::error!("no updates: {e}"),
    }
}

/// Checks on `update-mode`'s schedule (see the module notes); the mode is read again before each check, so a change in
/// Settings applies without a restart.
fn schedule(app: AppHandle, mode: impl Fn() -> UpdateMode + Send + 'static) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        let mut checked = false;
        loop {
            let due = match mode() {
                UpdateMode::Default => true,
                UpdateMode::Start => !checked,
                UpdateMode::Manual | UpdateMode::None => false,
            };
            if due {
                checked = true;
                if let Err(e) = app.state::<Updater>().check(&app).await {
                    log::warn!("{}", e.log_line());
                }
                tokio::time::sleep(EVERY).await;
            } else {
                // (off for now: look again in a minute, in case the setting changes)
                tokio::time::sleep(Duration::from_mins(1)).await;
            }
        }
    });
}

/// Removes what an update left behind: the old exe Restart to Update renamed aside (it may still be quitting: tried
/// for a few seconds), and downloads of versions no newer than this one.
fn clean_up(folder: &Path) {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_exe(&exe);
        if old.exists() {
            std::thread::spawn(move || {
                for _ in 0..20 {
                    if std::fs::remove_file(&old).is_ok() || !old.exists() {
                        log::info!("removed the exe the update replaced");
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
                log::warn!("couldn't remove {}", crate::error::shown(&old));
            });
        }
    }
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let version = name.strip_prefix("Stroma-").and_then(|n| n.strip_suffix(".exe"));
        if version.is_some_and(|v| !is_newer(v, env!("CARGO_PKG_VERSION"))) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Where the running exe goes while the new one takes its place: `Stroma.exe` -> `Stroma.old.exe`.
fn old_exe(exe: &Path) -> PathBuf {
    let stem = exe.file_stem().map_or_else(|| "Stroma".into(), |s| s.to_string_lossy().into_owned());
    exe.with_file_name(format!("{stem}.old.exe"))
}

/// Puts `new` where `exe` is, `exe` renamed aside first (`Stroma.old.exe`, removed by that install's next start); on
/// failure the old one is put back. `new` is moved there, or copied with `keep_new` (the setup page updating
/// another install from a downloaded exe, which stays where it was).
pub fn swap(exe: &Path, new: &Path, keep_new: bool) -> Result<()> {
    let old = old_exe(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(crate::error::io("move aside", exe))?;
    let copy = || std::fs::copy(new, exe).map(|_| ());
    let put = if keep_new { copy() } else { std::fs::rename(new, exe).or_else(|_| copy()) };
    if let Err(e) = put {
        let _ = std::fs::rename(&old, exe);
        return Err(crate::error::io("put the update in place of", exe)(e));
    }
    Ok(())
}

/// Checks `data` against `signature` (Tauri's signer's format) with [`PUBLIC_KEY`].
fn verify(data: &[u8], signature: &str) -> Result<()> {
    verify_with(data, signature, PUBLIC_KEY)
}

fn verify_with(data: &[u8], signature: &str, public_key: &str) -> Result<()> {
    let fail = |reason: &str| Error::update("checking the download", reason.to_owned());
    let decode = |b64: &str| {
        base64::engine::general_purpose::STANDARD
            .decode(b64.trim())
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
    };
    let key = decode(public_key)
        .and_then(|k| minisign_verify::PublicKey::decode(&k).ok())
        .ok_or_else(|| fail("Stroma's update key is unreadable"))?;
    let signature = decode(signature)
        .and_then(|s| minisign_verify::Signature::decode(&s).ok())
        .ok_or_else(|| fail("the signature is unreadable"))?;
    key.verify(data, &signature, true).map_err(|_| fail("its signature doesn't match: it was deleted"))
}

/// Whether version `a` is newer than `b` (`major.minor.patch`; anything unreadable is never newer).
pub fn is_newer(a: &str, b: &str) -> bool {
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn parse(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

fn percent(done: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    u8::try_from((done.min(total) * 100) / total).unwrap_or(100)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("v1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1", "0.0.1"));
        assert!(!is_newer("0.2.0-beta", "0.1.0"));
    }

    #[test]
    fn the_old_exe_goes_beside_the_new_one() {
        assert_eq!(old_exe(Path::new(r"F:\Mods\Stroma.exe")), PathBuf::from(r"F:\Mods\Stroma.old.exe"));
    }

    #[test]
    fn a_swap_keeps_the_old_exe_aside() {
        let dir = tempfile::tempdir().unwrap();
        let (exe, new) = (dir.path().join("Stroma.exe"), dir.path().join("Stroma-0.2.0.exe"));
        std::fs::write(&exe, "old").unwrap();
        std::fs::write(&new, "new").unwrap();
        swap(&exe, &new, false).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(dir.path().join("Stroma.old.exe")).unwrap(), "old");
    }

    #[test]
    fn the_public_key_reads_and_a_bad_signature_is_refused() {
        let key = base64::engine::general_purpose::STANDARD.decode(PUBLIC_KEY.trim()).unwrap();
        assert!(minisign_verify::PublicKey::decode(&String::from_utf8(key).unwrap()).is_ok());
        assert!(verify(b"anything", "not a signature").is_err());
    }

    #[test]
    fn progress_is_a_percentage() {
        assert_eq!(percent(50, 200), 25);
        assert_eq!(percent(10, 0), 0);
        assert_eq!(percent(300, 200), 100);
    }
}
