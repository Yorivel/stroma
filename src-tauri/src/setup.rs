//! The first run: Stroma.exe is its own installer (issue #27). Started in a folder that has no workspace yet, it writes
//! nothing there and opens on its setup page (`Setup.svelte`): set up here, or choose another folder (Stroma copies
//! itself there and starts from the copy). The placement check's findings are on the page, so a bad spot (Downloads,
//! Documents, a synced folder...) is caught before a workspace exists there. Setting up restarts Stroma into the new
//! workspace.
//!
//! Before that: without the WebView2 runtime the window can't open, so Stroma says so and offers Microsoft's download.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::desktop::{self, DialogKind};
use crate::error::{io, Result};
use crate::workspace::placement::{self, Notice};
use crate::workspace::{Workspace, OVERRIDE_VAR};

/// Passed to the copy started by "Choose Another Folder...": the folder was just chosen, so the copy sets up without
/// asking again (unless the placement check finds something there).
pub const SET_UP_ARG: &str = "--set-up";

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
}

/// What "Choose Another Folder..." did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Chosen {
    /// The picker was closed: the page stays.
    Cancelled,
    /// The folder Stroma is already in: set up here.
    Here,
    /// Stroma was copied there and the copy started: this one quits.
    Copied,
}

/// Whether this run opens on the setup page: no workspace in `ws` yet, and no reason to set up without asking (the
/// copy "Choose Another Folder..." started, in a good spot). None when the workspace exists or [`OVERRIDE_VAR`]
/// points elsewhere (development, tests).
pub fn pending(ws: &Workspace) -> Option<Pending> {
    if std::env::var_os(OVERRIDE_VAR).is_some() || ws.stroma().exists() {
        return None;
    }
    let chosen = std::env::args().any(|a| a == SET_UP_ARG);
    (!chosen || !placement::notices(&ws.root, &[]).is_empty()).then(|| Pending { root: ws.root.clone() })
}

impl Pending {
    /// The page's content: the folder and what the placement check finds there.
    pub fn view(&self) -> SetupView {
        SetupView { folder: self.root.display().to_string(), notices: placement::notices(&self.root, &[]) }
    }

    /// "Set Up Here": the workspace's folders (the caller restarts Stroma into them).
    pub fn set_up_here(&self) -> Result<()> {
        Workspace { root: self.root.clone() }.create_folders()
    }

    /// "Choose Another Folder...": Windows' folder picker over the window `hwnd`; another folder gets a copy of
    /// Stroma.exe, started there.
    pub fn choose(&self, hwnd: isize) -> Result<Chosen> {
        let Some(dir) = desktop::pick_folder(hwnd, "Choose a folder for Stroma", &self.root) else {
            return Ok(Chosen::Cancelled);
        };
        if same_folder(&dir, &self.root) {
            return Ok(Chosen::Here);
        }
        copy_to(&dir)?;
        Ok(Chosen::Copied)
    }
}

/// Whether two paths name the same folder (Windows: letter case doesn't matter).
fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    norm(a) == norm(b)
}

/// Copies the running exe into `dir` (under its own name) and starts the copy, which sets up there.
fn copy_to(dir: &Path) -> Result<()> {
    let exe = std::env::current_exe().map_err(io("find", "Stroma.exe"))?;
    let target: PathBuf = dir.join(exe.file_name().unwrap_or_else(|| "Stroma.exe".as_ref()));
    std::fs::copy(&exe, &target).map_err(io("copy Stroma.exe to", &target))?;
    std::process::Command::new(&target).arg(SET_UP_ARG).current_dir(dir).spawn().map_err(io("start", &target))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_compare_as_windows_does() {
        assert!(same_folder(Path::new(r"F:\Mods\Stroma\"), Path::new(r"f:\mods\stroma")));
        assert!(!same_folder(Path::new(r"F:\Mods\Stroma"), Path::new(r"F:\Mods")));
    }
}
