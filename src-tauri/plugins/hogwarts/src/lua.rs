//! Script mods for UE4SS. It has its `Mods` beside itself: in `ue4ss` since version 3.0.1, beside the exe before that; a mod made for
//! the one is brought to the other. It starts those that have an `enabled.txt`, and those that `Mods\mods.txt` switches on:
//! each mod that brings such a list means only itself, so they are made into one.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use stroma_game_api::{is_under, Content, Made, Making, ModCopy, ModFile, Unfit};

#[cfg(test)]
use crate::place::EXE;
use crate::place::SCRIPTS;

/// UE4SS itself, in its two places.
pub(crate) const NEW: &str = r"Phoenix\Binaries\Win64\ue4ss\UE4SS.dll";
pub(crate) const OLD: &str = r"Phoenix\Binaries\Win64\UE4SS.dll";
/// Its mods' folder beside the exe.
pub(crate) const OLD_SCRIPTS: &str = r"Phoenix\Binaries\Win64\Mods";
const LIST: &str = "mods.txt";
/// A mod of UE4SS's own, which has to be the last of the list.
pub(crate) const LAST: &str = "Keybinds";

/// The folder for mods of the UE4SS there is: the mods', else the one in the `game`'s folder.
fn folder(game: &Path, files: &[ModFile]) -> Option<&'static str> {
    let of_mods = |path: &str| files.iter().any(|file| file.path.eq_ignore_ascii_case(path));
    let places = [(NEW, SCRIPTS), (OLD, OLD_SCRIPTS)];
    let mods = places.iter().find(|(path, _)| of_mods(path));
    mods.or_else(|| places.iter().find(|(path, _)| game.join(path).is_file())).map(|(_, folder)| *folder)
}

/// The path in UE4SS's `Mods` of a file that is in either of the two.
fn inside(path: &str) -> Option<&str> {
    [SCRIPTS, OLD_SCRIPTS].into_iter().find(|folder| is_under(path, folder)).map(|folder| &path[folder.len() + 1..])
}

/// Whether several mods' files at `path` are made into one.
pub fn is_merged(path: &str) -> bool {
    inside(path).is_some_and(|name| name.eq_ignore_ascii_case(LIST))
}

/// The mods that a list switches on or off, in its order.
pub(crate) fn listed(bytes: &[u8]) -> Vec<(String, bool)> {
    let text = String::from_utf8_lossy(bytes);
    let lines = text.trim_start_matches('\u{feff}').lines().filter(|line| !line.trim_start().starts_with(';'));
    lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, on)| (name.trim().to_owned(), on.trim().starts_with('1')))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

/// Brings the script mods where the UE4SS that is there looks for them, makes their lists into one, and switches on those that
/// say nothing about it.
pub fn make(game: &Path, files: &[ModFile], making: &mut Making) {
    let Some(folder) = folder(game, files) else { return };
    let all: Vec<(&ModFile, &str)> = files.iter().filter_map(|file| Some((file, inside(file.path)?))).collect();
    let is_there = |file: &ModFile| is_under(file.path, folder);
    let there: BTreeSet<String> =
        all.iter().filter(|(file, _)| is_there(file)).map(|(_, name)| name.to_lowercase()).collect();
    for (file, name) in &all {
        // (a mod that has both: its own one for this version stays)
        if is_there(file) || name.eq_ignore_ascii_case(LIST) || there.contains(&name.to_lowercase()) {
            continue;
        }
        let content = Content::Same(file.source().to_owned());
        making.made.push(Made { path: format!(r"{folder}\{name}"), content, from: Vec::new() });
        making.unused.extend(file.copies.iter().map(|copy| copy.source.clone()));
    }

    let mut lists: Vec<(&ModCopy, Vec<(String, bool)>)> = Vec::new();
    for (file, _) in all.iter().filter(|(_, name)| name.eq_ignore_ascii_case(LIST)) {
        for copy in &file.copies {
            if let Ok(bytes) = std::fs::read(&copy.source) {
                lists.push((copy, listed(&bytes)));
            }
        }
    }
    lists.sort_by_key(|(copy, _)| copy.order);
    let own = std::fs::read(game.join(folder).join(LIST)).map_or_default(|bytes| listed(&bytes));
    let (mut names, mut on): (Vec<String>, BTreeMap<String, bool>) = (Vec::new(), BTreeMap::new());
    for (name, is_on) in own.iter().chain(lists.iter().flat_map(|(_, list)| list)) {
        if on.insert(name.to_lowercase(), *is_on).is_none() {
            names.push(name.clone());
        }
    }
    // (one that lies where the other UE4SS looks isn't read there)
    let is_elsewhere = all.iter().any(|(file, name)| name.eq_ignore_ascii_case(LIST) && !is_there(file));
    if lists.len() > 1 || !lists.is_empty() && (is_elsewhere || !own.is_empty()) {
        names.sort_by_key(|name| name.eq_ignore_ascii_case(LAST));
        let mut text = "; Made by Stroma from the lists of the mods that are on.\r\n".to_owned();
        for name in &names {
            let _ = write!(text, "{name} : {}\r\n", u8::from(on[&name.to_lowercase()]));
        }
        let from = if own.is_empty() { Vec::new() } else { vec![format!(r"{folder}\{LIST}")] };
        making.made.push(Made { path: format!(r"{folder}\{LIST}"), content: Content::Bytes(text.into_bytes()), from });
    }

    let mods: BTreeSet<&str> = all.iter().filter_map(|(_, name)| name.split_once('\\')).map(|(name, _)| name).collect();
    for name in mods {
        let has = |inner: &str| {
            let path = format!(r"{name}\{inner}");
            all.iter().any(|(_, other)| other.eq_ignore_ascii_case(&path))
        };
        // (switched off by its own list, as UE4SS does with some that it brings. What another one says about it, the one in the
        // game's folder most of all, is from before: here the mod list says whether it is on)
        let of: BTreeSet<usize> = all
            .iter()
            .filter(|(_, path)| path.split_once('\\').is_some_and(|(its, _)| its.eq_ignore_ascii_case(name)))
            .flat_map(|(file, _)| file.copies.iter().map(|copy| copy.order))
            .collect();
        let its_own = lists.iter().filter(|(copy, _)| of.contains(&copy.order)).flat_map(|(_, list)| list);
        let is_listed = its_own.map(|(listed, _)| listed).any(|listed| listed.eq_ignore_ascii_case(name));
        let says = on.get(&name.to_lowercase()).is_some_and(|is_on| *is_on) || is_listed || has("enabled.txt");
        if !says && (has(r"Scripts\main.lua") || has(r"dlls\main.dll")) {
            let path = format!(r"{folder}\{name}\enabled.txt");
            making.made.push(Made { path, content: Content::Bytes(Vec::new()), from: Vec::new() });
        }
    }
}

/// The script mods and the blueprint mods, where there is no UE4SS to load them.
pub fn unfit(game: &Path, files: &[ModFile]) -> Vec<Unfit> {
    if folder(game, files).is_some() {
        return Vec::new();
    }
    let mut told = BTreeSet::new();
    let mut all = Vec::new();
    for file in files {
        let lower = file.path.to_ascii_lowercase();
        let is_script = inside(file.path).is_some()
            && [r"\scripts\main.lua", r"\dlls\main.dll"].iter().any(|end| lower.ends_with(end));
        let is_blueprint = is_under(file.path, crate::place::LOGIC) && [".pak"].iter().any(|end| lower.ends_with(end));
        let Some(copy) = file.copies.last().filter(|copy| (is_script || is_blueprint) && told.insert(copy.order))
        else {
            continue;
        };
        let what = if is_script {
            inside(file.path).and_then(|name| name.split('\\').next())
        } else {
            file.path.rsplit('\\').next()
        };
        all.push(Unfit {
            order: Some(copy.order),
            file: what.unwrap_or(file.path).to_owned(),
            why: "needs UE4SS, which isn't there or is off: without it the game doesn't load the mod".to_owned(),
            needed: String::new(),
        });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// What the plugin makes of `files`, each with its mod's place and its text; `UE4SS.dll` is in the game's folder at `own`.
    fn made(own: &str, files: &[(&str, usize, &str)]) -> (Vec<(String, String)>, usize) {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(own).parent().unwrap()).unwrap();
        std::fs::write(tmp.path().join(own), "").unwrap();
        let mut all: Vec<ModFile> = Vec::new();
        for (at, (path, order, text)) in files.iter().enumerate() {
            let source = tmp.path().join(at.to_string());
            std::fs::write(&source, text).unwrap();
            let copy = ModCopy { order: *order, from: "Mod", source, over: &[] };
            match all.iter_mut().find(|file| file.path == *path) {
                Some(file) => file.copies.push(copy),
                None => all.push(ModFile { path, copies: vec![copy] }),
            }
        }
        let mut making = Making::default();
        make(tmp.path(), &all, &mut making);
        let text = |content: &Content| match content {
            Content::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            Content::Same(path) => std::fs::read_to_string(path).unwrap(),
            other => panic!("{other:?}"),
        };
        let made = making.made.iter().map(|made| (made.path.replace(EXE, "~"), text(&made.content))).collect();
        (made, making.unused.len())
    }

    #[test]
    fn script_mods_go_where_the_ue4ss_that_is_there_looks() {
        let old = r"Phoenix\Binaries\Win64\Mods\Skip\Scripts\main.lua";
        let enabled = r"Phoenix\Binaries\Win64\Mods\Skip\enabled.txt";
        let files = [(old, 0, "script"), (enabled, 0, "")];
        let (now, unused) = made(NEW, &files);
        let shown: Vec<_> = now.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
        assert_eq!(shown, [(r"~\ue4ss\Mods\Skip\Scripts\main.lua", "script"), (r"~\ue4ss\Mods\Skip\enabled.txt", "")]);
        assert_eq!(unused, 2);
        assert_eq!(made(OLD, &files), (vec![], 0));
        assert_eq!(made(OLD, &files[..1]).0, [(r"~\Mods\Skip\enabled.txt".to_owned(), String::new())]);
    }

    #[test]
    fn the_mods_lists_are_one() {
        let list = r"Phoenix\Binaries\Win64\ue4ss\Mods\mods.txt";
        let ours = "A : 1\r\nB : 0\r\n; Keep this last\r\nKeybinds : 1\r\n";
        let (now, _) = made(NEW, &[(list, 0, ours), (list, 2, "C : 1\nb : 1\n")]);
        let [(path, text)] = &now[..] else { panic!("{now:?}") };
        assert_eq!(path, r"~\ue4ss\Mods\mods.txt");
        assert!(text.ends_with("on.\r\nA : 1\r\nB : 1\r\nC : 1\r\nKeybinds : 1\r\n"), "{text}");
        assert!(is_merged(list) && !is_merged(r"Phoenix\Binaries\Win64\ue4ss\Mods\A\mods.txt"));
        assert_eq!(made(NEW, &[(list, 0, ours)]).0, [], "one alone stays as it is");
    }

    #[test]
    fn a_list_for_the_other_ue4ss_is_read_too() {
        let (now, _) = made(NEW, &[(r"Phoenix\Binaries\Win64\Mods\mods.txt", 0, "A : 1\n")]);
        assert_eq!(now.len(), 1);
        assert_eq!(now[0].0, r"~\ue4ss\Mods\mods.txt");
        assert!(now[0].1.ends_with("A : 1\r\n"));
    }

    #[test]
    fn only_a_mods_own_list_switches_it_off() {
        let list = r"Phoenix\Binaries\Win64\ue4ss\Mods\mods.txt";
        let script = r"Phoenix\Binaries\Win64\ue4ss\Mods\Split\Scripts\main.lua";
        let enabled = |files: &[(&str, usize, &str)]| {
            let (now, _) = made(NEW, files);
            now.iter().any(|(path, _)| path == r"~\ue4ss\Mods\Split\enabled.txt")
        };
        assert!(!enabled(&[(list, 0, "Split : 0\n"), (script, 0, "")]), "as UE4SS brings some");
        assert!(enabled(&[(list, 0, "Split : 0\n"), (script, 1, "")]), "another mod's list says nothing about it");
        assert!(!enabled(&[(list, 0, "Split : 1\n"), (script, 1, "")]), "on by the list already");
    }

    #[test]
    fn without_ue4ss_its_mods_are_told() {
        let copy = |order| vec![ModCopy { order, from: "Mod", source: PathBuf::new(), over: &[] }];
        let files = [
            ModFile { path: r"Phoenix\Binaries\Win64\ue4ss\Mods\Skip\Scripts\main.lua", copies: copy(0) },
            ModFile { path: r"Phoenix\Content\Paks\LogicMods\Clock.pak", copies: copy(1) },
            ModFile { path: r"Phoenix\Content\Paks\~mods\Robe.pak", copies: copy(2) },
        ];
        let told = unfit(Path::new("nowhere"), &files);
        assert_eq!(
            told.iter().map(|one| (one.order, one.file.as_str())).collect::<Vec<_>>(),
            [(Some(0), "Skip"), (Some(1), "Clock.pak")]
        );
        let own = ModFile { path: NEW, copies: copy(3) };
        assert_eq!(unfit(Path::new("nowhere"), &[own]), []);
    }
}
