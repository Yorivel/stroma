//! A game that Steam starts through Stroma: `"...\Stroma.exe" --launch %command%` in its Launch Options in Steam.
//!
//! For a game a script extender's loader starts (Skyrim's SKSE): it can't have the folder DLL (`folder_dll.rs`), so this is
//! how its mods play when it is started from Steam (Mods Outside Stroma). Steam puts what it would start in `%command%`'s
//! place. This process then does one of two things, and ends:
//!
//! - It hands the game to Stroma (starting it when it isn't running), which launches it as its Launch on Home does.
//! - It starts what Steam would have: Mods Outside Stroma is off, Stroma's own Play Vanilla asked Steam for it, or Stroma
//!   doesn't know the game. So the line never keeps a game from starting while Stroma is installed.
//!
//! The user puts the line in: Steam keeps its settings in a file it writes over while it runs. Stroma only reads that file.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::desktop::{self, DialogKind};
use crate::error::{io, Result};
use crate::files::{missing_ok, name_key};
use crate::games::{ManagedGame, Outside};
use crate::library::GameSetup;
use crate::user_data::UserData;

/// Steam's start: `--launch <what Steam would start> <its arguments>`.
pub const ARG: &str = "--launch";
/// What it hands to Stroma: `--play <the game's id>`.
pub const PLAY_ARG: &str = "--play";

/// In the game's `generated_dir`, while Play Vanilla waits for Steam: the next start is without mods.
const VANILLA_NOTE: &str = "Play Vanilla";
/// How long that counts: Steam may sync saves or ask something first.
const VANILLA_FOR: Duration = Duration::from_mins(5);
/// How long Stroma may take to start.
const STROMA_STARTS: Duration = Duration::from_secs(60);

/// The line for the game's Launch Options in Steam; `stroma`: Stroma's exe.
pub fn line(stroma: &Path) -> String {
    format!("\"{}\" {ARG} %command%", stroma.display())
}

/// Whether `options` (a game's Launch Options) start it through Stroma.
pub fn is_through_stroma(options: &str) -> bool {
    let options = options.to_ascii_lowercase();
    options.contains("stroma.exe") && options.split_whitespace().any(|word| word == ARG)
}

/// Play Vanilla is about to ask Steam for the game: that start is passed on as it is.
pub fn vanilla_next(setup: &GameSetup) -> Result<()> {
    let note = setup.generated_dir().join(VANILLA_NOTE);
    crate::files::create_dirs([setup.generated_dir()])?;
    std::fs::write(&note, "").map_err(io("write", &note))
}

/// Whether this start is Play Vanilla's; asked once.
pub fn take_vanilla(setup: &GameSetup) -> bool {
    let note = setup.generated_dir().join(VANILLA_NOTE);
    let asked = std::fs::metadata(&note).and_then(|m| m.modified());
    let is_new = asked.is_ok_and(|at| at.elapsed().map_or(true, |since| since < VANILLA_FOR));
    let _ = missing_ok(std::fs::remove_file(&note));
    is_new
}

/// Whether `exe` is in `folder`.
fn is_in(folder: &Path, exe: &Path) -> bool {
    let key = |path: &Path| path.components().map(|c| name_key(&c.as_os_str().to_string_lossy())).collect::<Vec<_>>();
    let (folder, exe) = (key(folder), key(exe));
    exe.len() > folder.len() && exe.starts_with(&folder)
}

/// Whether Stroma plays the game Steam starts now.
fn plays(game: &ManagedGame) -> bool {
    game.is_through_steam() && !take_vanilla(&game.setup) && game.outside() != Outside::Off
}

/// The game Stroma is to launch for a start of `exe`; None: it starts as it is.
fn game_of(data: &UserData, exe: &Path) -> Option<ManagedGame> {
    let games = crate::games::managed(data, &crate::games::steam::installed_apps()).ok()?;
    let id = games.into_iter().find(|g| g.install.as_ref().is_some_and(|dir| is_in(Path::new(dir), exe)))?.id;
    let mut game = ManagedGame::open(data, &id).ok().filter(plays)?;
    if game.outside() == Outside::Unasked {
        let _ = game.set_outside(true); // (who put the line in wants it: the plug says so)
    }
    Some(game)
}

/// Hands the game to Stroma, started first when it isn't running; whether it has it.
fn hand_over(data: &UserData, game: &ManagedGame) -> bool {
    let key = desktop::instance_key(Some(data));
    let args = [PLAY_ARG.to_owned(), game.id.to_string()];
    if desktop::send_to_running(&key, &args, Duration::ZERO) {
        return true;
    }
    // (Windows' Explorer starts it: as this process's child, Steam would count Stroma as the game for as long as it is open)
    let Ok(stroma) = std::env::current_exe() else { return false };
    std::process::Command::new("explorer.exe").arg(stroma).spawn().is_ok()
        && desktop::send_to_running(&key, &args, STROMA_STARTS)
}

/// Starts what Steam would have, and stays for as long as it runs (Steam shows the game as running).
fn start_as_it_is(command: &[String]) {
    let Some((exe, arguments)) = command.split_first() else { return };
    match std::process::Command::new(exe).args(arguments).spawn() {
        Ok(mut process) => {
            let _ = process.wait();
        }
        Err(e) => desktop::tell(0, DialogKind::Warning, "The game couldn't be started.", &format!("{exe}: {e}")),
    }
}

/// `Stroma.exe --launch ...`, started by Steam: `command` is what comes after the argument.
pub fn run(data: Option<&UserData>, command: &[String]) {
    let game = data.zip(command.first()).and_then(|(data, exe)| Some((data, game_of(data, &PathBuf::from(exe))?)));
    if let Some((data, game)) = game {
        if hand_over(data, &game) {
            return;
        }
        let answer = desktop::ask(
            0,
            DialogKind::Warning,
            &format!("Stroma didn't start, so {} would have no mods.", game.name),
            "Start Stroma yourself to see why, or play without mods this time.",
            &["Play &Without Mods", "&Cancel"],
            1,
        );
        if answer != Some(0) {
            return;
        }
    }
    start_as_it_is(command);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_known_again() {
        let line = line(Path::new(r"C:\My Programs\Stroma\Stroma.exe"));
        assert_eq!(line, r#""C:\My Programs\Stroma\Stroma.exe" --launch %command%"#);
        assert!(is_through_stroma(&line) && is_through_stroma(&format!("{line} -windowed")));
        assert!(!is_through_stroma("-windowed") && !is_through_stroma(r#""C:\Other.exe" --launch %command%"#));
    }

    #[test]
    fn a_games_exe_is_known_by_its_folder() {
        let folder = Path::new(r"D:\Steam\steamapps\common\Skyrim Special Edition");
        assert!(is_in(folder, Path::new(r"d:\steam\steamapps\common\skyrim special edition\SkyrimSELauncher.exe")));
        assert!(is_in(folder, Path::new(r"D:/Steam/steamapps/common/Skyrim Special Edition/bin/x.exe")));
        assert!(!is_in(folder, Path::new(r"D:\Steam\steamapps\common\Skyrim Special Edition 2\x.exe")));
        assert!(!is_in(folder, folder));
    }

    /// A game Stroma doesn't know, its name and arguments with spaces.
    #[test]
    #[cfg(windows)]
    fn what_stroma_does_not_launch_starts_as_steam_would() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("a game.cmd");
        std::fs::write(&script, "@echo %~1>\"%~dp0started.txt\"\r\n").unwrap();
        run(None, &[script.display().to_string(), "two words".into()]);
        assert_eq!(std::fs::read_to_string(dir.path().join("started.txt")).unwrap().trim(), "two words");
    }

    /// Only Skyrim needs the line: the others have the folder DLL.
    #[test]
    fn the_games_that_go_through_steam() {
        use crate::games::tests::{setup, steam_app};
        let (tmp, data, library) = setup();
        for (app_id, through) in [(489_830, true), (1_091_500, false), (20_900, false), (7, false)] {
            let app = steam_app(&tmp, app_id, &format!("Game {app_id}"));
            let added = crate::games::add_steam_game_to(&data, &library, &[app], app_id).unwrap();
            let game = ManagedGame::open(&data, &added.id).unwrap();
            assert_eq!((game.is_through_steam(), added.through_steam), (through, through), "{app_id}");
            assert_eq!(game.outside() == Outside::Unsupported, app_id == 7, "{app_id}");
        }
    }

    /// Off, or Play Vanilla's start: as Steam would.
    #[test]
    fn stroma_plays_it_unless_switched_off() {
        use crate::games::tests::{setup, steam_app};
        let (tmp, data, library) = setup();
        let app = steam_app(&tmp, 489_830, "Skyrim");
        let added = crate::games::add_steam_game_to(&data, &library, &[app], 489_830).unwrap();
        let mut game = ManagedGame::open(&data, &added.id).unwrap();
        assert!(plays(&game), "not asked: who put the line in wants it");
        vanilla_next(&game.setup).unwrap();
        assert!(!plays(&game) && plays(&game), "once");
        game.set_outside(false).unwrap();
        assert!(!plays(&game));
        game.set_outside(true).unwrap();
        assert!(plays(&game));
    }

    #[test]
    fn play_vanilla_counts_once() {
        let dir = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(dir.path().join("Skyrim"));
        assert!(!take_vanilla(&setup));
        vanilla_next(&setup).unwrap();
        assert!(take_vanilla(&setup));
        assert!(!take_vanilla(&setup), "the next start has the mods again");
        vanilla_next(&setup).unwrap();
        let old = std::time::SystemTime::now() - VANILLA_FOR - Duration::from_secs(1);
        let note = std::fs::File::options().write(true).open(setup.generated_dir().join(VANILLA_NOTE)).unwrap();
        note.set_modified(old).unwrap();
        drop(note);
        assert!(!take_vanilla(&setup), "Steam never started that one");
    }
}
