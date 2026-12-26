//! Updates, as VS Code's (issue #27; `platform/update/electron-main/abstractUpdateService.ts`, `updateService.win32.ts`,
//! `contrib/update/browser/update.ts`), for Stroma installed by StromaSetup.exe (VS Code's User Setup) in a folder of
//! the user's:
//!
//! - **When:** `update-mode` in Settings.toml (VS Code's `update.mode`): `default` checks 3 s after start-up and then
//!   every hour, `start` once 3 s after start-up, `manual` only on "Check for Updates...", `none` never. (VS Code
//!   waits 30 s; the check itself takes under a second, so Stroma doesn't make an update wait half a minute.) Never
//!   while a game runs: it comes once that has ended.
//! - **What:** the release's `latest.json` (written by `tools/release/release.py`): its version, the exe's
//!   address and the exe's signature. A newer version is downloaded in the background into `%APPDATA%\Stroma\Updates\`
//!   (as VS Code's Windows background updates), and its signature checked against [`PUBLIC_KEY`] (the minisign key
//!   Tauri's signer made; its private half never leaves the release PC): an exe that doesn't match is deleted.
//! - **Restart to Update:** the new exe is written beside the running one first (`<name>.new.exe`, whole and on the disk),
//!   so that only two renames are left, each done at once whatever drive the download is on: the running exe to
//!   `<name>.old.exe` (Windows lets a running exe be renamed), the new one to its name. The new exe is started; it takes
//!   over this window (`handoff.rs`). Its start-up removes what is left of both ([`clean_up`]). VS Code
//!   updates by running its setup silently, which can't replace a running exe (it installs beside it and swaps on
//!   quit); Stroma swaps itself, so Restart to Update keeps its window until the new one has drawn, and then writes the
//!   new version into the installer's entry in Windows' Apps list.
//! - **Quitting** with an update ready puts it in place the same way, for the next start (VS Code's Windows
//!   background updates install when it quits): unless the exe was replaced meanwhile, which is newer already.
//! - **A newer one** while an update is ready: the checks go on, and a newer version replaces the one waiting (VS
//!   Code's `Overwriting`: downloaded the same way, the waiting one ready again if that fails).
//!
//! The interface follows the state through `update-state` events ([`UpdateState`]).
//!
//! Development builds look for no updates unless [`ENDPOINT_VAR`] names a `latest.json` (the release test does).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{Error, Result};
use crate::user_data::settings::UpdateMode;

/// Where releases are announced: the newest release's `latest.json`.
const ENDPOINT: &str = "https://github.com/Yorivel/stroma/releases/latest/download/latest.json";

/// Another `latest.json` to read (the release test's local server); also lets development builds look for updates.
pub const ENDPOINT_VAR: &str = "STROMA_UPDATE_URL";

/// The public half of the key updates are signed with (Tauri's signer: base64 of a minisign public key file).
const PUBLIC_KEY: &str = include_str!("../update-key.pub");

/// How long after start-up the first check waits (past the window and the library's first load; VS Code's 30 s
/// made each update wait half a minute), and between checks in `default` mode (VS Code's 1 h).
const FIRST_CHECK: Duration = Duration::from_secs(3);
const EVERY: Duration = Duration::from_hours(1);

/// Where updates stand, as the interface shows them (VS Code's `StateType`, the ones Stroma has).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum UpdateState {
    /// Nothing to do (no update, or updates are off).
    None,
    /// Looking for one ("Checking for Updates...").
    Checking,
    /// A newer version exists, not downloaded yet, or its download failed (the next check tries again).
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
    /// `%APPDATA%\Stroma\Updates\`.
    folder: PathBuf,
    http: reqwest::Client,
    /// Which file this run's exe is ([`crate::desktop::file_id`]): one put in its place meanwhile isn't overwritten
    /// on quit.
    image: Option<(u32, u64)>,
}

impl Updater {
    /// The service, its updates going into `folder` (the user data's `Updates\`).
    pub fn new(folder: PathBuf) -> Result<Self> {
        let endpoint =
            std::env::var(ENDPOINT_VAR).ok().or_else(|| (!cfg!(debug_assertions)).then(|| ENDPOINT.to_owned()));
        let http = crate::net::client().map_err(|e| Error::update("starting", e.to_string()))?;
        let image = std::env::current_exe().ok().and_then(|exe| crate::desktop::file_id(&exe));
        Ok(Self { state: Mutex::new(UpdateState::None), found: Mutex::new(None), endpoint, folder, http, image })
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
    /// found. Does nothing while an update is already on its way. A download that fails (or doesn't match its
    /// signature) is the check's error: the scheduled checks log it, Check for Updates... shows it (VS Code shows the
    /// message only for an explicit check, updateService.win32.ts).
    ///
    /// With an update ready, it looks for a newer one still, quietly (VS Code's `readyStateCheck`): found, that one
    /// downloads in its place; failing, the waiting one is ready again.
    pub async fn check(&self, app: &AppHandle) -> Result<bool> {
        let Some(endpoint) = &self.endpoint else { return Ok(false) };
        let before = self.state();
        let waiting = match before.clone() {
            UpdateState::None | UpdateState::Available { .. } => None,
            UpdateState::Ready { version } => Some(version),
            _ => return Ok(true),
        };
        if waiting.is_none() {
            self.set(app, UpdateState::Checking);
        }
        let failed = waiting.clone().map_or(UpdateState::None, |version| UpdateState::Ready { version });
        let manifest = match self.fetch(endpoint).await {
            Ok(m) => m,
            Err(e) => {
                // (one found before stays available: its button tries again)
                let available = matches!(before, UpdateState::Available { .. });
                self.set(app, if available { before } else { failed });
                return Err(e);
            }
        };
        let newest = waiting.as_deref().unwrap_or(env!("CARGO_PKG_VERSION"));
        if !is_newer(&manifest.version, newest) {
            log::info!("no update: {} is the newest", manifest.version);
            self.set(app, failed);
            return Ok(waiting.is_some());
        }
        let version = manifest.version.clone();
        let failed = if waiting.is_some() { failed } else { UpdateState::Available { version: version.clone() } };
        *lock(&self.found) = Some(manifest);
        if let Some(old) = &waiting {
            log::info!("update available: {version}, newer than {old} waiting: it takes its place");
        } else {
            log::info!("update available: {version}");
            self.set(app, UpdateState::Available { version });
        }
        self.download_or(app, failed).await?;
        if let Some(old) = waiting {
            let _ = std::fs::remove_file(self.folder.join(format!("Stroma-{old}.exe")));
        }
        Ok(true)
    }

    async fn fetch(&self, endpoint: &str) -> Result<Manifest> {
        let fail = |e: reqwest::Error| Error::update("checking", e.without_url().to_string());
        let response = self.http.get(endpoint).send().await.map_err(fail)?.error_for_status().map_err(fail)?;
        response.json::<Manifest>().await.map_err(fail)
    }

    /// Downloads the version found into `%APPDATA%\Stroma\Updates\` and checks its signature: then Ready, else
    /// `failed` (an update found stays available: the Update button tries again, as does the next check). One already
    /// there (an earlier run's) is only checked again.
    async fn download_or(&self, app: &AppHandle, failed: UpdateState) -> Result<()> {
        let Some(manifest) = lock(&self.found).clone() else { return Ok(()) };
        let version = manifest.version.clone();
        let target = self.folder.join(format!("Stroma-{version}.exe"));
        let result = self.fetch_exe(app, &manifest, &target).await;
        self.set(app, if result.is_ok() { UpdateState::Ready { version } } else { failed });
        result
    }

    async fn fetch_exe(&self, app: &AppHandle, manifest: &Manifest, target: &Path) -> Result<()> {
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
        let bytes = crate::net::download(&self.http, &manifest.url, |progress| {
            self.set(app, UpdateState::Downloading { version: version.clone(), progress });
        })
        .await
        .map_err(fail)?;
        verify(&bytes, &manifest.signature)?;
        crate::files::write_atomic(target, &bytes)?;
        log::info!("update {version} downloaded and its signature checked");
        Ok(())
    }

    /// Restart to Update: the downloaded exe takes the running one's place (which is renamed aside). Answers it, for
    /// the caller to start (it takes over from this one's window, `handoff.rs`).
    pub fn apply(&self, app: &AppHandle) -> Result<PathBuf> {
        let UpdateState::Ready { version } = self.state() else {
            return Err(Error::update("restarting", "no update is ready"));
        };
        let new = self.checked(&version)?;
        let exe = std::env::current_exe().map_err(crate::error::io("find", "Stroma.exe"))?;
        self.set(app, UpdateState::Restarting);
        if let Err(e) = swap(&exe, &new) {
            self.set(app, UpdateState::Ready { version });
            return Err(e);
        }
        crate::desktop::record_installed_version(&exe, &version);
        log::info!("update {version} in place: restarting");
        Ok(exe)
    }
}

impl Updater {
    /// The downloaded exe of `version`, its signature checked again just before it takes this one's place (it waited
    /// in the user's folder since it was downloaded, maybe for hours). Its content: what was checked is what is used.
    fn checked(&self, version: &str) -> Result<Vec<u8>> {
        let new = self.folder.join(format!("Stroma-{version}.exe"));
        let signature = lock(&self.found).as_ref().map(|m| m.signature.clone());
        let signature = signature.ok_or_else(|| Error::update("restarting", "no update is ready"))?;
        let bytes = std::fs::read(&new).map_err(crate::error::io("read", &new))?;
        verify(&bytes, &signature)?;
        Ok(bytes)
    }

    /// Stroma is quitting: an update that is ready takes this exe's place for the next start (VS Code on Windows
    /// installs a downloaded update when it quits). Not after Restart to Update (done already), and not when another
    /// exe took this one's place while it ran (that one is newer).
    pub fn apply_on_quit(&self) {
        let UpdateState::Ready { version } = self.state() else { return };
        let Ok(exe) = std::env::current_exe() else { return };
        if self.image.is_none() || crate::desktop::file_id(&exe) != self.image {
            log::info!("update {version} left for later: Stroma.exe was replaced while it ran");
            return;
        }
        let new = match self.checked(&version) {
            Ok(new) => new,
            Err(e) => return log::warn!("update {version} not put in place on quit: {}", e.log_line()),
        };
        match swap(&exe, &new) {
            Ok(()) => {
                crate::desktop::record_installed_version(&exe, &version);
                log::info!("update {version} in place for the next start");
            }
            Err(e) => log::warn!("update {version} not put in place on quit: {}", e.log_line()),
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
            crate::running::none_playing().await;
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

/// Removes what an update left behind: a new exe that never took its place, the old exe Restart to Update renamed aside
/// (it may still be quitting: tried for a few seconds), and downloads of versions no newer than this one.
fn clean_up(folder: &Path) {
    if let Ok(exe) = std::env::current_exe() {
        let new = new_exe(&exe);
        if new.exists() {
            // (Stroma stopped, or the PC, while an update was put in place: the download is still there and tried again)
            match std::fs::remove_file(&new) {
                Ok(()) => log::info!("removed what an interrupted update left: {}", crate::error::shown(&new)),
                Err(e) => log::warn!("couldn't remove {}: {e}", crate::error::shown(&new)),
            }
        }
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
pub fn old_exe(exe: &Path) -> PathBuf {
    beside(exe, "old")
}

/// Where the new exe waits for it: `Stroma.exe` -> `Stroma.new.exe`.
fn new_exe(exe: &Path) -> PathBuf {
    beside(exe, "new")
}

fn beside(exe: &Path, what: &str) -> PathBuf {
    let stem = exe.file_stem().map_or_else(|| "Stroma".into(), |s| s.to_string_lossy().into_owned());
    exe.with_file_name(format!("{stem}.{what}.exe"))
}

/// Puts the exe with this content where `exe` is: written beside it first, then `exe` renamed aside (`Stroma.old.exe`,
/// removed by that install's next start) and the new one to its name. On failure the old one is there as before.
fn swap(exe: &Path, content: &[u8]) -> Result<()> {
    let (new, old) = (new_exe(exe), old_exe(exe));
    let failed = |what, e| {
        let _ = std::fs::remove_file(&new);
        Err(crate::error::io(what, exe)(e))
    };
    // (on the disk before anything is renamed: a power cut must not leave a name without what belongs to it)
    let written = std::fs::File::create(&new).and_then(|mut file| {
        file.write_all(content)?;
        file.sync_all()
    });
    if let Err(e) = written {
        return failed("write the update beside", e);
    }
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(exe, &old) {
        return failed("move aside", e);
    }
    if let Err(e) = std::fs::rename(&new, exe) {
        if let Err(back) = std::fs::rename(&old, exe) {
            log::error!("couldn't put {} back: {back}", crate::error::shown(exe));
        }
        return failed("put the update in place of", e);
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
        let (exe, old) = (dir.path().join("Stroma.exe"), dir.path().join("Stroma.old.exe"));
        std::fs::write(&exe, "old").unwrap();
        // (left by updates that were interrupted)
        std::fs::write(&old, "older").unwrap();
        std::fs::write(dir.path().join("Stroma.new.exe"), "half of a much longer one").unwrap();
        swap(&exe, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(old).unwrap(), "old");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn a_swap_that_fails_leaves_the_old_exe_in_place() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (exe, new) = (dir.path().join("Stroma.exe"), dir.path().join("Stroma.new.exe"));
        std::fs::write(&exe, "old").unwrap();
        let there = || (std::fs::read_to_string(&exe).unwrap(), std::fs::read_dir(dir.path()).unwrap().count());
        // (it can't be written)
        std::fs::create_dir(&new).unwrap();
        assert!(swap(&exe, b"new").is_err());
        assert_eq!(there(), ("old".into(), 2));
        std::fs::remove_dir(&new).unwrap();
        // (the old one can't be renamed: a program has it open without sharing that)
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&exe).unwrap();
        assert!(swap(&exe, b"new").is_err());
        assert_eq!(there(), ("old".into(), 1));
        drop(held);
        swap(&exe, b"new").unwrap();
        assert_eq!(there(), ("new".into(), 2));
    }

    #[test]
    fn an_exe_put_in_place_is_told_apart_from_the_one_that_ran() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Stroma.exe");
        std::fs::write(&exe, "old").unwrap();
        let ran = crate::desktop::file_id(&exe);
        assert!(ran.is_some());
        assert_eq!(crate::desktop::file_id(&exe), ran);
        swap(&exe, b"new").unwrap();
        assert_ne!(crate::desktop::file_id(&exe), ran);
    }

    #[test]
    fn the_public_key_reads_and_a_bad_signature_is_refused() {
        let key = base64::engine::general_purpose::STANDARD.decode(PUBLIC_KEY.trim()).unwrap();
        assert!(minisign_verify::PublicKey::decode(&String::from_utf8(key).unwrap()).is_ok());
        assert!(verify(b"anything", "not a signature").is_err());
    }

    #[test]
    fn a_download_changed_since_it_was_checked_is_refused_at_the_swap() {
        let dir = tempfile::tempdir().unwrap();
        let updater = Updater::new(dir.path().to_path_buf()).unwrap();
        std::fs::write(dir.path().join("Stroma-9.9.9.exe"), "replaced").unwrap();
        assert!(updater.checked("9.9.9").is_err(), "nothing found: nothing to put in place");
        let manifest = Manifest { version: "9.9.9".into(), url: String::new(), signature: "not a signature".into() };
        *lock(&updater.found) = Some(manifest);
        assert!(updater.checked("9.9.9").is_err());
    }
}
