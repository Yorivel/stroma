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
    /// This thread is reading the disk itself (a path is written long, a real folder listed): the hooks stand aside.
    static EXPANDING: Cell<bool> = const { Cell::new(false) };
}

/// Whether the hooks stand aside on this thread.
pub(crate) fn expanding() -> bool {
    EXPANDING.get()
}

/// What `read` finds on the disk itself, past the hooks.
pub(crate) fn past_the_hooks<T>(read: impl FnOnce() -> T) -> T {
    let before = EXPANDING.replace(true);
    let found = read();
    EXPANDING.set(before);
    found
}

/// `path` (a full Win32 path, `D:\...`) with its short parts written long, when it has any (`~`) and Windows knows
/// them: the longest leading part of it that is on the disk is asked, the rest kept as it is.
pub(crate) fn long_form(path: &[u16]) -> Option<Vec<u16>> {
    if !path.contains(&u16::from(b'~')) || EXPANDING.get() {
        return None;
    }
    past_the_hooks(|| longest(path))
}

/// [`long_form`]'s search: the whole path, then without its last part, and so on while a short part is left.
fn longest(path: &[u16]) -> Option<Vec<u16>> {
    let mut end = path.len();
    loop {
        let head = &path[..end];
        if let Some(long) = long_path(head) {
            let mut long = keep_spelling(head, &long);
            long.extend_from_slice(&path[end..]);
            return Some(long);
        }
        end = head.iter().rposition(|&u| u == u16::from(b'\\'))?;
        if !path[..end].contains(&u16::from(b'~')) {
            return None;
        }
    }
}

/// `long` (Windows' long form of `head`) with only the short parts taken from it: every other part keeps the caller's
/// spelling, as Windows writes those in the disk's case (`DATA` would come back `data`; the index ignores case, the
/// access log and the program don't). When the parts don't pair up, `long` as it is.
fn keep_spelling(head: &[u16], long: &[u16]) -> Vec<u16> {
    let slash = u16::from(b'\\');
    let (given, found): (Vec<&[u16]>, Vec<&[u16]>) =
        (head.split(|&u| u == slash).collect(), long.split(|&u| u == slash).collect());
    if given.len() != found.len() {
        return long.to_vec();
    }
    let parts: Vec<&[u16]> =
        given.iter().zip(&found).map(|(g, f)| if g.contains(&u16::from(b'~')) { *f } else { *g }).collect();
    parts.join(&slash)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn only_the_short_parts_are_written_long() {
        let head = wide(r"C:\Users\RUNNER~1\Temp\Game\DATA");
        let long = wide(r"C:\Users\runneradmin\Temp\Game\data");
        assert_eq!(String::from_utf16_lossy(&keep_spelling(&head, &long)), r"C:\Users\runneradmin\Temp\Game\DATA");
        let odd = wide(r"C:\x");
        assert_eq!(keep_spelling(&head, &odd), odd, "parts that don't pair up: Windows' answer");
    }
}
