//! `StromaVFS.dll`, Stroma's virtual file system inside the game (docs/VFS.md, milestone 2).
//!
//! `stroma_vfs::launch` starts the game with this DLL as its first import, so it loads before any of the game's own
//! code. On load it reads the compiled index (`STROMA_VFS_INDEX`) and the game's folder (`STROMA_VFS_GAME`) and hooks
//! ntdll's file calls with `MinHook`: `NtCreateFile` and `NtOpenFile` (every Win32 way of opening a file ends there:
//! `CreateFileW`, the C runtime's `fopen`, Rust's `std::fs`), `NtQueryAttributesFile` and
//! `NtQueryFullAttributesFile` (`GetFileAttributes(Ex)W`). A full path inside the game's folder that a mod provides is
//! opened at the mod's file instead (a folder only mods have, at the first mod's folder); everything else goes through
//! untouched. Folders a mod adds to are listed from the index (milestone 3, [`listing`]): `NtQueryDirectoryFile(Ex)`,
//! with `NtClose` to forget their handles. The first open of each mod's file is written to the access log
//! (`STROMA_VFS_LOG`, milestone 4, `stroma_vfs::access`). What the game makes goes to `Game Output\`
//! (`STROMA_VFS_OUTPUT`, milestone 5, [`output`]); a file that exists, opened for writing, is copied there on the first
//! real write ([`cow`]: every call on a file handle passes through here for that). Without the variables (a program
//! started some other way) the DLL does nothing.
//!
//! Still to come (VFS.md's milestones): paths relative to an open folder handle, deletes and renames (5), child
//! processes (6).
#![allow(non_snake_case)] // (the crate is named as the DLL is: StromaVFS)

mod cow;
mod listing;
mod output;

use std::collections::HashSet;
use std::ffi::c_void;
use std::io::Write as _;
use std::sync::{Mutex, OnceLock};

use stroma_vfs::launch::{GAME_VAR, INDEX_VAR, LOG_VAR, OUTPUT_VAR};
use stroma_vfs::stored::Stored;
use windows::core::{s, w, BOOL};
use windows::Win32::Foundation::{HANDLE, HINSTANCE, NTSTATUS};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

/// What the hooks need: the stored index's bytes and the game's folder, without a trailing backslash: as an upcased
/// key (`name::key`) and as spelt.
pub(crate) struct State {
    index: Vec<u8>,
    game: Vec<u16>,
    game_path: Vec<u16>,
    /// The access log, when one could be opened.
    log: Option<Mutex<Log>>,
    /// `Game Output\`, as spelt, without a trailing backslash (None: the game's writes aren't redirected).
    output: Option<Vec<u16>>,
}

/// The access log and the paths (keys) already in it.
struct Log {
    file: std::fs::File,
    seen: HashSet<Vec<u16>>,
}

impl State {
    /// Writes `path`'s first open, served from `layer`, to the access log (to disk at once: a crash keeps it).
    fn log(&self, layer: u32, path: &str) {
        let Some(Ok(mut log)) = self.log.as_ref().map(Mutex::lock) else { return };
        if log.seen.insert(stroma_vfs::name::key(path)) {
            let _ = log.file.write_all(stroma_vfs::access::line(layer, path).as_bytes());
        }
    }
}

static STATE: OnceLock<State> = OnceLock::new();

/// The function the game's import table asks for: the DLL's work starts when it loads, so it does nothing.
#[unsafe(no_mangle)]
pub extern "C" fn StromaVFS() {}

/// Windows calls this as the DLL loads: the hooks go in then, before the game's code runs.
#[unsafe(no_mangle)]
pub extern "system" fn DllMain(_module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        start();
    }
    BOOL(1)
}

/// Reads the index and hooks the file calls (nothing when the variables aren't set or the index can't be read).
fn start() {
    let (Some(index), Some(game)) = (std::env::var_os(INDEX_VAR), std::env::var_os(GAME_VAR)) else { return };
    let Ok(bytes) = std::fs::read(&index) else { return };
    if Stored::new(&bytes).is_err() {
        return;
    }
    let game = game.to_string_lossy();
    let game = game.trim_end_matches('\\');
    let log = std::env::var_os(LOG_VAR)
        .and_then(|path| std::fs::OpenOptions::new().create(true).append(true).open(path).ok())
        .map(|file| Mutex::new(Log { file, seen: HashSet::new() }));
    let output = std::env::var_os(OUTPUT_VAR)
        .map(|o| o.to_string_lossy().trim_end_matches('\\').encode_utf16().collect::<Vec<u16>>())
        .filter(|o| !o.is_empty());
    let state = State {
        index: bytes,
        game: stroma_vfs::name::key(game),
        game_path: game.encode_utf16().collect(),
        log,
        output,
    };
    if STATE.set(state).is_err() {
        return;
    }
    // SAFETY: the targets are ntdll's exports, found by name; the detours have their exact signatures; the
    // trampolines are stored before the hooks are enabled, so a detour never runs without its original.
    unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else { return };
        let hook = |name: windows::core::PCSTR, detour: *mut c_void, original: &OnceLock<usize>| {
            if let Some(target) = GetProcAddress(ntdll, name) {
                if let Ok(trampoline) = minhook::MinHook::create_hook(target as *mut c_void, detour) {
                    let _ = original.set(trampoline as usize);
                }
            }
        };
        hook(s!("NtCreateFile"), nt_create_file as *mut c_void, &NT_CREATE_FILE);
        hook(s!("NtOpenFile"), nt_open_file as *mut c_void, &NT_OPEN_FILE);
        hook(s!("NtQueryAttributesFile"), nt_query_attributes_file as *mut c_void, &NT_QUERY_ATTRIBUTES_FILE);
        hook(
            s!("NtQueryFullAttributesFile"),
            nt_query_full_attributes_file as *mut c_void,
            &NT_QUERY_FULL_ATTRIBUTES_FILE,
        );
        hook(s!("NtQueryDirectoryFile"), nt_query_directory_file as *mut c_void, &NT_QUERY_DIRECTORY_FILE);
        hook(s!("NtQueryDirectoryFileEx"), nt_query_directory_file_ex as *mut c_void, &NT_QUERY_DIRECTORY_FILE_EX);
        hook(s!("NtClose"), nt_close as *mut c_void, &NT_CLOSE);
        hook(s!("NtReadFile"), nt_read_file as *mut c_void, &NT_READ_FILE);
        hook(s!("NtWriteFile"), nt_write_file as *mut c_void, &NT_WRITE_FILE);
        hook(s!("NtQueryInformationFile"), nt_query_information_file as *mut c_void, &NT_QUERY_INFORMATION_FILE);
        hook(s!("NtSetInformationFile"), nt_set_information_file as *mut c_void, &NT_SET_INFORMATION_FILE);
        hook(s!("NtFlushBuffersFile"), nt_flush_buffers_file as *mut c_void, &NT_FLUSH_BUFFERS_FILE);
        hook(s!("NtLockFile"), nt_lock_file as *mut c_void, &NT_LOCK_FILE);
        hook(s!("NtUnlockFile"), nt_unlock_file as *mut c_void, &NT_UNLOCK_FILE);
        hook(
            s!("NtQueryVolumeInformationFile"),
            nt_query_volume_information_file as *mut c_void,
            &NT_QUERY_VOLUME_INFORMATION_FILE,
        );
        hook(s!("NtDeviceIoControlFile"), nt_device_io_control_file as *mut c_void, &NT_DEVICE_IO_CONTROL_FILE);
        hook(s!("NtFsControlFile"), nt_fs_control_file as *mut c_void, &NT_FS_CONTROL_FILE);
        hook(s!("NtCreateSection"), nt_create_section as *mut c_void, &NT_CREATE_SECTION);
        if let Some(matcher) = GetProcAddress(ntdll, s!("RtlIsNameInExpression")) {
            let _ = listing::IS_NAME_IN_EXPRESSION.set(matcher as usize);
        }
        let _ = minhook::MinHook::enable_all_hooks();
    }
}

// --- ntdll's structures, as far as the hooks read them

#[repr(C)]
pub(crate) struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct ObjectAttributes {
    length: u32,
    root_directory: *mut c_void,
    object_name: *mut UnicodeString,
    attributes: u32,
    security_descriptor: *mut c_void,
    security_quality_of_service: *mut c_void,
}

/// The attributes of an open redirected to a mod's file: a copy of the caller's with another name. Boxed, so the
/// pointers inside stay put while the call runs.
struct Redirected {
    /// The winning layer, when it is a mod's file (not a folder).
    layer: Option<u32>,
    attributes: ObjectAttributes,
    name: UnicodeString,
    _buffer: Vec<u16>,
}

/// NT's prefix for a Win32 path (`\??\`).
pub(crate) const NT_PREFIX: [u16; 4] = [b'\\' as u16, b'?' as u16, b'?' as u16, b'\\' as u16];

/// The path in the game's folder that `attributes` name (`""`: the game's folder itself), when they name a full path
/// inside it.
///
/// # Safety
/// `attributes` is null or points at a valid `OBJECT_ATTRIBUTES` (as ntdll's callers pass it).
unsafe fn inside_game(state: &State, attributes: *const ObjectAttributes) -> Option<String> {
    let attributes = unsafe { attributes.as_ref()? };
    if !attributes.root_directory.is_null() {
        return None; // (relative to an open folder: later)
    }
    let name = unsafe { attributes.object_name.as_ref()? };
    if name.buffer.is_null() {
        return None;
    }
    let units = unsafe { std::slice::from_raw_parts(name.buffer, usize::from(name.length) / 2) };
    let path = units.strip_prefix(&NT_PREFIX[..])?;
    let game = &state.game;
    if path.len() < game.len() || path.get(game.len()).is_some_and(|&u| u != u16::from(b'\\')) {
        return None;
    }
    if stroma_vfs::name::key(&String::from_utf16_lossy(&path[..game.len()])) != *game {
        return None;
    }
    let inside = String::from_utf16(path.get(game.len() + 1..).unwrap_or_default()).ok()?;
    Some(inside.trim_end_matches('\\').to_owned())
}

/// What to open instead of `inside` (a path in the game's folder), as attributes like the caller's: what this session
/// made in `Game Output\`, else the mod's file (or folder only mods have).
fn redirect(state: &State, inside: &str, attributes: &ObjectAttributes) -> Option<Box<Redirected>> {
    if output::find(inside).is_some() {
        return redirected(attributes, in_output(state, inside)?, None);
    }
    let stored = Stored::new(&state.index).ok()?;
    let (source, layer) = match stored.file(inside) {
        Some(hit) => (hit.source, Some(hit.layer)),
        None => (stored.folder_source(inside)?, None),
    };
    redirected(attributes, source, layer)
}

/// `path` (in the game's folder) in `Game Output\`, when the game's writes go there.
fn in_output(state: &State, path: &str) -> Option<Vec<u16>> {
    let mut real = state.output.clone()?;
    if !path.is_empty() {
        real.push(u16::from(b'\\'));
        real.extend(path.encode_utf16());
    }
    Some(real)
}

/// Whether `path` (in the game's folder) is there as the game sees it: Some(whether a folder), None when it isn't.
fn exists(state: &State, path: &str) -> Option<bool> {
    if let Some(made) = output::find(path) {
        return Some(made.dir);
    }
    let stored = Stored::new(&state.index).ok()?;
    if stored.file(path).is_some() {
        return Some(false);
    }
    if stored.list(path).is_some() {
        return Some(true);
    }
    listing::real_info(&listing::in_game(state, path)).map(|info| info.is_dir())
}

/// Attributes like the caller's, naming the real path `source` (and the layer it came from, when a mod's file).
fn redirected(attributes: &ObjectAttributes, source: Vec<u16>, layer: Option<u32>) -> Option<Box<Redirected>> {
    let mut buffer: Vec<u16> = NT_PREFIX.iter().copied().chain(source).collect();
    let length = u16::try_from(buffer.len() * 2).ok()?;
    let mut redirected = Box::new(Redirected {
        layer,
        attributes: ObjectAttributes { object_name: std::ptr::null_mut(), ..*attributes },
        name: UnicodeString { length, maximum_length: length, buffer: buffer.as_mut_ptr() },
        _buffer: buffer,
    });
    redirected.attributes.object_name = &raw mut redirected.name;
    Some(redirected)
}

// --- The hooks: each calls the original with the mod's file's name when `redirect` has one

static NT_CREATE_FILE: OnceLock<usize> = OnceLock::new();
static NT_OPEN_FILE: OnceLock<usize> = OnceLock::new();
static NT_QUERY_ATTRIBUTES_FILE: OnceLock<usize> = OnceLock::new();
pub(crate) static NT_QUERY_FULL_ATTRIBUTES_FILE: OnceLock<usize> = OnceLock::new();
static NT_QUERY_DIRECTORY_FILE: OnceLock<usize> = OnceLock::new();
static NT_QUERY_DIRECTORY_FILE_EX: OnceLock<usize> = OnceLock::new();
static NT_CLOSE: OnceLock<usize> = OnceLock::new();

type NtCreateFile = unsafe extern "system" fn(
    *mut c_void,
    u32,
    *const ObjectAttributes,
    *mut c_void,
    *mut i64,
    u32,
    u32,
    u32,
    u32,
    *mut c_void,
    u32,
) -> NTSTATUS;
type NtOpenFile =
    unsafe extern "system" fn(*mut c_void, u32, *const ObjectAttributes, *mut c_void, u32, u32) -> NTSTATUS;
pub(crate) type NtQueryAttributes = unsafe extern "system" fn(*const ObjectAttributes, *mut c_void) -> NTSTATUS;
type NtQueryDirectoryFile = unsafe extern "system" fn(
    HANDLE,
    HANDLE,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    u32,
    u32,
    u8,
    *const UnicodeString,
    u8,
) -> NTSTATUS;
type NtQueryDirectoryFileEx = unsafe extern "system" fn(
    HANDLE,
    HANDLE,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    u32,
    u32,
    u32,
    *const UnicodeString,
) -> NTSTATUS;
type NtClose = unsafe extern "system" fn(HANDLE) -> NTSTATUS;

/// The trampoline stored in `original`, as a function of type `F`.
///
/// # Safety
/// `F` is the hooked function's signature, and the hook is enabled (so `original` is set).
unsafe fn original<F: Copy>(original: &OnceLock<usize>) -> F {
    // SAFETY: the caller's; a function pointer is a usize wide.
    unsafe { std::mem::transmute_copy(original.get().unwrap_unchecked()) }
}

/// Where `attributes` point in the game's folder (if they do), and the attributes to open instead (if a mod has it).
///
/// # Safety
/// As [`inside_game`].
unsafe fn resolve(attributes: *const ObjectAttributes) -> (Option<String>, Option<Box<Redirected>>) {
    let Some(state) = STATE.get() else { return (None, None) };
    let Some(inside) = (unsafe { inside_game(state, attributes) }) else { return (None, None) };
    let redirected = unsafe { attributes.as_ref() }.and_then(|a| redirect(state, &inside, a));
    (Some(inside), redirected)
}

/// The attributes to pass on: the redirected ones, or the caller's.
fn chosen(redirected: Option<&Redirected>, attributes: *const ObjectAttributes) -> *const ObjectAttributes {
    redirected.map_or(attributes, |r| &raw const r.attributes)
}

/// After an open: logs a mod's file opened; remembers the handle when it is a folder a mod adds to, for its listing.
///
/// # Safety
/// `handle` points at the handle the open wrote.
unsafe fn opened(status: NTSTATUS, inside: Option<String>, redirected: Option<&Redirected>, handle: *mut c_void) {
    let (Some(state), Some(inside)) = (STATE.get(), inside) else { return };
    if !status.is_ok() {
        return;
    }
    if let Some(layer) = redirected.and_then(|r| r.layer) {
        state.log(layer, &inside);
    } else if Stored::new(&state.index).is_ok_and(|s| s.list(&inside).is_some())
        || !output::children(&inside).is_empty()
    {
        listing::track(unsafe { handle.cast::<usize>().read() }, inside);
    }
}

#[allow(clippy::too_many_arguments)] // (NtCreateFile's own)
unsafe extern "system" fn nt_create_file(
    handle: *mut c_void,
    access: u32,
    attributes: *const ObjectAttributes,
    status: *mut c_void,
    size: *mut i64,
    file_attributes: u32,
    share: u32,
    disposition: u32,
    options: u32,
    ea: *mut c_void,
    ea_length: u32,
) -> NTSTATUS {
    // SAFETY (every hook): the trampoline was set before the hook was enabled, with this function's signature; the
    // arguments are the caller's, passed on as they came (the attributes perhaps replaced by an equal-shaped copy).
    let (inside, mut redirected) = unsafe { resolve(attributes) };
    let mut disposition = disposition;
    let made = match (STATE.get(), inside.as_deref(), unsafe { attributes.as_ref() }) {
        (Some(state), Some(path), Some(caller)) => make(state, path, caller, disposition),
        _ => None,
    };
    let making = made.is_some();
    if let Some((into, attributes)) = made {
        (disposition, redirected) = (into, Some(attributes));
    }
    let (mut access, mut share, mut options) = (access, share, options);
    let cow = copy_on_write(inside.as_deref(), access, share, options, disposition);
    if cow.is_some() {
        (access, share, options) = (cow::read_only(access), cow::share(share), options & !cow::FILE_DELETE_ON_CLOSE);
    }
    let attributes = chosen(redirected.as_deref(), attributes);
    let result = unsafe {
        original::<NtCreateFile>(&NT_CREATE_FILE)(
            handle,
            access,
            attributes,
            status,
            size,
            file_attributes,
            share,
            disposition,
            options,
            ea,
            ea_length,
        )
    };
    if making && result.is_ok() {
        if let Some(path) = &inside {
            output::add(path, options & FILE_DIRECTORY_FILE != 0);
        }
    }
    if let (Some(cow), true) = (cow, result.is_ok()) {
        cow::track(unsafe { handle.cast::<usize>().read() }, cow);
    }
    unsafe { opened(result, inside, redirected.as_deref(), handle) };
    result
}

/// `NtCreateFile`'s option for a folder.
const FILE_DIRECTORY_FILE: u32 = 1;

/// When an open of `inside` (a path in the game's folder) may write a file that exists there (the game's or a mod's,
/// not one already in `Game Output\`): what to track so the first real write copies it ([`cow`]).
fn copy_on_write(inside: Option<&str>, access: u32, share: u32, options: u32, disposition: u32) -> Option<cow::Cow> {
    let (state, path) = (STATE.get()?, inside?);
    let opens = matches!(disposition, output::FILE_OPEN | output::FILE_OPEN_IF);
    if path.is_empty() || !opens || !cow::writes(access) || options & FILE_DIRECTORY_FILE != 0 {
        return None;
    }
    if output::find(path).is_some() || exists(state, path) != Some(false) {
        return None;
    }
    let stored = Stored::new(&state.index).ok()?;
    let real = stored.file(path).map_or_else(|| listing::in_game(state, path), |hit| hit.source);
    let output = in_output(state, "")?;
    let under = stroma_vfs::name::key(&String::from_utf16_lossy(&real));
    let mut folder = stroma_vfs::name::key(&String::from_utf16_lossy(&output));
    folder.push(u16::from(b'\\'));
    if under.starts_with(&folder) {
        return None; // (Game Output's own file, from an earlier session: written where it is)
    }
    Some(cow::Cow::new(path.to_owned(), real, in_output(state, path)?, access, share, options))
}

/// When an open with `disposition` makes `path` (new, or a file replaced whole: [`output::plan`]): the disposition and
/// attributes to make it in `Game Output\` with, its folder made there first. None: the usual lookup.
fn make(state: &State, path: &str, caller: &ObjectAttributes, disposition: u32) -> Option<(u32, Box<Redirected>)> {
    if path.is_empty() || state.output.is_none() {
        return None;
    }
    let output::Plan::Make(into) = output::plan(disposition, exists(state, path)) else { return None };
    let parent = stroma_vfs::name::split(path).0;
    if exists(state, parent) != Some(true) {
        return None; // (the real call fails as it would: no such folder)
    }
    std::fs::create_dir_all(String::from_utf16_lossy(&in_output(state, parent)?)).ok()?;
    Some((into, redirected(caller, in_output(state, path)?, None)?))
}

unsafe extern "system" fn nt_open_file(
    handle: *mut c_void,
    access: u32,
    attributes: *const ObjectAttributes,
    status: *mut c_void,
    share: u32,
    options: u32,
) -> NTSTATUS {
    let (inside, redirected) = unsafe { resolve(attributes) };
    let attributes = chosen(redirected.as_deref(), attributes);
    let (mut access, mut share, mut options) = (access, share, options);
    let cow = copy_on_write(inside.as_deref(), access, share, options, output::FILE_OPEN);
    if cow.is_some() {
        (access, share, options) = (cow::read_only(access), cow::share(share), options & !cow::FILE_DELETE_ON_CLOSE);
    }
    let result = unsafe { original::<NtOpenFile>(&NT_OPEN_FILE)(handle, access, attributes, status, share, options) };
    if let (Some(cow), true) = (cow, result.is_ok()) {
        cow::track(unsafe { handle.cast::<usize>().read() }, cow);
    }
    unsafe { opened(result, inside, redirected.as_deref(), handle) };
    result
}

unsafe extern "system" fn nt_query_attributes_file(attributes: *const ObjectAttributes, info: *mut c_void) -> NTSTATUS {
    let (_, redirected) = unsafe { resolve(attributes) };
    unsafe { original::<NtQueryAttributes>(&NT_QUERY_ATTRIBUTES_FILE)(chosen(redirected.as_deref(), attributes), info) }
}

unsafe extern "system" fn nt_query_full_attributes_file(
    attributes: *const ObjectAttributes,
    info: *mut c_void,
) -> NTSTATUS {
    let (_, redirected) = unsafe { resolve(attributes) };
    let attributes = chosen(redirected.as_deref(), attributes);
    unsafe { original::<NtQueryAttributes>(&NT_QUERY_FULL_ATTRIBUTES_FILE)(attributes, info) }
}

/// A listing query answered from the index when it is a tracked folder's (and asks no APC; those go through).
fn listed(apc: *mut c_void, query: &listing::Query) -> Option<NTSTATUS> {
    if !apc.is_null() {
        return None;
    }
    // SAFETY: the caller's pointers, as ntdll's contract has them.
    unsafe { listing::query(STATE.get()?, query) }
}

#[allow(clippy::too_many_arguments)] // (NtQueryDirectoryFile's own)
unsafe extern "system" fn nt_query_directory_file(
    handle: HANDLE,
    event: HANDLE,
    apc: *mut c_void,
    apc_context: *mut c_void,
    status: *mut c_void,
    buffer: *mut c_void,
    length: u32,
    class: u32,
    single: u8,
    pattern: *const UnicodeString,
    restart: u8,
) -> NTSTATUS {
    let query = listing::Query {
        handle: handle.0 as usize,
        event,
        status,
        buffer: buffer.cast(),
        length,
        class,
        single: single != 0,
        pattern,
        restart: restart != 0,
    };
    if let Some(answer) = listed(apc, &query) {
        return answer;
    }
    unsafe {
        original::<NtQueryDirectoryFile>(&NT_QUERY_DIRECTORY_FILE)(
            handle,
            event,
            apc,
            apc_context,
            status,
            buffer,
            length,
            class,
            single,
            pattern,
            restart,
        )
    }
}

#[allow(clippy::too_many_arguments)] // (NtQueryDirectoryFileEx's own)
unsafe extern "system" fn nt_query_directory_file_ex(
    handle: HANDLE,
    event: HANDLE,
    apc: *mut c_void,
    apc_context: *mut c_void,
    status: *mut c_void,
    buffer: *mut c_void,
    length: u32,
    class: u32,
    flags: u32,
    pattern: *const UnicodeString,
) -> NTSTATUS {
    // (SL_RESTART_SCAN, SL_RETURN_SINGLE_ENTRY)
    let query = listing::Query {
        handle: handle.0 as usize,
        event,
        status,
        buffer: buffer.cast(),
        length,
        class,
        single: flags & 2 != 0,
        pattern,
        restart: flags & 1 != 0,
    };
    if let Some(answer) = listed(apc, &query) {
        return answer;
    }
    unsafe {
        original::<NtQueryDirectoryFileEx>(&NT_QUERY_DIRECTORY_FILE_EX)(
            handle,
            event,
            apc,
            apc_context,
            status,
            buffer,
            length,
            class,
            flags,
            pattern,
        )
    }
}

unsafe extern "system" fn nt_close(handle: HANDLE) -> NTSTATUS {
    listing::forget(handle.0 as usize);
    let close = unsafe { original::<NtClose>(&NT_CLOSE) };
    if let Some(copy) = cow::forget(handle.0 as usize) {
        let _ = unsafe { close(HANDLE(copy as *mut c_void)) };
    }
    unsafe { close(handle) }
}

// --- Calls on a file handle: to the copy once a write made one ([`cow`])

/// A detour that passes the call on to [`cow::handle_for`]'s handle: `$write` says whether the call changes the file.
macro_rules! forwarded {
    ($detour:ident, $original:ident, $type:ident, $write:expr; $($arg:ident: $ty:ty),*) => {
        pub(crate) static $original: OnceLock<usize> = OnceLock::new();
        pub(crate) type $type = unsafe extern "system" fn(HANDLE, $($ty),*) -> NTSTATUS;

        #[allow(clippy::too_many_arguments)] // (ntdll's own)
        unsafe extern "system" fn $detour(handle: HANDLE, $($arg: $ty),*) -> NTSTATUS {
            match cow::handle_for(handle, $write) {
                Ok(handle) => unsafe { original::<$type>(&$original)(handle, $($arg),*) },
                Err(status) => status,
            }
        }
    };
}

type Ptr = *mut c_void;
forwarded!(nt_read_file, NT_READ_FILE, NtReadFile, false;
    event: HANDLE, apc: Ptr, apc_context: Ptr, status: Ptr, buffer: Ptr, length: u32, offset: Ptr, key: Ptr);
forwarded!(nt_write_file, NT_WRITE_FILE, NtWriteFile, true;
    event: HANDLE, apc: Ptr, apc_context: Ptr, status: Ptr, buffer: Ptr, length: u32, offset: Ptr, key: Ptr);
forwarded!(nt_query_information_file, NT_QUERY_INFORMATION_FILE, NtQueryInformationFile, false;
    status: Ptr, info: Ptr, length: u32, class: u32);
forwarded!(nt_set_information_file_on, NT_SET_INFORMATION_FILE, NtSetInformationFile, changes_file(class);
    status: Ptr, info: Ptr, length: u32, class: u32);
forwarded!(nt_flush_buffers_file, NT_FLUSH_BUFFERS_FILE, NtFlushBuffersFile, false; status: Ptr);
forwarded!(nt_lock_file, NT_LOCK_FILE, NtLockFile, false;
    event: HANDLE, apc: Ptr, apc_context: Ptr, status: Ptr, offset: Ptr, length: Ptr, key: u32, now: u8, exclusive: u8);
forwarded!(nt_unlock_file, NT_UNLOCK_FILE, NtUnlockFile, false; status: Ptr, offset: Ptr, length: Ptr, key: u32);
forwarded!(nt_query_volume_information_file, NT_QUERY_VOLUME_INFORMATION_FILE, NtQueryVolumeInformationFile, false;
    status: Ptr, info: Ptr, length: u32, class: u32);
forwarded!(nt_device_io_control_file, NT_DEVICE_IO_CONTROL_FILE, NtDeviceIoControlFile, false;
    event: HANDLE, apc: Ptr, apc_context: Ptr, status: Ptr, code: u32, input: Ptr, input_length: u32, output: Ptr,
    output_length: u32);
forwarded!(nt_fs_control_file, NT_FS_CONTROL_FILE, NtFsControlFile, false;
    event: HANDLE, apc: Ptr, apc_context: Ptr, status: Ptr, code: u32, input: Ptr, input_length: u32, output: Ptr,
    output_length: u32);

/// Whether `NtSetInformationFile` with `class` changes the file: its times or attributes, allocation, end or valid
/// data length (`FileBasicInformation`, `FileAllocationInformation`, `FileEndOfFileInformation`,
/// `FileValidDataLengthInformation`).
fn changes_file(class: u32) -> bool {
    matches!(class, 4 | 19 | 20 | 39)
}

/// `NtSetInformationFile`: a completion port bound before the first write is bound to the copy too.
unsafe extern "system" fn nt_set_information_file(
    handle: HANDLE,
    status: Ptr,
    info: Ptr,
    length: u32,
    class: u32,
) -> NTSTATUS {
    if class == cow::FILE_COMPLETION_INFORMATION {
        unsafe { cow::note_completion(handle.0 as usize, info, length) };
    }
    unsafe { nt_set_information_file_on(handle, status, info, length, class) }
}

static NT_CREATE_SECTION: OnceLock<usize> = OnceLock::new();
type NtCreateSection = unsafe extern "system" fn(Ptr, u32, *const ObjectAttributes, Ptr, u32, u32, HANDLE) -> NTSTATUS;

/// `NtCreateSection`: a writable mapping of a file is a write (`PAGE_READWRITE`, `PAGE_EXECUTE_READWRITE`).
unsafe extern "system" fn nt_create_section(
    section: Ptr,
    access: u32,
    attributes: *const ObjectAttributes,
    size: Ptr,
    protection: u32,
    allocation: u32,
    file: HANDLE,
) -> NTSTATUS {
    let write = matches!(protection, 0x04 | 0x40);
    match cow::handle_for(file, write) {
        Ok(file) => unsafe {
            original::<NtCreateSection>(&NT_CREATE_SECTION)(
                section, access, attributes, size, protection, allocation, file,
            )
        },
        Err(status) => status,
    }
}
