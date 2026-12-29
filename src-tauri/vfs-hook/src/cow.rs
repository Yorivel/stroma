//! Copy on the first real write (docs/VFS.md milestone 5): a file that exists (the game's or a mod's) opened for
//! writing is opened read-only, and remembered ([`track`]). Nothing is copied until the game really writes: its first
//! write, size change, time change or writable mapping copies the file to `Game Output\` and opens the copy as the
//! game asked; from then on every call on the game's handle goes to the copy ([`handle_for`]), until it is closed
//! ([`forget`]). A game that asks for write access it never uses (many do, on archives of gigabytes) costs nothing.
//!
//! There is one copy of a file: its other handles opened for writing go over to it at their next call, also those of the
//! session's other programs, and threads that write meanwhile wait until it is whole.
//!
//! Carried over to the copy: the file position, and the completion port the handle was bound to. Not carried over:
//! byte-range locks taken before the first write, and handles that only read or were duplicated before it (they still read
//! the original). Until the first write, a file opened for writing isn't kept from others as its share mode asks.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use windows::Win32::Foundation::{HANDLE, NTSTATUS};

use crate::{NtCreateFile, ObjectAttributes, UnicodeString, NT_PREFIX};

/// A handle the game opened for writing on a file that exists, and its copy once made.
#[derive(Clone)]
pub(crate) struct Cow {
    /// The path in the game's folder.
    pub path: String,
    /// The real file it reads until the first write (a mod's or the game's).
    pub real: Vec<u16>,
    /// Where the copy goes (in `Game Output\`).
    pub copy_path: Vec<u16>,
    /// The game's own access, share mode and options, for opening the copy.
    pub access: u32,
    pub share: u32,
    pub options: u32,
    /// The copy's handle, once made.
    copy: Option<usize>,
    /// The completion port and key the handle was bound to (`FileCompletionInformation`).
    completion: Option<[usize; 2]>,
    /// The session's changes known when a read last found no copy: it isn't looked for again before there are new ones.
    asked_at: Option<crate::output::News>,
}

impl Cow {
    pub(crate) fn new(
        path: String,
        real: Vec<u16>,
        copy_path: Vec<u16>,
        access: u32,
        share: u32,
        options: u32,
    ) -> Self {
        Self { path, real, copy_path, access, share, options, copy: None, completion: None, asked_at: None }
    }
}

static COWS: LazyLock<Mutex<HashMap<usize, Cow>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Held while a file is copied or its copy opened.
static COPYING: Mutex<()> = Mutex::new(());
/// How many handles are tracked: every file call checks it first and skips the lock while there are none.
static TRACKED: AtomicUsize = AtomicUsize::new(0);

/// Access rights that change a file (`FILE_WRITE_DATA`, `FILE_APPEND_DATA`, `FILE_WRITE_EA`, `FILE_WRITE_ATTRIBUTES`,
/// `DELETE`, `GENERIC_WRITE`, `GENERIC_ALL`, `MAXIMUM_ALLOWED`).
const WRITES: u32 = 0x2 | 0x4 | 0x10 | 0x100 | 0x1_0000 | 0x4000_0000 | 0x1000_0000 | 0x0200_0000;
const GENERIC_READ: u32 = 0x8000_0000;
const FILE_READ_ATTRIBUTES: u32 = 0x80;
const FILE_SHARE_READ: u32 = 1;
/// `NtCreateFile`'s option that deletes the file when its last handle closes.
pub(crate) const FILE_DELETE_ON_CLOSE: u32 = 0x1000;
const STATUS_ACCESS_DENIED: NTSTATUS = NTSTATUS(0xC000_0022_u32.cast_signed());
/// `FILE_INFORMATION_CLASS` values the hooks look at.
const FILE_POSITION_INFORMATION: u32 = 14;
pub(crate) const FILE_COMPLETION_INFORMATION: u32 = 30;

/// Whether an open asking for `access` may change the file.
pub(crate) fn writes(access: u32) -> bool {
    access & WRITES != 0
}

/// `access` without what changes the file (reading kept; a generic or maximal ask reads).
pub(crate) fn read_only(access: u32) -> u32 {
    let wide = access & (0x1000_0000 | 0x0200_0000) != 0;
    (access & !WRITES) | FILE_READ_ATTRIBUTES | if wide { GENERIC_READ } else { 0 }
}

/// The share mode the read-only handle gets: the game's, plus reading, so the file can be copied while it is open.
pub(crate) fn share(share: u32) -> u32 {
    share | FILE_SHARE_READ
}

/// Remembers the read-only `handle` the game opened for writing.
pub(crate) fn track(handle: usize, cow: Cow) {
    if let Ok(mut cows) = COWS.lock() {
        if cows.insert(handle, cow).is_none() {
            TRACKED.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// `handle` is being closed: the copy's handle to close with it, if one was made.
pub(crate) fn forget(handle: usize) -> Option<usize> {
    if TRACKED.load(Ordering::Relaxed) == 0 {
        return None;
    }
    let cow = COWS.lock().ok()?.remove(&handle)?;
    TRACKED.fetch_sub(1, Ordering::Relaxed);
    cow.copy
}

/// Notes the completion port a tracked handle is bound to (`NtSetInformationFile`'s `FileCompletionInformation`), so
/// the copy is bound to it too.
///
/// # Safety
/// `info` points at `length` readable bytes.
pub(crate) unsafe fn note_completion(handle: usize, info: *const c_void, length: u32) {
    if TRACKED.load(Ordering::Relaxed) == 0 || (length as usize) < 16 {
        return;
    }
    if let Ok(mut cows) = COWS.lock() {
        if let Some(cow) = cows.get_mut(&handle) {
            let words = info.cast::<usize>();
            // SAFETY: `info` holds `length` readable bytes (the caller's promise), at least the two words read here.
            cow.completion = Some(unsafe { [words.read_unaligned(), words.add(1).read_unaligned()] });
        }
    }
}

/// The handle a call on `handle` goes to: the copy once there is one, whichever handle or program had it made; when the
/// call `write`s, it is made first. Err: it couldn't be (the call is refused as a read-only handle would be).
pub(crate) fn handle_for(handle: HANDLE, write: bool) -> Result<HANDLE, NTSTATUS> {
    if TRACKED.load(Ordering::Relaxed) == 0 || crate::short::expanding() {
        return Ok(handle);
    }
    let key = handle.0 as usize;
    // (every read comes by here: only what is needed is looked at, nothing copied)
    let known = COWS.lock().ok().and_then(|cows| cows.get(&key).map(|cow| (cow.copy, cow.asked_at)));
    let Some((copy, asked_at)) = known else { return Ok(handle) };
    let at = |copy: usize| HANDLE(copy as *mut c_void);
    if let Some(copy) = copy {
        return Ok(at(copy));
    }
    if !write {
        let news = crate::output::news();
        if asked_at == Some(news) {
            return Ok(handle);
        }
        let Some(cow) = tracked(key) else { return Ok(handle) };
        if !is_made(&cow.path) {
            change(key, |cow| cow.asked_at = Some(news));
            return Ok(handle);
        }
    }
    // (one at a time: who writes the same file meanwhile finds the copy made. The hooks stand aside for what is done here,
    // so nothing below waits for this again)
    let _one = COPYING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(cow) = tracked(key) else { return Ok(handle) };
    if let Some(copy) = cow.copy {
        return Ok(at(copy));
    }
    if !is_made(&cow.path) {
        crate::short::past_the_hooks(|| make_copy(&cow)).map_err(|e| crate::whole::refused(&e))?;
        crate::output::add(&cow.path, false);
    }
    let copy = match open_copy(handle, &cow) {
        Ok(copy) => copy,
        // (another has the copy for itself: this one reads on where it was)
        Err(_) if !write => return Ok(handle),
        Err(refused) => return Err(refused),
    };
    if !change(key, |cow| cow.copy = Some(copy)) {
        close(copy); // (the game closed its handle meanwhile)
        return Ok(handle);
    }
    Ok(at(copy))
}

/// What is remembered of `handle`.
fn tracked(handle: usize) -> Option<Cow> {
    COWS.lock().ok()?.get(&handle).cloned()
}

/// Changes what is remembered of `handle`; whether it still is.
fn change(handle: usize, change: impl FnOnce(&mut Cow)) -> bool {
    COWS.lock().ok().and_then(|mut cows| cows.get_mut(&handle).map(change)).is_some()
}

/// Whether the session has a file at `path` in `Game Output\`.
fn is_made(path: &str) -> bool {
    crate::output::find(path).is_some_and(|made| !made.dir)
}

/// Copies the real file to `Game Output\`; one that another program put there meanwhile stays.
fn make_copy(cow: &Cow) -> std::io::Result<()> {
    let (real, copy) = (String::from_utf16_lossy(&cow.real), String::from_utf16_lossy(&cow.copy_path));
    let copy = std::path::Path::new(&copy);
    if let Some(folder) = copy.parent() {
        std::fs::create_dir_all(folder)?;
    }
    match crate::whole::copy(std::path::Path::new(&real), copy, false) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        done => done,
    }
}

/// Closes a handle of ours.
pub(crate) fn close(copy: usize) {
    // SAFETY: the trampoline of the hook on NtClose, set before any handle was tracked, of that signature; a handle this
    // module opened, given up by who calls this.
    let _ = unsafe { crate::original::<crate::NtClose>(&crate::NT_CLOSE)(HANDLE(copy as *mut c_void)) };
}

/// Opens the copy as the game asked, at the handle's position and bound to its completion port. The copy's handle.
fn open_copy(handle: HANDLE, cow: &Cow) -> Result<usize, NTSTATUS> {
    let mut units: Vec<u16> = NT_PREFIX.iter().copied().chain(cow.copy_path.iter().copied()).collect();
    let length = u16::try_from(units.len() * 2).map_err(|_| STATUS_ACCESS_DENIED)?;
    let mut name = UnicodeString { length, maximum_length: length, buffer: units.as_mut_ptr() };
    let attributes = ObjectAttributes {
        length: u32::try_from(std::mem::size_of::<ObjectAttributes>()).map_err(|_| STATUS_ACCESS_DENIED)?,
        root_directory: std::ptr::null_mut(),
        object_name: &raw mut name,
        attributes: 0x40, // (OBJ_CASE_INSENSITIVE)
        security_descriptor: std::ptr::null_mut(),
        security_quality_of_service: std::ptr::null_mut(),
    };
    let mut opened: usize = 0;
    let mut status = [0usize; 2];
    // SAFETY: the trampolines were set before any hook ran; every pointer is to a local that outlives its call.
    unsafe {
        let create: NtCreateFile = crate::original(&crate::NT_CREATE_FILE);
        let result = create(
            (&raw mut opened).cast(),
            cow.access,
            &raw const attributes,
            status.as_mut_ptr().cast(),
            std::ptr::null_mut(),
            0,
            cow.share,
            1, // (FILE_OPEN)
            cow.options & !FILE_DELETE_ON_CLOSE,
            std::ptr::null_mut(),
            0,
        );
        if !result.is_ok() {
            return Err(result);
        }
        let query: crate::NtQueryInformationFile = crate::original(&crate::NT_QUERY_INFORMATION_FILE);
        let set: crate::NtSetInformationFile = crate::original(&crate::NT_SET_INFORMATION_FILE);
        let copy = HANDLE(opened as *mut c_void);
        let mut position: i64 = 0;
        if query(handle, status.as_mut_ptr().cast(), (&raw mut position).cast(), 8, FILE_POSITION_INFORMATION).is_ok() {
            let _ = set(copy, status.as_mut_ptr().cast(), (&raw mut position).cast(), 8, FILE_POSITION_INFORMATION);
        }
        if let Some(mut port) = cow.completion {
            let _ = set(copy, status.as_mut_ptr().cast(), port.as_mut_ptr().cast(), 16, FILE_COMPLETION_INFORMATION);
        }
    }
    Ok(opened)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_open_becomes_a_read_open_that_lets_the_copy_be_made() {
        // (GENERIC_READ | GENERIC_WRITE, as fopen's "r+" asks)
        assert!(writes(0xC000_0000));
        assert_eq!(read_only(0xC000_0000), GENERIC_READ | FILE_READ_ATTRIBUTES);
        // (FILE_APPEND_DATA | SYNCHRONIZE, as an append-only log asks)
        assert_eq!(read_only(0x4 | 0x10_0000), 0x10_0000 | FILE_READ_ATTRIBUTES);
        assert_eq!(read_only(0x0200_0000), GENERIC_READ | FILE_READ_ATTRIBUTES, "(MAXIMUM_ALLOWED)");
        assert!(!writes(GENERIC_READ | FILE_READ_ATTRIBUTES | 0x10_0000));
        assert_eq!(share(0), FILE_SHARE_READ);
    }
}
