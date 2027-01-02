//! Folders outside the game's mapped onto others (#74, `stroma_vfs::launch::FOLDERS_VAR`): a profile's own saves and
//! settings. A path in such a folder, or under it, is opened in the folder that takes its place, whole: what is there
//! is all the program sees, and what it writes, deletes or renames happens there, for real (no merging, no copy on
//! write, no deleted list). The real folder isn't touched, so a cloud sync of it keeps the shared saves.
//!
//! - Opens by full path and relative to a handle of a folder above the mapped one go through [`redirect`]; one relative
//!   to a handle of the mapped folder itself (or below) needs nothing: the handle is the other folder's already.
//! - A rename to a full path in a mapped folder goes to the other folder ([`rename_info`]).
//! - A folder can also be mapped into the game's own: what the program then finds there is what the mods have there, as if it
//!   had asked for that path (The Witcher 2's user packages, which it looks for in the user's documents).
//! - A mapped file takes its siblings whose names go on from its name along (`a.json.tmp`): written first and renamed
//!   to it, they are on its drive.

use std::sync::OnceLock;

use crate::rename::Rename;
use crate::{names, short, ObjectAttributes, Redirected, NT_PREFIX};

/// Each mapped folder's key (`stroma_vfs::name::key`) and length as spelt, with the folder that takes its place.
static MAPS: OnceLock<Vec<Map>> = OnceLock::new();

struct Map {
    from: Vec<u16>,
    from_length: usize,
    to: Vec<u16>,
    /// A file: its siblings whose names go on from its name are mapped with it.
    file: bool,
}

/// The mapped folders, read from the variable on first use (the process's own, as it started: what it sets later is
/// for the programs it starts).
fn maps() -> Option<&'static [Map]> {
    let maps = MAPS.get_or_init(|| {
        let value = std::env::var(stroma_vfs::launch::FOLDERS_VAR).unwrap_or_default();
        let maps = stroma_vfs::launch::folders(&value).into_iter().map(|m| Map {
            from_length: m.from.encode_utf16().count(),
            from: stroma_vfs::name::key(&m.from),
            to: m.to.encode_utf16().collect(),
            file: m.file,
        });
        maps.collect()
    });
    Some(maps.as_slice()).filter(|maps| !maps.is_empty())
}

/// Where the full Win32 path `path` (`C:\...`) is opened instead, when it is in a mapped folder or under it; a path
/// with 8.3 short parts is written long first.
pub(crate) fn mapped(path: &[u16]) -> Option<Vec<u16>> {
    let maps = maps()?;
    let find = |path: &[u16]| {
        maps.iter().find_map(|map| {
            let rest = path.get(map.from_length..)?;
            let slash = u16::from(b'\\');
            let fits = if map.file { !rest.contains(&slash) } else { rest.first().is_none_or(|&u| u == slash) };
            if !fits {
                return None;
            }
            let start = String::from_utf16_lossy(&path[..map.from_length]);
            (stroma_vfs::name::key(&start) == map.from).then(|| map.to.iter().chain(rest).copied().collect())
        })
    };
    find(path).or_else(|| find(&short::long_form(path)?))
}

/// What to open instead of what `attributes` name, when it is in a mapped folder: by its full path, or relative to a
/// handle of a folder above one.
///
/// # Safety
/// `attributes` is null or a valid `OBJECT_ATTRIBUTES` whose name is null or a valid `UNICODE_STRING`.
pub(crate) unsafe fn redirect(attributes: *const ObjectAttributes) -> Option<Box<Redirected>> {
    maps()?;
    // SAFETY: the caller's promise: null or valid.
    let caller = unsafe { attributes.as_ref()? };
    // SAFETY: as above: a valid OBJECT_ATTRIBUTES' name is null or a UNICODE_STRING.
    let name = unsafe { caller.object_name.as_ref()? };
    if name.buffer.is_null() {
        return None;
    }
    // SAFETY: a UNICODE_STRING's `length` bytes at its `buffer`, checked not null.
    let units = unsafe { std::slice::from_raw_parts(name.buffer, usize::from(name.length) / 2) };
    let full = if caller.root_directory.is_null() {
        units.strip_prefix(&NT_PREFIX[..])?.to_vec()
    } else {
        let mut full = names::real_path(caller.root_directory as usize)?;
        let relative: Vec<u16> = String::from_utf16_lossy(units).trim_matches('\\').encode_utf16().collect();
        if !relative.is_empty() {
            full.push(u16::from(b'\\'));
            full.extend(relative);
        }
        full
    };
    crate::redirected(caller, mapped(&full)?, None)
}

/// Whether `handle` is open on a file that a mapped one stands for and that was made for this start: it lies beside the
/// index (Skyrim's list of plugins). The next start makes it anew, so nothing is lost with it when the power goes.
/// Skyrim writes that list again and again on the way to its menu and has it put on the disk each time, which took a
/// hard disk seconds.
pub(crate) fn made_for_this_start(handle: usize) -> bool {
    static MADE: OnceLock<Vec<Vec<u16>>> = OnceLock::new();
    let made = MADE.get_or_init(|| {
        let index = std::env::var(stroma_vfs::launch::INDEX_VAR).unwrap_or_default();
        let files = maps().unwrap_or_default().iter().filter(|map| map.file);
        beside(&index, files.map(|map| String::from_utf16_lossy(&map.to)))
    });
    if made.is_empty() {
        return false;
    }
    let is_one = |path: Vec<u16>| made.contains(&stroma_vfs::name::key(&String::from_utf16_lossy(&path)));
    names::real_path(handle).is_some_and(is_one)
}

/// The keys of those of `files` that lie in the folder of `index`, as Windows names an open file: the folder's real path,
/// also when Stroma was told one with a link or a short name (`RUNNER~1`) in it.
fn beside(index: &str, files: impl Iterator<Item = String>) -> Vec<Vec<u16>> {
    let Some((folder, _)) = index.rsplit_once('\\') else { return Vec::new() };
    let own = stroma_vfs::name::key(folder);
    let real = std::fs::canonicalize(folder).map(|path| path.to_string_lossy().into_owned());
    let real = real.as_deref().map_or(folder, |path| path.strip_prefix(r"\\?\").unwrap_or(path));
    let name = |file: String| {
        let (folder, name) = file.rsplit_once('\\')?;
        (stroma_vfs::name::key(folder) == own).then(|| stroma_vfs::name::key(&format!(r"{real}\{name}")))
    };
    files.filter_map(name).collect()
}

/// A rename's structure (`bytes`) written again with the target in the folder that takes its place, when it is a full
/// path in a mapped folder.
pub(crate) fn rename_info(bytes: &[u8]) -> Option<Vec<u8>> {
    maps()?;
    let asked = Rename::read(bytes)?;
    if asked.is_relative() {
        return None; // (to a handle: that handle's folder is where it goes)
    }
    let mapped = mapped(asked.name.strip_prefix(&NT_PREFIX[..]).unwrap_or(&asked.name))?;
    asked.to(NT_PREFIX.iter().copied().chain(mapped))
}
