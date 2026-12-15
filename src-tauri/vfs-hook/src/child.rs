//! Child processes (docs/VFS.md milestone 6): a program the game starts (a launcher, a crash reporter, a tool) sees the
//! same files. `CreateProcessInternalW` (where every Win32 way of starting a program ends: `CreateProcess(A/W)`,
//! `ShellExecute`, Rust's `Command`) is hooked: the child is created paused, `StromaVFS.dll` put first in its import
//! table as for the game, then let run (unless the caller asked for it paused). Only a program inside the game's folder
//! gets the VFS (Steam, a browser, anything else the game starts runs as it is). A child given its own environment
//! gets the VFS's variables and the DLL's folder added to it. A 32-bit child runs without the VFS.

use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::OnceLock;

use stroma_vfs::launch::{Vfs, GAME_VAR, INDEX_VAR, LOG_VAR, OUTPUT_VAR};
use windows::core::BOOL;
use windows::core::PWSTR;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{QueryFullProcessImageNameW, ResumeThread, PROCESS_NAME_WIN32};

/// The DLL's own folder (set as it loads).
pub(crate) static DLL_DIR: OnceLock<PathBuf> = OnceLock::new();
pub(crate) static CREATE_PROCESS_INTERNAL_W: OnceLock<usize> = OnceLock::new();

const CREATE_SUSPENDED: u32 = 0x4;
const CREATE_UNICODE_ENVIRONMENT: u32 = 0x400;

type CreateProcessInternalW = unsafe extern "system" fn(
    HANDLE,
    *const u16,
    *mut u16,
    *mut c_void,
    *mut c_void,
    BOOL,
    u32,
    *mut c_void,
    *const u16,
    *mut c_void,
    *mut c_void,
    *mut HANDLE,
) -> BOOL;

#[allow(clippy::too_many_arguments)] // (CreateProcessInternalW's own)
pub(crate) unsafe extern "system" fn create_process_internal_w(
    token: HANDLE,
    application: *const u16,
    command_line: *mut u16,
    process_attributes: *mut c_void,
    thread_attributes: *mut c_void,
    inherit: BOOL,
    flags: u32,
    environment: *mut c_void,
    directory: *const u16,
    startup: *mut c_void,
    information: *mut c_void,
    new_token: *mut HANDLE,
) -> BOOL {
    // SAFETY: set before the hook was enabled, with this signature.
    let original: CreateProcessInternalW = unsafe { crate::original(&CREATE_PROCESS_INTERNAL_W) };
    // (a custom environment block gets the VFS's variables; an ANSI one, rare, is passed on as it came)
    let mut merged = (!environment.is_null() && flags & CREATE_UNICODE_ENVIRONMENT != 0)
        .then(|| unsafe { merged_environment(environment.cast()) })
        .flatten();
    let environment = merged.as_mut().map_or(environment, |block| block.as_mut_ptr().cast());
    let created = unsafe {
        original(
            token,
            application,
            command_line,
            process_attributes,
            thread_attributes,
            inherit,
            flags | CREATE_SUSPENDED,
            environment,
            directory,
            startup,
            information,
            new_token,
        )
    };
    if created.as_bool() && !information.is_null() {
        // (PROCESS_INFORMATION: the process handle, then the thread's)
        let [process, thread] = unsafe { information.cast::<[HANDLE; 2]>().read_unaligned() };
        // SAFETY: the child is paused and ours to change; a program the DLL can't go into runs without it.
        if in_game_folder(process) {
            let _ = unsafe { stroma_vfs::launch::add_import(process) };
        }
        if flags & CREATE_SUSPENDED == 0 {
            unsafe { ResumeThread(thread) };
        }
    }
    created
}

/// Whether `process`'s program lies in the game's folder (false when the VFS isn't running here).
fn in_game_folder(process: HANDLE) -> bool {
    let Some(state) = crate::STATE.get() else { return false };
    let mut path = [0u16; 1024];
    let mut length = 1024_u32;
    // SAFETY: `process` is the child just created, with full access; the buffer and its length are locals.
    if unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut length) }
        .is_err()
    {
        return false;
    }
    let image = String::from_utf16_lossy(&path[..length as usize]);
    let image = stroma_vfs::name::key(&image);
    image.len() > state.game.len() && image.starts_with(&state.game) && image[state.game.len()] == u16::from(b'\\')
}

/// `block` (a caller's UTF-16 environment block) with the VFS's variables and the DLL's folder in `PATH`; None when
/// this process hasn't the variables (then the child runs without the VFS).
///
/// # Safety
/// `block` points at a double-NUL-terminated UTF-16 environment block.
unsafe fn merged_environment(block: *const u16) -> Option<Vec<u16>> {
    let ours = |var: &str| std::env::var_os(var).map(PathBuf::from);
    let (index, game, log, output) = (ours(INDEX_VAR)?, ours(GAME_VAR)?, ours(LOG_VAR)?, ours(OUTPUT_VAR)?);
    let dll_dir = DLL_DIR.get()?;
    let mut vars = Vec::new();
    let mut at = block;
    loop {
        let mut length = 0;
        while unsafe { *at.add(length) } != 0 {
            length += 1;
        }
        if length == 0 {
            break;
        }
        let entry = unsafe { std::slice::from_raw_parts(at, length) };
        // (the first '=' after the first unit: hidden variables such as "=C:" start with one)
        if let Some(split) = entry.iter().skip(1).position(|&u| u == u16::from(b'=')).map(|p| p + 1) {
            vars.push((OsString::from_wide(&entry[..split]), OsString::from_wide(&entry[split + 1..])));
        }
        at = unsafe { at.add(length + 1) };
    }
    let asi_exe = std::env::var_os(stroma_vfs::launch::ASI_EXE_VAR);
    let vfs = Vfs { dll_dir, index: &index, game: &game, log: &log, output: &output, asi_exe: asi_exe.as_deref() };
    Some(stroma_vfs::launch::environment_block(vars, &vfs))
}
