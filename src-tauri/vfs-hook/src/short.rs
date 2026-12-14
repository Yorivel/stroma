//! 8.3 short names (`PROGRA~2`, USVFS #105): a path into the game's folder written with a short part is written
//! long, as the disk has it, before the index is asked.
//!
//! Listings the VFS answers carry no short names (as NTFS with 8.3 names turned off), so a program only meets short
//! names of what is on the disk: the game's folder's own path and its real folders. Those Windows writes long
//! (`GetLongPathNameW`); while it does, every hook on this thread lets the calls through to the disk, which is where
//! the short names are (and what keeps the hooks from asking again).

use std::cell::Cell;

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::GetLongPathNameW;

thread_local! {
    /// This thread is writing a path long: the hooks stand aside.
    static EXPANDING: Cell<bool> = const { Cell::new(false) };
}

/// Whether the hooks stand aside on this thread (a path is being written long).
pub(crate) fn expanding() -> bool {
    EXPANDING.get()
}

/// `path` (a full Win32 path, `D:\...`) with its short parts written long, when it has any (`~`) and Windows knows
/// them: the longest leading part of it that is on the disk is asked, the rest kept as it is.
pub(crate) fn long_form(path: &[u16]) -> Option<Vec<u16>> {
    if !path.contains(&u16::from(b'~')) || EXPANDING.get() {
        return None;
    }
    EXPANDING.set(true);
    let long = longest(path);
    EXPANDING.set(false);
    long
}

/// [`long_form`]'s search: the whole path, then without its last part, and so on while a short part is left.
fn longest(path: &[u16]) -> Option<Vec<u16>> {
    let mut end = path.len();
    loop {
        let head = &path[..end];
        if let Some(mut long) = long_path(head) {
            long.extend_from_slice(&path[end..]);
            return Some(long);
        }
        end = head.iter().rposition(|&u| u == u16::from(b'\\'))?;
        if !path[..end].contains(&u16::from(b'~')) {
            return None;
        }
    }
}

/// Windows' long form of `path`, when all of it is on the disk.
fn long_path(path: &[u16]) -> Option<Vec<u16>> {
    let wide: Vec<u16> = path.iter().copied().chain([0]).collect();
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: `wide` is NUL-terminated and outlives the call; `buffer` is writable for its whole length, which is
    // passed with it.
    let length = unsafe { GetLongPathNameW(PCWSTR(wide.as_ptr()), Some(&mut buffer)) } as usize;
    (length > 0 && length < buffer.len()).then(|| {
        buffer.truncate(length);
        buffer
    })
}
