//! The names of what a hook opened elsewhere: a handle to a mod's file (or a folder a mod has, or one in
//! `Game Output\`) has the game's path as its name, as it would in a plain install. `GetFinalPathNameByHandleW` asks the
//! file system, which knows only the real place; a program that compares the answers (Cyber Engine Tweaks checks that a
//! mod's `init.lua` is inside its folder with `std::filesystem::relative`) would find a folder from `Game Output\` and
//! a file from a mod in two unrelated places.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

use windows::Win32::Foundation::{SetLastError, ERROR_INSUFFICIENT_BUFFER, HANDLE, HMODULE, WIN32_ERROR};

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
/// How a full path with a drive letter starts in `GetFinalPathNameByHandleW`'s answers.
const DOS_PREFIX: &str = r"\\?\";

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

/// The real full path (`C:\...`) of `handle`, as the file system names it (through the detour below: a named handle
/// answers the game's path). For a folder no hook saw opened: the process's current folder, opened with the process
/// before the hooks were in, which every relative name (`echo hi> x.txt` in a command prompt) is opened against.
pub(crate) fn real_path(handle: usize) -> Option<Vec<u16>> {
    let mut buffer = [0u16; 1024];
    // SAFETY: a handle the caller was given to open against; the buffer is ours, its length passed.
    let size = unsafe {
        windows::Win32::Storage::FileSystem::GetFinalPathNameByHandleW(
            HANDLE(handle as *mut _),
            &mut buffer,
            windows::Win32::Storage::FileSystem::GETFINALPATHNAMEBYHANDLE_FLAGS(VOLUME_NAME_DOS),
        )
    } as usize;
    let name = buffer.get(..size).filter(|_| size > 0 && size < buffer.len())?;
    let dos: Vec<u16> = DOS_PREFIX.encode_utf16().collect();
    name.strip_prefix(&dos[..]).map(<[u16]>::to_vec)
}

/// The program's own place in the game's folder, when it was started from a mod's ([`stroma_vfs::launch::SELF_VAR`]).
static OWN_PATH: OnceLock<Vec<u16>> = OnceLock::new();
/// kernelbase's `GetModuleFileNameW`.
pub(crate) static GET_MODULE_FILE_NAME_W: OnceLock<usize> = OnceLock::new();
type GetModuleFileNameW = unsafe extern "system" fn(HMODULE, *mut u16, u32) -> u32;

/// The program answers `path` (full, in the game's folder) as its own.
pub(crate) fn set_own_path(path: &str) {
    let _ = OWN_PATH.set(path.encode_utf16().collect());
}

/// The detour: the program's own module (`None`, or its handle) is named by its place in the game's folder, as
/// `GetModuleFileNameW` names it: cut to the buffer (its NUL included) and `ERROR_INSUFFICIENT_BUFFER` when it doesn't
/// fit. A tool looks for its files beside its own exe.
pub(crate) unsafe extern "system" fn get_module_file_name_w(module: HMODULE, buffer: *mut u16, size: u32) -> u32 {
    // SAFETY: this detour runs, so its hook is enabled and the trampoline set; the type is GetModuleFileNameW's
    // signature. The caller's arguments go on as they came.
    let real = || unsafe { original::<GetModuleFileNameW>(&GET_MODULE_FILE_NAME_W)(module, buffer, size) };
    let Some(own) = OWN_PATH.get() else { return real() };
    // SAFETY: no name: the program's own module, which stays loaded.
    let main = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(windows::core::PCWSTR::null()) };
    let ours = module.0.is_null() || main.is_ok_and(|m| m.0 == module.0);
    let Ok(length) = u32::try_from(own.len()) else { return real() };
    if !ours || buffer.is_null() || size == 0 {
        return real();
    }
    let copied = length.min(size - 1);
    // SAFETY: the caller's buffer holds `size` units: `copied` and the NUL fit.
    unsafe {
        std::ptr::copy_nonoverlapping(own.as_ptr(), buffer, copied as usize);
        buffer.add(copied as usize).write(0);
        SetLastError(if copied < length { ERROR_INSUFFICIENT_BUFFER } else { WIN32_ERROR(0) });
    }
    if copied < length {
        size
    } else {
        length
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
    // SAFETY: as in get_module_file_name_w: the detour runs, so the trampoline is set; GetFinalPathNameByHandleW's
    // signature; the caller's arguments.
    let real = || unsafe {
        original::<GetFinalPathNameByHandleW>(&GET_FINAL_PATH_NAME_BY_HANDLE_W)(file, buffer, length, flags)
    };
    let volume = flags & VOLUME_NAME_MASK;
    let (Some(state), Some(path)) = (STATE.get(), name_of(file.0 as usize)) else { return real() };
    let full = listing::in_game(state, &path);
    let name: Vec<u16> = match volume {
        VOLUME_NAME_DOS => DOS_PREFIX.encode_utf16().chain(full).collect(),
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
