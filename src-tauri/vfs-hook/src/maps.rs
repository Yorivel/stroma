//! Folders outside the game's mapped onto others (#74, `stroma_vfs::launch::FOLDERS_VAR`): a profile's own saves and
//! settings. A path in such a folder, or under it, is opened in the folder that takes its place, whole: what is there
//! is all the program sees, and what it writes, deletes or renames happens there, for real (no merging, no copy on
//! write, no deleted list). The real folder isn't touched, so a cloud sync of it keeps the shared saves.
//!
//! - Opens by full path and relative to a handle of a folder above the mapped one go through [`redirect`]; one relative
//!   to a handle of the mapped folder itself (or below) needs nothing: the handle is the other folder's already.
//! - A rename to a full path in a mapped folder goes to the other folder ([`rename_info`]).
//! - A mapped file takes its siblings whose names go on from its name along (`a.json.tmp`): written first and renamed
//!   to it, they are on its drive.

use std::sync::OnceLock;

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

/// `FILE_RENAME_INFORMATION(Ex)`'s `bytes` (flags at 0, `RootDirectory` at 8, `FileNameLength` at 16, the name at 20)
/// written again with the target in the folder that takes its place, when it is a full path in a mapped folder.
pub(crate) fn rename_info(bytes: &[u8]) -> Option<Vec<u8>> {
    maps()?;
    if bytes.get(8..16)?.iter().any(|&b| b != 0) {
        return None; // (relative to a handle: that handle's folder is where it goes)
    }
    let length = u32::from_le_bytes(bytes.get(16..20)?.try_into().ok()?) as usize;
    let units: Vec<u16> =
        bytes.get(20..20 + length)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let mapped = mapped(units.strip_prefix(&NT_PREFIX[..]).unwrap_or(&units))?;
    let name: Vec<u16> = NT_PREFIX.iter().copied().chain(mapped).collect();
    let mut info = bytes.get(..20)?.to_vec();
    info[16..20].copy_from_slice(&u32::try_from(name.len() * 2).ok()?.to_le_bytes());
    info.extend(name.iter().flat_map(|u| u.to_le_bytes()));
    Some(info)
}
