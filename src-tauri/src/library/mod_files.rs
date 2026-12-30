//! A mod's files, and `Game Output`'s, as the mod window and the mod list show and change them (#53, #54).
//!
//! **Hidden files**: a file or folder of a mod whose name ends in [`stroma_vfs::HIDDEN`] (or MO2's `.mohidden`) stays
//! in the mod and is kept from the game, in every profile. The virtual file system's index leaves it out
//! (`stroma_vfs::is_hidden`), so everything read through the index (launches, conflicts, what the plugin makes) does.
//! Hiding renames the file, showing it takes the ending off; an update of the mod hides the same files again
//! ([`hide_again`]).
//!
//! **Game Output** holds what the game and its mods wrote while playing. Its files can become a mod, go into one, or be
//! deleted.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use stroma_vfs::{is_hidden, shown_name, HIDDEN};

use super::mod_changes::Change;
use super::mod_info;
use super::GameSetup;
use crate::error::{io, Error, Result};
use crate::files::{self, name_key, Document as _, FolderName};

/// A file or folder of a mod, or of `Game Output`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    /// Its path in the mod as it is on the disk (a hidden one's name with its ending).
    pub path: String,
    /// Whether it is a folder.
    pub dir: bool,
    /// Hidden from the game itself (what is in a hidden folder isn't marked).
    pub hidden: bool,
    /// A file's size in bytes.
    pub size: u64,
    /// What the user did to it (a mod's files).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Change>,
}

/// The files in `dir` (paths in it) made or changed since `since`.
pub fn written_since(dir: &Path, since: std::time::SystemTime) -> Result<Vec<String>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let new = |file: &FileView| {
        let Ok(there) = std::fs::metadata(dir.join(&file.path)) else { return false };
        // (a file copied there keeps the date it was changed)
        [there.modified(), there.created()].into_iter().flatten().any(|at| at >= since)
    };
    Ok(list(dir, &[])?.into_iter().filter(|f| !f.dir && new(f)).map(|f| f.path).collect())
}

/// Whether there is a file anywhere in `dir`.
pub fn has_files(dir: &Path) -> bool {
    let inside = std::fs::read_dir(dir).into_iter().flatten().flatten();
    inside.into_iter().any(|e| if e.file_type().is_ok_and(|t| t.is_dir()) { has_files(&e.path()) } else { true })
}

/// Everything in `dir` but its top-level names in `skip`: folders before what is in them, sorted as Windows sorts.
pub(super) fn list(dir: &Path, skip: &[String]) -> Result<Vec<FileView>> {
    let mut found = Vec::new();
    let mut pending = vec![(dir.to_owned(), String::new())];
    while let Some((at, inside)) = pending.pop() {
        for entry in std::fs::read_dir(&at).map_err(io("read", &at))? {
            let entry = entry.map_err(io("read", &at))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if inside.is_empty() && skip.iter().any(|s| files::same_name(s, &name)) {
                continue;
            }
            let path = if inside.is_empty() { name.clone() } else { format!("{inside}\\{name}") };
            let meta = entry.metadata().map_err(io("read", entry.path()))?;
            if meta.is_dir() {
                pending.push((entry.path(), path.clone()));
            }
            let size = if meta.is_dir() { 0 } else { meta.len() };
            found.push(FileView { path, dir: meta.is_dir(), hidden: is_hidden(&name), size, change: None });
        }
    }
    found.sort_by_cached_key(|f| name_key(&f.path));
    Ok(found)
}

/// `path`, checked to stay inside the folder it is used in.
pub(crate) fn inside(path: &str) -> Result<&Path> {
    let path = Path::new(path);
    let plain = path.components().all(|c| matches!(c, Component::Normal(_))) && path.components().next().is_some();
    plain.then_some(path).ok_or_else(|| Error::not_found("file", path.display().to_string()))
}

/// The path with [`HIDDEN`] added to its last name, or the hidden ending taken off it.
fn renamed(path: &Path, hidden: bool) -> PathBuf {
    let name = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let name = if hidden { format!("{name}{HIDDEN}") } else { shown_name(&name).to_owned() };
    path.with_file_name(name)
}

/// The path as the game would see it: no hidden ending anywhere in it.
pub(super) fn shown_path(path: &str) -> String {
    path.split('\\').map(shown_name).collect::<Vec<_>>().join("\\")
}

/// Hides in `new` (a mod's folder about to take `old`'s place) what is hidden in `old`. Answers with the paths `new`
/// doesn't have any more.
pub fn hide_again(old: &Path, new: &Path) -> Result<Vec<String>> {
    let mut hidden: Vec<String> =
        list(old, &[])?.into_iter().filter(|f| f.hidden).map(|f| shown_path(&f.path)).collect();
    // (what is in a hidden folder before the folder itself, whose name changes)
    hidden.sort_by_key(|p| std::cmp::Reverse(p.matches('\\').count()));
    let mut gone = Vec::new();
    for path in hidden {
        let file = new.join(&path);
        if file.exists() {
            std::fs::rename(&file, renamed(&file, true)).map_err(io("hide", &file))?;
        } else if !renamed(&file, true).exists() {
            gone.push(path);
        }
    }
    Ok(gone)
}

impl GameSetup {
    /// A mod's files and folders, without Stroma's own (`Mod.toml`, its picture).
    pub fn mod_files(&self, name: &str) -> Result<Vec<FileView>> {
        let name = self.existing_mod(name)?;
        let mut skip = vec![mod_info::FILE.to_owned()];
        let info = self.mod_info(&name);
        skip.extend(info.picture.clone());
        let mut files = list(&self.mods_dir().join(&name), &skip)?;
        if info.changes() > 0 {
            for file in files.iter_mut().filter(|f| !f.dir) {
                file.change = info.change_of(&shown_path(&file.path));
            }
        }
        Ok(files)
    }

    /// Hides files or folders of a mod from the game, or shows them again (those that are so already stay).
    pub fn hide_mod_files(&self, name: &str, paths: &[String], hidden: bool) -> Result<()> {
        let name = self.existing_mod(name)?;
        let dir = self.mods_dir().join(&name);
        for path in paths {
            let from = dir.join(inside(path)?);
            if is_hidden(path) == hidden {
                continue;
            }
            let to = renamed(&from, hidden);
            if to.exists() {
                return Err(Error::exists("file", to.file_name().unwrap_or_default().to_string_lossy()));
            }
            std::fs::rename(&from, &to).map_err(io(if hidden { "hide" } else { "show" }, &from))?;
        }
        log::info!("{name}: {} {}", if hidden { "hidden" } else { "shown" }, paths.join(", "));
        Ok(())
    }

    /// Sets the user's notes on a mod (`Mod.toml`'s `notes`; empty: none).
    pub fn set_mod_notes(&self, name: &str, notes: &str) -> Result<()> {
        let name = self.existing_mod(name)?;
        let notes = (!notes.trim().is_empty()).then(|| notes.replace("\r\n", "\n"));
        let info = mod_info::ModInfo { notes, ..self.mod_info_to_change(&name)? };
        info.write(&self.mods_dir().join(&name).join(mod_info::FILE))
    }

    /// `Game Output`'s files and folders (none while it doesn't exist).
    pub fn output_files(&self) -> Result<Vec<FileView>> {
        let dir = self.output_dir();
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        list(&dir, &[])
    }

    /// The files of the mod `name` that [`Self::output_into_mod`] would replace with others.
    pub fn output_replaces(&self, paths: &[String], name: &FolderName) -> Result<Vec<String>> {
        let (output, target) = (self.output_dir(), self.mods_dir().join(name));
        let there =
            |path: &String| target.join(path).is_file() && !files::same_file(&output.join(path), &target.join(path));
        Ok(self.output_paths(paths)?.into_iter().filter(there).collect())
    }

    /// Moves files or folders of `Game Output` (by path; none: everything) into the mod `name`, in place of the files it
    /// has (which go to the Recycle Bin).
    pub fn output_into_mod(&self, paths: &[String], name: &FolderName) -> Result<()> {
        let (output, target) = (self.output_dir(), self.mods_dir().join(name));
        let paths_in = self.output_paths(paths)?;
        let replaced = paths_in.iter().map(|path| (output.join(path), target.join(path)));
        let replaced = replaced.filter(|(from, to)| from.is_file() && to.is_file() && !files::same_file(from, to));
        files::recycle_all(&replaced.map(|(_, to)| to).collect::<Vec<_>>())?;
        for path in paths_in {
            let from = output.join(&path);
            let to = target.join(&path);
            if from.is_dir() {
                std::fs::create_dir_all(&to).map_err(io("create", &to))?;
            } else {
                crate::session::move_file(&from, &to)?;
            }
        }
        remove_empty(&output, &self.output_files()?);
        log::info!("Game Output: {} moved into {name}", said(paths));
        Ok(())
    }

    /// Makes an empty mod, for files of the user's own or what a tool writes. Answers with its name.
    pub fn new_mod(&self, name: &str) -> Result<FolderName> {
        let name = FolderName::new(name)?;
        if self.has_mod(&name) {
            return Err(Error::exists("mod", name));
        }
        let info = mod_info::ModInfo { installed: Some(super::install::now()), ..mod_info::ModInfo::default() };
        let dir = self.mods_dir().join(&name);
        std::fs::create_dir_all(&dir).map_err(io("create", &dir))?;
        info.write(&dir.join(mod_info::FILE)).inspect_err(|_| self.take_back_new(&name))?;
        Ok(name)
    }

    /// Takes the mod away that [`new_mod`](Self::new_mod) just made, as what follows it failed.
    pub fn take_back_new(&self, name: &FolderName) {
        let dir = self.mods_dir().join(name);
        let _ = std::fs::remove_file(dir.join(mod_info::FILE)); // (it may not have come that far)
        if let Err(e) = std::fs::remove_dir(&dir) {
            log::warn!("{name}: the new mod's folder stays: {e}");
        }
    }

    /// Makes a new mod of files of `Game Output` (none: everything). Answers with its name.
    pub fn output_as_mod(&self, paths: &[String], name: &str) -> Result<FolderName> {
        let name = self.new_mod(name)?;
        self.output_into_mod(paths, &name)?;
        Ok(name)
    }

    /// Deletes files or folders of `Game Output` (none: everything), to the Recycle Bin.
    pub fn delete_output(&self, paths: &[String]) -> Result<()> {
        let output = self.output_dir();
        let top: Vec<String> = if paths.is_empty() {
            self.output_files()?.into_iter().map(|f| f.path).filter(|p| !p.contains('\\')).collect()
        } else {
            paths.to_vec()
        };
        // (one in a folder deleted just before it is gone with it)
        let top = top.iter().map(|path| Ok(output.join(inside(path)?))).collect::<Result<Vec<_>>>()?;
        files::recycle_all(&top)?;
        log::info!("Game Output: {} deleted", said(paths));
        Ok(())
    }

    /// The paths of `Game Output` asked for, with everything in the folders among them (none: all of it).
    fn output_paths(&self, paths: &[String]) -> Result<Vec<String>> {
        for path in paths {
            inside(path)?;
        }
        let asked: Vec<String> = paths.iter().map(|p| name_key(p)).collect();
        let within = |path: &str| {
            let path = name_key(path);
            asked.iter().any(|a| path.strip_prefix(a.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('\\')))
        };
        let all = self.output_files()?.into_iter().map(|f| f.path);
        Ok(all.filter(|p| paths.is_empty() || within(p)).collect())
    }
}

/// How the log names the files worked on.
fn said(paths: &[String]) -> String {
    if paths.is_empty() {
        "everything".to_owned()
    } else {
        paths.join(", ")
    }
}

/// Removes the folders in `list` that are empty (the deepest first).
fn remove_empty(root: &Path, list: &[FileView]) {
    for folder in list.iter().rev().filter(|f| f.dir) {
        let _ = std::fs::remove_dir(root.join(&folder.path)); // (only when empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, GameSetup) {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        (tmp, setup)
    }

    fn paths(list: &[FileView]) -> Vec<&str> {
        list.iter().map(|f| f.path.as_str()).collect()
    }

    #[test]
    fn a_hidden_file_is_renamed_and_kept_from_the_game() {
        let (tmp, setup) = setup();
        let dir = setup.mods_dir().join("A");
        crate::testing::touch(&dir, &["data\\a.txt", "data\\b.txt", "old.ini.mohidden", "Mod.toml"]);
        setup.hide_mod_files("a", &["data\\a.txt".into()], true).unwrap();
        let list = setup.mod_files("A").unwrap();
        assert_eq!(paths(&list), ["data", "data\\a.txt.stromahidden", "data\\b.txt", "old.ini.mohidden"]);
        assert_eq!(list.iter().map(|f| f.hidden).collect::<Vec<_>>(), [false, true, false, true]);

        let mut order = setup.load_order(&FolderName::new("Default").unwrap()).unwrap().0;
        order.set_enabled("A", true).unwrap();
        let index =
            stroma_vfs::Index::compile(&tmp.path().join("None"), &crate::session::layers(&setup, &order)).unwrap();
        assert_eq!(index.files().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["data\\b.txt"]);

        setup.hide_mod_files("A", &["old.ini.mohidden".into(), "data\\a.txt.stromahidden".into()], false).unwrap();
        assert_eq!(paths(&setup.mod_files("A").unwrap()), ["data", "data\\a.txt", "data\\b.txt", "old.ini"]);
        assert!(setup.hide_mod_files("A", &["..\\B\\x".into()], true).is_err(), "never outside the mod");
    }

    #[test]
    fn an_updated_mod_hides_the_same_files_and_names_those_gone() {
        let tmp = tempfile::tempdir().unwrap();
        let (old, new) = (tmp.path().join("old"), tmp.path().join("new"));
        crate::testing::touch(
            &old,
            &["x\\a.txt.stromahidden", "gone.txt.stromahidden", "whole.mohidden\\in.txt.stromahidden"],
        );
        crate::testing::touch(&new, &["x\\a.txt", "whole\\in.txt", "whole\\more.txt"]);
        assert_eq!(hide_again(&old, &new).unwrap(), ["gone.txt"]);
        let list = list(&new, &[]).unwrap();
        let hidden: Vec<_> = list.iter().filter(|f| f.hidden).map(|f| f.path.as_str()).collect();
        assert_eq!(hidden, ["whole.stromahidden", "whole.stromahidden\\in.txt.stromahidden", "x\\a.txt.stromahidden"]);
    }

    #[test]
    fn what_a_run_wrote_is_told_from_what_was_there() {
        let dir = tempfile::tempdir().unwrap();
        crate::testing::touch(dir.path(), &["old.txt"]);
        let since = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        let file = std::fs::File::create(dir.path().join("new.txt")).unwrap();
        file.set_modified(since + std::time::Duration::from_secs(1)).unwrap();
        assert_eq!(written_since(dir.path(), since).unwrap(), ["new.txt"]);
        assert_eq!(written_since(&dir.path().join("none"), since).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn game_output_becomes_a_mod_or_goes_into_one() {
        let (_tmp, setup) = setup();
        crate::testing::touch(&setup.output_dir(), &["bin64\\a.ini", "bin64\\logs\\b.log", "cache\\c.bin"]);
        crate::testing::touch(&setup.mods_dir().join("A"), &["bin64\\a.ini"]);
        let a = FolderName::new("A").unwrap();
        assert_eq!(setup.output_replaces(&[], &a).unwrap(), Vec::<String>::new(), "(the same file)");
        std::fs::write(setup.output_dir().join("bin64\\a.ini"), "the game's").unwrap();
        assert_eq!(setup.output_replaces(&["bin64".into()], &a).unwrap(), ["bin64\\a.ini"]);
        setup.output_into_mod(&["bin64".into()], &a).unwrap();
        let moved = setup.mod_files("A").unwrap();
        assert_eq!(paths(&moved), ["bin64", "bin64\\a.ini", "bin64\\logs", "bin64\\logs\\b.log"]);
        assert_eq!(paths(&setup.output_files().unwrap()), ["cache", "cache\\c.bin"], "its empty folders go");

        assert!(setup.output_as_mod(&[], "a").is_err(), "a mod of that name is never added to unasked");
        setup.output_as_mod(&[], "Cache").unwrap();
        assert_eq!(paths(&setup.mod_files("Cache").unwrap()), ["cache", "cache\\c.bin"]);
        assert_eq!(setup.output_files().unwrap(), []);

        let empty = setup.new_mod(" Tool Output ").unwrap();
        assert_eq!((empty.as_str(), setup.mod_files("Tool Output").unwrap()), ("Tool Output", vec![]));
        assert!(setup.new_mod("tool output").is_err() && setup.new_mod("a:b").is_err());
        setup.take_back_new(&empty);
        assert!(!setup.has_mod(&empty));

        crate::testing::touch(&setup.output_dir(), &["d\\e.txt", "f.txt"]);
        setup.delete_output(&["d\\e.txt".into()]).unwrap();
        assert_eq!(paths(&setup.output_files().unwrap()), ["d", "f.txt"]);
        setup.delete_output(&[]).unwrap();
        assert_eq!(setup.output_files().unwrap(), []);
    }

    #[test]
    fn notes_are_kept_in_the_mods_toml() {
        let (_tmp, setup) = setup();
        crate::testing::touch(&setup.mods_dir().join("A"), &["a.txt"]);
        setup.set_mod_notes("A", "F10 opens it\r\nhttps://example.com").unwrap();
        let name = FolderName::new("A").unwrap();
        assert_eq!(setup.mod_info(&name).notes.as_deref(), Some("F10 opens it\nhttps://example.com"));
        setup.set_mod_notes("A", " \n").unwrap();
        assert_eq!(setup.mod_info(&name).notes, None);
    }
}
