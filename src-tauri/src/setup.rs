//! The first run: Stroma.exe is its own installer (issue #27). Started in a folder that has no workspace yet, it writes
//! nothing there and opens on its setup page (`Setup.svelte`): set up here, or choose another folder (Stroma copies
//! itself there and starts from the copy). Stroma is always set up in a folder named Stroma, with the exe inside
//! ([`home`]): a folder of another name gets one (the copy goes there; the hand-over between the two windows is `handoff.rs`). The placement check's findings are on the page, so a bad spot (Downloads,
//! Documents, a synced folder...) is caught before a workspace exists there; with them come suggested folders (next to
//! a Steam library, or a `Games\Stroma` of its own on another local drive; never on Windows' drive), each one click away. Setting up restarts Stroma into the new
//! workspace.
//!
//! Stroma already set up elsewhere on this PC (`installs.rs`) is listed first: Update It puts this exe in its place
//! (when this one is newer) and starts it, Open It starts it as it is; this copy then quits. An install that is
//! running is asked about first (Update It: it restarts in the new version, its window turning into the updated
//! one's, as Restart to Update does) or brought to the front (Open It).
//!
//! Before that: without the WebView2 runtime the window can't open, so Stroma says so and offers Microsoft's download.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::desktop::{self, DialogKind};
use crate::error::{io, Result};
use crate::games::steam;
use crate::workspace::placement::{self, Notice};
use crate::workspace::{Workspace, OVERRIDE_VAR};

/// Passed to the copy started by "Choose Another Folder...": the folder was just chosen, so the copy sets up without
/// asking again (unless the placement check finds something there).
pub const SET_UP_ARG: &str = "--set-up";

/// This exe's version.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Microsoft's WebView2 runtime download (the Evergreen bootstrapper's page).
const WEBVIEW2_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Whether start-up goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Start Stroma in this folder.
    Run,
    /// Quit at once: cancelled, or another copy took over.
    Quit,
}

/// Whether the WebView2 runtime is there; if not, says so (offering the download) and answers Quit.
pub fn check_webview2() -> Outcome {
    if desktop::webview2_version().is_some() {
        return Outcome::Run;
    }
    let chosen = desktop::ask(
        0,
        DialogKind::Warning,
        "Stroma needs the Microsoft Edge WebView2 Runtime",
        "Stroma's window is drawn by WebView2, which Windows 11 includes but this PC is missing. Install it from \
         Microsoft, then start Stroma again.",
        &["&Download WebView2"],
        0,
    );
    if chosen == Some(0) {
        desktop::open_url(WEBVIEW2_URL);
    }
    Outcome::Quit
}

/// A first run waiting on the setup page: the folder it would set up.
#[derive(Debug, Clone)]
pub struct Pending {
    root: PathBuf,
}

/// The setup page's content.
#[derive(Debug, Clone, Serialize)]
pub struct SetupView {
    /// The folder Stroma.exe is in.
    pub folder: String,
    /// What the placement check found there.
    pub notices: Vec<Notice>,
    /// Better folders, when there are notices.
    pub suggestions: Vec<Suggestion>,
    /// Stroma set up elsewhere on this PC.
    pub installs: Vec<InstallView>,
    /// This exe's version.
    pub version: &'static str,
}

/// An install found on this PC, as the setup page shows it.
#[derive(Debug, Clone, Serialize)]
pub struct InstallView {
    /// The folder it is set up in.
    pub folder: String,
    /// Its exe (what the page sends back to pick it).
    pub exe: String,
    /// The version that last ran there.
    pub version: String,
    /// Whether this exe is newer: Update It, else Open It.
    pub older: bool,
}

/// A better folder to set up in, offered when this one is a bad place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    /// The folder (made when picked).
    pub folder: String,
    /// Why it's a good place.
    pub detail: String,
}

/// The most folders the page suggests.
const MAX_SUGGESTIONS: usize = 3;

/// What "Choose Another Folder..." did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    /// The picker was closed: the page stays.
    Cancelled,
    /// The folder Stroma is already in: set up here.
    Here,
    /// Stroma was copied there: this exe (the caller starts it).
    Copied(PathBuf),
}

/// The first version that takes over from the Stroma that started it (`handoff.rs`); an older install opened from
/// the setup page is simply started.
const HANDOFF_SINCE: &str = "0.1.5";

/// Whether this run opens on the setup page: no workspace in `ws` yet, and no reason to set up without asking (the
/// copy "Choose Another Folder..." started, in a good spot). None when the workspace exists or [`OVERRIDE_VAR`]
/// points elsewhere (development, tests).
pub fn pending(ws: &Workspace) -> Option<Pending> {
    if std::env::var_os(OVERRIDE_VAR).is_some() || ws.exists() {
        return None;
    }
    let chosen = std::env::args().any(|a| a == SET_UP_ARG);
    (!chosen || !placement::notices(&ws.root, &[]).is_empty()).then(|| Pending { root: ws.root.clone() })
}

impl Pending {
    /// The page's content: the folder and what the placement check finds there.
    pub fn view(&self) -> SetupView {
        let home = home(&self.root);
        let notices = placement::notices(&home, &[]);
        let suggestions = if notices.is_empty() { Vec::new() } else { suggestions() };
        let installs = crate::installs::list()
            .into_iter()
            .map(|i| InstallView {
                folder: i.folder().display().to_string(),
                exe: i.exe.display().to_string(),
                older: crate::update::is_newer(VERSION, &i.version),
                version: i.version,
            })
            .collect();
        SetupView { folder: home.display().to_string(), notices, suggestions, installs, version: VERSION }
    }

    /// "Choose Another Folder...": Windows' folder picker over the window `hwnd`; another folder gets a copy of
    /// Stroma.exe.
    pub fn choose(&self, hwnd: isize) -> Result<Chosen> {
        let Some(dir) = desktop::pick_folder(hwnd, "Choose a folder for Stroma", &self.root) else {
            return Ok(Chosen::Cancelled);
        };
        let dir = home(&dir);
        if same_folder(&dir, &self.root) {
            return Ok(Chosen::Here);
        }
        Ok(Chosen::Copied(copy_to(&dir)?))
    }

    /// "Set Up Here": the workspace's folders, in the folder Stroma is in when that is its [`home`] (the caller
    /// restarts Stroma into them: None); else Stroma is copied into its home here, answered for the caller to start.
    pub fn set_up_here(&self) -> Result<Option<PathBuf>> {
        let dir = home(&self.root);
        if same_folder(&dir, &self.root) {
            return Workspace { root: dir }.create_folders().map(|()| None);
        }
        copy_to(&dir).map(Some)
    }
}

/// The folder Stroma sets up in for `dir`: `dir` itself when it is named Stroma, else its `Stroma` folder.
fn home(dir: &Path) -> PathBuf {
    if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Stroma")) {
        dir.to_owned()
    } else {
        dir.join("Stroma")
    }
}

/// What Update It / Open It does with an install found on this PC.
#[derive(Debug)]
pub enum Picked {
    /// It isn't running: start it (updated first when this exe is newer), taking over this window when it can
    /// (`handoff.rs`).
    Start {
        /// Its exe.
        exe: PathBuf,
        /// Whether it takes over this window.
        takes_over: bool,
    },
    /// It is running, as new as this exe or newer (Open It): its window comes to the front.
    Show {
        /// Its window.
        window: isize,
    },
    /// It is running and older (Update It): the caller asks, then [`update_running`] and the updated one takes over
    /// the running one's window.
    Running {
        /// Its folder.
        folder: PathBuf,
        /// Its exe.
        exe: PathBuf,
        /// Its version.
        version: String,
        /// The running one's window.
        window: isize,
    },
}

/// An install was picked (Update It / Open It); only a listed one is accepted. One that isn't running gets this exe
/// in its place when this one is newer (answered for the caller to start); a running one is the caller's to ask about
/// or show. Running without a window of its own (still starting, or quitting), it is left alone.
pub fn use_install(exe: &str) -> Result<Picked> {
    let refuse = |name: String, reason| crate::error::Error::Refused { what: "Stroma in", name, reason };
    let Some(install) = crate::installs::list().into_iter().find(|i| i.exe.to_string_lossy() == exe) else {
        return Err(refuse(exe.to_owned(), "it isn't one of the installs found"));
    };
    let folder = install.folder().to_owned();
    let newer = crate::update::is_newer(VERSION, &install.version);
    if install.is_running() {
        let Some(window) = desktop::window_of(&install.exe) else {
            return Err(refuse(folder.display().to_string(), "it's running: close it, then try again"));
        };
        return Ok(if newer {
            Picked::Running { folder, exe: install.exe, version: install.version, window }
        } else {
            Picked::Show { window }
        });
    }
    let mut version = install.version.as_str();
    if newer {
        put_in_place(&install.exe, &folder, version)?;
        version = VERSION;
    }
    let takes_over = !crate::update::is_newer(HANDOFF_SINCE, version);
    Ok(Picked::Start { exe: install.exe, takes_over })
}

/// Update It on a running install, once the user said so: this exe takes the running one's place (Windows lets a
/// running exe be renamed aside, as Restart to Update does), for the caller to start; it takes over the running one's
/// window, which then closes as its close button would.
pub fn update_running(exe: &Path, folder: &Path, from: &str) -> Result<()> {
    put_in_place(exe, folder, from)
}

/// This exe in place of the install's `exe` (of version `from`).
fn put_in_place(exe: &Path, folder: &Path, from: &str) -> Result<()> {
    let this = std::env::current_exe().map_err(io("find", "Stroma.exe"))?;
    crate::update::swap(exe, &this, true)?;
    log::info!("updated the install in {} from {from} to {VERSION}", folder.display());
    Ok(())
}

/// A suggested folder was picked: made, and Stroma copied there; answers the copy, for the caller to start. Only a
/// folder the page suggests is accepted.
pub fn set_up_in(folder: &str) -> Result<PathBuf> {
    let Some(chosen) = suggestions().into_iter().find(|s| s.folder == folder) else {
        return Err(crate::error::Error::Refused {
            what: "Folder",
            name: folder.to_owned(),
            reason: "it isn't one of the suggested folders",
        });
    };
    copy_to(&PathBuf::from(chosen.folder))
}

/// The suggested folders on this PC: Steam's libraries that have games, then the local drives; none on Windows'
/// drive.
fn suggestions() -> Vec<Suggestion> {
    let libraries: Vec<(PathBuf, usize)> = steam::steam_folder()
        .map_or_default(|s| steam::library_folders(&s))
        .into_iter()
        .map(|l| {
            let games = steam::apps_in(&l).len();
            (l, games)
        })
        .collect();
    let windows = std::env::var("SystemDrive").map_or_default(|d| format!("{d}\\"));
    suggest(&libraries, &desktop::fixed_drives(), &windows, |dir| {
        placement::notices(dir, &[]).is_empty()
            && std::fs::read_dir(dir).map_or(true, |mut entries| entries.next().is_none())
    })
}

/// The folders to suggest, best first: `Stroma` in each Steam library with games (most games first: mods then sit on
/// the games' drive), then `Games\Stroma` on each of `drives`; none on `windows` (Windows' drive: a full or reset
/// system drive takes the mods with it), only those `fits` accepts (no placement notice, empty or missing), each
/// once, at most [`MAX_SUGGESTIONS`].
fn suggest(
    libraries: &[(PathBuf, usize)],
    drives: &[String],
    windows: &str,
    fits: impl Fn(&Path) -> bool,
) -> Vec<Suggestion> {
    let mut libraries: Vec<_> = libraries.iter().filter(|(_, games)| *games > 0).collect();
    libraries.sort_by_key(|(_, games)| std::cmp::Reverse(*games));
    let plural = |n: usize| if n == 1 { "game" } else { "games" };
    let candidates = libraries
        .into_iter()
        .map(|(library, games)| {
            let detail = format!("next to your Steam library, with {games} {}", plural(*games));
            (library.join("Stroma"), detail)
        })
        .chain(drives.iter().filter(|d| !d.is_empty()).map(|drive| {
            (
                Path::new(drive).join("Games").join("Stroma"),
                format!("a folder of its own on {}", drive.trim_end_matches('\\')),
            )
        }));
    let mut out: Vec<Suggestion> = Vec::new();
    for (dir, detail) in candidates {
        let folder = dir.display().to_string();
        let on_windows = !windows.is_empty() && same_folder(Path::new(&placement::drive_of(&dir)), Path::new(windows));
        if out.len() < MAX_SUGGESTIONS
            && !on_windows
            && !out.iter().any(|s| same_folder(Path::new(&s.folder), &dir))
            && fits(&dir)
        {
            out.push(Suggestion { folder, detail });
        }
    }
    out
}

/// Whether two paths name the same folder (Windows: letter case doesn't matter).
fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    norm(a) == norm(b)
}

/// Copies the running exe into `dir` (made if missing; under its own name); answers the copy (started with
/// [`SET_UP_ARG`], it sets up there).
fn copy_to(dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).map_err(io("create", dir))?;
    let exe = std::env::current_exe().map_err(io("find", "Stroma.exe"))?;
    let target: PathBuf = dir.join(exe.file_name().unwrap_or_else(|| "Stroma.exe".as_ref()));
    std::fs::copy(&exe, &target).map_err(io("copy Stroma.exe to", &target))?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stroma_sets_up_in_a_folder_named_stroma() {
        assert_eq!(home(Path::new(r"D:\Games")), Path::new(r"D:\Games\Stroma"));
        assert_eq!(home(Path::new(r"D:\Games\stroma")), Path::new(r"D:\Games\stroma"));
    }

    #[test]
    fn suggestions_put_libraries_with_games_first_then_a_games_folder_never_on_windows_drive() {
        let libraries = [
            (PathBuf::from(r"C:\Games\SteamLibrary"), 20),
            (PathBuf::from(r"D:\SteamLibrary"), 12),
            (PathBuf::from(r"E:\Empty"), 0),
        ];
        let drives = [r"C:\".to_owned(), r"E:\".to_owned(), r"e:\".to_owned()];
        let found = suggest(&libraries, &drives, r"c:\", |_| true);
        let folders: Vec<_> = found.iter().map(|s| s.folder.as_str()).collect();
        assert_eq!(folders, [r"D:\SteamLibrary\Stroma", r"E:\Games\Stroma"]);
        assert_eq!(found[0].detail, "next to your Steam library, with 12 games");
        assert_eq!(found[1].detail, "a folder of its own on E:");
    }

    #[test]
    fn suggestions_leave_out_what_the_check_refuses() {
        let libraries = [(PathBuf::from(r"D:\Dropbox\SteamLibrary"), 3)];
        let found = suggest(&libraries, &[], r"C:\", |dir| !dir.starts_with(r"D:\Dropbox"));
        assert_eq!(found, Vec::<Suggestion>::new());
    }

    #[test]
    fn suggestions_stop_at_three() {
        let libraries: Vec<_> = (0..5).map(|i| (PathBuf::from(format!(r"D:\Lib{i}")), 1)).collect();
        assert_eq!(suggest(&libraries, &[], r"C:\", |_| true).len(), MAX_SUGGESTIONS);
    }

    #[test]
    fn folders_compare_as_windows_does() {
        assert!(same_folder(Path::new(r"F:\Mods\Stroma\"), Path::new(r"f:\mods\stroma")));
        assert!(!same_folder(Path::new(r"F:\Mods\Stroma"), Path::new(r"F:\Mods")));
    }
}
