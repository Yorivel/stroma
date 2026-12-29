//! The user's own changes to a mod's files (the mod window's New File, Rename, Cut, Copy, Paste, Delete), and what an
//! update makes of them.
//!
//! **The record** is in `Mod.toml`: `[[edited]]` has the files the user wrote ([`Edited`]: an author's one changed, or a
//! new one), under the names they have now; `[[moved]]` has what was moved, renamed or deleted ([`Moved`]), in the order
//! it was done. All paths are as the game sees them (without a hidden file's ending).
//!
//! **An update** does the same moves to the new version, in that order, then puts the user's files in ([`apply`],
//! `GameSetup::carry_edits`). The user is told before, and can take the new version as its author made it
//! ([`GameSetup::changes_in_question`]).

use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;
use stroma_vfs::{is_hidden, HIDDEN};

use super::mod_files::{inside, list, shown_path};
use super::mod_info::{self, Edited, ModInfo, Moved};
use super::mod_texts::on_disk;
use super::GameSetup;
use crate::error::{io, Error, Result};
use crate::files::{self, same_name, Document as _, FolderName};

/// What the user did to a file of a mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Change {
    /// Its content.
    Edited,
    /// The mod didn't have it.
    New,
    /// Its name, or its folder.
    Moved,
}

/// The changes in an installed mod that an update is about to meet, a line for each.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// All that would be done to the new version.
    pub all: Vec<String>,
    /// Those the new version may not fit: its author changed or removed the file, or has one of that name now.
    pub doubtful: Vec<String>,
    /// What can't be done to it: something else has the name.
    pub impossible: Vec<String>,
}

/// The part of `path` below `at`: empty when it is `at` itself, none when it is elsewhere.
fn below<'a>(path: &'a str, at: &str) -> Option<&'a str> {
    let mut left = path;
    for name in at.split('\\') {
        let (first, more) = left.split_once('\\').unwrap_or((left, ""));
        if !same_name(first, name) {
            return None;
        }
        left = more;
    }
    Some(left)
}

/// Where `path` is once `from` is called `to`; none when it isn't in `from`.
fn moved_to(path: &str, from: &str, to: &str) -> Option<String> {
    below(path, from).map(|rest| if rest.is_empty() { to.to_owned() } else { format!("{to}\\{rest}") })
}

impl ModInfo {
    /// How many changes of the user's are recorded.
    pub fn changes(&self) -> usize {
        self.edited.len() + self.moved.len()
    }

    /// What the user did to the file at `path`.
    pub fn change_of(&self, path: &str) -> Option<Change> {
        if let Some(edit) = self.edited.iter().find(|e| same_name(&e.file, path)) {
            return Some(if edit.is_new() { Change::New } else { Change::Edited });
        }
        // (back through the moves to the name its author gave it)
        let mut was = path.to_owned();
        for Moved { from, to } in self.moved.iter().rev() {
            if let Some(before) = to.as_deref().and_then(|to| moved_to(&was, to, from)) {
                was = before;
            }
        }
        (was != path).then_some(Change::Moved)
    }

    /// Whether every one of `files` is the user's own.
    fn all_new(&self, files: &[String]) -> bool {
        files.iter().all(|f| self.change_of(f) == Some(Change::New))
    }

    /// Records that `from` is called `to` now; `files`: the files it stands for (itself, or those in the folder).
    fn record_move(&mut self, from: &str, to: &str, files: &[String]) {
        let own = self.all_new(files);
        for edit in &mut self.edited {
            if let Some(now) = moved_to(&edit.file, from, to) {
                edit.file = now;
            }
        }
        if own {
            return;
        }
        // (renamed twice in a row: one move, or none when it has its old name again; two still when it goes into a folder
        // of its old name, as nothing can go into itself)
        let again = |m: &&mut Moved| {
            m.to.as_deref().is_some_and(|t| same_name(t, from)) && below(to, &m.from).is_none_or(str::is_empty)
        };
        if let Some(last) = self.moved.last_mut().filter(again) {
            last.to = Some(to.to_owned());
            if last.from == to {
                self.moved.pop();
            }
        } else {
            self.moved.push(Moved { from: from.to_owned(), to: Some(to.to_owned()) });
        }
    }

    /// Records that `path` was deleted; `files` as in [`Self::record_move`].
    pub(super) fn record_delete(&mut self, path: &str, files: &[String]) {
        let own = self.all_new(files);
        self.edited.retain(|e| below(&e.file, path).is_none());
        if own {
            return;
        }
        if let Some(last) = self.moved.last_mut().filter(|m| m.to.as_deref().is_some_and(|t| same_name(t, path))) {
            last.to = None;
        } else {
            self.moved.push(Moved { from: path.to_owned(), to: None });
        }
    }

    /// Records a file the user put there.
    pub(super) fn record_new(&mut self, path: &str) {
        if !self.edited.iter().any(|e| same_name(&e.file, path)) {
            self.edited.push(Edited { file: path.to_owned(), original: String::new() });
        }
    }
}

/// Whether the mod folder `dir` has something the game sees at `shown`, hidden or not.
fn is_there(dir: &Path, shown: &str) -> bool {
    dir.join(shown).exists() || dir.join(format!("{shown}{HIDDEN}")).exists() || on_disk(dir, shown).is_some()
}

/// The files at `path` of the mod folder `dir` (itself, or all in the folder), as the game sees them.
fn files_at(dir: &Path, path: &str) -> Result<Vec<String>> {
    let shown = shown_path(path);
    if !dir.join(path).is_dir() {
        return Ok(vec![shown]);
    }
    let inside = list(&dir.join(path), &[])?.into_iter().filter(|f| !f.dir);
    Ok(inside.map(|f| format!("{shown}\\{}", shown_path(&f.path))).collect())
}

/// `path` as typed for a new name, checked part by part: `/` and `\` make folders, as in VS Code's Explorer.
fn typed(path: &str) -> Result<String> {
    let names = path.split(['\\', '/']).map(|name| FolderName::new(name).map(String::from));
    Ok(names.collect::<Result<Vec<_>>>()?.join("\\"))
}

/// What moves when `path` of a mod goes into the folder `at` of `dir`, into `going` with the folder each goes into: itself,
/// or, where there is a folder of its name, what is in it, among the files there (`merged`: the folders left empty).
fn among(
    (from, path): (&Path, &str),
    (dir, at): (&Path, &str),
    going: &mut Vec<(String, String)>,
    merged: &mut Vec<String>,
) -> Result<()> {
    let to = join(at, split(path).1);
    let (old, new) = (from.join(path), dir.join(&to));
    if !old.is_dir() || !new.is_dir() || (from == dir && (same_name(&to, path) || below(at, path).is_some())) {
        going.push((path.to_owned(), at.to_owned()));
        return Ok(());
    }
    merged.push(path.to_owned());
    for entry in std::fs::read_dir(&old).map_err(io("read", &old))? {
        let name = entry.map_err(io("read", &old))?.file_name();
        among((from, &join(path, &name.to_string_lossy())), (dir, &to), going, merged)?;
    }
    Ok(())
}

/// `name` in the folder `folder` of a mod (empty: at its top).
pub(super) fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}\\{name}")
    }
}

/// The folder and the name in `path`.
pub(super) fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('\\').unwrap_or(("", path))
}

/// The name a copy of `name` gets beside it: "a copy.txt", then "a copy 2.txt" (fileActions.ts `incrementFileName`).
pub(super) fn next_copy(name: &str, folder: bool) -> String {
    let (stem, ending) = match name.rfind('.') {
        Some(at) if at > 0 && !folder => name.split_at(at),
        _ => (name, ""),
    };
    if stem.ends_with(" copy") {
        return format!("{stem} 2{ending}");
    }
    if let Some((before, n)) = stem.rsplit_once(' ') {
        if let (true, Ok(n)) = (before.ends_with(" copy"), n.parse::<u32>()) {
            return format!("{before} {}{ending}", n.saturating_add(1));
        }
    }
    format!("{stem} copy{ending}")
}

/// The moves of `moves` that still hold in the installed mod at `dir`: something deleted or renamed here and put back
/// outside Stroma (from the Recycle Bin) is left out.
pub(super) fn still_held(dir: &Path, info: &ModInfo) -> Vec<Moved> {
    let covers = |a: &str, b: &str| below(a, b).is_some() || below(b, a).is_some();
    // (a folder counts by the files in it: an empty one of that name isn't what was there)
    let files: Vec<String> =
        list(dir, &[]).unwrap_or_default().iter().filter(|f| !f.dir).map(|f| shown_path(&f.path)).collect();
    let there = |at: &str| files.iter().any(|f| below(f, at).is_some());
    let holds = |(at, m): &(usize, &Moved)| {
        !there(&m.from)
            || m.to.as_deref().is_some_and(there)
            // (or something else has its name since)
            || info.moved[at + 1..].iter().filter_map(|m| m.to.as_deref()).any(|to| covers(to, &m.from))
            || info.edited.iter().any(|e| e.is_new() && covers(&e.file, &m.from))
    };
    info.moved.iter().enumerate().filter(holds).map(|(_, m)| m.clone()).collect()
}

/// The names files have in a mod, and those of the folders they are in.
struct Taken {
    files: HashSet<String>,
    folders: HashSet<String>,
}

impl Taken {
    fn of(paths: &[&str]) -> Self {
        let files: HashSet<String> = paths.iter().map(|p| files::name_key(p)).collect();
        let folders = files.iter().flat_map(|p| folders_of(p)).map(str::to_owned).collect();
        Self { files, folders }
    }

    /// Whether no file can be at `path`: a file or folder is there, or a file has the name of a folder on the way.
    fn has(&self, path: &str) -> bool {
        let key = files::name_key(path);
        self.files.contains(&key) || self.folders.contains(&key) || folders_of(&key).any(|f| self.files.contains(f))
    }
}

/// The folders `path` is in, the innermost first.
fn folders_of(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(path.rsplit_once('\\'), |(at, _)| at.rsplit_once('\\')).map(|(at, _)| at)
}

/// Where each of `files` (a new version's) goes by `moves`, and the moves that can't be done: something has the name.
fn replay<'a>(files: &[String], moves: &'a [Moved]) -> (Vec<Option<String>>, Vec<&'a Moved>, Vec<&'a Moved>) {
    let mut now: Vec<Option<String>> = files.iter().cloned().map(Some).collect();
    let (mut done, mut lost) = (Vec::new(), Vec::new());
    for m in moves {
        let is_from = |path: &&str| below(path, &m.from).is_some();
        let (going, staying): (Vec<&str>, Vec<&str>) = now.iter().flatten().map(String::as_str).partition(is_from);
        if going.is_empty() {
            continue; // (done already, or its author took it out)
        }
        // (a folder goes into one of its new name, but not over a file there)
        let taken = Taken::of(&staying);
        if m.to
            .as_deref()
            .is_some_and(|to| going.iter().filter_map(|p| moved_to(p, &m.from, to)).any(|p| taken.has(&p)))
        {
            lost.push(m);
            continue;
        }
        done.push(m);
        for path in now.iter_mut().filter(|path| path.as_deref().is_some_and(|p| is_from(&p))) {
            *path = m.to.as_deref().and_then(|to| moved_to(path.as_deref()?, &m.from, to));
        }
    }
    (now, done, lost)
}

/// Where what is moved in a new version waits for its new name.
const ASIDE: &str = ".stroma-moved";

/// Removes the folder at `path` of a new version when there is no file in it: it has the name of one.
pub(super) fn clear_empty(path: &Path) -> Result<()> {
    if path.is_dir() && list(path, &[])?.iter().all(|f| f.dir) {
        std::fs::remove_dir_all(path).map_err(io("delete", path))?;
    }
    Ok(())
}

/// Does `moves` to the new version in the folder `new`. Answers with those that count for it from now on: all but the
/// ones that couldn't be done.
pub(super) fn apply(new: &Path, moves: &[Moved]) -> Result<Vec<Moved>> {
    let files: Vec<String> = list(new, &[])?.into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
    let (_, done, lost) = replay(&files, moves);
    for m in done {
        let from = new.join(inside(&m.from)?);
        let aside = new.join(ASIDE);
        match &m.to {
            Some(to) => {
                let to = new.join(inside(to)?);
                // (out of the way first: it may be in the folder whose name it gets, or that in it)
                std::fs::rename(&from, &aside).map_err(io("rename", &from))?;
                clear_empty(&to)?;
                files::create_dirs(to.parent())?;
                if to.is_dir() {
                    // (its files among those there, whose names are others: `replay`)
                    for file in list(&aside, &[])?.iter().filter(|f| !f.dir) {
                        let target = to.join(&file.path);
                        clear_empty(&target)?;
                        files::create_dirs(target.parent())?;
                        std::fs::rename(aside.join(&file.path), &target).map_err(io("move", &target))?;
                    }
                    std::fs::remove_dir_all(&aside).map_err(io("delete", &aside))?;
                } else {
                    std::fs::rename(&aside, &to).map_err(io("rename", &from))?;
                }
            }
            None if from.is_dir() => std::fs::remove_dir_all(&from).map_err(io("delete", &from))?,
            None => std::fs::remove_file(&from).map_err(io("delete", &from))?,
        }
    }
    Ok(moves.iter().filter(|m| !lost.contains(m)).cloned().collect())
}

/// A move as the question before an update names it.
fn said(m: &Moved) -> String {
    match &m.to {
        Some(to) => format!("{} → {to}", m.from),
        None => format!("{} (deleted)", m.from),
    }
}

impl GameSetup {
    /// The mod `name`, its folder's record ready to be changed, for a change to its files.
    pub(super) fn to_change(&self, name: &str) -> Result<(FolderName, ModInfo)> {
        let name = self.existing_mod(name)?;
        let info = self.mod_info_to_change(&name)?;
        Ok((name, info))
    }

    /// Refuses `path` where it is Stroma's own (the record, the picture) or one of the mod's parts, which profiles choose
    /// by their names.
    pub(super) fn may_change(info: &ModInfo, path: &str) -> Result<()> {
        inside(path)?;
        let is = |own: &str| same_name(own, &shown_path(path));
        if is(mod_info::FILE) || info.picture.as_deref().is_some_and(is) {
            return Err(Error::refused("File", path, "it is Stroma's own"));
        }
        if info.part.iter().any(|p| is(&p.folder)) {
            return Err(Error::refused("Folder", path, "it is one of the parts that Choose Parts... offers"));
        }
        Ok(())
    }

    /// Makes an empty file (or folder) at `path` of a mod, with the folders on the way.
    pub fn new_mod_file(&self, name: &str, path: &str, folder: bool) -> Result<()> {
        let (name, mut info) = self.to_change(name)?;
        let path = typed(path)?;
        Self::may_change(&info, &path)?;
        let dir = self.mods_dir().join(&name);
        if is_there(&dir, &path) {
            return Err(Error::exists("file", split(&path).1));
        }
        let to = dir.join(&path);
        if folder {
            return std::fs::create_dir_all(&to).map_err(io("create", &to));
        }
        files::create_dirs(to.parent())?;
        std::fs::File::create_new(&to).map_err(io("create", &to))?;
        info.record_new(&shown_path(&path));
        log::info!("{name}: {path} made");
        info.write(&dir.join(mod_info::FILE))
    }

    /// Gives a file or folder of a mod the name `to` (in its folder; with `\` in one below).
    pub fn rename_mod_file(&self, name: &str, path: &str, to: &str) -> Result<()> {
        let (name, mut info) = self.to_change(name)?;
        let dir = self.mods_dir().join(&name);
        // (a hidden one stays hidden)
        let ending = if is_hidden(path) { HIDDEN } else { "" };
        let to = format!("{}{ending}", join(split(path).0, &typed(to)?));
        Self::move_in(&dir, &mut info, path, &to)?;
        info.write(&dir.join(mod_info::FILE))
    }

    /// Moves `path` of the mod folder `dir` to `to` (both as on the disk), recorded in `info`.
    fn move_in(dir: &Path, info: &mut ModInfo, path: &str, to: &str) -> Result<()> {
        let (was, now) = (shown_path(path), shown_path(to));
        if was == now {
            return Ok(());
        }
        Self::may_change(info, path)?;
        Self::may_change(info, to)?;
        if !same_name(&was, &now) {
            if below(&now, &was).is_some() {
                return Err(Error::refused("Folder", was, "it can't go into itself"));
            }
            if is_there(dir, &now) {
                return Err(Error::exists("file", split(&now).1));
            }
        }
        let files = files_at(dir, path)?;
        let (from, target) = (dir.join(path), dir.join(to));
        files::create_dirs(target.parent())?;
        std::fs::rename(&from, &target).map_err(io("rename", &from))?;
        info.record_move(&was, &now, &files);
        log::info!("{was} is {now} now, in {}", dir.display());
        Ok(())
    }

    /// Pastes `paths` of the mod `source` into the folder `at` of the mod `name` (empty: its top): copies, which get a
    /// name of their own beside one that is there, or the files themselves (`cut`), in place of those there when
    /// `replace` says so.
    pub fn paste_mod_files(
        &self,
        name: &str,
        at: &str,
        source: &str,
        paths: &[String],
        cut: bool,
        replace: bool,
    ) -> Result<()> {
        let (name, mut info) = self.to_change(name)?;
        let (origin, mut giving) = self.to_change(source)?;
        let (dir, from_dir) = (self.mods_dir().join(&name), self.mods_dir().join(&origin));
        if !at.is_empty() {
            inside(at)?;
        }
        let same = name == origin;
        // (what is in a folder that goes too goes with it)
        let within = |path: &String| paths.iter().any(|p| below(path, p).is_some_and(|rest| !rest.is_empty()));
        let mut merged = Vec::new();
        let mut going_in = Vec::new();
        for path in paths.iter().filter(|p| !within(p)) {
            if cut && replace {
                Self::may_change(&giving, path)?;
                let from = (from_dir.as_path(), path.as_str());
                among(from, (&dir, at), &mut going_in, &mut merged)?;
            } else {
                going_in.push((path.clone(), at.to_owned()));
            }
        }
        if cut && replace {
            // (all at once and before anything moves: what the Recycle Bin refuses is asked about, and this is called again)
            let mut going = Vec::new();
            for (path, at) in &going_in {
                let shown = shown_path(&join(at, split(path).1));
                Self::may_change(&info, &shown)?;
                if from_dir.join(path).is_file() && !(same && same_name(&shown, &shown_path(path))) {
                    going.extend(on_disk(&dir, &shown).map(|file| (shown, file)));
                }
            }
            let recycled = files::recycle_all(&going.iter().map(|(_, file)| file.clone()).collect::<Vec<_>>());
            let gone: Vec<&String> = going.iter().filter(|(_, file)| !file.exists()).map(|(shown, _)| shown).collect();
            for shown in &gone {
                info.record_delete(shown, std::slice::from_ref(shown));
            }
            if !gone.is_empty() {
                info.write(&dir.join(mod_info::FILE))?;
            }
            recycled?;
        }
        let mut paste = |path: &str, at: &str| -> Result<()> {
            Self::may_change(&giving, path)?;
            let from = from_dir.join(path);
            if same && below(&shown_path(at), &shown_path(path)).is_some() {
                return Err(Error::refused("Folder", path, "it can't go into itself"));
            }
            let mut to = join(at, split(path).1);
            if cut {
                if same && same_name(&to, path) {
                    return Ok(());
                }
                let shown = shown_path(&to);
                if is_there(&dir, &shown) {
                    return Err(Error::exists("file", split(&shown).1));
                }
                if same {
                    return Self::move_in(&dir, &mut info, path, &to);
                }
            } else {
                while is_there(&dir, &shown_path(&to)) {
                    let (folder, own) = split(&to);
                    let ending = if is_hidden(own) { HIDDEN } else { "" };
                    let next = next_copy(&shown_path(own), from.is_dir());
                    to = format!("{}{ending}", join(folder, &next));
                }
            }
            Self::may_change(&info, &to)?;
            let target = dir.join(&to);
            files::create_dirs(target.parent())?;
            let was = files_at(&from_dir, path)?;
            if cut {
                std::fs::rename(&from, &target).map_err(io("move", &from))?;
                giving.record_delete(&shown_path(path), &was);
            } else if from.is_dir() {
                files::copy_dir(&from, &target)?;
            } else {
                std::fs::copy(&from, &target).map_err(io("copy", &from))?;
            }
            for file in files_at(&dir, &to)? {
                info.record_new(&file);
            }
            Ok(())
        };
        let result = going_in.iter().try_for_each(|(path, at)| paste(path, at));
        for folder in merged.iter().rev() {
            // (its files are in the other one now; what couldn't go keeps it)
            let _ = std::fs::remove_dir(from_dir.join(folder));
        }
        // (some may have gone in before one failed)
        info.write(&dir.join(mod_info::FILE))?;
        if cut && !same {
            giving.write(&from_dir.join(mod_info::FILE))?;
        }
        log::info!(
            "{name}: {} {} from {origin}",
            if cut { "moved in" } else { "copied in" },
            paths.iter().map(String::as_str).collect::<Vec<_>>().join(", ")
        );
        result
    }

    /// Deletes files or folders of a mod, to the Recycle Bin.
    pub fn delete_mod_files(&self, name: &str, paths: &[String]) -> Result<()> {
        let (name, mut info) = self.to_change(name)?;
        let dir = self.mods_dir().join(&name);
        let mut going = Vec::new();
        for path in paths {
            Self::may_change(&info, path)?;
            if dir.join(path).exists() {
                going.push((path, files_at(&dir, path)?));
            }
        }
        let deleted = files::recycle_all(&going.iter().map(|(path, _)| dir.join(path)).collect::<Vec<_>>());
        // (the bin may have refused some)
        for (path, files) in going.iter().filter(|(path, _)| !dir.join(path).exists()) {
            info.record_delete(&shown_path(path), files);
        }
        info.write(&dir.join(mod_info::FILE))?;
        log::info!("{name}: {} deleted", paths.join(", "));
        deleted
    }

    /// The user's changes in the installed mod `name` that `new` (its new version, not in place yet) doesn't have.
    pub fn changes_in_question(&self, name: &FolderName, new: &Path) -> Changes {
        let dir = self.mods_dir().join(name);
        let info = self.mod_info(name);
        let moves = still_held(&dir, &info);
        let files: Vec<String> =
            list(new, &[]).unwrap_or_default().into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
        let (now, done, lost) = replay(&files, &moves);
        let taken = Taken::of(&now.iter().flatten().map(String::as_str).collect::<Vec<_>>());
        let mut changes = Changes {
            all: done.into_iter().map(said).collect(),
            doubtful: Vec::new(),
            impossible: lost.into_iter().map(said).collect(),
        };
        for edit in info.edited {
            // (where the new version has it before the moves)
            let at = now.iter().position(|p| p.as_deref().is_some_and(|p| same_name(p, &edit.file)));
            let Some((mine, there)) = super::mod_texts::versions(&dir, new, &edit, at.map(|at| files[at].as_str()))
            else {
                continue;
            };
            if there.as_ref() == Some(&mine) {
                continue;
            }
            let line = format!("{} ({})", edit.file, if edit.is_new() { "new" } else { "edited" });
            if there.is_none() && taken.has(&edit.file) {
                changes.impossible.push(line);
                continue;
            }
            if there.as_ref().map_or(!edit.is_new(), |there| *there != edit.original) {
                changes.doubtful.push(line.clone());
            }
            changes.all.push(line);
        }
        changes
    }

    /// Does to `new`, the new version of the installed mod `name`, what the user did to that one. Answers with the
    /// record of it for the new `Mod.toml`.
    pub(super) fn carry_changes(&self, name: &FolderName, new: &Path) -> Result<(Vec<Moved>, Vec<Edited>)> {
        let moved = apply(new, &still_held(&self.mods_dir().join(name), &self.mod_info(name)))?;
        Ok((moved, self.carry_edits(name, new)?))
    }

    /// The record for `new`, the files of the installed mod `name` itself sorted anew: what the user did is in them.
    pub(super) fn keep_changes(&self, name: &FolderName, new: &Path) -> (Vec<Moved>, Vec<Edited>) {
        let moved = still_held(&self.mods_dir().join(name), &self.mod_info(name));
        (moved, self.keep_edits(name, new))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(files: &[(&str, &[u8])]) -> (tempfile::TempDir, GameSetup, FolderName) {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        let name = FolderName::new("A").unwrap();
        crate::testing::files(&setup.mods_dir().join(&name), files);
        (tmp, setup, name)
    }

    fn files_in(dir: &Path) -> Vec<String> {
        let found = list(dir, &[mod_info::FILE.to_owned()]).unwrap();
        found.into_iter().filter(|f| !f.dir).map(|f| f.path).collect()
    }

    fn moved(from: &str, to: Option<&str>) -> Moved {
        Moved { from: from.into(), to: to.map(Into::into) }
    }

    #[test]
    fn renames_are_recorded_as_one_until_the_old_name_is_back() {
        let (_tmp, setup, name) = setup(&[("data\\a.txt", b"1"), ("data\\b.txt.stromahidden", b"2")]);
        setup.rename_mod_file("a", "data\\a.txt", "c.txt").unwrap();
        setup.rename_mod_file("A", "data\\c.txt", "deep/d.txt").unwrap();
        assert_eq!(setup.mod_info(&name).moved, [moved("data\\a.txt", Some("data\\deep\\d.txt"))]);
        assert_eq!(setup.mod_info(&name).change_of("data\\deep\\d.txt"), Some(Change::Moved));
        assert_eq!(setup.mod_info(&name).change_of("data\\b.txt"), None);
        assert!(setup.rename_mod_file("A", "data\\deep\\d.txt", "x?.txt").is_err());
        assert!(setup.rename_mod_file("A", "data", "Mod.toml").is_err());

        setup.rename_mod_file("A", "data\\b.txt.stromahidden", "B.txt").unwrap();
        assert!(setup.rename_mod_file("A", "data\\B.txt.stromahidden", "deep").is_err(), "a folder has that name");
        assert_eq!(files_in(&setup.mods_dir().join(&name)), ["data\\B.txt.stromahidden", "data\\deep\\d.txt"]);
        setup.rename_mod_file("A", "data\\B.txt.stromahidden", "b.txt").unwrap();
        assert_eq!(setup.mod_info(&name).changes(), 1);
    }

    #[test]
    fn new_files_leave_no_trace_when_they_go() {
        let (_tmp, setup, name) = setup(&[("a.txt", b"1")]);
        setup.new_mod_file("A", "mine/x.ini", false).unwrap();
        setup.new_mod_file("A", "empty", true).unwrap();
        assert!(setup.new_mod_file("A", "A.TXT", false).is_err());
        assert_eq!(setup.mod_info(&name).change_of("mine\\x.ini"), Some(Change::New));
        setup.rename_mod_file("A", "mine", "yours").unwrap();
        assert_eq!(setup.mod_info(&name).edited, [Edited { file: "yours\\x.ini".into(), original: String::new() }]);
        assert_eq!(setup.mod_info(&name).moved, []);
        setup.paste_mod_files("A", "yours", "A", &["yours\\x.ini".into(), "a.txt".into()], false, false).unwrap();
        assert_eq!(
            files_in(&setup.mods_dir().join(&name)),
            ["a.txt", "yours\\a.txt", "yours\\x copy.ini", "yours\\x.ini"]
        );
        assert!(setup.paste_mod_files("A", "yours", "A", &["yours".into()], true, false).is_err(), "into itself");
        assert!(setup.paste_mod_files("A", "yours", "A", &["a.txt".into()], true, false).is_err(), "not replaced");
        assert_eq!(setup.mod_info(&name).changes(), 3);
    }

    #[test]
    fn files_go_from_one_mod_into_another() {
        let (_tmp, setup, name) = setup(&[("d\\a.txt", b"1"), ("d\\b.txt", b"2")]);
        let other = FolderName::new("B").unwrap();
        crate::testing::files(&setup.mods_dir().join(&other), &[("z.txt", b"3")]);
        setup.paste_mod_files("B", "", "A", &["d".into(), "d\\a.txt".into()], true, false).unwrap();
        assert_eq!(files_in(&setup.mods_dir().join(&other)), ["d\\a.txt", "d\\b.txt", "z.txt"]);
        assert_eq!(setup.mod_info(&name).moved, [moved("d", None)]);
        assert_eq!(setup.mod_info(&other).edited.len(), 2);
    }

    #[test]
    fn a_folder_moved_onto_one_of_its_name_goes_in_among_its_files() {
        let (_tmp, setup, name) =
            setup(&[("d\\a.txt", b"old"), ("d\\b.txt", b"2"), ("x\\d\\a.txt", b"new"), ("x\\d\\s\\c.txt", b"3")]);
        let paste = |replace| setup.paste_mod_files("A", "", "A", &["x\\d".into()], true, replace);
        assert!(paste(false).is_err());
        paste(true).unwrap();
        let dir = setup.mods_dir().join(&name);
        assert_eq!(files_in(&dir), ["d\\a.txt", "d\\b.txt", "d\\s\\c.txt"]);
        assert_eq!(std::fs::read(dir.join("d\\a.txt")).unwrap(), b"new");
        assert!(!dir.join("x\\d").exists());
        let other = FolderName::new("B").unwrap();
        crate::testing::files(&setup.mods_dir().join(&other), &[("d\\b.txt", b"5"), ("d\\z.txt", b"4")]);
        setup.paste_mod_files("B", "", "A", &["d".into()], true, true).unwrap();
        let theirs = setup.mods_dir().join(&other);
        assert_eq!(files_in(&theirs), ["d\\a.txt", "d\\b.txt", "d\\s\\c.txt", "d\\z.txt"]);
        assert_eq!(std::fs::read(theirs.join("d\\b.txt")).unwrap(), b"2");
        assert!(!dir.join("d").exists());
    }

    #[test]
    fn copies_are_numbered() {
        let names = ["a.txt", "a copy.txt", "a copy 2.txt", ".ini", "my file 3.txt"].map(|n| next_copy(n, false));
        assert_eq!(names, ["a copy.txt", "a copy 2.txt", "a copy 3.txt", ".ini copy", "my file 3 copy.txt"]);
        assert_eq!(next_copy("v1.5", true), "v1.5 copy");
    }

    #[test]
    fn an_update_gets_the_users_changes_again() {
        let original = [("data\\a.txt", &b"1"[..]), ("data\\b.txt", b"2"), ("gone.txt", b"3"), ("back.txt", b"4")];
        let (tmp, setup, name) = setup(&original);
        let dir = setup.mods_dir().join(&name);
        setup.rename_mod_file("A", "data", "stuff").unwrap();
        setup.save_mod_text("A", "stuff\\a.txt", "mine", super::super::mod_texts::Encoding::Utf8, None).unwrap();
        setup.new_mod_file("A", "own.ini", false).unwrap();
        // (deleted as the commands record it: the Recycle Bin isn't there on every machine the tests run on)
        let mut info = setup.mod_info(&name);
        for file in ["gone.txt", "back.txt"] {
            info.record_delete(file, &[file.to_owned()]);
        }
        info.write(&dir.join(mod_info::FILE)).unwrap();
        std::fs::remove_file(dir.join("gone.txt")).unwrap(); // (the other one was put back)

        let version = |folder: &str, files: &[(&str, &[u8])]| {
            let new = tmp.path().join(folder);
            crate::testing::files(&new, files);
            new
        };
        let new = version("one", &original);
        let changes = setup.changes_in_question(&name, &new);
        let all = ["data → stuff", "gone.txt (deleted)", "stuff\\a.txt (edited)", "own.ini (new)"];
        assert_eq!((changes.all, changes.doubtful), (all.map(String::from).to_vec(), Vec::new()));
        let (moves, edited) = setup.carry_changes(&name, &new).unwrap();
        assert_eq!(files_in(&new), ["back.txt", "own.ini", "stuff\\a.txt", "stuff\\b.txt"]);
        assert_eq!(std::fs::read(new.join("stuff\\a.txt")).unwrap(), b"mine");
        assert_eq!((moves.len(), edited), (2, setup.mod_info(&name).edited));

        // (its author has a file of the user's name now, changed the edited one, and dropped the deleted one)
        let new = version("two", &[("data\\a.txt", b"5"), ("stuff\\c.txt", b"6"), ("own.ini", b"7")]);
        let changes = setup.changes_in_question(&name, &new);
        assert_eq!(changes.doubtful, ["stuff\\a.txt (edited)", "own.ini (new)"]);
        setup.carry_changes(&name, &new).unwrap();
        assert_eq!(files_in(&new), ["own.ini", "stuff\\a.txt", "stuff\\c.txt"], "in the author's folder of that name");
        assert_eq!(std::fs::read(new.join("stuff\\a.txt")).unwrap(), b"mine");
        let new = version("three", &[("data\\a.txt", b"1"), ("stuff", b"a file")]);
        assert_eq!(setup.changes_in_question(&name, &new).impossible[0], "data → stuff");
        assert_eq!(apply(&new, &[moved("data", Some("stuff"))]).unwrap(), []);
    }

    #[test]
    fn a_folder_can_go_into_one_of_its_old_name() {
        let (tmp, setup, name) = setup(&[("a\\x.txt", b"1")]);
        setup.rename_mod_file("A", "a", "t").unwrap();
        setup.paste_mod_files("A", "a", "A", &["t".into()], true, false).unwrap();
        assert_eq!(files_in(&setup.mods_dir().join(&name)), ["a\\t\\x.txt"]);
        let new = tmp.path().join("new");
        crate::testing::files(&new, &[("a\\x.txt", b"2")]);
        setup.carry_changes(&name, &new).unwrap();
        assert_eq!(files_in(&new), ["a\\t\\x.txt"]);
    }

    /// The mod `name` updated to `files`: its files then.
    fn updated(tmp: &Path, setup: &GameSetup, name: &FolderName, files: &[(&str, &[u8])]) -> Vec<String> {
        let new = tmp.join("new");
        crate::testing::files(&new, files);
        setup.carry_changes(name, &new).unwrap();
        files_in(&new)
    }

    #[test]
    fn a_copy_beside_its_original_stays_the_users() {
        let files = [("d1\\x.ini", &b"one"[..]), ("d2\\y.txt", b"two")];
        let (tmp, setup, name) = setup(&files);
        setup.paste_mod_files("A", "d2", "A", &["d1\\x.ini".into()], false, false).unwrap();
        assert_eq!(updated(tmp.path(), &setup, &name, &files), ["d1\\x.ini", "d2\\x.ini", "d2\\y.txt"]);
        let (_, edited) = setup.carry_changes(&name, &tmp.path().join("new")).unwrap();
        assert_eq!(edited, [Edited { file: "d2\\x.ini".into(), original: String::new() }]);
    }

    #[test]
    fn a_new_file_in_a_hidden_folder_is_recorded_as_the_game_sees_it() {
        let files = [("d\\a.txt", &b"1"[..])];
        let (tmp, setup, name) = setup(&files);
        setup.hide_mod_files("A", &["d".into()], true).unwrap();
        setup.new_mod_file("A", "d.stromahidden\\x.txt", false).unwrap();
        assert_eq!(setup.mod_info(&name).edited[0].file, "d\\x.txt");
        assert_eq!(updated(tmp.path(), &setup, &name, &files), ["d\\a.txt", "d\\x.txt"]);
    }

    #[test]
    fn what_has_no_place_in_a_new_version_is_said_and_left_out() {
        let (tmp, setup, name) = setup(&[("a.txt", b"1")]);
        setup.new_mod_file("A", "own", false).unwrap();
        setup.new_mod_file("A", "mine\\c.txt", false).unwrap();
        let files = [("a.txt", &b"1"[..]), ("own\\c.txt", b"2"), ("mine", b"3")];
        assert_eq!(updated(tmp.path(), &setup, &name, &files), ["a.txt", "mine", "own\\c.txt"]);
        let changes = setup.changes_in_question(&name, &tmp.path().join("new"));
        assert_eq!(changes.impossible, ["own (new)", "mine\\c.txt (new)"]);
        assert!(changes.all.is_empty() && changes.doubtful.is_empty());
    }

    #[test]
    fn a_name_that_only_an_empty_folder_has_is_free() {
        let tmp = tempfile::tempdir().unwrap();
        crate::testing::files(tmp.path(), &[("x\\y", b"1"), ("a.txt", b"2")]);
        std::fs::create_dir_all(tmp.path().join("b\\empty")).unwrap();
        let moves = [moved("x\\y", Some("x")), moved("a.txt", Some("b"))];
        assert_eq!(apply(tmp.path(), &moves).unwrap(), moves);
        assert_eq!(files_in(tmp.path()), ["b", "x"]);
    }

    #[test]
    fn a_deletion_holds_beside_an_empty_folder_of_its_name() {
        let (_tmp, setup, name) = setup(&[("a.txt", b"1")]);
        let dir = setup.mods_dir().join(&name);
        let info = ModInfo { moved: vec![moved("d", None), moved("a.txt", None)], ..ModInfo::default() };
        std::fs::create_dir(dir.join("d")).unwrap();
        assert_eq!(still_held(&dir, &info), [moved("d", None)], "the file is back");
    }

    #[test]
    fn moves_are_done_in_their_order() {
        let files = ["a", "b", "c"].map(String::from);
        // (a and b swapped by way of t, c deleted)
        let moves = [moved("a", Some("t")), moved("b", Some("a")), moved("t", Some("b")), moved("c", None)];
        let (now, done, lost) = replay(&files, &moves);
        assert_eq!(now, [Some("b".to_owned()), Some("a".to_owned()), None]);
        assert_eq!((done.len(), lost.len()), (4, 0));
    }
}
