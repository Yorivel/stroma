//! The first run: Stroma.exe is its own installer (issue #27). Started in a folder that has no workspace yet, it asks
//! before writing anything, in Windows' own dialog: set up here, choose another folder (Stroma copies itself there and
//! starts from the copy), or cancel (nothing is written). The placement check's findings are in the question, so a bad
//! spot (Downloads, the Desktop, a synced folder...) is caught before a workspace exists there.
//!
//! Before that: without the WebView2 runtime the window can't open, so Stroma says so and offers Microsoft's download.

use std::path::{Path, PathBuf};

use crate::desktop::{self, DialogKind};
use crate::workspace::{placement, Workspace, OVERRIDE_VAR};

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

/// Asks before a first run sets up its workspace (see the module notes). Answers Run at once when the workspace exists
/// or [`OVERRIDE_VAR`] points elsewhere (development, tests).
pub fn first_run(ws: &Workspace) -> Outcome {
    if std::env::var_os(OVERRIDE_VAR).is_some() || ws.stroma().exists() {
        return Outcome::Run;
    }
    let warnings: Vec<String> = placement::notices(&ws.root, &[]).into_iter().map(|n| n.message).collect();
    if warnings.is_empty() && std::env::args().any(|a| a == SET_UP_ARG) {
        return Outcome::Run;
    }
    loop {
        let (kind, default) = if warnings.is_empty() { (DialogKind::Info, 0) } else { (DialogKind::Warning, 1) };
        let chosen = desktop::ask(
            0,
            kind,
            "Set up Stroma in this folder?",
            &question(&ws.root, &warnings),
            &["&Set Up Here", "&Choose Another Folder..."],
            default,
        );
        match chosen {
            Some(0) => return Outcome::Run,
            Some(_) => {
                let Some(dir) = desktop::pick_folder("Choose a folder for Stroma", &ws.root) else { continue };
                if same_folder(&dir, &ws.root) {
                    return Outcome::Run;
                }
                match copy_to(&dir) {
                    Ok(()) => return Outcome::Quit,
                    Err(e) => desktop::tell(0, DialogKind::Warning, "Stroma couldn't be copied there", &e.to_string()),
                }
            }
            None => return Outcome::Quit,
        }
    }
}

/// The question's text: the folder, what goes there, and what the placement check found.
fn question(root: &Path, warnings: &[String]) -> String {
    let mut text = format!(
        "{}\n\nYour games' mods, profiles and settings will be kept here, in a Stroma folder next to Stroma.exe.",
        root.display()
    );
    for warning in warnings {
        text.push_str("\n\n");
        text.push_str(warning);
    }
    if !warnings.is_empty() {
        text.push_str(
            "\n\nChoose Another Folder... puts Stroma somewhere better (a folder of its own next to your games).",
        );
    }
    text
}

/// Whether two paths name the same folder (Windows: letter case doesn't matter).
fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    norm(a) == norm(b)
}

/// Copies the running exe into `dir` (under its own name) and starts the copy, which sets up there.
fn copy_to(dir: &Path) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let target: PathBuf = dir.join(exe.file_name().unwrap_or_else(|| "Stroma.exe".as_ref()));
    std::fs::copy(&exe, &target)?;
    std::process::Command::new(&target).arg(SET_UP_ARG).current_dir(dir).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_names_the_folder_and_what_is_wrong_with_it() {
        let root = Path::new(r"C:\Users\me\Downloads");
        let plain = question(root, &[]);
        assert!(plain.starts_with(r"C:\Users\me\Downloads"));
        assert!(!plain.contains("Choose Another Folder"));
        let warned = question(root, &["Stroma is in Downloads, which often gets cleaned out.".into()]);
        assert!(warned.contains("often gets cleaned out"));
        assert!(warned.contains("Choose Another Folder..."));
    }

    #[test]
    fn folders_compare_as_windows_does() {
        assert!(same_folder(Path::new(r"F:\Mods\Stroma\"), Path::new(r"f:\mods\stroma")));
        assert!(!same_folder(Path::new(r"F:\Mods\Stroma"), Path::new(r"F:\Mods")));
    }
}
