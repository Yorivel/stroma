//! File helpers the rest of the core shares:
//!
//! - writing safely ([`write_atomic`]) and the readable TOML files every part keeps ([`Document`]);
//! - folders: listing ([`subfolders`]), creating ([`create_dirs`]), copying ([`copy_dir`]);
//! - names: [`FolderName`], a name checked to be a single valid Windows folder name (every path built from a name
//!   that comes from the interface or a file goes through it), [`to_folder_name`] to make one from any text,
//!   [`label`] for names that aren't folders, and [`same_name`] / [`name_key`], which compare names the way Windows
//!   does (without regard to case).

use std::fmt;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{io, Error, Result};

// --- Writing

/// Makes `path` the same file as `source` without copying it (a hard link; another drive: a copy). One there already
/// with its size and time stays.
pub fn stand_in(source: &Path, path: &Path) -> Result<()> {
    let stamp = |path: &Path| fs::metadata(path).and_then(|m| Ok((m.len(), m.modified()?)));
    if stamp(path).is_ok_and(|there| stamp(source).is_ok_and(|s| s == there)) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io("create", dir))?;
    }
    if path.exists() {
        fs::remove_file(path).map_err(io("replace", path))?;
    }
    fs::hard_link(source, path).or_else(|_| fs::copy(source, path).map(|_| ())).map_err(io("copy", source))
}

/// Makes `path` a copy of `source`, free to be written to. One there already with its size and time stays: one written to
/// since, or cut short, has another time.
pub fn copy_of(source: &Path, path: &Path) -> Result<()> {
    let stamp = |path: &Path| fs::metadata(path).and_then(|m| Ok((m.len(), m.modified()?)));
    if stamp(path).is_ok_and(|there| stamp(source).is_ok_and(|s| s == there)) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io("create", dir))?;
    }
    missing_ok(fs::remove_file(path)).map_err(io("replace", path))?;
    // (Windows gives the copy its source's time, and read-only with it)
    fs::copy(source, path).map_err(io("copy", source))?;
    let mut permissions = fs::metadata(path).map_err(io("read", path))?.permissions();
    if permissions.readonly() {
        #[allow(clippy::permissions_set_readonly_false)] // (Windows: the attribute alone)
        permissions.set_readonly(false);
        fs::set_permissions(path, permissions).map_err(io("change", path))?;
    }
    Ok(())
}

/// Writes a file so that it is either fully the old or fully the new content, never half written: the content goes
/// to a temporary file next to it (flushed to the disk), which then replaces the file in one step. The temporary file
/// is removed if anything fails.
pub fn write_atomic(path: &Path, content: &[u8]) -> Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io("create", dir))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let tmp = PathBuf::from(tmp);
    let written = fs::File::create(&tmp).and_then(|mut file| {
        file.write_all(content)?;
        file.sync_all()
    });
    // (On Windows, rename replaces an existing file in one step: MoveFileEx with MOVEFILE_REPLACE_EXISTING.)
    let result =
        // (the file asked for is named, not the temporary one: that is what the user knows)
        written.map_err(io("write", path)).and_then(|()| rename_within(WAIT_FOR_A_FILE, &tmp, path).map_err(io("replace", path)));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// `Ok(None)` for a "not found" error: something missing is not a failure where an absent file or folder simply
/// means "nothing yet".
pub fn missing_ok<T>(result: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

// --- Readable TOML files

/// A file Stroma keeps as TOML that people can read and edit by hand: a commented header, and a note above each
/// setting (the rule is in docs/RULES.md). Implementing it gives the type `read` / `write`.
pub trait Document: Serialize + DeserializeOwned {
    /// Comment lines at the top: what the file is, and whether editing it by hand is fine.
    const HEADER: &'static str;
    /// `(key, note)`: the note goes as comment lines above the first line that sets `key` (what the setting does,
    /// which values work).
    const NOTES: &'static [(&'static str, &'static str)] = &[];

    /// The notes as written: [`Self::NOTES`], unless a type builds its notes (Settings, from its list of settings).
    fn notes() -> Vec<(&'static str, String)> {
        Self::NOTES.iter().map(|&(key, note)| (key, note.to_owned())).collect()
    }

    /// Reads the file. A missing file is `Ok(None)`; a broken one is an error naming the file.
    fn read(path: &Path) -> Result<Option<Self>> {
        read_toml(path)
    }

    /// Reads the file, or the defaults when it is missing or broken. A broken file is logged and left as it is until
    /// it is written again, so a hand edit isn't lost silently. For files whose content isn't the user's work
    /// (settings, records); a load order must not fall back like this.
    fn read_or_default(path: &Path) -> Self
    where
        Self: Default,
    {
        Self::read(path)
            .unwrap_or_else(|e| {
                log::warn!("{e}; using the defaults");
                None
            })
            .unwrap_or_default()
    }

    /// Reads the file to change it and write it again: the defaults when it is missing, but an error that says what to do
    /// when it is broken, so that nothing in it is written over.
    fn read_to_change(path: &Path) -> Result<Self>
    where
        Self: Default,
    {
        Self::read(path).map(Option::unwrap_or_default).map_err(|e| match e {
            Error::Parse { path, message } => Error::Broken { path, message },
            e => e,
        })
    }

    /// Writes the file with its comments (safely, see [`write_atomic`]).
    fn write(&self, path: &Path) -> Result<()> {
        let notes = Self::notes();
        let notes: Vec<(&str, &str)> = notes.iter().map(|(key, note)| (*key, note.as_str())).collect();
        write_toml(path, self, Self::HEADER, &notes)
    }

    /// The file's text, for one that is written elsewhere than on the disk (`path`: its name in an error).
    fn to_text(&self, path: &Path) -> Result<String> {
        let notes = Self::notes();
        let notes: Vec<(&str, &str)> = notes.iter().map(|(key, note)| (*key, note.as_str())).collect();
        toml_text(path, self, Self::HEADER, &notes)
    }
}

/// Reads a TOML file into `T`. A missing file is `Ok(None)`; a broken one is an error naming the file.
fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let Some(text) = missing_ok(fs::read_to_string(path)).map_err(io("read", path))? else { return Ok(None) };
    toml::from_str(&text).map(Some).map_err(|e| Error::Parse { path: path.to_owned(), message: e.message().to_owned() })
}

/// Writes `value` as TOML with `header` as comment lines at the top and each note above the first line that sets its
/// key (`key = ...`, or a table's `[key]` or `[[key]]` header).
pub(crate) fn write_toml<T: Serialize>(path: &Path, value: &T, header: &str, notes: &[(&str, &str)]) -> Result<()> {
    write_atomic(path, toml_text(path, value, header, notes)?.as_bytes())
}

/// What [`write_toml`] writes.
fn toml_text<T: Serialize>(path: &Path, value: &T, header: &str, notes: &[(&str, &str)]) -> Result<String> {
    let body = toml::to_string_pretty(value)
        .map_err(|e| Error::Serialize { path: path.to_owned(), message: e.to_string() })?;
    let mut text = String::new();
    push_comment(&mut text, header, "");
    if !header.is_empty() {
        text.push('\n');
    }
    let mut done = vec![false; notes.len()];
    for line in body.lines() {
        let indent = &line[..line.len() - line.trim_start().len()];
        let trimmed = line.trim_start();
        let table = trimmed
            .strip_prefix("[[")
            .and_then(|rest| rest.strip_suffix("]]"))
            .or_else(|| trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')));
        let key = table.unwrap_or_else(|| line.trim_start().split(['=', ' ']).next().unwrap_or(""));
        if let Some(i) = notes.iter().position(|(k, _)| *k == key) {
            if !done[i] && (table.is_some() || line.contains('=')) {
                done[i] = true;
                push_comment(&mut text, notes[i].1, indent);
            }
        }
        text.push_str(line);
        text.push('\n');
    }
    Ok(text)
}

/// Appends `comment` as `# ` lines with the given indent.
pub(crate) fn push_comment(text: &mut String, comment: &str, indent: &str) {
    for line in comment.lines() {
        text.push_str(indent);
        text.push_str(if line.is_empty() { "#" } else { "# " });
        text.push_str(line);
        text.push('\n');
    }
}

// --- Folders

/// `path` in the form Windows takes literally (`\\?\C:\...`): a file may have a name that otherwise means a device (a
/// `nul`, which some tools leave in a game's folder by accident). Only for handing to Windows, never to show or keep.
pub fn literal(path: &Path) -> PathBuf {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(prefix)) = path.components().next() else { return path.to_owned() };
    let start = match prefix.kind() {
        Prefix::Disk(_) if path.is_absolute() => r"\\?\",
        Prefix::UNC(..) => r"\\?\UNC",
        _ => return path.to_owned(),
    };
    // (its parts one by one: what is taken literally can't have a `/` or a `.` in between)
    let text = path.components().collect::<PathBuf>().into_os_string();
    let mut literal = std::ffi::OsString::from(start);
    match text.to_str() {
        Some(text) if start.ends_with('C') => literal.push(&text[1..]),
        _ => literal.push(text),
    }
    PathBuf::from(literal)
}

/// Creates the folders that are missing (and their parents).
pub fn create_dirs(dirs: impl IntoIterator<Item = impl AsRef<Path>>) -> Result<()> {
    for dir in dirs {
        let dir = dir.as_ref();
        fs::create_dir_all(dir).map_err(io("create", dir))?;
    }
    Ok(())
}

/// The names of the folders in `dir` (none if it doesn't exist), sorted as Windows sorts them (without regard to
/// case).
pub fn subfolders(dir: &Path) -> Result<Vec<String>> {
    // (one implementation, the plugin interface's, which game plugins use too)
    Ok(stroma_game_api::subfolders(dir)?)
}

/// Every file under `folder` (in its subfolders too), with its metadata; a folder that can't be read is an error.
pub fn files_in(folder: &Path) -> Result<Vec<(PathBuf, fs::Metadata)>> {
    let mut found = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(io("read", &dir))? {
            let entry = entry.map_err(io("read", &dir))?;
            let path = entry.path();
            let meta = entry.metadata().map_err(io("read", &path))?;
            if meta.is_dir() {
                stack.push(path);
            } else {
                found.push((path, meta));
            }
        }
    }
    Ok(found)
}

/// The size of the files under `path` (0 for what can't be read).
pub fn size_of(path: &Path) -> u64 {
    fs::read_dir(path).into_iter().flatten().flatten().fold(0, |sum, entry| {
        let size = match entry.file_type() {
            Ok(t) if t.is_dir() => size_of(&entry.path()),
            Ok(_) => entry.metadata().map_or(0, |m| m.len()),
            Err(_) => 0,
        };
        sum + size
    })
}

/// When a file under `path` was last written, in seconds since 1970; none without files. (The folder's own date doesn't
/// change when one of them is written over.)
pub fn written_in(path: &Path) -> Option<u64> {
    let entries = fs::read_dir(path).into_iter().flatten().flatten();
    let dates = entries.filter_map(|entry| match entry.file_type() {
        Ok(kind) if kind.is_dir() => written_in(&entry.path()),
        Ok(_) => entry.metadata().ok().map(|meta| crate::clock::modified(&meta)),
        Err(_) => None,
    });
    dates.max()
}

/// Copies a folder and everything in it. Any file that can't be read stops the copy with an error (nothing is
/// skipped silently).
pub fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    copy_dir_with(src, dst, &std::sync::atomic::AtomicBool::new(false), &mut |_| {}).map(|_| ())
}

/// [`copy_dir`], telling `copied` the bytes copied as they go (inside a big file too) and stopping when `cancel` is
/// set, mid-file too (what was copied stays: the caller removes it). Whether it completed.
pub fn copy_dir_with(
    src: &Path,
    dst: &Path,
    cancel: &std::sync::atomic::AtomicBool,
    copied: &mut dyn FnMut(u64),
) -> Result<bool> {
    fs::create_dir_all(dst).map_err(io("create", dst))?;
    for entry in fs::read_dir(src).map_err(io("read", src))? {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(false);
        }
        let entry = entry.map_err(io("read", src))?;
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        if entry.file_type().map_err(io("read", &from))?.is_dir() {
            if !copy_dir_with(&from, &to, cancel, copied)? {
                return Ok(false);
            }
        } else if !crate::desktop::copy_file(&from, &to, cancel, copied)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// How long a folder's rename waits for who holds something in it, and a file's replacement (somebody may wait for that one).
const WAIT_FOR_A_FOLDER: Duration = Duration::from_secs(5);
const WAIT_FOR_A_FILE: Duration = Duration::from_secs(2);

/// Renames `from` to `to`, waiting a few seconds for a virus scanner or Explorer that still holds something in it.
pub fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    rename_within(WAIT_FOR_A_FOLDER, from, to)
}

/// [`rename`], waiting for at most `wait`.
fn rename_within(wait: Duration, from: &Path, to: &Path) -> std::io::Result<()> {
    const PAUSE: Duration = Duration::from_millis(100);
    let until = Instant::now() + wait;
    loop {
        match fs::rename(from, to) {
            Err(e) if is_held(&e) && Instant::now() < until && can_be_free(to) && from.exists() => {
                std::thread::sleep(PAUSE);
            }
            done => return done,
        }
    }
}

/// `what`, tried for a few seconds while another program has the file open.
pub fn when_free<T>(what: impl Fn() -> std::io::Result<T>) -> std::io::Result<T> {
    let until = Instant::now() + WAIT_FOR_A_FOLDER;
    loop {
        match what() {
            Err(e) if is_held(&e) && Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
}

/// Whether `error` is what Windows says of a file another program has open (`ERROR_ACCESS_DENIED`, `ERROR_SHARING_VIOLATION`).
fn is_held(error: &std::io::Error) -> bool {
    matches!(error.raw_os_error(), Some(5 | 32))
}

/// Whether something could take the place of `to` later on: never that of a folder or a read-only file.
fn can_be_free(to: &Path) -> bool {
    fs::metadata(to).map_or(true, |there| there.is_file() && !there.permissions().readonly())
}

/// Puts the file or folder `new` in the place of `target`. What was there goes to the Recycle Bin once the new one is
/// in, and waits as `old` (a free name on the same drive) until then: when anything fails it is back, or the error says
/// where it is.
fn swap_in(new: &Path, target: &Path, old: &Path) -> Result<()> {
    if fs::symlink_metadata(target).is_err() {
        return rename(new, target).map_err(io("move into place", target));
    }
    rename(target, old).map_err(io("move", target))?;
    if let Err(e) = rename(new, target) {
        rename(old, target).map_err(io("move back", old))?;
        return Err(io("move into place", target)(e));
    }
    // (the Recycle Bin refuses some: the new one is in all the same, and the old one is there to be found)
    if let Err(e) = recycle(old) {
        log::warn!("what {} replaced stays in {}: {e}", target.display(), old.display());
        lock(&BIN).left.push(old.to_owned());
    }
    Ok(())
}

/// Puts the folder `new` in the place of `target` ([`swap_in`]); what was there waits in the folder `aside`, which is
/// there only meanwhile, or for one the Recycle Bin refuses.
pub fn replace_dir(new: &Path, target: &Path, aside: &Path) -> Result<()> {
    create_dirs(target.parent().into_iter().chain([aside]))?;
    let swapped = swap_in(new, target, &free(&aside.join(target.file_name().unwrap_or_default())));
    let _ = fs::remove_dir(aside); // (only when it is empty)
    swapped
}

/// Copies a file or folder to `to`: whole before it takes that name, what was there to the Recycle Bin. The same file
/// already there is left alone.
pub fn copy_in_place_of(from: &Path, to: &Path) -> Result<()> {
    if same_file(from, to) {
        return Ok(());
    }
    create_dirs(to.parent())?;
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let beside = |ending: &str| free(&to.with_file_name(format!("{name}.{ending}")));
    let new = beside("new");
    let copied =
        if from.is_dir() { copy_dir(from, &new) } else { fs::copy(from, &new).map(drop).map_err(io("copy", from)) };
    let placed = copied.and_then(|()| swap_in(&new, to, &beside("old")));
    if placed.is_err() {
        let _ = if new.is_dir() { fs::remove_dir_all(&new) } else { fs::remove_file(&new) };
    }
    placed
}

/// The lock on `mutex`, one left by a panic too.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether both are files with the same bytes.
pub fn same_file(a: &Path, b: &Path) -> bool {
    let size = |path: &Path| fs::metadata(path).ok().filter(fs::Metadata::is_file).map(|m| m.len());
    size(a).is_some() && size(a) == size(b) && matches!((fs::read(a), fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

/// `path`, or with a number after its name ("Name (2)") when something is there.
fn free(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut found = path.to_owned();
    for n in 2.. {
        if fs::symlink_metadata(&found).is_err() {
            break;
        }
        found = path.with_file_name(format!("{name} ({n})"));
    }
    found
}

/// What the Recycle Bin didn't take in this run.
#[derive(Default)]
struct Bin {
    /// What was to be deleted, with the error's text the user got: the path refused and, of several deleted together
    /// ([`recycle_all`]), those after it.
    refused: Vec<(String, Vec<PathBuf>)>,
    /// Of these, what the user allowed to be deleted for good.
    allowed: Vec<PathBuf>,
    /// Old versions whose new one is in place.
    left: Vec<PathBuf>,
}

static BIN: Mutex<Bin> = Mutex::new(Bin { refused: Vec::new(), allowed: Vec::new(), left: Vec::new() });

/// Whether `message` is of something the Recycle Bin refused.
pub fn is_bin_refusal(message: &str) -> bool {
    lock(&BIN).refused.iter().any(|(said, _)| said == message)
}

/// The user agreed to delete for good what the Recycle Bin refused with `message`: [`recycle`] does so the next time it
/// is asked to delete that, and [`recycle_all`] with everything that was still to go: one question for all.
pub fn allow_for_good(message: &str) {
    let mut bin = lock(&BIN);
    if let Some(at) = bin.refused.iter().position(|(said, _)| said == message) {
        let (_, paths) = bin.refused.remove(at);
        bin.allowed.extend(paths);
    }
}

/// Removes the folders `path` was in that are empty now, up to `top`, which stays.
pub fn remove_empty_parents(path: &Path, top: &Path) {
    let mut dir = path.parent();
    while let Some(d) = dir.filter(|d| *d != top && d.starts_with(top)) {
        // (removing a link to a folder takes the link, whatever that folder has in it)
        if fs::symlink_metadata(d).is_ok_and(|meta| meta.is_symlink()) || fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

/// The old versions the Recycle Bin didn't take.
pub fn left_over() -> Vec<String> {
    lock(&BIN).left.iter().map(|path| path.display().to_string()).collect()
}

/// Deletes [`left_over`] for good (`delete`), or leaves them where they are; asked about once.
pub fn settle_left_over(delete: bool) -> Result<()> {
    let left = std::mem::take(&mut lock(&BIN).left);
    if !delete {
        return Ok(());
    }
    // (each is tried: one that is held open doesn't keep the others)
    let deleted = left.iter().map(|path| {
        delete_for_good(path)?;
        let _ = path.parent().map(fs::remove_dir); // (the folder replaced mods wait in, once it is empty)
        Ok(())
    });
    deleted.fold(Ok(()), Result::and)
}

/// Moves a file or folder to the Recycle Bin, whole (Windows' own file operation, as Explorer's Delete); deleted for good
/// when the bin refused it before and the user agreed to that ([`allow_for_good`]). Files in it named like a device get an
/// ordinary name first: that operation refuses them.
pub fn recycle(path: &Path) -> Result<()> {
    {
        let mut bin = lock(&BIN);
        if let Some(at) = bin.allowed.iter().position(|allowed| allowed == path) {
            bin.allowed.remove(at);
            drop(bin);
            return delete_for_good(path);
        }
    }
    if path.is_dir() {
        name_devices_plainly(path)?;
    }
    #[cfg(test)] // (the tests' files don't go into the user's Recycle Bin)
    return if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }.map_err(io("delete", path));
    #[cfg(not(test))]
    crate::recycle_bin::put(path).map_err(|reason| refuse(path, reason))
}

/// Moves several files and folders to the Recycle Bin as one deletion ([`recycle`]); what is gone already is left out.
/// When the bin refuses one, the user's answer counts for it and all after it, as in VS Code (fileActions.ts).
pub fn recycle_all(paths: &[PathBuf]) -> Result<()> {
    for (at, path) in paths.iter().enumerate() {
        if fs::symlink_metadata(path).is_err() {
            continue;
        }
        if let Err(e) = recycle(path) {
            let mut bin = lock(&BIN);
            // (what was allowed was for this deletion, not a later one)
            bin.allowed.retain(|allowed| !paths.contains(allowed));
            let message = e.to_string();
            if let Some((_, group)) = bin.refused.iter_mut().find(|(said, _)| *said == message) {
                *group = paths[at..].to_vec();
            }
            return Err(e);
        }
    }
    Ok(())
}

/// The error for `path`, which the Recycle Bin doesn't take, kept for [`allow_for_good`].
#[cfg_attr(test, allow(dead_code, reason = "the tests delete without the Recycle Bin"))]
fn refuse(path: &Path, reason: String) -> Error {
    let error = Error::BinRefused { path: path.to_owned(), reason };
    let mut bin = lock(&BIN);
    let message = error.to_string();
    bin.refused.retain(|(said, _)| *said != message);
    bin.refused.push((message, vec![path.to_owned()]));
    error
}

/// Deletes a file or folder for good: only once the user was told that the Recycle Bin refuses it.
pub fn delete_for_good(path: &Path) -> Result<()> {
    if path.is_dir() {
        name_devices_plainly(path)?;
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
    .map_err(io("delete", path))
}

/// Renames what is in `dir` (and its folders) and named like a device: `nul` becomes `_nul`.
fn name_devices_plainly(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir).map_err(io("read", dir))? {
        let entry = entry.map_err(io("read", dir))?;
        let mut path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_device(&name) {
            let mut plain = dir.join(format!("_{name}"));
            while fs::symlink_metadata(&plain).is_ok() {
                plain = dir.join(format!("_{}", plain.file_name().unwrap_or_default().to_string_lossy()));
            }
            fs::rename(literal(&path), &plain).map_err(io("rename", &path))?;
            path = plain;
        }
        // (a link to a folder isn't one here: what it leads to is left alone)
        if entry.file_type().map_err(io("read", &path))?.is_dir() {
            name_devices_plainly(&path)?;
        }
    }
    Ok(())
}

// --- Names

/// Characters Windows refuses in a file or folder name.
const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Names Windows reserves for devices, which can't be folder names (with or without an extension).
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Whether Windows takes `name` for a device.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem))
}

/// A name that is one valid folder name on Windows: not empty, no slashes (so never a path, and never `.` or `..`),
/// none of the characters Windows refuses, no control characters, no trailing dot, not a device name. Mods, profiles
/// and games are folders, and every path built from their names takes a `FolderName`, so a name from the interface
/// or a hand-edited file can't point outside its folder.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FolderName(String);

impl FolderName {
    /// Checks `name` (trimmed first).
    pub fn new(name: &str) -> Result<Self> {
        let trimmed = name.trim();
        let invalid = |reason| Error::invalid_name(name, reason);
        if trimmed.is_empty() {
            return Err(invalid("it is empty"));
        }
        if let Some(c) = trimmed.chars().find(|c| FORBIDDEN.contains(c)) {
            return Err(invalid(if c == '/' || c == '\\' {
                "it contains a slash"
            } else {
                "it contains < > : \" | ? or *"
            }));
        }
        if trimmed.chars().any(char::is_control) {
            return Err(invalid("it contains a control character"));
        }
        if trimmed.ends_with('.') {
            return Err(invalid("it ends with a dot"));
        }
        if is_device(trimmed) {
            return Err(invalid("Windows reserves it for a device"));
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::ops::Deref for FolderName {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<Path> for FolderName {
    fn as_ref(&self) -> &Path {
        Path::new(&self.0)
    }
}

impl fmt::Display for FolderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<FolderName> for String {
    fn from(name: FolderName) -> Self {
        name.0
    }
}

/// Makes a folder name from any text (a game's name): `: ` becomes ` - `, characters Windows refuses and control
/// characters are dropped, trailing dots go. When nothing usable is left (or Windows reserves what is), `fallback`
/// is used, which must itself be a valid name.
pub fn to_folder_name(text: &str, fallback: &str) -> FolderName {
    let cleaned: String =
        text.replace(": ", " - ").chars().filter(|c| !FORBIDDEN.contains(c) && !c.is_control()).collect();
    let cleaned = cleaned.trim().trim_end_matches('.').trim();
    FolderName::new(cleaned).unwrap_or_else(|_| {
        FolderName::new(fallback).expect("the fallback is a valid folder name (it comes from code)")
    })
}

/// A label that isn't a folder name (a separator's): trimmed, not empty, no control characters.
pub fn label(text: &str) -> Result<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(Error::invalid_name(text, "it is empty"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(Error::invalid_name(text, "it contains a control character"));
    }
    Ok(trimmed.to_owned())
}

/// Bytes as lowercase hex (a hash, an id).
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut text, b| {
        let _ = write!(text, "{b:02x}");
        text
    })
}

/// A name's form for comparing and sorting the way Windows does: without regard to case (any letter, not only A-Z).
pub fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// Whether two names are the same to Windows (without regard to case).
pub fn same_name(a: &str, b: &str) -> bool {
    a == b || name_key(a) == name_key(b)
}

/// `each` of `items`, several at a time, the answers in their order: for reading many small files, where most of the time is
/// waiting for the disk (#150).
pub fn at_once<T: Sync, R: Send>(items: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<R> {
    const AT_ONCE: usize = 8;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let some = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(item) = items.get(at) else { return done };
            done.push((at, each(item)));
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(AT_ONCE).min(items.len());
    if threads < 2 {
        return items.iter().map(each).collect();
    }
    let mut all: Vec<(usize, R)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(some)).collect();
        let done =
            |thread: std::thread::ScopedJoinHandle<_>| thread.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        threads.into_iter().flat_map(done).collect()
    });
    all.sort_by_key(|&(at, _)| at);
    all.into_iter().map(|(_, answer)| answer).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn many_at_once_answer_in_their_order() {
        let items: Vec<u32> = (0..500).collect();
        assert_eq!(at_once(&items, |n| n * 2), items.iter().map(|n| n * 2).collect::<Vec<_>>());
        assert_eq!(at_once(&[], |n: &u32| *n), [0_u32; 0]);
    }

    #[test]
    fn a_copy_is_made_again_once_it_was_written_to() {
        let dir = tempfile::tempdir().unwrap();
        let (source, copy) = (dir.path().join("mod.bin"), dir.path().join("made\\mod.bin"));
        let read = |path: &Path| fs::read_to_string(path).unwrap();
        fs::write(&source, "one").unwrap();
        let mut permissions = fs::metadata(&source).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&source, permissions).unwrap();
        copy_of(&source, &copy).unwrap();
        fs::write(&copy, "two").expect("free to be written to");
        // (as long as the other, and later: a run is, here both can fall into one tick of the clock)
        let later = fs::metadata(&copy).unwrap().modified().unwrap() + std::time::Duration::from_secs(1);
        fs::File::options().write(true).open(&copy).unwrap().set_modified(later).unwrap();
        assert_eq!(read(&source), "one");
        copy_of(&source, &copy).unwrap();
        assert_eq!(read(&copy), "one");
    }

    use super::*;

    #[test]
    fn a_file_somebody_holds_for_a_moment_is_written_once_it_is_free() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Profile.toml");
        fs::write(&path, "old").unwrap();
        // (as a virus scanner does: others may read it, not replace it)
        let held = fs::File::options().read(true).share_mode(1).open(&path).unwrap();
        std::thread::scope(|scope| {
            let written = scope.spawn(|| write_atomic(&path, b"new"));
            std::thread::sleep(std::time::Duration::from_millis(600));
            assert_eq!(fs::read(&path).unwrap(), b"old");
            drop(held);
            written.join().unwrap().unwrap();
        });
        assert_eq!(fs::read(&path).unwrap(), b"new");

        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        let since = std::time::Instant::now();
        let _ = write_atomic(&path, b"newer");
        assert!(since.elapsed().as_millis() < 500, "nothing to wait for");
    }

    #[test]
    fn files_named_like_a_device_get_an_ordinary_name_to_be_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("game");
        let found = game.join("Found");
        fs::create_dir_all(&found).unwrap();
        fs::write(literal(&found.join("nul")), "").unwrap();
        fs::write(literal(&found.join("Aux.txt")), "").unwrap();
        fs::write(found.join("_nul"), "").unwrap();
        fs::write(found.join("null.txt"), "").unwrap();
        name_devices_plainly(&game).unwrap();
        let mut names: Vec<String> =
            fs::read_dir(&found).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["_Aux.txt", "__nul", "_nul", "null.txt"]);
        recycle(&game).unwrap();
        assert!(!game.exists());
    }

    #[test]
    fn a_folder_is_replaced_only_once_the_new_one_is_in() {
        let dir = tempfile::tempdir().unwrap();
        let (new, target, aside) =
            (dir.path().join("new"), dir.path().join("Mods").join("A"), dir.path().join("Aside"));
        let text = || fs::read_to_string(target.join("a.txt")).unwrap();
        for (i, said) in ["first", "second"].into_iter().enumerate() {
            fs::create_dir_all(&new).unwrap();
            fs::write(new.join("a.txt"), said).unwrap();
            fs::write(new.join(format!("only {i}.txt")), "").unwrap();
            replace_dir(&new, &target, &aside).unwrap();
            assert_eq!(text(), said);
        }
        assert!(!target.join("only 0.txt").exists(), "(not mixed)");
        assert!(!aside.exists() && !new.exists());
        assert!(replace_dir(&new, &target, &aside).is_err(), "(there is no new one)");
        assert_eq!(text(), "second", "the old one is back");
        assert!(!aside.exists());
    }

    #[test]
    fn what_the_bin_refuses_goes_for_good_only_once_allowed() {
        let dir = tempfile::tempdir().unwrap();
        let (one, other) = (dir.path().join("one"), dir.path().join("other"));
        let message = refuse(&one, "too large".into()).to_string();
        assert!(is_bin_refusal(&message) && !is_bin_refusal("couldn't read it"));
        refuse(&other, "too large".into());
        allow_for_good(&message);
        assert!(!is_bin_refusal(&message));
        let allowed = lock(&BIN).allowed.clone();
        assert!(allowed.contains(&one) && !allowed.contains(&other));
        fs::write(&one, "").unwrap();
        recycle(&one).unwrap();
        assert!(!one.exists() && !lock(&BIN).allowed.contains(&one), "(allowed once)");
    }

    #[test]
    fn one_answer_counts_for_all_that_is_deleted_together() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = ["a", "b", "c"].map(|name| dir.path().join(name)).into();
        paths[1..].iter().for_each(|path| fs::write(path, "").unwrap());
        let message = refuse(&paths[1], "no bin".into()).to_string();
        lock(&BIN).refused.iter_mut().find(|(said, _)| *said == message).unwrap().1 = paths[1..].to_vec();
        allow_for_good(&message);
        recycle_all(&paths).unwrap(); // ("a" is gone already)
        assert!(paths.iter().all(|path| !path.exists()));
        assert!(!lock(&BIN).allowed.iter().any(|allowed| paths.contains(allowed)), "(allowed once)");
    }

    #[test]
    fn a_copy_takes_the_place_of_what_was_there_whole() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("Save1"), dir.path().join("to").join("Save1"));
        for (folder, file) in [(&from, "a.sav"), (&to, "old.sav")] {
            fs::create_dir_all(folder).unwrap();
            fs::write(folder.join(file), file).unwrap();
        }
        copy_in_place_of(&from, &to).unwrap();
        let names: Vec<_> = fs::read_dir(&to).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["a.sav"], "(none of the old one's)");
        assert_eq!(fs::read_dir(to.parent().unwrap()).unwrap().count(), 1, "(nothing left beside it)");
        let (one, other) = (from.join("a.sav"), dir.path().join("to").join("b.sav"));
        copy_in_place_of(&one, &other).unwrap();
        assert!(same_file(&one, &other) && !same_file(&from, &to));
        assert!(copy_in_place_of(&dir.path().join("gone"), &other).is_err());
        assert!(same_file(&one, &other), "(what was there stays)");
    }

    #[test]
    fn a_big_file_reports_its_bytes_as_it_copies_and_cancels_mid_file() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("big.bin"), vec![7u8; 16 << 20]).unwrap();
        let mut parts = Vec::new();
        let never = std::sync::atomic::AtomicBool::new(false);
        assert!(copy_dir_with(&src, &dir.path().join("a"), &never, &mut |n| parts.push(n)).unwrap());
        assert_eq!(parts.iter().sum::<u64>(), 16 << 20);
        assert!(parts.iter().filter(|&&n| n > 0).count() > 1, "one report for the whole file: {parts:?}");
        assert_eq!(fs::read(dir.path().join("a").join("big.bin")).unwrap().len(), 16 << 20);

        let cancel = std::sync::atomic::AtomicBool::new(false);
        let to = dir.path().join("b");
        let done = copy_dir_with(&src, &to, &cancel, &mut |n| {
            if n > 0 {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        });
        assert!(!done.unwrap());
        assert!(!to.join("big.bin").exists(), "a cancelled file's partial copy stays");
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("a.txt");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        let left: Vec<_> = fs::read_dir(dir.path().join("sub")).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["a.txt"]);
    }

    #[test]
    fn a_failed_write_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("taken");
        fs::create_dir_all(target.join("inside")).unwrap(); // (a non-empty folder can't be replaced by a file)
        assert!(write_atomic(&target, b"x").is_err());
        let left: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["taken"]);
    }

    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug, Default)]
    struct Doc {
        a: u32,
        #[serde(default)]
        list: Vec<Item>,
    }
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Item {
        name: String,
    }
    impl Document for Doc {
        const HEADER: &'static str = "header line";
        const NOTES: &'static [(&'static str, &'static str)] =
            &[("a", "what a does\nand its values"), ("name", "a name")];
    }

    #[test]
    fn documents_round_trip_with_their_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.toml");
        assert_eq!(Doc::read(&path).unwrap(), None);
        let doc = Doc { a: 7, list: vec![Item { name: "x".into() }, Item { name: "y".into() }] };
        doc.write(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# header line\n\n# what a does\n# and its values\na = 7\n"), "{text}");
        assert_eq!(text.matches("# a name").count(), 1, "a note goes above the first occurrence only: {text}");
        assert_eq!(Doc::read(&path).unwrap(), Some(doc));
    }

    #[test]
    fn broken_documents_are_errors_or_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.toml");
        fs::write(&path, "a = \"seven\"").unwrap();
        assert!(matches!(Doc::read(&path), Err(Error::Parse { .. })));
        assert_eq!(Doc::read_or_default(&path), Doc::default());
        assert_eq!(fs::read_to_string(&path).unwrap(), "a = \"seven\"", "the broken file is kept");
    }

    #[test]
    fn folders_are_listed_sorted_and_copied_whole() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        create_dirs([src.join("b"), src.join("A").join("deep")]).unwrap();
        fs::write(src.join("A").join("deep").join("f.txt"), "x").unwrap();
        fs::write(src.join("file.txt"), "y").unwrap();
        assert_eq!(subfolders(&src).unwrap(), ["A", "b"]);
        assert_eq!(subfolders(&dir.path().join("none")).unwrap(), Vec::<String>::new());
        copy_dir(&src, &dir.path().join("dst")).unwrap();
        assert_eq!(fs::read_to_string(dir.path().join("dst").join("A").join("deep").join("f.txt")).unwrap(), "x");
        assert_eq!(fs::read_to_string(dir.path().join("dst").join("file.txt")).unwrap(), "y");
    }

    #[test]
    fn folder_names() {
        assert_eq!(FolderName::new("  Outfit Manager ").unwrap().as_str(), "Outfit Manager");
        assert_eq!(&*FolderName::new("NaiK Tattoo 2K (2.05 fix)").unwrap(), "NaiK Tattoo 2K (2.05 fix)");
        for bad in [
            "",
            "   ",
            ".",
            "..",
            r"..\..",
            "a/b",
            r"a\b",
            r"C:\Windows",
            "what?",
            "con",
            "COM1.txt",
            "ends.",
            "tab\there",
        ] {
            assert!(FolderName::new(bad).is_err(), "{bad:?} should be refused");
        }
    }

    #[test]
    fn folder_names_from_any_text() {
        let name = |text| to_folder_name(text, "Steam app 1").to_string();
        assert_eq!(name("Crimson Desert"), "Crimson Desert");
        assert_eq!(name("The Witcher 3: Wild Hunt"), "The Witcher 3 - Wild Hunt");
        assert_eq!(name("What? Game*"), "What Game");
        assert_eq!(name("Bell\u{7}Game"), "BellGame");
        assert_eq!(name("CON"), "Steam app 1");
        assert_eq!(name("???"), "Steam app 1");
    }

    #[test]
    fn labels_and_names_compared_as_windows_does() {
        assert_eq!(label("  Core ").unwrap(), "Core");
        assert!(label("  ").is_err() && label("a\nb").is_err());
        assert!(same_name("Default", "default"));
        assert!(same_name("Äpfel", "äpfel"));
        assert!(!same_name("Default", "Defaults"));
    }
}
