//! The mods' DLLs that the game doesn't get because its own folder has another in their place (#160). Windows loads what the
//! game's exe asks for by itself, from the exe's folder first, before the mods' files are there (docs/VFS.md, "Root files and DLL
//! loaders"): the copy lying there is used, whatever its version. Often it is one put there by hand before.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use stroma_game_api::{GamePlugin, ModFile, Start};
use stroma_vfs::image;
use stroma_vfs::launch::Machine;

/// A mod's DLL that isn't used.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Taken {
    /// The mod's place ([`stroma_game_api::ModCopy::order`]).
    pub order: usize,
    /// The DLL's name.
    pub file: String,
    /// The one there stands in for a DLL of Windows, so the game came without it: it may be taken out.
    pub is_extra: bool,
}

/// Those among `files` for the game installed in `folder` (none for a game whose folder gets the mods' files themselves). What
/// can't be read is left out: the session's log says it once the game runs.
pub(super) fn find(plugin: &dyn GamePlugin, folder: &Path, files: &[ModFile]) -> Vec<Taken> {
    let system = system(&folder.join(plugin.game().exe));
    let ours = plugin.folder_dll().map(|dll| dll.path);
    if ours.is_none() && matches!(plugin.start(), Start::Store) {
        return Vec::new();
    }
    find_for(plugin.game().exe, folder, files, ours, (system.as_deref(), &crate::desktop::known_dlls()))
}

fn find_for(
    exe: &str,
    folder: &Path,
    files: &[ModFile],
    ours: Option<&str>,
    (system, known): (Option<&Path>, &[String]),
) -> Vec<Taken> {
    let beside = exe.rfind('\\').map_or("", |end| &exe[..=end]);
    let in_place = |file: &&ModFile| {
        let name = file.path.get(..beside.len()).filter(|start| start.eq_ignore_ascii_case(beside));
        let name = name.map_or("", |start| &file.path[start.len()..]);
        !name.contains('\\')
            && Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("dll"))
            && !ours.is_some_and(|ours| ours.eq_ignore_ascii_case(file.path))
            && !known.iter().any(|dll| dll.eq_ignore_ascii_case(name))
            && folder.join(file.path).is_file()
    };
    let there: Vec<&ModFile> = files.iter().filter(in_place).collect();
    if there.is_empty() {
        return Vec::new();
    }
    let asked = asked_by(&folder.join(exe), system, known);
    let taken = |file: &ModFile| {
        let name = &file.path[beside.len()..];
        if !asked.contains(&name.to_lowercase()) {
            return None;
        }
        // (what another mod manager left in the game's folder is often the very same DLL)
        let (its, mods) = (image::build(&folder.join(file.path)).ok()?, image::build(file.source()).ok()?);
        (its != mods).then(|| Taken {
            order: file.copies[file.copies.len() - 1].order,
            file: name.to_owned(),
            is_extra: system.is_some_and(|system| system.join(name).is_file()),
        })
    };
    there.into_iter().filter_map(taken).collect()
}

/// The DLLs Windows loads for `exe` before any of the game's code runs, in lower case: those it asks for, those they ask for, and so
/// on. The Witcher 3 gets `dxgi.dll` through a DLL beside its exe.
pub fn asked_at_start(exe: &Path) -> HashSet<String> {
    asked_by(exe, system(exe).as_deref(), &crate::desktop::known_dlls())
}

/// Where Windows has the DLLs for programs of `exe`'s kind.
fn system(exe: &Path) -> Option<PathBuf> {
    let name = if matches!(Machine::of_exe(exe), Ok(Machine::X86)) { "SysWOW64" } else { "System32" };
    std::env::var_os("SystemRoot").map(|windows| Path::new(&windows).join(name))
}

/// [`asked_at_start`], each DLL looked for as Windows does: beside the exe, then in `system`, but one of its `known` ones only there.
/// What can't be read asks for nothing.
fn asked_by(exe: &Path, system: Option<&Path>, known: &[String]) -> HashSet<String> {
    let (mut all, mut left) = (HashSet::new(), vec![exe.to_owned()]);
    while let Some(file) = left.pop() {
        for name in image::imports(&file).unwrap_or_default() {
            let name = name.to_lowercase();
            if all.contains(&name) {
                continue;
            }
            let beside = (!known.iter().any(|dll| dll.eq_ignore_ascii_case(&name))).then(|| exe.with_file_name(&name));
            let places = [beside, system.map(|system| system.join(&name))];
            left.extend(places.into_iter().flatten().find(|place| place.is_file()));
            all.insert(name);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::ModCopy;

    #[test]
    fn a_dll_the_game_loads_from_its_own_folder_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let (game, of_mod, system) = (dir.path().join("game"), dir.path().join("mod"), dir.path().join("system"));
        let write = |root: &Path, name: &str, made: u32, asks: &[&str]| {
            std::fs::create_dir_all(root.join("bin")).unwrap();
            std::fs::write(root.join("bin").join(name), image::made_up(made, asks)).unwrap();
        };
        write(
            &game,
            "Game.exe",
            1,
            &["DSOUND.dll", "own.dll", "same.dll", "version.dll", "hid.dll", "bad.dll", "known.dll"],
        );
        for (name, there, mods) in [
            ("dsound.dll", Some(1), 2),
            ("own.dll", Some(1), 2),
            ("same.dll", Some(1), 1),
            ("version.dll", None, 2),
            ("later.dll", Some(1), 2),
            ("hid.dll", Some(1), 2),
            ("bad.dll", Some(1), 2),
            ("known.dll", Some(1), 2),
        ] {
            if let Some(made) = there {
                write(&game, name, made, &[]);
            }
            write(&of_mod, name, mods, &[]);
        }
        std::fs::write(of_mod.join(r"bin\bad.dll"), "no program").unwrap();
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("dsound.dll"), "").unwrap();
        let paths = [
            r"Bin\dsound.dll",
            r"bin\own.dll",
            r"bin\same.dll",
            r"bin\version.dll",
            r"bin\later.dll",
            r"bin\hid.dll",
            r"bin\bad.dll",
            r"bin\known.dll",
            r"bin\sub\own.dll",
            "own.dll",
            "\u{e4}\u{e4}\u{e4}.dll",
        ];
        let copy = |path: &str| ModCopy { order: 3, from: "Mod", source: of_mod.join(path), over: &[] };
        let files: Vec<ModFile> = paths.iter().map(|path| ModFile { path, copies: vec![copy(path)] }).collect();
        let find = |files: &[ModFile]| {
            find_for(r"bin\Game.exe", &game, files, Some(r"bin\hid.dll"), (Some(&system), &["KNOWN.dll".to_owned()]))
        };
        let taken = |file: &str, is_extra| Taken { order: 3, file: file.to_owned(), is_extra };
        assert_eq!(find(&files), [taken("dsound.dll", true), taken("own.dll", false)]);
        std::fs::remove_file(game.join(r"bin\Game.exe")).unwrap();
        assert_eq!(find(&files), []);
    }

    #[test]
    fn what_a_dll_asks_for_is_loaded_at_the_start_too() {
        let dir = tempfile::tempdir().unwrap();
        let (game, system) = (dir.path().join("game"), dir.path().join("system"));
        let write = |root: &Path, name: &str, asks: &[&str]| {
            std::fs::create_dir_all(root).unwrap();
            std::fs::write(root.join(name), image::made_up(1, asks)).unwrap();
        };
        write(&game, "Game.exe", &["Upscaler.dll", "known.dll"]);
        write(&game, "upscaler.dll", &["DXGI.dll", "upscaler.dll"]);
        write(&game, "dxgi.dll", &["of_system.dll"]);
        write(&game, "known.dll", &["never.dll"]);
        write(&game, "later.dll", &["later_too.dll"]);
        write(&system, "known.dll", &["gone.dll"]);
        write(&system, "of_system.dll", &["version.dll"]);
        let asked = asked_by(&game.join("Game.exe"), Some(&system), &["Known.dll".to_owned()]);
        let mut asked: Vec<_> = asked.iter().map(String::as_str).collect();
        asked.sort_unstable();
        assert_eq!(asked, ["dxgi.dll", "gone.dll", "known.dll", "of_system.dll", "upscaler.dll", "version.dll"]);
    }

    #[cfg(windows)]
    #[test]
    fn windows_tells_its_known_dlls() {
        let known = crate::desktop::known_dlls();
        assert!(known.iter().any(|dll| dll.eq_ignore_ascii_case("kernel32.dll")), "{known:?}");
    }
}
