//! The log that a crash of the game left: Skyrim's Crash Logger, an SKSE mod, writes one beside SKSE's own logs
//! ([`stroma_game_api::CrashLogs`]). It names program files, and Stroma knows whose mod each is.
//!
//! What it says is a hint, not a verdict. The file the game crashed in is where it went wrong, mostly the right mod to
//! look at. The others on the probable call stack only were at work. The rest of the log, a scan of the whole stack and the
//! objects in it, names whatever lay about, so it isn't read.
//!
//! A crash of a game that was closing already is nobody's concern (some mods do so at every end, as `RaceMenu`'s DLL as it
//! clears up): it is only noted in Stroma's log.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::files::same_name;
use crate::games::ManagedGame;
use crate::library::fault_search;
use crate::library::load_order::Entry;
use crate::profile_folders::{self, Kind};

/// A mod's program file that a crash log names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub file: String,
    pub of_mod: String,
}

/// What a crash log says of the mods.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Crash {
    /// The log.
    pub path: PathBuf,
    /// The one it crashed in; None: in the game itself, or in Windows.
    pub inside: Option<Named>,
    /// Those that were at work then, the nearest first.
    pub near: Vec<Named>,
}

/// The crash that a run of `profile` since `since` left a log of. A run of the search for the faulty mod (`is_search`) left it
/// in the copies it played. None as well for one that came while the game was closing.
pub fn of_run(managed: &ManagedGame, profile: &str, is_search: bool, since: SystemTime) -> Option<Crash> {
    let logs = managed.plugin()?.crash_logs()?;
    let profile = managed.setup.existing_profile(profile).ok()?;
    // (beside the profile's own settings, when it has some)
    let dir = if is_search { fault_search::stand_in_of(&managed.setup) } else { managed.setup.profile_dir(&profile) };
    let path = newest(&folder_of(managed, &dir)?, since)?;
    let text = std::fs::read(&path)
        .inspect_err(|e| log::warn!("{}: the crash log {} can't be read: {e}", managed.name, path.display()))
        .ok()?;
    let order = managed.setup.saved_load_order(&profile).ok()?;
    let mods = managed.setup.mods_dir();
    // (the last one on that has it is the one the game gets)
    let of_mod = |file: &str| {
        order.entries.iter().rev().find_map(|entry| match entry {
            Entry::Mod { name, enabled: true, .. } => {
                mods.join(name).join(logs.plugins).join(file).is_file().then(|| name.to_string())
            }
            _ => None,
        })
    };
    let text = String::from_utf8_lossy(&text);
    let (inside, near) = read(&text, of_mod);
    let names = |all: &[Named]| all.iter().map(|n| format!("{} ({})", n.file, n.of_mod)).collect::<Vec<_>>().join(", ");
    log::info!(
        "{} crashed{}, by {}: in {}; at work: {}",
        managed.name,
        if while_closing(&text) { " while it was closing" } else { "" },
        path.file_name().map_or_default(|name| name.to_string_lossy()),
        inside.as_ref().map_or_else(|| "none of the mods".into(), |n| names(std::slice::from_ref(n))),
        names(&near)
    );
    (!while_closing(&text)).then_some(Crash { path, inside, near })
}

/// The newest crash log of the open profile's written since `since`, whatever it says.
pub fn last(managed: &ManagedGame, since: SystemTime) -> Option<PathBuf> {
    newest(&folder_of(managed, &managed.setup.profile_dir(managed.profile()))?, since)
}

/// Where the crash logs of a run are whose profile's folder is `dir`; None: the game has none that Stroma knows.
fn folder_of(managed: &ManagedGame, dir: &Path) -> Option<PathBuf> {
    let plugin = managed.plugin()?;
    let folder = profile_folders::real(plugin.crash_logs()?.folder).into_iter().next()?;
    let own = profile_folders::has(dir, Kind::Settings)
        .then(|| profile_folders::pairs(plugin, Kind::Settings, dir).into_iter().find(|pair| pair.real == folder))
        .flatten();
    Some(own.map_or(folder, |pair| pair.own))
}

/// Whether the log `text` says, before what it tells of the crash, that the game was closing already.
fn while_closing(text: &str) -> bool {
    let mut head = text.lines().take_while(|line| !line.starts_with("Unhandled exception"));
    head.any(|line| line.contains("already exiting when this crash happened"))
}

/// The newest crash log in `folder` written since `since`.
fn newest(folder: &Path, since: SystemTime) -> Option<PathBuf> {
    let logs = std::fs::read_dir(folder).ok()?.flatten().filter(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        name.strip_prefix("crash-").is_some_and(|rest| rest.rsplit('.').next() == Some("log"))
    });
    let written = logs.filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())));
    written.filter(|(at, _)| *at >= since).max().map(|(_, path)| path)
}

/// What the log `text` says: the mod's file it crashed in, and those on the probable call stack; `of_mod` names the mod
/// of a file.
fn read(text: &str, of_mod: impl Fn(&str) -> Option<String>) -> (Option<Named>, Vec<Named>) {
    /// (Crash Logger's own, which is on the stack of some crashes as it writes them down)
    const LOGGER: &str = "CrashLogger.dll";
    let named = |file: &str| {
        let of_mod = if same_name(file, LOGGER) { None } else { of_mod(file) };
        Some(Named { file: file.to_owned(), of_mod: of_mod? })
    };
    let mut lines = text.lines();
    let at = lines.find(|line| line.starts_with("Unhandled exception"));
    let inside = at.and_then(module).and_then(&named);
    let mut near: Vec<Named> = Vec::new();
    let stack =
        lines.skip_while(|line| !line.contains("CALL STACK")).skip(1).take_while(|line| !line.trim().is_empty());
    // (newer versions mark each frame: [P]robable, or only found by a [S]can)
    for file in stack.filter(|line| !line.contains("][S]")).filter_map(module) {
        let new = !inside.iter().chain(&near).any(|n| same_name(&n.file, file));
        near.extend(named(file).filter(|_| new));
    }
    (inside, near)
}

/// The program file that a line of the log names with a place in it (`Some.dll+0012AB`).
fn module(line: &str) -> Option<&str> {
    // (what is after the place is an instruction, or a path of its author's)
    let lower = line.to_ascii_lowercase(); // (some are named `.DLL`; the places in the text stay the same)
    let end = lower.find(".dll+").or_else(|| lower.find(".exe+"))? + ".dll".len();
    let before = &line[..end];
    // (its name may have spaces: it starts after the address)
    let address = before.rfind("0x")?;
    let start = address + before[address..].find(' ')?;
    Some(line[start..end].trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLDER: &str = "Skyrim SSE v1.6.1170\nCrashLoggerSSE v1-16-0-0\n\nUnhandled exception \"EXCEPTION_ACCESS_VIOLATION\" at 0x7FFE5E656DB7 My Mod.dll+00B6DB7\tmov rcx, [rbx+0x38] |  D:\\a\\Font.cpp:78 void Load(void)\n\nPROBABLE CALL STACK:\n\t[0] 0x7FFE5E656DB7           My Mod.dll+00B6DB7\tmov rcx, [rbx+0x38] |  D:\\a\\Font.cpp:78\n\t[1] 0x7FFEEC842BF2 skse64_1_6_1170.dll+0082BF2\n\t[2] 0x7FF609762FCC        SkyrimSE.exe+0642FCC -> 36553+0x3FC\tcmp dword ptr [0x00007FF60C7111D0], 0x02\n\t[3] 0x7FFE5DA64153   Water.dll+0024153\n\nREGISTERS:\n\tRAX 0x7FFE5E891E50     (void* -> Other.dll+02F1E50)\n";
    const NEWER: &str = "Unhandled exception \"EXCEPTION_ACCESS_VIOLATION\" at 0x000000000000\n\nCALL STACK ([P]robable / [S]tack scan):\n\t[ 0][P] 0x7FFE6C62A0BD       CrashLogger.dll+00DA0BD\tcmp rax, rbx\n\t[ 1][P] 0x7FFE6C62A0BE       Water.dll+00DA0BD\n\t[ 2][P] 0x7FFE6C62A0BF       water.dll+00DA0BE\n\t[10][S] 0x7FFE847E0E05       Other.dll+00F0E05\tmov r8d, eax\n\nREGISTERS:\n";

    fn of_mod(file: &str) -> Option<String> {
        ["My Mod.dll", "Water.dll", "Other.dll", "CrashLogger.dll"]
            .iter()
            .find(|known| same_name(known, file))
            .map(|known| format!("The {}", known.trim_end_matches(".dll")))
    }

    fn named(file: &str, of_mod: &str) -> Named {
        Named { file: file.into(), of_mod: of_mod.into() }
    }

    #[test]
    fn a_crash_log_names_the_mod_it_crashed_in_and_those_at_work() {
        let (inside, near) = read(OLDER, of_mod);
        assert_eq!(inside, Some(named("My Mod.dll", "The My Mod")));
        assert_eq!(near, [named("Water.dll", "The Water")]);
        // (the logger itself is no suspect, nor is what only lay on the stack)
        assert_eq!(read(NEWER, of_mod), (None, vec![named("Water.dll", "The Water")]));
        let shouted = "Unhandled exception \"EXCEPTION_ACCESS_VIOLATION\" at 0x7FFB7F26AE57 WATER.DLL+004AE57\tmov ecx, [r15+0x04]";
        assert_eq!(read(shouted, of_mod), (Some(named("WATER.DLL", "The Water")), vec![]));
        assert_eq!(read("", of_mod), (None, vec![]));
        assert_eq!(read("Unhandled exception\nCALL STACK:\n[0] 0x1 .dll+\n0x.dll+", of_mod), (None, vec![]));
    }

    #[test]
    fn a_crash_of_a_closing_game_is_told_apart() {
        let closing = format!(
            "CrashLoggerSSE v1-29-5-0\nThe game was already exiting when this crash happened; system details are omitted.\n\n{NEWER}"
        );
        assert!(while_closing(&closing));
        assert!(!while_closing(NEWER) && !while_closing(OLDER) && !while_closing(""));
    }

    #[test]
    fn only_a_log_of_this_run_counts() {
        let dir = tempfile::tempdir().unwrap();
        crate::testing::files(dir.path(), &[("crash-1.log", ""), ("CrashLogger.log", ""), ("crash-2.txt", "")]);
        let now = SystemTime::now();
        let hour = std::time::Duration::from_secs(3600);
        assert_eq!(newest(dir.path(), now - hour), Some(dir.path().join("crash-1.log")));
        assert_eq!(newest(dir.path(), now + hour), None);
        assert_eq!(newest(&dir.path().join("none"), now - hour), None);
    }
}
