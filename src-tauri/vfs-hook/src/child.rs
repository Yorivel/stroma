//! Child processes (docs/VFS.md milestone 6): a program the game starts (a launcher, a crash reporter, a tool) sees the
//! same files. `CreateProcessInternalW` (where every Win32 way of starting a program ends: `CreateProcess(A/W)`,
//! `ShellExecute`, Rust's `Command`) is hooked: the child is created paused, the DLL put into it
//! (`stroma_vfs::inject`) as for the game, then let run (unless the caller asked for it paused). Of what a game starts, only a program
//! inside its folder gets the VFS (Steam, a browser, anything else runs as it is). Of what a tool starts (its own program
//! lies elsewhere, in a mod mostly) also the helpers beside it and console programs wherever they are: `DynDOLOD`'s `LODGen`,
//! the `dotnet` that Synthesis runs its patchers with. A child given its own environment gets the VFS's variables and the DLL's folder added to it. A child of the
//! other kind (a 32-bit one of a 64-bit game, or the other way round) gets the DLL of its kind, which lies beside this
//! one. A program that only the mods have at the place it is started by, and a folder to start in that only they have:
//! `place.rs`. A child the DLL can't go into runs without it, and the session log says so.

use std::ffi::{c_void, OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use stroma_vfs::launch::{Vfs, DIR_VAR, GAME_VAR, INDEX_VAR, LOG_VAR, OUTPUT_VAR, SELF_VAR, SESSION_VAR};
use stroma_vfs::name::key;
use windows::core::BOOL;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{
    GetCurrentProcess, QueryFullProcessImageNameW, ResumeThread, PROCESS_NAME_WIN32,
};

use crate::place::{self, Found};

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

/// A program and its command line, as `CreateProcess` takes them.
type Program = (*const u16, *mut u16);

#[allow(clippy::too_many_arguments)] // (CreateProcessInternalW's own)
pub(crate) unsafe extern "system" fn create_process_internal_w(
    token: HANDLE,
    application_name: *const u16,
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
    let own_environment = given_environment(environment, flags);
    // SAFETY: the caller's arguments as they came, but for these five, which outlive the call: the child is created
    // paused, a string of ours is NUL-terminated (the command line writable) and the environment block double-NUL-terminated UTF-16.
    let start = |program: Program, environment: *mut c_void, flags: u32, directory: *const u16| unsafe {
        let (application, command_line) = program;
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
    // SAFETY: null or a NUL-terminated path, as Windows takes it.
    let starts_in = unsafe { only_in_the_mods(directory) };
    let start = |found: Option<&Found>| {
        // (a batch file: the command prompt runs it, and reads it at its place through the hooks)
        // SAFETY: null or a NUL-terminated command line, as Windows takes it.
        let mut batch = found.filter(|found| found.is_batch()).map(|found| unsafe { prompt_for(found, command_line) });
        let source = found.map(|found| terminated(&found.source));
        let program = match (&mut batch, &source) {
            (Some(prompt), _) => (std::ptr::null(), prompt.as_mut_ptr()),
            (None, Some(source)) => (source.as_ptr(), command_line),
            (None, None) => (application_name, command_line),
        };
        // (a folder that is really there: Windows opens it past the hooks. The DLL moves the child to the other)
        let folder = starts_in.as_ref().and_then(|_| real_folder(found));
        let directory = folder.as_ref().map_or(directory, Vec::as_ptr);
        let place = found.filter(|found| !found.is_batch()).map(|found| (SELF_VAR, OsString::from_wide(&found.place)));
        let dir = starts_in.as_ref().filter(|_| folder.is_some()).map(|dir| (DIR_VAR, dir.clone()));
        let added: Vec<_> = place.into_iter().chain(dir).collect();
        match own_environment.block(&added) {
            Some(mut block) => start(program, block.as_mut_ptr().cast(), flags | CREATE_UNICODE_ENVIRONMENT, directory),
            None => start(program, environment, flags, directory),
        }
    };
    let (mut created, found) = place::watched(|| start(None));
    if let Some(found) = &found {
        created = start(Some(found));
    }
    if created.as_bool() && !information.is_null() {
        // (PROCESS_INFORMATION: the process handle, then the thread's)
        // SAFETY: a created process filled the caller's PROCESS_INFORMATION, which starts with these two handles.
        let [process, thread] = unsafe { information.cast::<[HANDLE; 2]>().read_unaligned() };
        if found.is_some() || gets_the_files(process) {
            // SAFETY: the child was just created paused (nothing of it has run) and is ours to change.
            unsafe { give_the_files(process, thread) };
        }
        if flags & CREATE_SUSPENDED == 0 {
            // SAFETY: the child's first thread, paused by us above; the caller didn't ask for it paused.
            unsafe { ResumeThread(thread) };
        }
    }
    created
}

/// Puts the DLL into the child `process`; one it can't go into runs without it, which the session log says.
///
/// # Safety
/// `process` was just created paused, with `thread` its first thread, by this program.
unsafe fn give_the_files(process: HANDLE, thread: HANDLE) {
    let Some(dll_dir) = DLL_DIR.get() else { return };
    // SAFETY: this function's contract.
    if let Err(e) = unsafe { stroma_vfs::inject::put_in(process, thread, dll_dir) } {
        let program = program_of(process).map(|path| PathBuf::from(OsString::from_wide(&path)));
        let name = program.as_deref().and_then(Path::file_name).unwrap_or(OsStr::new("A program")).to_string_lossy();
        if let Some(state) = crate::STATE.get() {
            state.log(&stroma_vfs::access::loader(false, &format!("{name} ran without the mods' files: {e}")));
        }
    }
}

/// Whether the child `process` gets the VFS (false when it isn't running here).
fn gets_the_files(process: HANDLE) -> bool {
    let Some(state) = crate::STATE.get() else { return false };
    // (through in_game, which also reads short names: a program started by its short path keeps it as its name, #49)
    let in_game = |program: &[u16]| crate::in_game(state, program).is_some_and(|inside| !inside.is_empty());
    let Some(child) = program_of(process) else { return false };
    // (the loader that puts the DLL into a child of the other kind: this very step starts it)
    if DLL_DIR.get().is_some_and(|dir| is_in(&key(&(dir.to_string_lossy() + "\\")), &child)) {
        return false;
    }
    if in_game(&child) {
        return true;
    }
    // SAFETY: only names this process.
    match program_of(unsafe { GetCurrentProcess() }) {
        Some(own) if !in_game(&own) => {
            is_beside(&own, &child)
                || stroma_vfs::launch::is_console(&PathBuf::from(OsString::from_wide(&child))).unwrap_or(false)
        }
        _ => false,
    }
}

/// Whether the program `child` lies in the folder of the program `own`, or somewhere below it.
fn is_beside(own: &[u16], child: &[u16]) -> bool {
    let own = key(&String::from_utf16_lossy(own));
    let folder = own.iter().rposition(|&u| u == u16::from(b'\\')).map(|end| &own[..=end]);
    folder.is_some_and(|folder| is_in(folder, child))
}

/// Whether the program `child` lies in `folder` (its [`key`], with a backslash at its end).
fn is_in(folder: &[u16], child: &[u16]) -> bool {
    key(&String::from_utf16_lossy(child)).starts_with(folder)
}

/// The full path of `process`'s program, where it really is (a tool mod's in the mod, whatever place it was given).
fn program_of(process: HANDLE) -> Option<Vec<u16>> {
    let mut path = [0u16; 1024];
    let mut length = 1024_u32;
    // SAFETY: `process` is this one or the child just created, with full access; the buffer and its length are locals.
    unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut length) }
        .ok()?;
    Some(path[..length as usize].to_vec())
}

/// The command line that has the command prompt run the batch file `found`, asked for with `command_line` (null: by its
/// path alone). As Windows does it, but for a file it can't find itself.
///
/// # Safety
/// `command_line` is null or NUL-terminated.
unsafe fn prompt_for(found: &Found, command_line: *const u16) -> Vec<u16> {
    let quote = u16::from(b'"');
    let asked = if command_line.is_null() {
        [&[quote], &found.place[..], &[quote]].concat()
    } else {
        // SAFETY: not null, so NUL-terminated (this function's contract).
        unsafe { PCWSTR(command_line).as_wide() }.to_vec()
    };
    let prompt = std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into());
    // (the prompt takes the outer quotes off and leaves the rest as it is)
    let start: Vec<u16> = [quote].into_iter().chain(prompt.encode_wide()).chain("\" /c \"".encode_utf16()).collect();
    [&start[..], &asked, &[quote, 0]].concat()
}

/// `path`, NUL-terminated.
fn terminated(path: &[u16]) -> Vec<u16> {
    path.iter().copied().chain([0]).collect()
}

/// The folder a child starts in (`directory`; null: this program's own), when it is in the game's folder but there only
/// through the mods.
///
/// # Safety
/// `directory` is null or NUL-terminated.
unsafe fn only_in_the_mods(directory: *const u16) -> Option<OsString> {
    let state = crate::STATE.get()?;
    let folder = if directory.is_null() {
        std::env::current_dir().ok()?
    } else {
        // SAFETY: not null, so NUL-terminated (this function's contract).
        std::path::absolute(OsString::from_wide(unsafe { PCWSTR(directory).as_wide() })).ok()?
    };
    let path: Vec<u16> = folder.as_os_str().encode_wide().collect();
    let inside = crate::in_game(state, &path)?;
    let there = crate::listing::real_info(&crate::listing::in_game(state, &inside));
    // (one that nobody has is refused by Windows, as it should be)
    (there.is_none() && crate::exists(state, &inside) == Some(true)).then(|| folder.into_os_string())
}

/// A folder that is there for such a child to be created in: its program's own (`found`), else the game's.
fn real_folder(found: Option<&Found>) -> Option<Vec<u16>> {
    match found {
        Some(found) => {
            let program = PathBuf::from(OsString::from_wide(&found.source));
            Some(program.parent()?.as_os_str().encode_wide().chain([0]).collect())
        }
        None => Some(terminated(&crate::STATE.get()?.game_path)),
    }
}

/// The environment a child is given.
enum Environment {
    /// This program's own.
    Inherited,
    /// One of its own, as variables.
    Given(Vec<(OsString, OsString)>),
    /// One in Windows' ANSI letters (rare): passed on as it came.
    Ansi,
}

/// The environment `block` that a caller passes with `flags`.
fn given_environment(block: *const c_void, flags: u32) -> Environment {
    if block.is_null() {
        Environment::Inherited
    } else if flags & CREATE_UNICODE_ENVIRONMENT != 0 {
        // SAFETY: a Unicode environment block the caller gave (not null), double-NUL-terminated as Windows takes it.
        Environment::Given(unsafe { variables(block.cast()) })
    } else {
        Environment::Ansi
    }
}

impl Environment {
    /// It as a block with the variables `added`, the VFS's and the DLL's folder in `PATH`; None when the caller's own
    /// does: nothing to add to this program's, or no way to (then a child is where it really is, or has no VFS).
    fn block(&self, added: &[(&str, OsString)]) -> Option<Vec<u16>> {
        let vars = match self {
            Self::Inherited if !added.is_empty() => std::env::vars_os().collect(),
            Self::Given(vars) => vars.clone(),
            Self::Inherited | Self::Ansi => return None,
        };
        let ours = |var: &str| std::env::var_os(var).map(PathBuf::from);
        let (index, game, log, output) = (ours(INDEX_VAR)?, ours(GAME_VAR)?, ours(LOG_VAR)?, ours(OUTPUT_VAR)?);
        let asi_exe = std::env::var_os(stroma_vfs::launch::ASI_EXE_VAR);
        let vfs = Vfs {
            dll_dir: DLL_DIR.get()?,
            index: &index,
            game: &game,
            log: &log,
            output: &output,
            asi_exe: asi_exe.as_deref(),
        };
        let session = std::env::var_os(SESSION_VAR).map(|session| (SESSION_VAR, session));
        let added = added.iter().cloned().chain(session).map(|(name, value)| (OsString::from(name), value));
        Some(stroma_vfs::launch::environment_block(vars.into_iter().chain(added), &vfs))
    }
}

/// The variables of `block`.
///
/// # Safety
/// `block` points at a double-NUL-terminated UTF-16 environment block.
unsafe fn variables(block: *const u16) -> Vec<(OsString, OsString)> {
    let mut vars = Vec::new();
    let mut at = block;
    loop {
        let mut length = 0;
        // SAFETY: inside the block (the caller's promise): each entry ends with a NUL before the block's last one.
        while unsafe { *at.add(length) } != 0 {
            length += 1;
        }
        if length == 0 {
            break;
        }
        // SAFETY: the `length` units just read, before the entry's NUL.
        let entry = unsafe { std::slice::from_raw_parts(at, length) };
        // (the first '=' after the first unit: hidden variables such as "=C:" start with one)
        if let Some(split) = entry.iter().skip(1).position(|&u| u == u16::from(b'=')).map(|p| p + 1) {
            vars.push((OsString::from_wide(&entry[..split]), OsString::from_wide(&entry[split + 1..])));
        }
        // SAFETY: past this entry's NUL: the next entry, or the block's closing NUL, both in the block.
        at = unsafe { at.add(length + 1) };
    }
    vars
}
