//! The names of what a hook opened elsewhere: a handle to a mod's file (or a folder a mod has, or one in
//! `Game Output\`) has the game's path as its name, as it would in a plain install. `GetFinalPathNameByHandleW` asks the
//! file system, which knows only the real place; a program that compares the answers (Cyber Engine Tweaks checks that a
//! mod's `init.lua` is inside its folder with `std::filesystem::relative`) would find a folder from `Game Output\` and
//! a file from a mod in two unrelated places.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

use windows::Win32::Foundation::HANDLE;

use crate::{listing, original, STATE};

static NAMES: LazyLock<Mutex<HashMap<usize, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// How many handles are named, so `NtClose` (called all the time) skips the lock while there are none.
static NAMED: AtomicUsize = AtomicUsize::new(0);

/// kernelbase's `GetFinalPathNameByHandleW`.
pub(crate) static GET_FINAL_PATH_NAME_BY_HANDLE_W: OnceLock<usize> = OnceLock::new();
type GetFinalPathNameByHandleW = unsafe extern "system" fn(HANDLE, *mut u16, u32, u32) -> u32;

/// `GetFinalPathNameByHandleW`'s volume kinds: a drive letter (`\\?\C:\...`), and none (`\...`).
const VOLUME_NAME_DOS: u32 = 0;
const VOLUME_NAME_NONE: u32 = 4;
const VOLUME_NAME_MASK: u32 = 7;

/// Remembers that `handle`, opened elsewhere, is `path` in the game's folder.
pub(crate) fn name(handle: usize, path: String) {
    if let Ok(mut names) = NAMES.lock() {
        if names.insert(handle, path).is_none() {
            NAMED.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// `handle` is being closed.
pub(crate) fn forget(handle: usize) {
    if NAMED.load(Ordering::Relaxed) == 0 {
        return;
    }
    if let Ok(mut names) = NAMES.lock() {
        if names.remove(&handle).is_some() {
            NAMED.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

fn name_of(handle: usize) -> Option<String> {
    if NAMED.load(Ordering::Relaxed) == 0 {
        return None;
    }
    NAMES.lock().ok()?.get(&handle).cloned()
}

/// The detour: a named handle's path is the game's, written as asked (with a drive letter, or none; a volume's GUID
/// or device name is the real one's, as few ask for those).
pub(crate) unsafe extern "system" fn get_final_path_name_by_handle_w(
    file: HANDLE,
    buffer: *mut u16,
    length: u32,
    flags: u32,
) -> u32 {
    let real = || unsafe {
        original::<GetFinalPathNameByHandleW>(&GET_FINAL_PATH_NAME_BY_HANDLE_W)(file, buffer, length, flags)
    };
    let volume = flags & VOLUME_NAME_MASK;
    let (Some(state), Some(path)) = (STATE.get(), name_of(file.0 as usize)) else { return real() };
    let full = listing::in_game(state, &path);
    let name: Vec<u16> = match volume {
        VOLUME_NAME_DOS => r"\\?\".encode_utf16().chain(full).collect(),
        // (the drive letter and its colon left out)
        VOLUME_NAME_NONE if full.get(1) == Some(&u16::from(b':')) => full[2..].to_vec(),
        _ => return real(),
    };
    let Ok(size) = u32::try_from(name.len()) else { return real() };
    if buffer.is_null() || length <= size {
        return size + 1; // (too small: the size it takes, with its NUL)
    }
    // SAFETY: the caller's buffer holds `length` units, more than the name and its NUL.
    unsafe {
        std::ptr::copy_nonoverlapping(name.as_ptr(), buffer, name.len());
        buffer.add(name.len()).write(0);
    }
    size
}
