//! `Stroma.exe --uninstall`: what Stroma's uninstaller (`tools/release/StromaSetup.iss`) runs after "Are you sure you
//! want to completely remove Stroma?", before it removes the program (#36).
//!
//! VS Code's uninstaller removes the program only: its user data stays, so a new install finds the settings again.
//! Stroma does the same by default and asks once whether to remove more (Windows' task dialogs, no window): the
//! settings and the Nexus Mods sign-in, or those and libraries, each library asked for on its own (its games' mods
//! and profiles, with the downloads inside it kept or deleted separately). The games themselves are never touched,
//! but Stroma's folder DLL leaves their folders either way (`folder_dll.rs`).

use std::path::Path;

use crate::desktop::DialogKind;
use crate::error::{io, Result};
use crate::games::{ManagedGame, Outside};
use crate::libraries::{self, Library};
use crate::library::GameSetup;
use crate::own_saves::Wanted;
use crate::profile_folders::Kind;
use crate::question::{Asker, ForGood};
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

/// The exit code for Cancel: the uninstaller stops, with nothing removed yet (`StromaSetup.iss`).
pub const CANCELLED: i32 = 10;

/// Asks and removes; false when the user cancelled. Every failure is told and skipped: the uninstaller goes on. (No user
/// data folder: nothing to ask about.)
pub fn run(data: Option<&UserData>) -> bool {
    let Some(data) = data.filter(|d| d.dir.exists()) else { return true };
    // (their own saves have a question of their own; the shared ones stay where the games find them)
    let own = crate::own_saves::of(crate::games::all(data));
    let saves = if own.is_empty() {
        " Your saves stay where the games keep them; one that was made with mods may not load without them, or miss things."
    } else {
        ""
    };
    let settings = |game: &ManagedGame| {
        let profiles = game.setup.profile_names().unwrap_or_default();
        profiles.iter().any(|name| crate::profile_folders::has(&game.setup.profile_dir(name), Kind::Settings))
    };
    let settings = if crate::games::all(data).iter().any(settings) {
        " The settings that a profile has of its own aren't used without Stroma."
    } else {
        ""
    };
    let in_steam = crate::steam_options::ours(data);
    let through = through_stroma(data, &in_steam);
    let chosen = Asker::WINDOWS.ask(
        DialogKind::Info,
        "Remove your Stroma data too?",
        &format!(
            "Your settings, your Nexus Mods sign-in and your libraries (the games' mods, profiles and downloads) stay \
             on this PC unless you remove them here, so installing Stroma again finds them. The games themselves are \
             never touched.{saves}{settings}{through}"
        ),
        &["&Keep Them", "Remove &Settings and Sign-In", "Remove Settings, Sign-In and &Libraries..."],
        Some(0),
    );
    let extra = match chosen {
        Some(1) => Extra::Settings,
        Some(2) => Extra::SettingsAndLibraries,
        Some(_) => Extra::Nothing,
        None => return false,
    };
    let Some(wanted) = crate::own_saves::ask(&Asker::WINDOWS, &own) else { return false };
    let Some(from_steam) = ask_about_steam(&Asker::WINDOWS, data, &in_steam, true) else { return false };
    // (the copies first: they are made before anything else changes, so Cancel still leaves Stroma whole)
    let keep = match wanted {
        Wanted::Copy => match crate::own_saves::copy(&Asker::WINDOWS, &own) {
            Some(keep) => keep,
            None => return false,
        },
        Wanted::Leave => Vec::new(),
    };
    if from_steam {
        take_out_of_steam(&Asker::WINDOWS, data, &in_steam);
    }
    remove_folder_dlls(data);
    crate::mover::drop_half_copies(&data.moves());
    if extra == Extra::SettingsAndLibraries {
        for library in libraries::available(data) {
            // (saves that couldn't be copied are only there)
            if keep.iter().any(|game| game.starts_with(&library.dir)) {
                log::info!("{} stays: it has saves that weren't copied", library.dir.display());
            } else {
                ask_library(&library);
            }
        }
    }
    if extra != Extra::Nothing {
        remove_settings(data);
    }
    true
}

/// Asks whether to take what Stroma put into the Launch Options of `games` out of Steam ([`take_out_of_steam`]), as they leave
/// Stroma or it goes (`all_goes`); None when the user cancelled. `user`: who is asked, in the window or in Windows' dialog.
pub fn ask_about_steam(user: &Asker, data: &UserData, games: &[ManagedGame], all_goes: bool) -> Option<bool> {
    if games.is_empty() {
        return Some(false);
    }
    let left_in = match (games.iter().any(ManagedGame::is_through_steam), all_goes) {
        (false, _) => "",
        (true, true) => " With Stroma's line left in there, Steam can't start a game once Stroma is gone.",
        (true, false) => " With Stroma's line left in there, Steam starts it through Stroma, without mods.",
    };
    // (what exactly changes; one whose file can't be read now says so when it is tried)
    let changes: String = games
        .iter()
        .filter_map(|game| {
            let shown = crate::steam_options::preview(data, game, crate::steam_options::Change::TakeOut).ok()?;
            Some(format!("{}\n{shown}\n\n", game.name))
        })
        .collect();
    let chosen = user.ask(
        DialogKind::Info,
        "Take Stroma out of Steam too?",
        &format!("Stroma has set Launch Options in Steam.{left_in}\n\n{changes}Steam restarts for this."),
        &["&Take It Out", "&Leave It"],
        Some(0),
    );
    chosen.map(|button| button == 0)
}

/// Takes what Stroma put into the Launch Options of `games` out of Steam; says so when it can't.
pub fn take_out_of_steam(user: &Asker, data: &UserData, games: &[ManagedGame]) {
    if let Err(e) = crate::steam_options::change(data, games, crate::steam_options::Change::TakeOut) {
        let names = games.iter().map(|g| g.name.to_string()).collect::<Vec<_>>().join(" and ");
        user.tell(
            DialogKind::Warning,
            "Stroma is still in Steam's Launch Options.",
            &format!("{e}.\n\nTake it out by hand: in Steam, right-click {names}, Properties, General."),
        );
    }
}

/// The games Steam starts through Stroma (`steam_start.rs`) besides what is `known` of them, the signed-in account's line
/// (another account's, or not written down by Steam yet): without it, it can't start them until the user takes the line out.
fn through_stroma(data: &UserData, known: &[ManagedGame]) -> String {
    let steam = crate::games::steam::steam_folder();
    let has_line = |game: &ManagedGame| {
        let options = steam.as_deref().zip(game.steam_app_id());
        let options = options.map_or_default(|(steam, id)| crate::games::steam::launch_options(steam, id));
        // (switched on: Steam may not have written the line down yet)
        let lines = options.iter().filter(|o| crate::steam_start::is_through_stroma(o)).count();
        let is_known = known.iter().any(|k| k.id == game.id);
        game.is_through_steam() && if is_known { lines > 1 } else { lines > 0 || game.outside() == Outside::On }
    };
    let names: Vec<String> =
        crate::games::all(data).iter().filter(|g| has_line(g)).map(|g| g.name.to_string()).collect();
    if names.is_empty() {
        return String::new();
    }
    format!(
        "\n\nIn Steam, take Stroma's line out of the Launch Options of {} (right-click it, Properties, General): with it, \
         Steam can't start it once Stroma is gone. Each account in Steam has its own.",
        names.join(" and ")
    )
}

/// Takes Stroma's folder DLL out of every game's folder that has one (#44): without Stroma, the games start as
/// Steam installed them.
fn remove_folder_dlls(data: &UserData) {
    for library in libraries::available(data) {
        for setup in games(&library) {
            if let Err(e) = crate::folder_dll::remove(&setup) {
                Asker::WINDOWS.tell(
                    DialogKind::Warning,
                    "Couldn't take Stroma's DLL out of a game's folder",
                    &e.to_string(),
                );
            }
        }
    }
}

/// Asks whether to delete `library`'s games (and their downloads) and does what was chosen.
fn ask_library(library: &Library) {
    let games = games(library);
    let downloads_size: u64 = games.iter().map(|g| crate::files::size_of(&g.downloads_dir())).sum();
    let total: u64 = games.iter().map(|g| crate::files::size_of(&g.dir)).sum();
    let detail = format!(
        "Its {} ({}) go to the Recycle Bin.{} The games themselves and any other files in this folder stay.",
        match games.len() {
            1 => "game's mods and profiles".to_owned(),
            n => format!("{n} games' mods and profiles"),
        },
        size_text(total.saturating_sub(downloads_size)),
        own_saves(games.iter()),
    );
    let keep_label = format!("Delete It, &Keep Downloads ({})", size_text(downloads_size));
    let buttons: Vec<&str> =
        if downloads_size == 0 { vec!["&Delete Library"] } else { vec!["&Delete Library and Downloads", &keep_label] };
    let message = format!("Delete the library {}?", library.dir.display());
    let Some(chosen) = Asker::WINDOWS.ask(DialogKind::Warning, &message, &detail, &buttons, Some(0)) else { return };
    let keep = chosen == 1;
    let Err(e) = delete(library, keep, &crate::files::recycle) else { return };
    if Asker::WINDOWS.ask_for_good(&e.to_string(), false) == ForGood::No {
        return;
    }
    if let Err(e) = delete(library, keep, &crate::games::delete_for_good) {
        Asker::WINDOWS.tell(
            DialogKind::Warning,
            &format!("Couldn't delete all of {}", library.dir.display()),
            &e.to_string(),
        );
    }
}

/// The profiles of `games` that have their own saves or settings, each with its game: sentences with a space before.
fn own_saves<'a>(games: impl Iterator<Item = &'a GameSetup>) -> String {
    let said = |game: &GameSetup| Some(crate::profile_folders::said_to_go(game)).filter(|said| !said.is_empty());
    games.filter_map(|g| Some(format!(" {}:{}", g.dir.file_name()?.to_string_lossy(), said(g)?))).collect()
}

/// The games in `library`.
fn games(library: &Library) -> Vec<GameSetup> {
    library.games().unwrap_or_default().iter().map(|name| GameSetup::at(library.dir.join(name.as_str()))).collect()
}

/// Deletes what is Stroma's in `library` with `delete`: its games' folders (but the downloads in them when
/// `keep_downloads`), then its marker, so that what is left is a plain folder; the folder itself when nothing is.
fn delete(library: &Library, keep_downloads: bool, delete: &dyn Fn(&Path) -> Result<()>) -> Result<()> {
    for game in games(library) {
        crate::games::remove_folder(&game, keep_downloads, delete)?;
    }
    let marker = library.dir.join(libraries::MARKER);
    crate::files::missing_ok(std::fs::remove_file(&marker)).map_err(io("delete", &marker))?;
    let _ = std::fs::remove_dir(&library.dir); // (refused while there is anything in it)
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
        Asker::WINDOWS.tell(DialogKind::Warning, "Some of Stroma's data couldn't be removed", &failed.join("\n"));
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
    fn deleting_a_library_takes_only_what_is_stromas() {
        let tmp = tempfile::tempdir().unwrap();
        for (keep, others) in [(true, true), (false, true), (false, false)] {
            let library = Library::create(&tmp.path().join("Stroma")).unwrap();
            let game = library.dir.join("Some Game");
            let photo = library.dir.join("Photos").join("cat.jpg");
            crate::testing::touch(&game, &["Downloads\\a.zip", "Mods\\A Mod\\a.txt", crate::games::GAME_FILE]);
            if others {
                crate::testing::touch(&library.dir, &["Photos\\cat.jpg"]);
            }
            delete(&library, keep, &crate::files::recycle).unwrap();
            assert_eq!(game.join("Downloads").join("a.zip").is_file(), keep);
            assert!(!game.join("Mods").exists() && !game.join(crate::games::GAME_FILE).exists());
            assert!(!library.dir.join(libraries::MARKER).exists(), "(no longer a library)");
            assert_eq!(photo.is_file(), others, "(the user's own files stay)");
            assert_eq!(library.dir.exists(), others, "(an empty folder goes)");
            if others {
                std::fs::remove_dir_all(&library.dir).unwrap();
            }
        }
    }
}
