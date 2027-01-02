//! What comes from `ReShade`'s own places: its newest version and its setup from reshade.me, and the two lists its setup reads
//! from its maker's repository. Kept in `Tools\ReShade\`, and asked for again once a day.
//!
//! The setup isn't run: it is a zip behind a small program, and Stroma takes the DLL out of it. Before the DLL goes anywhere it has
//! to say that it is `ReShade` in the version asked for, and the standard build, which its maker signs, has to have a signature that
//! fits it.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri::AppHandle;

use super::ini::Ini;
use super::shaders::Package;
use super::Build;
use crate::error::{io, Error, Result};
use crate::tools::Tools;
use crate::{files, progress};

const SITE: &str = "https://reshade.me/";
const LISTS: &str = "https://raw.githubusercontent.com/crosire/reshade-shaders/list/";
/// The setup's list of games, and its list of effects.
const GAMES: &str = "Compatibility.ini";
const EFFECTS: &str = "EffectPackages.ini";
/// The newest version, as last seen.
const NEWEST: &str = "Newest.txt";
const FRESH: Duration = Duration::from_hours(24);
/// The status bar's task.
const TASK: &str = "reshade";

fn fail(action: &str) -> impl Fn(reqwest::Error) -> Error + '_ {
    move |e| Error::tool("ReShade", action, e.without_url().to_string())
}

/// A version's numbers, to compare them: the first three, as the site names it ("6.9.1"; the DLL has a fourth).
pub fn numbers(version: &str) -> [u32; 3] {
    let mut parts = version.split('.').map(|part| part.trim().parse().unwrap_or(0));
    std::array::from_fn(|_| parts.next().unwrap_or(0))
}

/// The newest version whose setup the `page` links to.
fn newest_on(page: &str) -> Option<String> {
    let linked = page.split("ReShade_Setup_").skip(1).filter_map(|rest| {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        let version = rest[..end].trim_end_matches('.');
        (version.split('.').count() == 3).then_some(version)
    });
    linked.max_by_key(|version| numbers(version)).map(str::to_owned)
}

/// The task in the status bar, for as long as this is held.
struct Shown<'a>(&'a AppHandle);

impl Drop for Shown<'_> {
    fn drop(&mut self) {
        progress::done(self.0, TASK);
    }
}

impl Tools {
    fn reshade_file(&self, name: &str) -> PathBuf {
        self.folder.join("ReShade").join(name)
    }

    fn keep(&self, name: &str, text: &str) -> Result<()> {
        let file = self.reshade_file(name);
        files::create_dirs(file.parent())?;
        files::write_atomic(&file, text.as_bytes())
    }

    /// The text kept as `name`; asked for with `ask` first when it is a day old, or `again`. One that can't be asked for stays as it
    /// was.
    async fn kept(&self, name: &str, again: bool, ask: impl AsyncFnOnce() -> Result<String>) -> Result<String> {
        let file = self.reshade_file(name);
        let age = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok());
        let there = std::fs::read_to_string(&file).ok();
        if let Some(there) = there.clone().filter(|_| !again && age.is_some_and(|age| age < FRESH)) {
            return Ok(there);
        }
        match (ask().await, there) {
            (Ok(text), _) => {
                self.keep(name, &text)?;
                Ok(text)
            }
            // (asked for on purpose: why it didn't work is the answer)
            (Err(e), Some(there)) if !again => {
                log::warn!("ReShade's {name} stays as it was: {}", e.log_line());
                Ok(there)
            }
            (Err(e), _) => Err(e),
        }
    }

    async fn text(&self, url: &str, action: &str) -> Result<String> {
        let response = self.http.get(url).send().await.and_then(reqwest::Response::error_for_status);
        response.map_err(fail(action))?.text().await.map_err(fail(action))
    }

    async fn list(&self, name: &str) -> Result<Ini> {
        let text = self
            .kept(name, false, async || {
                let text = self.text(&format!("{LISTS}{name}"), "reading its lists").await?;
                // (a page that says sorry isn't the list)
                if Ini::parse(&text).sections().is_empty() {
                    return Err(Error::tool("ReShade", "reading its lists", "what came isn't one of its lists"));
                }
                Ok(text)
            })
            .await?;
        Ok(Ini::parse(&text))
    }

    /// The setup's list of games: which ones draw with what.
    pub async fn reshade_games(&self) -> Result<Ini> {
        self.list(GAMES).await
    }

    /// The setup's list of collections of effects.
    pub async fn reshade_effects(&self) -> Result<Vec<Package>> {
        Ok(super::shaders::packages(&self.list(EFFECTS).await?))
    }

    /// The newest version there is ("6.9.1"), asked for once a day, or `again`.
    pub async fn reshade_newest(&self, again: bool) -> Result<String> {
        self.kept(NEWEST, again, async || {
            let page = self.text(SITE, "looking for the newest version").await?;
            newest_on(&page).ok_or_else(|| {
                Error::tool("ReShade", "looking for the newest version", "reshade.me doesn't link to it where it did")
            })
        })
        .await
    }

    /// The newest version as last seen, without asking.
    pub fn reshade_known(&self) -> Option<String> {
        std::fs::read_to_string(self.reshade_file(NEWEST)).ok()
    }

    /// `ReShade`'s DLL in `version` and `build`, for a 64-bit game or a 32-bit one, checked.
    pub async fn reshade_dll(&self, app: &AppHandle, version: &str, build: Build, is_64: bool) -> Result<Vec<u8>> {
        let _busy = self.busy.lock().await;
        let _shown = Shown(app);
        let title = format!("Downloading ReShade {version}");
        progress::report(app, TASK, &title, None);
        let end = if build == Build::Addon { "_Addon" } else { "" };
        let url = format!("{SITE}downloads/ReShade_Setup_{version}{end}.exe");
        let setup =
            crate::net::download(&self.http, &url, |p| progress::report(app, TASK, &title, Some(format!("{p}%"))));
        let setup = setup.await.map_err(fail("downloading"))?;
        let (version, folder) = (version.to_owned(), self.reshade_file("Checking"));
        let taken = tauri::async_runtime::spawn_blocking(move || take(&setup, &version, build, is_64, &folder)).await;
        taken.map_err(|e| Error::tool("ReShade", "checking the download", e.to_string()))?
    }

    /// The collection's archive.
    pub async fn reshade_package(&self, app: &AppHandle, package: &Package) -> Result<Vec<u8>> {
        let _shown = Shown(app);
        let title = format!("Downloading {}", package.name);
        progress::report(app, TASK, &title, None);
        let got = crate::net::download(&self.http, &package.url, |p| {
            progress::report(app, TASK, &title, Some(format!("{p}%")));
        });
        got.await.map_err(fail(&format!("downloading {}", package.name)))
    }
}

/// Takes the DLL out of the `setup`, and checks it in `folder`.
fn take(setup: &[u8], version: &str, build: Build, is_64: bool, folder: &Path) -> Result<Vec<u8>> {
    let wrong = |why: String| Error::tool("ReShade", "checking the download", why);
    let mut zip = zip::ZipArchive::new(Cursor::new(setup)).map_err(|e| wrong(e.to_string()))?;
    let mut dll = Vec::new();
    let name = if is_64 { "ReShade64.dll" } else { "ReShade32.dll" };
    let mut entry = zip.by_name(name).map_err(|e| wrong(format!("{name}: {e}")))?;
    entry.read_to_end(&mut dll).map_err(|e| wrong(format!("{name}: {e}")))?;
    // (Windows reads a program's version and signature only from a file)
    let file = folder.join(name);
    files::create_dirs([folder])?;
    std::fs::write(&file, &dll).map_err(io("write", &file))?;
    let found = check(&file, version, build);
    let _ = std::fs::remove_file(&file);
    found.map_err(wrong).map(|()| dll)
}

/// Whether the DLL at `file` is what it was asked for as; else why not.
fn check(file: &Path, version: &str, build: Build) -> std::result::Result<(), String> {
    if !super::is_reshade(file) {
        return Err("it isn't ReShade".to_owned());
    }
    let its = crate::desktop::product_version(file).unwrap_or_default();
    if numbers(&its) != numbers(version) {
        return Err(format!("it is version {its}, not {version}"));
    }
    if build == Build::Standard && !crate::desktop::is_signed(file) {
        return Err("its signature is missing or broken".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_version_is_read_from_the_page() {
        let page = r#"<a href="/downloads/ReShade_Setup_6.9.1.exe">a</a> <a href="/downloads/ReShade_Setup_6.10.0_Addon.exe">b</a>"#;
        assert_eq!(newest_on(page).as_deref(), Some("6.10.0"));
        assert_eq!(newest_on("<p>sorry</p>"), None);
        assert!(numbers("6.9.1.2134") == numbers("6.9.1") && numbers("6.10.0") > numbers("6.9.1"));
    }

    /// The real setups, both builds: `STROMA_RESHADE` is the folder they are in (`ReShade_Setup_6.9.1.exe`, `..._Addon.exe`).
    #[test]
    #[ignore = "reads downloaded files"]
    fn the_real_setups_hold_what_they_say() {
        let folder = PathBuf::from(std::env::var("STROMA_RESHADE").unwrap());
        let (plain, addon) = (
            std::fs::read(folder.join("ReShade_Setup_6.9.1.exe")).unwrap(),
            std::fs::read(folder.join("ReShade_Setup_6.9.1_Addon.exe")).unwrap(),
        );
        let tmp = tempfile::tempdir().unwrap();
        for is_64 in [true, false] {
            let take = |setup, version, build| take(setup, version, build, is_64, tmp.path());
            take(&plain, "6.9.1", Build::Standard).unwrap();
            take(&addon, "6.9.1", Build::Addon).unwrap();
            assert!(take(&addon, "6.9.1", Build::Standard).unwrap_err().to_string().contains("signature"));
            assert!(take(&plain, "6.9.0", Build::Standard).is_err());
        }
    }
}
