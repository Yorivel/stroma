//! User packages: mods made with the game's own editor. Each is a folder that the player puts into their documents
//! (`UserContent\<name>`, with `pack0.dzip` and often `scripts.dzip`, texts and a picture) and switches on in the game's launcher,
//! which keeps the list [`LIST`].
//!
//! In Stroma they stay in their mod, in [`FOLDER`]. The game finds them in the documents all the same, where nothing is put:
//! [`make`] says where it is to look, and gives it the list. TESTED in the game: the package listed last wins over the others,
//! each wins over the game's own, and a folder is looked for by its name alone. Their scripts are merged with the other mods'
//! ([`scripts`](crate::scripts)).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use stroma_game_api::described::merge_into;
use stroma_game_api::order::arrange;
use stroma_game_api::{io, subfolders, Content, Made, Making, ModFile, ModOrder, Part, Result};

use crate::dzip;
use crate::scripts::is_script;

/// Where the mods have their user packages.
pub const FOLDER: &str = "UserContent";
/// Where the game looks for them.
const DOCUMENTS: &str = r"%DOCUMENTS%\Witcher 2\UserContent";
/// The game's list of those that are on.
const LIST: &str = r"%DOCUMENTS%\Witcher 2\Config\UserContent.ini";
/// Its one section.
const SECTION: &str = "[Packages]";
/// What a package has in it. The game only takes one that has the first.
const FILES: &str = "pack0.dzip";
const SCRIPTS: &str = "scripts.dzip";
/// Its name and what it does, for people.
const ABOUT: &str = "config.ini";

/// The game's list, as Stroma uses it.
pub const ORDER: ModOrder = ModOrder { list: LIST, place, off: |_| Vec::new(), with };

/// The package that the file at game path `path` is in, and its path there.
fn split(path: &str) -> Option<(&str, &str)> {
    let (top, rest) = path.split_once('\\')?;
    rest.split_once('\\').filter(|_| top.eq_ignore_ascii_case(FOLDER))
}

/// Whether the file at `path` has a package's scripts.
pub fn is_scripts(path: &str) -> bool {
    split(path).is_some_and(|(_, file)| file.eq_ignore_ascii_case(SCRIPTS))
}

/// The name of the package that the file at `path` is what the game loads of.
pub fn name_of(path: &str) -> Option<&str> {
    split(path).filter(|(_, file)| file.eq_ignore_ascii_case(FILES)).map(|(name, _)| name)
}

/// The mods' packages that the game can load, and those of `more`, the one that wins last.
fn all<'a>(files: &[ModFile<'a>], more: &'a [As]) -> Vec<&'a str> {
    let mut found: BTreeMap<String, (&str, usize, &[usize])> = BTreeMap::new();
    for file in files {
        let (Some(name), Some(copy)) = (name_of(file.path), file.copies.last()) else { continue };
        found.insert(name.to_lowercase(), (name, copy.order, copy.over));
    }
    // (one mod's by their names, and its own user packages win)
    let more = more.iter().map(|one| (&*one.name, one.order, one.over));
    let mut all: Vec<_> = more.chain(found.into_values()).collect();
    all.sort_by_key(|(_, order, _)| *order);
    arrange(all.len(), |a, b| all[a].2.contains(&all[b].1)).into_iter().map(|at| all[at].0).collect()
}

/// A package that only lies in the mod as another kind, and is given to the game as a user package ([`packs`](crate::packs)).
pub struct As<'a> {
    /// What it is called as one.
    pub name: String,
    /// The file.
    pub source: &'a Path,
    /// Its mod's place, and those it wins over by a rule, as [`ModCopy`](stroma_game_api::ModCopy) has them.
    pub order: usize,
    /// (see `order`)
    pub over: &'a [usize],
}

/// Has the game find the mods' packages, and `more`, and switch them on. Their scripts it gets merged.
pub fn make(files: &[ModFile], more: &[As], making: &mut Making) {
    let scripts = files.iter().filter(|file| is_scripts(file.path));
    making.unused.extend(scripts.flat_map(|file| &file.copies).map(|copy| copy.source.clone()));
    making.made.extend(more.iter().map(|one| Made {
        path: format!(r"{FOLDER}\{}\{FILES}", one.name),
        content: Content::Same(one.source.to_owned()),
        from: Vec::new(),
    }));
    let all = all(files, more);
    if all.is_empty() {
        return;
    }
    making.folders.extend(all.iter().map(|name| (format!(r"{DOCUMENTS}\{name}"), format!(r"{FOLDER}\{name}"))));
    making.outside.push((LIST, list("", &all).into_bytes()));
}

/// The name that `line` of the list switches on.
fn mounted(line: &str) -> Option<&str> {
    let (key, name) = line.split_once('=')?;
    key.trim().eq_ignore_ascii_case("Mount").then(|| name.trim())
}

/// The list `users` with `names` on behind its own.
fn list(users: &str, names: &[&str]) -> String {
    let is_ours =
        |line: &&str| mounted(line).is_some_and(|its| names.iter().any(|name| name.eq_ignore_ascii_case(its)));
    let mut lines: Vec<&str> = users.lines().filter(|line| !is_ours(line)).collect();
    let is_section = |line: &str| line.trim().eq_ignore_ascii_case(SECTION);
    let section = lines.iter().position(|line| is_section(line)).unwrap_or_else(|| {
        lines.push(SECTION);
        lines.len() - 1
    });
    let next = lines[section + 1..].iter().position(|line| line.trim_start().starts_with('['));
    let mut end = next.map_or(lines.len(), |next| section + 1 + next);
    while lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    let ours = names.iter().map(|name| format!("Mount={name}"));
    let (before, after) = (lines[..end].iter(), lines[end..].iter());
    let all = before.map(|&line| line.to_owned()).chain(ours).chain(after.map(|&line| line.to_owned()));
    all.map(|line| line + "\r\n").collect()
}

/// The list Stroma `made`, behind what the player has in `users`: packages in the documents themselves.
fn with(made: &[u8], users: &[u8], _: &Path) -> Vec<u8> {
    let made = String::from_utf8_lossy(made);
    let names: Vec<&str> = made.lines().filter_map(mounted).collect();
    list(String::from_utf8_lossy(users).trim_start_matches('\u{feff}'), &names).into_bytes()
}

/// The place `list` gives the package that the file at `path` is in: the one listed last wins.
fn place(list: &[u8], path: &str) -> Option<usize> {
    let (name, _) = split(path)?;
    let list = String::from_utf8_lossy(list);
    let names: Vec<&str> = list.lines().filter_map(mounted).collect();
    names.iter().rev().position(|its| its.eq_ignore_ascii_case(name))
}

/// Whether the folder `dir` of an archive is a package, or holds one as the documents do.
pub fn is_whole(dir: &Path) -> bool {
    is_package(dir) || way_in(dir).is_some()
}

/// Whether a package of the mod at `root` has scripts.
///
/// # Errors
/// The mod's folder for packages can't be read.
pub fn has_scripts(root: &Path) -> Result<bool> {
    let content = root.join(FOLDER);
    let all = if content.is_dir() { subfolders(&content)? } else { Vec::new() };
    Ok(all.iter().any(|folder| content.join(folder).join(SCRIPTS).is_file()))
}

fn is_package(dir: &Path) -> bool {
    let is_games = dir.file_name().is_some_and(|name| name.eq_ignore_ascii_case("CookedPC"));
    !is_games && [FILES, SCRIPTS].iter().any(|file| dir.join(file).is_file())
}

/// The folder for packages in `dir`, which stands for the player's documents or a folder of them.
fn way_in(dir: &Path) -> Option<PathBuf> {
    const DOCUMENTS: [&str; 5] = ["Documents", "My Documents", "User Folder", "Witcher 2", "The Witcher 2"];
    let name = dir.file_name()?;
    if !DOCUMENTS.iter().any(|its| name.eq_ignore_ascii_case(its)) {
        return None;
    }
    let content = dir.join(FOLDER);
    if content.is_dir() {
        return Some(content);
    }
    subfolders(dir).ok()?.iter().find_map(|inside| way_in(&dir.join(inside)))
}

/// Puts the packages of the mod at `root` into its [`FOLDER`].
///
/// # Errors
/// A file or folder can't be read or moved.
pub fn settle(root: &Path) -> Result<()> {
    let content = root.join(FOLDER);
    for folder in subfolders(root)? {
        let dir = root.join(&folder);
        if let Some(inside) = way_in(&dir) {
            merge_into(&inside, &content)?;
        } else if is_package(&dir) && !folder.eq_ignore_ascii_case(FOLDER) {
            merge_into(&dir, &content.join(&folder))?;
        }
    }
    settle_loose(root)
}

/// The package whose files lie at the archive's top: those the game knows went into `CookedPC` already.
fn settle_loose(root: &Path) -> Result<()> {
    let cooked = root.join("CookedPC");
    let has = |name: &str| cooked.join(name).is_file();
    // (beside the game's scripts it is the game's own package, changed)
    let is_games = has("base_scripts.dzip") && !root.join(ABOUT).is_file();
    if is_games || !has(FILES) && !has(SCRIPTS) {
        return Ok(());
    }
    let to = root.join(FOLDER).join(name_for(root, &cooked));
    std::fs::create_dir_all(&to).map_err(io("make", &to))?;
    let beside = [ABOUT, "cook.hash", "screen.png", "shader.cache"].map(|name| root.join(name));
    let mut files: Vec<PathBuf> = beside.into_iter().filter(|file| file.is_file()).collect();
    for entry in std::fs::read_dir(&cooked).map_err(io("read", &cooked))?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if [FILES, SCRIPTS].contains(&name.as_str()) || name.contains("_user.w2s") {
            files.push(entry.path());
        }
    }
    for from in files {
        let Some(name) = from.file_name() else { continue };
        std::fs::rename(&from, to.join(name)).map_err(io("move", &from))?;
    }
    Ok(())
}

/// A name for the package whose files have no folder: what it calls itself, or one that only these files have.
fn name_for(root: &Path, cooked: &Path) -> String {
    let named = about(root, "Name").map(|name| {
        let fits = |c: char| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' };
        name.chars().map(fits).collect::<String>()
    });
    named.filter(|name| name.chars().any(|c| c.is_ascii_alphanumeric())).unwrap_or_else(|| {
        let first = [FILES, SCRIPTS].iter().find_map(|name| dzip::checksum_of(&cooked.join(name)));
        format!("package_{:016x}", first.unwrap_or_default())
    })
}

/// What the package in `dir` says of itself under `key`.
fn about(dir: &Path, key: &str) -> Option<String> {
    let text = String::from_utf8_lossy(&std::fs::read(dir.join(ABOUT)).ok()?).into_owned();
    let mut lines = text.lines().filter_map(|line| line.split_once('='));
    let (_, value) = lines.find(|(its, _)| its.trim().eq_ignore_ascii_case(key))?;
    Some(value.trim().to_owned()).filter(|value| !value.is_empty())
}

/// The packages of the mod at `root` of which only one can be used: all of them change one script, each in its own way. Each
/// gets a folder of its own.
///
/// # Errors
/// A file or folder can't be read or moved.
pub fn variants(root: &Path) -> Result<Vec<Part>> {
    let content = root.join(FOLDER);
    let folders = if content.is_dir() { subfolders(&content)? } else { Vec::new() };
    let read = |folder: &String| {
        let package = std::fs::read(content.join(folder).join(SCRIPTS)).ok()?;
        let scripts = dzip::read(&package, is_script).ok()?;
        Some(scripts.into_iter().map(|one| (one.name.to_lowercase(), one.content)).collect::<BTreeMap<_, _>>())
    };
    let Some(scripts) = folders.iter().map(read).collect::<Option<Vec<_>>>() else { return Ok(Vec::new()) };
    let names: BTreeSet<&String> = scripts.first().into_iter().flat_map(BTreeMap::keys).collect();
    let differs = |name: &&String| {
        let versions: HashSet<_> = scripts.iter().filter_map(|its| its.get(*name)).collect();
        versions.len() == scripts.len()
    };
    if folders.len() < 2 || !names.iter().any(differs) {
        return Ok(Vec::new());
    }
    for folder in &folders {
        let (from, to) = (content.join(folder), root.join(folder).join(FOLDER));
        std::fs::create_dir_all(&to).map_err(io("make", &to))?;
        std::fs::rename(&from, to.join(folder)).map_err(io("move", &from))?;
    }
    let _ = std::fs::remove_dir(&content); // (a readme beside the packages stays, and the folder with it)
    let part = |folder: String| {
        let description = about(&root.join(&folder).join(FOLDER).join(&folder), "Description");
        Part { folder, description, required: false, one_of: None, needs_dlc: false }
    };
    Ok(folders.into_iter().map(part).collect())
}

#[cfg(test)]
mod tests {
    use stroma_game_api::ModCopy;

    use super::*;

    fn file<'a>(path: &'a str, order: usize, over: &'a [usize]) -> ModFile<'a> {
        ModFile { path, copies: vec![ModCopy { order, from: "Mod", source: path.into(), over }] }
    }

    #[test]
    fn the_mods_packages_are_on_in_the_order_of_the_mod_list() {
        let files = [
            file(r"UserContent\b\pack0.dzip", 0, &[]),
            file(r"UserContent\a\pack0.dzip", 1, &[]),
            file(r"UserContent\a\scripts.dzip", 1, &[]),
            file(r"UserContent\only scripts\scripts.dzip", 2, &[]),
            file(r"CookedPC\other.dzip", 3, &[]),
        ];
        let mut making = Making::default();
        make(&files, &[], &mut making);
        assert_eq!(making.outside, [(LIST, b"[Packages]\r\nMount=b\r\nMount=a\r\n".to_vec())]);
        assert_eq!(making.folders[0], (format!(r"{DOCUMENTS}\b"), r"UserContent\b".to_owned()));
        assert_eq!((making.folders.len(), making.unused.len()), (2, 2), "the scripts are merged, not given");

        let ruled = [file(r"UserContent\b\pack0.dzip", 0, &[1]), file(r"UserContent\a\pack0.dzip", 1, &[])];
        assert_eq!(all(&ruled, &[]), ["a", "b"]);
    }

    #[test]
    fn what_the_player_has_on_stays_on() {
        let made = b"[Packages]\r\nMount=new\r\nMount=Both\r\n";
        let with = |users: &str| String::from_utf8(with(made, users.as_bytes(), Path::new(""))).unwrap();
        assert_eq!(with(""), "[Packages]\r\nMount=new\r\nMount=Both\r\n");
        assert_eq!(
            with("[Packages]\nMount=theirs\nMount=both\n\n[Other]\nx=1\n"),
            "[Packages]\r\nMount=theirs\r\nMount=new\r\nMount=Both\r\n\r\n[Other]\r\nx=1\r\n"
        );
        assert_eq!(with("[Other]\nx=1"), "[Other]\r\nx=1\r\n[Packages]\r\nMount=new\r\nMount=Both\r\n");
    }

    #[test]
    fn a_readme_beside_the_versions_of_a_package_is_no_trouble() {
        let root = tempfile::tempdir().unwrap();
        for name in ["fov_80", "fov_90"] {
            let dir = root.path().join(FOLDER).join(name);
            std::fs::create_dir_all(&dir).unwrap();
            let script = dzip::Entry { name: r"game\a.ws".into(), time: 1, content: name.into() };
            std::fs::write(dir.join(SCRIPTS), dzip::write(&[script]).unwrap()).unwrap();
        }
        std::fs::write(root.path().join(FOLDER).join("readme.txt"), "read me").unwrap();
        let parts = variants(root.path()).unwrap();
        assert_eq!(parts.iter().map(|part| part.folder.as_str()).collect::<Vec<_>>(), ["fov_80", "fov_90"]);
        assert!(root.path().join(r"fov_90\UserContent\fov_90\scripts.dzip").is_file());
    }

    #[test]
    fn the_package_listed_last_has_the_first_place() {
        let list = b"[Packages]\r\nMount=a\r\nMount=b\r\n";
        let place = |path| place(list, path);
        assert_eq!(place(r"UserContent\B\pack0.dzip"), Some(0));
        assert_eq!(place(r"UserContent\a\pack0.dzip"), Some(1));
        assert_eq!((place(r"UserContent\c\pack0.dzip"), place(r"CookedPC\a\b")), (None, None));
    }
}
