//! Folder listings from the index (docs/VFS.md milestone 3): a folder a mod adds to is listed from its merged listing,
//! the game's own entries included, whole and in NTFS's order, as many entries per call as fit (batched, never one
//! per call).
//!
//! Every folder in the game's folder a hook sees opened is remembered by its handle ([`track`]; opens relative to it
//! use its path, [`path_of`]); `NtQueryDirectoryFile(Ex)` on that handle is answered here ([`query`]) when a mod adds
//! to the folder or the session made or deleted something in it, and the handle forgotten at `NtClose` ([`forget`]). Each entry's sizes, times and
//! attributes are the real file's (the winning mod's, or the game's), read once, at the listing's first query.
//! Information classes answered: the six Win32 asks for (`FindFirstFileEx`, `GetFileInformationByHandleEx`); any
//! other goes to the real folder.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

use stroma_vfs::name;
use windows::Win32::Foundation::{HANDLE, NTSTATUS};
use windows::Win32::System::Threading::SetEvent;

use crate::{ObjectAttributes, State, UnicodeString, NT_PREFIX};

/// An open folder a mod adds to, and how far its listing has been read.
struct Listing {
    /// Its path in the game's folder (`""`: the game's folder).
    path: String,
    /// Whether the listing is answered from the index (decided at the first query; None before it).
    merged: Option<bool>,
    /// The pattern the first query gave, upcased (None: every entry).
    pattern: Option<Vec<u16>>,
    /// The entries, read at the first query.
    entries: Option<Vec<Entry>>,
    /// The next entry to return.
    next: usize,
}

struct Entry {
    name: Vec<u16>,
    info: NetworkOpenInfo,
}

/// `FILE_NETWORK_OPEN_INFORMATION`: what `NtQueryFullAttributesFile` returns, and every field a listing entry needs.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct NetworkOpenInfo {
    creation: i64,
    access: i64,
    write: i64,
    change: i64,
    allocation: i64,
    end: i64,
    attributes: u32,
    _reserved: u32,
}

static LISTINGS: LazyLock<Mutex<HashMap<usize, Listing>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// How many handles are tracked, so `NtClose` (called all the time) skips the lock while there are none.
static TRACKED: AtomicUsize = AtomicUsize::new(0);
/// ntdll's `RtlIsNameInExpression`: the file system's own wildcard match (`*`, `?` and DOS's `<`, `>`, `"`).
pub(crate) static IS_NAME_IN_EXPRESSION: OnceLock<usize> = OnceLock::new();

type IsNameInExpression = unsafe extern "system" fn(*const UnicodeString, *const UnicodeString, u8, *const u16) -> u8;

const STATUS_SUCCESS: NTSTATUS = NTSTATUS(0);
const STATUS_BUFFER_OVERFLOW: NTSTATUS = NTSTATUS(0x8000_0005_u32.cast_signed());
const STATUS_NO_MORE_FILES: NTSTATUS = NTSTATUS(0x8000_0006_u32.cast_signed());
const STATUS_INFO_LENGTH_MISMATCH: NTSTATUS = NTSTATUS(0xC000_0004_u32.cast_signed());
const STATUS_NO_SUCH_FILE: NTSTATUS = NTSTATUS(0xC000_000F_u32.cast_signed());
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const OBJ_CASE_INSENSITIVE: u32 = 0x40;

/// Remembers that `handle` is folder `path` (in the game's folder), a folder a mod adds to.
pub(crate) fn track(handle: usize, path: String) {
    if let Ok(mut listings) = LISTINGS.lock() {
        let listing = Listing { path, merged: None, pattern: None, entries: None, next: 0 };
        if listings.insert(handle, listing).is_none() {
            TRACKED.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// The path in the game's folder of folder `handle`, if a hook saw it opened.
pub(crate) fn path_of(handle: usize) -> Option<String> {
    if TRACKED.load(Ordering::Relaxed) == 0 {
        return None;
    }
    LISTINGS.lock().ok()?.get(&handle).map(|l| l.path.clone())
}

/// `handle` is being closed.
pub(crate) fn forget(handle: usize) {
    if TRACKED.load(Ordering::Relaxed) == 0 {
        return;
    }
    if let Ok(mut listings) = LISTINGS.lock() {
        if listings.remove(&handle).is_some() {
            TRACKED.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// What a query asked, `NtQueryDirectoryFile`'s and `NtQueryDirectoryFileEx`'s arguments in one shape.
pub(crate) struct Query {
    pub handle: usize,
    pub event: HANDLE,
    pub status: *mut c_void,
    pub buffer: *mut u8,
    pub length: u32,
    pub class: u32,
    pub single: bool,
    pub pattern: *const UnicodeString,
    pub restart: bool,
}

/// Answers `query` when its handle is a tracked folder and its class one of ours; None: the real call answers it.
///
/// # Safety
/// The pointers are the caller's to ntdll: `status` an `IO_STATUS_BLOCK`, `buffer` `length` writable bytes,
/// `pattern` null or a `UNICODE_STRING`.
pub(crate) unsafe fn query(state: &State, query: &Query) -> Option<NTSTATUS> {
    let layout = Layout::of(query.class)?;
    if TRACKED.load(Ordering::Relaxed) == 0 {
        return None;
    }
    // (taken out while it is worked on: reading the entries calls ntdll, which must never wait on this lock)
    let mut listing = LISTINGS.lock().ok()?.remove(&query.handle)?;
    if listing.merged.is_none() || query.restart {
        listing.merged = Some(crate::merged(state, &listing.path));
    }
    if listing.merged == Some(false) {
        if let Ok(mut listings) = LISTINGS.lock() {
            listings.insert(query.handle, listing);
        }
        return None;
    }
    let first = listing.entries.is_none();
    if query.restart {
        listing.next = 0;
    }
    if first || query.restart {
        // SAFETY: `pattern` is null or the caller's `UNICODE_STRING`, alive for the call; its `buffer` holds `length`
        // bytes, as a UNICODE_STRING's does.
        if let Some(pattern) = unsafe { query.pattern.as_ref() }.filter(|p| p.length > 0 && !p.buffer.is_null()) {
            // SAFETY: as above: `length` bytes at `buffer`, checked not null.
            let units = unsafe { std::slice::from_raw_parts(pattern.buffer, usize::from(pattern.length) / 2) };
            listing.pattern = Some(name::key(&String::from_utf16_lossy(units)));
        }
    }
    if listing.entries.is_none() {
        listing.entries = read_entries(state, &listing.path);
    }
    let Some(entries) = listing.entries.as_ref() else {
        // (the real folder couldn't be read: said so, as a listing without its files would be taken for the truth)
        if let Ok(mut listings) = LISTINGS.lock() {
            listings.insert(query.handle, listing);
        }
        return Some(crate::STATUS_ACCESS_DENIED);
    };
    // SAFETY: the caller's `buffer` is `length` writable bytes, its own for the call (nothing else reads it meanwhile).
    let buffer = unsafe { std::slice::from_raw_parts_mut(query.buffer, query.length as usize) };
    let (status, written) = fill(&layout, buffer, entries, &mut listing.next, listing.pattern.as_deref(), query.single);
    let status = match status {
        STATUS_NO_MORE_FILES if first || (query.restart && written == 0) => STATUS_NO_SUCH_FILE,
        other => other,
    };
    if let Ok(mut listings) = LISTINGS.lock() {
        listings.insert(query.handle, listing);
    }
    // SAFETY: `status` is the caller's IO_STATUS_BLOCK (a status, then the count), written as ntdll would; `event` is
    // the caller's, or none.
    unsafe {
        query.status.cast::<i32>().write_unaligned(status.0);
        query.status.cast::<usize>().add(1).write_unaligned(written);
        if !query.event.is_invalid() && !query.event.0.is_null() {
            let _ = SetEvent(query.event);
        }
    }
    Some(status)
}

/// Writes the entries from `next` on that match `pattern` into `buffer`, as many as fit (one when `single`), and moves
/// `next` past them. The status and the bytes written.
fn fill(
    layout: &Layout,
    buffer: &mut [u8],
    entries: &[Entry],
    next: &mut usize,
    pattern: Option<&[u16]>,
    single: bool,
) -> (NTSTATUS, usize) {
    if buffer.len() < layout.name {
        return (STATUS_INFO_LENGTH_MISMATCH, 0);
    }
    let (mut written, mut last): (usize, Option<usize>) = (0, None);
    while let Some(entry) = entries.get(*next) {
        if !pattern.is_none_or(|p| matches(p, &entry.name)) {
            *next += 1;
            continue;
        }
        let size = layout.name + entry.name.len() * 2;
        let at = written.next_multiple_of(8);
        if at + size > buffer.len() {
            if last.is_none() {
                return (STATUS_BUFFER_OVERFLOW, 0);
            }
            break;
        }
        if let Some(previous) = last {
            put_u32(buffer, previous, u32::try_from(at - previous).unwrap_or(0));
        }
        layout.write(&mut buffer[at..at + size], entry);
        (written, last) = (at + size, Some(at));
        *next += 1;
        if single {
            break;
        }
    }
    if last.is_none() {
        return (STATUS_NO_MORE_FILES, 0);
    }
    (STATUS_SUCCESS, written)
}

/// Whether `name` matches the upcased `pattern`, as the file system matches it.
fn matches(pattern: &[u16], name: &[u16]) -> bool {
    let Some(&function) = IS_NAME_IN_EXPRESSION.get() else { return true };
    // SAFETY: set from ntdll's export of that name, whose signature this is.
    let function: IsNameInExpression = unsafe { std::mem::transmute(function) };
    let string = |units: &[u16]| UnicodeString {
        length: u16::try_from(units.len() * 2).unwrap_or(u16::MAX),
        maximum_length: u16::try_from(units.len() * 2).unwrap_or(u16::MAX),
        buffer: units.as_ptr().cast_mut(),
    };
    let (pattern, name) = (string(pattern), string(name));
    // SAFETY: both strings point at slices that outlive the call; ntdll only reads them.
    unsafe { function(&raw const pattern, &raw const name, 1, std::ptr::null()) != 0 }
}

/// `.`, `..` and the folder's merged listing with what this session made in it, each with its real file's
/// information. None: the real folder can't be read.
fn read_entries(state: &State, path: &str) -> Option<Vec<Entry>> {
    let stored = &state.index;
    let made = |path: &str| crate::output::find(path).and_then(|_| crate::in_output(state, path));
    let real_folder = |path: &str| -> Vec<u16> {
        made(path).or_else(|| stored.folder_source(path)).unwrap_or_else(|| in_game(state, path))
    };
    let parent = if path.is_empty() {
        let game = String::from_utf16_lossy(&state.game_path);
        std::path::Path::new(&game)
            .parent()
            .map_or(game.clone(), |p| p.to_string_lossy().into_owned())
            .encode_utf16()
            .collect()
    } else {
        real_folder(name::split(path).0)
    };
    let mut entries = vec![
        Entry { name: vec![u16::from(b'.')], info: info(&real_folder(path), true) },
        Entry { name: vec![u16::from(b'.'); 2], info: info(&parent, true) },
    ];
    // (a folder no mod adds to is not in the index: its own entries are read from the disk)
    let mut children: Vec<(String, bool)> = match stored.list(path) {
        Some(children) => children.into_iter().map(|c| (c.name, c.dir)).collect(),
        None => on_disk(&in_game(state, path))?,
    };
    for (name, dir) in crate::output::children(path) {
        if !children.iter().any(|(n, _)| name::compare(n, &name).is_eq()) {
            children.push((name, dir));
        }
    }
    children.retain(|(child, _)| crate::output::gone(&name::join(path, child)).is_none());
    children.sort_by(|a, b| name::compare(&a.0, &b.0));
    for (child, dir) in children {
        let at = name::join(path, &child);
        let real = if dir {
            real_folder(&at)
        } else {
            made(&at).or_else(|| stored.file(&at).map(|hit| hit.source)).unwrap_or_else(|| in_game(state, &at))
        };
        entries.push(Entry { name: child.encode_utf16().collect(), info: info(&real, dir) });
    }
    Some(entries)
}

/// `path` (in the game's folder) as a real path.
pub(crate) fn in_game(state: &State, path: &str) -> Vec<u16> {
    let mut real = state.game_path.clone();
    if !path.is_empty() {
        real.push(u16::from(b'\\'));
        real.extend(path.encode_utf16());
    }
    real
}

/// The names (with whether each is a folder) in the real folder `real`, past the hooks: empty when it isn't there,
/// None when it can't be read.
fn on_disk(real: &[u16]) -> Option<Vec<(String, bool)>> {
    let real = String::from_utf16_lossy(real);
    crate::short::past_the_hooks(|| match std::fs::read_dir(real) {
        Ok(entries) => entries
            .map(|e| e.and_then(|e| Ok((e.file_name().to_string_lossy().into_owned(), e.file_type()?.is_dir()))).ok())
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    })
}

/// The real file's information (a plain folder or file when it can't be read).
fn info(real: &[u16], dir: bool) -> NetworkOpenInfo {
    real_info(real).unwrap_or(NetworkOpenInfo {
        attributes: if dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL },
        ..NetworkOpenInfo::default()
    })
}

impl NetworkOpenInfo {
    pub(crate) fn is_dir(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_DIRECTORY != 0
    }
}

/// The real file's information, read past the hooks; None when it isn't there.
pub(crate) fn real_info(real: &[u16]) -> Option<NetworkOpenInfo> {
    let &original = crate::NT_QUERY_FULL_ATTRIBUTES_FILE.get()?;
    // SAFETY: the trampoline to ntdll's NtQueryFullAttributesFile, set before any hook ran.
    let original: crate::NtQueryAttributes = unsafe { std::mem::transmute(original) };
    let mut units: Vec<u16> = NT_PREFIX.iter().copied().chain(real.iter().copied()).collect();
    let length = u16::try_from(units.len() * 2).ok()?;
    let mut name = UnicodeString { length, maximum_length: length, buffer: units.as_mut_ptr() };
    let attributes = ObjectAttributes {
        length: u32::try_from(std::mem::size_of::<ObjectAttributes>()).unwrap_or(0),
        root_directory: std::ptr::null_mut(),
        object_name: &raw mut name,
        attributes: OBJ_CASE_INSENSITIVE,
        security_descriptor: std::ptr::null_mut(),
        security_quality_of_service: std::ptr::null_mut(),
    };
    let mut info = NetworkOpenInfo::default();
    // SAFETY: the attributes, name and info are locals that outlive the call.
    let status = unsafe { original(&raw const attributes, (&raw mut info).cast()) };
    status.is_ok().then_some(info)
}

/// Where an information class puts its fields (byte offsets; None: the class hasn't the field).
struct Layout {
    /// The file name's offset: the fixed part's size.
    name: usize,
    /// The name length's offset.
    name_length: usize,
    /// Whether it has the times, sizes and attributes (at 8..60).
    details: bool,
}

impl Layout {
    /// The classes Win32 lists folders with (`FILE_INFORMATION_CLASS`); any other is left to the real call.
    fn of(class: u32) -> Option<Self> {
        let (name, details) = match class {
            1 => (64, true),   // FileDirectoryInformation
            2 => (68, true),   // FileFullDirectoryInformation (FindFirstFileEx, basic)
            3 => (94, true),   // FileBothDirectoryInformation (FindFirstFile)
            12 => (12, false), // FileNamesInformation
            37 => (104, true), // FileIdBothDirectoryInformation (GetFileInformationByHandleEx)
            38 => (80, true),  // FileIdFullDirectoryInformation
            _ => return None,
        };
        Some(Self { name, name_length: if details { 60 } else { 8 }, details })
    }

    /// Writes `entry` into `out` (exactly its size; the next-entry offset 0, set by the caller when one follows).
    /// The EA size, short name and file id stay 0.
    fn write(&self, out: &mut [u8], entry: &Entry) {
        out[..self.name].fill(0);
        put_u32(out, self.name_length, u32::try_from(entry.name.len() * 2).unwrap_or(0));
        if self.details {
            let i = &entry.info;
            for (k, value) in [i.creation, i.access, i.write, i.change, i.end, i.allocation].into_iter().enumerate() {
                out[8 + k * 8..16 + k * 8].copy_from_slice(&value.to_le_bytes());
            }
            put_u32(out, 56, i.attributes);
        }
        for (k, unit) in entry.name.iter().enumerate() {
            out[self.name + k * 2..self.name + k * 2 + 2].copy_from_slice(&unit.to_le_bytes());
        }
    }
}

fn put_u32(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str) -> Entry {
        Entry { name: name.encode_utf16().collect(), info: NetworkOpenInfo { end: 7, ..NetworkOpenInfo::default() } }
    }

    #[test]
    fn entries_are_batched_aligned_and_chained() {
        let layout = Layout::of(3).expect("(FileBothDirectoryInformation)");
        let entries = [entry("."), entry(".."), entry("a.txt")];
        let mut buffer = vec![0u8; 1024];
        let mut next = 0;
        let (status, written) = fill(&layout, &mut buffer, &entries, &mut next, None, false);
        assert_eq!((status, next), (STATUS_SUCCESS, 3));
        let first: usize = 94 + 2;
        let second = first.next_multiple_of(8);
        assert_eq!(u32::from_le_bytes(buffer[0..4].try_into().unwrap()) as usize, second);
        let third = second + (94 + 4_usize).next_multiple_of(8);
        assert_eq!(u32::from_le_bytes(buffer[second..second + 4].try_into().unwrap()) as usize, third - second);
        assert_eq!(u32::from_le_bytes(buffer[third..third + 4].try_into().unwrap()), 0, "(the last)");
        assert_eq!(written, third + 94 + 10);
        assert_eq!(&buffer[third + 40..third + 48], &7i64.to_le_bytes(), "(the end of file)");
        assert_eq!(fill(&layout, &mut buffer, &entries, &mut next, None, false), (STATUS_NO_MORE_FILES, 0));
    }

    #[test]
    fn a_small_buffer_takes_what_fits_and_the_rest_follows() {
        let layout = Layout::of(12).expect("(FileNamesInformation)");
        let entries = [entry("one"), entry("two")];
        let mut buffer = vec![0u8; 30];
        let mut next = 0;
        assert_eq!(fill(&layout, &mut buffer, &entries, &mut next, None, false), (STATUS_SUCCESS, 18));
        assert_eq!(fill(&layout, &mut buffer, &entries, &mut next, None, false), (STATUS_SUCCESS, 18));
        assert_eq!(next, 2);
        let mut tiny = vec![0u8; 14];
        let mut again = 0;
        assert_eq!(fill(&layout, &mut tiny, &entries, &mut again, None, false), (STATUS_BUFFER_OVERFLOW, 0));
        assert_eq!(again, 0, "(not skipped)");
        assert_eq!(fill(&layout, &mut tiny[..4], &entries, &mut again, None, false), (STATUS_INFO_LENGTH_MISMATCH, 0));
    }

    #[test]
    fn one_entry_when_asked_for_one() {
        let layout = Layout::of(1).expect("(FileDirectoryInformation)");
        let entries = [entry("one"), entry("two")];
        let mut buffer = vec![0u8; 1024];
        let mut next = 0;
        assert_eq!(fill(&layout, &mut buffer, &entries, &mut next, None, true), (STATUS_SUCCESS, 64 + 6));
        assert_eq!(next, 1);
    }
}
