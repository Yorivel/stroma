//! `Stroma.exe --uninstall`: what Stroma's uninstaller (`tools/release/StromaSetup.iss`) runs after "Are you sure you
//! want to completely remove Stroma?", before it removes the program (#36).
//!
//! VS Code's uninstaller removes the program only: its user data stays, so a new install finds the settings again.
//! Stroma does the same by default and asks once whether to remove more (Windows' task dialogs, no window): the
//! settings and the Nexus Mods sign-in, or those and libraries, each library asked for on its own (its games' mods
//! and profiles, with the downloads inside it kept or deleted separately). The games themselves are never touched,
//! but Stroma's folder DLL leaves their folders either way (`folder_dll.rs`).

use std::path::{Path, PathBuf};

use crate::desktop::{self, DialogKind};
use crate::libraries::{self, Library};
use crate::user_data::{UserData, OVERRIDE_VAR};

/// The argument the uninstaller starts Stroma with.
pub const ARG: &str = "--uninstall";

/// What the user chose to remove besides the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Extra {
    Nothing,
    Settings,
    SettingsAndLibraries,
}

/// Asks and removes. Every failure is told and skipped: the uninstaller goes on either way. (No user data folder:
/// nothing to ask about.)
pub fn run(data: Option<&UserData>) {
    let Some(data) = data.filter(|d| d.dir.exists()) else { return };
    remove_folder_dlls(data);
    let chosen = desktop::ask(
        0,
        DialogKind::Info,
        "Remove your Stroma data too?",
        "Your settings, your Nexus Mods sign-in and your libraries (the games' mods, profiles and downloads) stay on \
         this PC unless you remove them here, so installing Stroma again finds them. The games themselves are never \
         touched.",
        &["&Keep Them", "Remove &Settings and Sign-In", "Remove Settings, Sign-In and &Libraries..."],
        0,
    );
    let extra = match chosen {
        Some(1) => Extra::Settings,
        Some(2) => Extra::SettingsAndLibraries,
        _ => Extra::Nothing,
    };
    if extra == Extra::SettingsAndLibraries {
        for library in libraries::available(data) {
            ask_library(&library);
        }
    }
    if extra != Extra::Nothing {
        remove_settings(data);
    }
}

/// Takes Stroma's folder DLL out of every game's folder that has one (#44): without Stroma, the games start as
/// Steam installed them.
fn remove_folder_dlls(data: &UserData) {
    for library in libraries::available(data) {
        for game in library.games().unwrap_or_default() {
            let setup = crate::library::GameSetup::at(library.dir.join(game.as_str()));
            if let Err(e) = crate::folder_dll::remove(&setup) {
                desktop::tell(
                    0,
                    DialogKind::Warning,
                    "Couldn't take Stroma's DLL out of a game's folder",
                    &e.to_string(),
                );
            }
        }
    }
}

/// Asks whether to delete `library` (and its downloads) and does what was chosen.
fn ask_library(library: &Library) {
    let games = library.games().unwrap_or_default();
    let downloads: Vec<PathBuf> =
        games.iter().map(|g| library.dir.join(g.as_str()).join("Downloads")).filter(|d| d.is_dir()).collect();
    let downloads_size: u64 = downloads.iter().map(|d| crate::files::size_of(d)).sum();
    let total = crate::files::size_of(&library.dir);
    let detail = format!(
        "Its {} ({}) are deleted for good. The games themselves stay.",
        match games.len() {
            1 => "game's mods and profiles".to_owned(),
            n => format!("{n} games' mods and profiles"),
        },
        size_text(total.saturating_sub(downloads_size)),
    );
    let keep_label = format!("Delete It, &Keep Downloads ({})", size_text(downloads_size));
    let buttons: Vec<&str> =
        if downloads.is_empty() { vec!["&Delete Library"] } else { vec!["&Delete Library and Downloads", &keep_label] };
    let message = format!("Delete the library {}?", library.dir.display());
    let result = match desktop::ask(0, DialogKind::Warning, &message, &detail, &buttons, 0) {
        Some(0) => std::fs::remove_dir_all(&library.dir),
        Some(1) => delete_keeping(&library.dir, &downloads),
        _ => return,
    };
    if let Err(e) = result {
        desktop::tell(
            0,
            DialogKind::Warning,
            &format!("Couldn't delete all of {}", library.dir.display()),
            &e.to_string(),
        );
    }
}

/// Deletes everything in `dir` but the folders in `keep` (and the folders holding them); the library's marker goes
/// too, so what is left is a plain folder.
fn delete_keeping(dir: &Path, keep: &[PathBuf]) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if keep.iter().any(|k| k == &path) {
            continue;
        }
        if keep.iter().any(|k| k.starts_with(&path)) {
            delete_keeping(&path, keep)?;
        } else if path.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// Removes this PC's Stroma data: the user data folder, the window's web data and the Nexus Mods sign-in. (A run on
/// other user data, `STROMA_USER_DATA`, a test's, leaves the PC's own sign-in and web data alone.)
fn remove_settings(data: &UserData) {
    let mut failed = Vec::new();
    if data.dir.exists() {
        if let Err(e) = std::fs::remove_dir_all(&data.dir) {
            failed.push(format!("{}: {e}", data.dir.display()));
        }
    }
    if std::env::var_os(OVERRIDE_VAR).is_none() {
        if let Err(e) = crate::nexus::forget_sign_in() {
            failed.push(e.to_string());
        }
        let web = dirs::data_local_dir().map(|d| d.join("com.yorivel.stroma"));
        if let Some(web) = web.filter(|w| w.exists()) {
            if let Err(e) = std::fs::remove_dir_all(&web) {
                failed.push(format!("{}: {e}", web.display()));
            }
        }
    }
    if !failed.is_empty() {
        desktop::tell(0, DialogKind::Warning, "Some of Stroma's data couldn't be removed", &failed.join("\n"));
    }
}

/// A size as Explorer writes it: KB, MB or GB, one decimal below 10.
fn size_text(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)] // (a size to show: rounding is fine)
    let mut value = bytes as f64;
    for unit in ["bytes", "KB", "MB", "GB"] {
        if value < 1024.0 || unit == "GB" {
            return if unit == "bytes" || value >= 10.0 {
                format!("{value:.0} {unit}")
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1024.0;
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_explorer_writes_them() {
        assert_eq!(size_text(0), "0 bytes");
        assert_eq!(size_text(2048), "2.0 KB");
        assert_eq!(size_text(15 * 1024 * 1024), "15 MB");
        assert_eq!(size_text(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
    }

    #[test]
    fn deleting_a_library_can_keep_its_downloads() {
        let tmp = tempfile::tempdir().unwrap();
        let library = Library::create(&tmp.path().join("Stroma")).unwrap();
        let game = library.dir.join("Some Game");
        std::fs::create_dir_all(game.join("Downloads")).unwrap();
        std::fs::create_dir_all(game.join("Mods").join("A Mod")).unwrap();
        std::fs::write(game.join("Downloads").join("a.zip"), b"zip").unwrap();
        std::fs::write(game.join("Game.toml"), b"").unwrap();
        delete_keeping(&library.dir, &[game.join("Downloads")]).unwrap();
        assert!(game.join("Downloads").join("a.zip").is_file());
        assert!(!game.join("Mods").exists() && !game.join("Game.toml").exists());
        assert!(!library.dir.join(libraries::MARKER).exists(), "(no longer a library)");
        assert_eq!(crate::files::size_of(&library.dir), 3);
    }
}
