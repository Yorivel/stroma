//! `StromaVFS.dll`, Stroma's virtual file system inside the game (docs/VFS.md, milestone 2).
//!
//! `stroma_vfs::launch` starts the game with this DLL as its first import, so it loads before any of the game's own
//! code. On load it reads the compiled index (`STROMA_VFS_INDEX`) and the game's folder (`STROMA_VFS_GAME`) and hooks
//! ntdll's file calls with `MinHook`: `NtCreateFile` and `NtOpenFile` (every Win32 way of opening a file ends there:
//! `CreateFileW`, the C runtime's `fopen`, Rust's `std::fs`), `NtQueryAttributesFile` and
//! `NtQueryFullAttributesFile` (`GetFileAttributes(Ex)W`), and `NtQueryInformationByName` (`GetFileInformationByName`,
//! which Python's `os.path.exists` uses on new versions of Windows). A full path inside the game's folder that a mod provides is
//! opened at the mod's file instead (a folder only mods have, at the first mod's folder); everything else goes through
//! untouched. Folders a mod adds to are listed from the index (milestone 3, [`listing`]): `NtQueryDirectoryFile(Ex)`,
//! with `NtClose` to forget their handles. The first open of each mod's file is written to the access log
//! (`STROMA_VFS_LOG`, milestone 4, `stroma_vfs::access`). What the game makes goes to `Game Output\`
//! (`STROMA_VFS_OUTPUT`, milestone 5, [`output`]); a file that exists, opened for writing, is copied there on the first
//! real write ([`cow`]: every call on a file handle passes through here for that). Without the variables (a program
//! started some other way) the DLL does nothing.
//!
//! Deletes and renames ([`deletes`]) put what a mod or the game has on the session's deleted list, which every lookup
//! checks first.
//!
//! Programs the game starts get the DLL too ([`child`], milestone 6).
//!
//! The game's exe loads the ASI mods ([`asi`]), as its entry point is called.
//!
//! A name relative to an open folder of the game's (`OBJECT_ATTRIBUTES.RootDirectory`, as Rust's `remove_dir_all`
//! uses) is resolved through that folder's path ([`listing::path_of`]); one relative to a folder no hook saw opened
//! (the process's current folder, opened with it) through the path the file system gives it ([`names::real_path`]).
//!
//! Still to come (VFS.md's milestones): renaming a folder the game or a mod has, the
//! review (5).
#![allow(non_snake_case)] // (the crate is named as the DLL is: StromaVFS)

mod arrive;
mod asi;
mod child;
mod cow;
mod deletes;
mod details;
mod hooks;
mod journal;
mod listing;
mod maps;
mod names;
mod output;
mod place;
mod rename;
mod short;
mod whole;

use std::collections::HashSet;
use std::ffi::c_void;
use std::io::Write as _;
use std::sync::{Mutex, OnceLock};

use hooks::{Hook, Need};
use stroma_vfs::launch::{GAME_VAR, INDEX_VAR, LOG_VAR, OUTPUT_VAR};
use stroma_vfs::stored::Stored;
use windows::core::{s, w, BOOL};
use windows::Win32::Foundation::{HANDLE, HINSTANCE, NTSTATUS};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, GetProcAddress};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

/// What the hooks need: the stored index (checked once, as the DLL starts) and the game's folder, without a trailing backslash: as an upcased
/// key (`name::key`) and as spelt.
pub(crate) struct State {
    index: Stored<'static>,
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
    /// Writes `path`'s first open, served from `layer`, to the session log (to disk at once: a crash keeps it).
    fn log_opened(&self, layer: u32, path: &str) {
        let Some(Ok(mut log)) = self.log.as_ref().map(Mutex::lock) else { return };
        if log.seen.insert(stroma_vfs::name::key(path)) {
            let _ = log.file.write_all(stroma_vfs::access::opened(layer, path).as_bytes());
        }
    }

    /// Writes `line` (one of `stroma_vfs::access`'s) to the session log.
    fn log(&self, line: &str) {
        let Some(Ok(mut log)) = self.log.as_ref().map(Mutex::lock) else { return };
        let _ = log.file.write_all(line.as_bytes());
    }
}

pub(crate) static STATE: OnceLock<State> = OnceLock::new();

/// The function the game's import table asks for: the DLL's work starts when it loads, so it does nothing.
#[unsafe(no_mangle)]
pub extern "C" fn StromaVFS() {}

/// Windows calls this as the DLL loads: the hooks go in then, before the game's code runs.
#[unsafe(no_mangle)]
pub extern "system" fn DllMain(module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        // (left changed, only a program that checks itself minds, and that one says so)
        let _ = stroma_vfs::inject::put_back();
        let mut path = [0u16; 1024];
        // SAFETY: `module` is this DLL, as Windows passes it; the buffer is a local.
        let length = unsafe { GetModuleFileNameW(Some(module.into()), &mut path) } as usize;
        let path = std::path::PathBuf::from(String::from_utf16_lossy(&path[..length]));
        if let Some(folder) = path.parent() {
            let _ = child::DLL_DIR.set(folder.to_path_buf());
        }
        start();
    }
    BOOL(1)
}

/// Tells the session log that the mods stay out of this program, and why.
fn give_up(why: &str) {
    if let Some(log) = std::env::var_os(LOG_VAR) {
        let lines = stroma_vfs::access::loader(false, why) + &stroma_vfs::access::step(0, 0, "");
        stroma_vfs::access::tell(std::path::Path::new(&log), &lines);
    }
}

/// Tells the session log that the file system is in this program, and which it is.
fn say_in(state: &State) {
    let program = std::env::current_exe().ok();
    let program = program.as_deref().and_then(std::path::Path::file_name).map(std::ffi::OsStr::to_string_lossy);
    state.log(&stroma_vfs::access::began(&program.unwrap_or_default()));
}

/// Reads the index and hooks the file calls (nothing when the variables aren't set, the index can't be read or a hook it needs
/// doesn't go in).
fn start() {
    let (Some(index), Some(game)) = (std::env::var_os(INDEX_VAR), std::env::var_os(GAME_VAR)) else { return };
    let bytes = match std::fs::read(&index) {
        Ok(bytes) => bytes,
        Err(e) => return give_up(&format!("the list of its mods' files can't be read, so it ran without them: {e}")),
    };
    // (kept for as long as the program runs)
    let Ok(stored) = Stored::new(bytes.leak()) else {
        return give_up("the list of its mods' files is damaged, so it ran without them: launch it from Stroma once");
    };
    let game = game.to_string_lossy();
    let game = game.trim_end_matches('\\');
    // (written long, so a launch given a short path still matches the long paths a program opens)
    let wide: Vec<u16> = game.encode_utf16().collect();
    let written_long = short::long_form(&wide).map(|long| String::from_utf16_lossy(&long));
    let game = written_long.as_deref().unwrap_or(game);
    let log = std::env::var_os(LOG_VAR)
        .and_then(|path| std::fs::OpenOptions::new().create(true).append(true).open(path).ok());
    if let Some(file) = stroma_vfs::made::changed(std::path::Path::new(&index), std::path::Path::new(game)) {
        return give_up(&format!(
            "the game was updated since Stroma prepared its mods ({file} changed), so it ran without them: launch it \
             from Stroma once"
        ));
    }
    let log = log.map(|file| Mutex::new(Log { file, seen: HashSet::new() }));
    let output = std::env::var_os(OUTPUT_VAR)
        .map(|o| o.to_string_lossy().trim_end_matches('\\').encode_utf16().collect::<Vec<u16>>())
        .filter(|o| !o.is_empty());
    let state = State {
        index: stored,
        game: stroma_vfs::name::key(game),
        game_path: game.encode_utf16().collect(),
        log,
        output,
    };
    if let Some(output) = &state.output {
        output::preload(std::path::Path::new(&String::from_utf16_lossy(output)), &session());
    }
    let own = own_place();
    // SAFETY: each detour has its function's exact signature, and goes through while `STATE` isn't set.
    let without = match unsafe { hooks(own.0.is_some()).and_then(|hooks| hooks::put_in(&hooks)) } {
        Ok(without) => without,
        Err(why) => {
            return give_up(&format!(
                "Windows or a security program kept Stroma from adding its mods, so it ran without them: {why}"
            ));
        }
    };
    dll_dir_on_path();
    say_in(&state); // (before the next, which may say already that all is in: who follows the log stops there)
    for what in &without {
        state.log(&stroma_vfs::access::loader(false, what));
    }
    asi::hook_first_call(game);
    if let Some(place) = &own.0 {
        names::set_own_path(place);
    }
    // (from here on the hooks do their work)
    if STATE.set(state).is_err() {
        return;
    }
    // (through the hooks: the folder may be there only through the mods)
    if let Some(dir) = own.1 {
        let _ = std::env::set_current_dir(dir);
    }
}

/// All the hooks, and what it means when one doesn't go in (`is_from_a_mod`: this program is a mod's, run as if in the
/// game's folder).
fn hooks(is_from_a_mod: bool) -> Result<Vec<Hook>, String> {
    // SAFETY: NUL-terminated names; both DLLs are in every program for as long as it runs.
    let module = |name| unsafe { GetModuleHandleW(name) }.map_err(|e| e.message());
    let (ntdll, kernelbase) = (module(w!("ntdll.dll"))?, module(w!("kernelbase.dll"))?);
    let of_ntdll = |name, detour, original, need| Hook { module: ntdll, name, detour, original, need };
    let of_windows =
        |name, detour, original, what| Hook { module: kernelbase, name, detour, original, need: Need::Without(what) };
    let started = "the programs it starts run without the mods' files";
    let from_mods = "programs that only mods have can't be started by their place in the game's folder";
    let named = "a program that asks for a mod file's full path gets its real place, and may not accept it";
    let beside = "a program of a mod's looks for its files beside its real place";
    let mut hooks = vec![
        of_windows(
            s!("CreateProcessInternalW"),
            child::create_process_internal_w as *mut c_void,
            &child::CREATE_PROCESS_INTERNAL_W,
            started,
        ),
        of_windows(
            s!("GetFinalPathNameByHandleW"),
            names::get_final_path_name_by_handle_w as *mut c_void,
            &names::GET_FINAL_PATH_NAME_BY_HANDLE_W,
            named,
        ),
        of_ntdll(
            s!("NtCreateUserProcess"),
            place::nt_create_user_process as *mut c_void,
            &place::NT_CREATE_USER_PROCESS,
            Need::Without(from_mods),
        ),
        of_ntdll(
            s!("NtQueryInformationByName"),
            nt_query_information_by_name as *mut c_void,
            &NT_QUERY_INFORMATION_BY_NAME,
            Need::WhereWindowsHasIt,
        ),
        of_ntdll(
            s!("NtQueryDirectoryFileEx"),
            nt_query_directory_file_ex as *mut c_void,
            &NT_QUERY_DIRECTORY_FILE_EX,
            Need::WhereWindowsHasIt,
        ),
    ];
    if is_from_a_mod {
        let (wide, ansi) = (names::get_module_file_name_w as *mut c_void, names::get_module_file_name_a as *mut c_void);
        hooks.push(of_windows(s!("GetModuleFileNameW"), wide, &names::GET_MODULE_FILE_NAME_W, beside));
        hooks.push(of_windows(s!("GetModuleFileNameA"), ansi, &names::GET_MODULE_FILE_NAME_A, beside));
    }
    let needed = by_name().into_iter().chain(on_handles());
    hooks.extend(needed.map(|(name, detour, original)| of_ntdll(name, detour, original, Need::Always)));
    // SAFETY: as above.
    if let Some(matcher) = unsafe { GetProcAddress(ntdll, s!("RtlIsNameInExpression")) } {
        let _ = listing::IS_NAME_IN_EXPRESSION.set(matcher as usize);
    }
    Ok(hooks)
}

/// A function of ntdll's, its detour and where its trampoline goes.
type Call = (windows::core::PCSTR, *mut c_void, &'static OnceLock<usize>);

/// The calls that open, ask for, list and close a file.
fn by_name() -> [Call; 6] {
    [
        (s!("NtCreateFile"), nt_create_file as *mut c_void, &NT_CREATE_FILE),
        (s!("NtOpenFile"), nt_open_file as *mut c_void, &NT_OPEN_FILE),
        (s!("NtQueryAttributesFile"), nt_query_attributes_file as *mut c_void, &NT_QUERY_ATTRIBUTES_FILE),
        (s!("NtQueryFullAttributesFile"), nt_query_full_attributes_file as *mut c_void, &NT_QUERY_FULL_ATTRIBUTES_FILE),
        (s!("NtQueryDirectoryFile"), nt_query_directory_file as *mut c_void, &NT_QUERY_DIRECTORY_FILE),
        (s!("NtClose"), nt_close as *mut c_void, &NT_CLOSE),
    ]
}

/// The calls on an open file.
fn on_handles() -> [Call; 11] {
    [
        (s!("NtReadFile"), nt_read_file as *mut c_void, &NT_READ_FILE),
        (s!("NtWriteFile"), nt_write_file as *mut c_void, &NT_WRITE_FILE),
        (s!("NtQueryInformationFile"), nt_query_information_file as *mut c_void, &NT_QUERY_INFORMATION_FILE),
        (s!("NtSetInformationFile"), nt_set_information_file as *mut c_void, &NT_SET_INFORMATION_FILE),
        (s!("NtFlushBuffersFile"), nt_flush_buffers_file as *mut c_void, &NT_FLUSH_BUFFERS_FILE),
        (s!("NtLockFile"), nt_lock_file as *mut c_void, &NT_LOCK_FILE),
        (s!("NtUnlockFile"), nt_unlock_file as *mut c_void, &NT_UNLOCK_FILE),
        (
            s!("NtQueryVolumeInformationFile"),
            nt_query_volume_information_file as *mut c_void,
            &NT_QUERY_VOLUME_INFORMATION_FILE,
        ),
        (s!("NtDeviceIoControlFile"), nt_device_io_control_file as *mut c_void, &NT_DEVICE_IO_CONTROL_FILE),
        (s!("NtFsControlFile"), nt_fs_control_file as *mut c_void, &NT_FS_CONTROL_FILE),
        (s!("NtCreateSection"), nt_create_section as *mut c_void, &NT_CREATE_SECTION),
    ]
}

/// The session this program is part of: the one of the program that started it, else a new one, which the programs it
/// starts inherit.
fn session() -> String {
    use stroma_vfs::launch::SESSION_VAR;
    std::env::var(SESSION_VAR).ok().filter(|session| !session.is_empty()).unwrap_or_else(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let session = format!("{}-{}", std::process::id(), now.as_nanos());
        std::env::set_var(SESSION_VAR, &session);
        session
    })
}

/// The DLL's folder first in `PATH`: a program the game starts finds the DLL its import table names, also when the
/// folder DLL loaded this one.
fn dll_dir_on_path() {
    let Some(dll_dir) = child::DLL_DIR.get() else { return };
    let path = std::env::var_os("PATH").unwrap_or_default();
    if !std::env::split_paths(&path).any(|p| p == *dll_dir) {
        let joined = std::env::join_paths(std::iter::once(dll_dir.clone()).chain(std::env::split_paths(&path)));
        if let Ok(joined) = joined {
            std::env::set_var("PATH", joined);
        }
    }
}

/// The place in the game's folder of a program started from a mod's (#56), and the folder in the game's that a program
/// starts in when that is there only through the mods: taken out of the environment (the programs it starts are themselves).
fn own_place() -> (Option<String>, Option<String>) {
    use stroma_vfs::launch::{DIR_VAR, SELF_VAR};
    let place = std::env::var(SELF_VAR).ok().filter(|p| !p.is_empty());
    let dir = std::env::var(DIR_VAR).ok().filter(|d| !d.is_empty());
    std::env::remove_var(SELF_VAR);
    std::env::remove_var(DIR_VAR);
    (place, dir)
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
pub(crate) struct Redirected {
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
    // SAFETY: null or a valid OBJECT_ATTRIBUTES (the caller's promise).
    let attributes = unsafe { attributes.as_ref()? };
    // SAFETY: a valid OBJECT_ATTRIBUTES' name is null or a UNICODE_STRING.
    let name = unsafe { attributes.object_name.as_ref()? };
    if name.buffer.is_null() {
        return None;
    }
    // SAFETY: a UNICODE_STRING's `length` bytes at its `buffer`, checked not null.
    let units = unsafe { std::slice::from_raw_parts(name.buffer, usize::from(name.length) / 2) };
    if !attributes.root_directory.is_null() {
        // (relative to an open folder: one of the game's that a hook saw opened, else one in the game's real folder)
        let root = attributes.root_directory as usize;
        let folder = listing::path_of(root).or_else(|| in_game(state, &names::real_path(root)?))?;
        let relative = String::from_utf16(units).ok()?;
        let relative = relative.trim_matches('\\');
        return Some(if relative.is_empty() { folder } else { stroma_vfs::name::join(&folder, relative) });
    }
    let path = units.strip_prefix(&NT_PREFIX[..])?;
    in_game(state, path)
}

/// The path in the game's folder that the full Win32 path `path` (`D:\...`) names, when it is inside it; a path with
/// 8.3 short parts is written long first (`short.rs`).
fn in_game(state: &State, path: &[u16]) -> Option<String> {
    if short::expanding() {
        return None;
    }
    let inside = |path: &[u16]| -> Option<String> {
        let game = &state.game;
        if path.len() < game.len() || path.get(game.len()).is_some_and(|&u| u != u16::from(b'\\')) {
            return None;
        }
        if stroma_vfs::name::key(&String::from_utf16_lossy(&path[..game.len()])) != *game {
            return None;
        }
        let inside = String::from_utf16(path.get(game.len() + 1..).unwrap_or_default()).ok()?;
        Some(inside.trim_end_matches('\\').to_owned())
    };
    inside(path).or_else(|| inside(&short::long_form(path)?))
}

/// What to open instead of `inside` (a path in the game's folder), as attributes like the caller's: what this session
/// made in `Game Output\`, else the mod's file (or folder only mods have).
fn redirect(state: &State, inside: &str, attributes: &ObjectAttributes) -> Option<Box<Redirected>> {
    if output::find(inside).is_some() {
        return redirected(attributes, in_output(state, inside)?, None);
    }
    let (source, layer) = match state.index.file(inside) {
        Some(hit) => (hit.source, Some(hit.layer)),
        None => (state.index.folder_source(inside)?, None),
    };
    redirected(attributes, source, layer)
}

/// Whether the file at the full Win32 path `path` is a mod's, as the game sees it.
fn from_a_mod(state: &State, path: &[u16]) -> bool {
    let inside = in_game(state, path);
    inside.is_some_and(|inside| state.index.file(&inside).is_some())
}

/// Whether the game gets the file at the full Win32 path `path` only through Stroma: a mod's, or one in `Game Output\`.
fn from_stroma(state: &State, path: &[u16]) -> bool {
    let is_made = |inside: &str| in_output(state, inside).is_some_and(|made| details::real_info(&made).is_some());
    from_a_mod(state, path) || in_game(state, path).is_some_and(|inside| is_made(&inside))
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
    if output::gone(path).is_some() {
        return None;
    }
    if let Some(made) = output::find(path) {
        return Some(made.dir);
    }
    if state.index.file(path).is_some() {
        return Some(false);
    }
    if state.index.has_folder(path) {
        return Some(true);
    }
    details::real_info(&listing::in_game(state, path)).map(|info| info.is_dir())
}

/// Attributes like the caller's, naming the real path `source` (and the layer it came from, when a mod's file).
pub(crate) fn redirected(
    attributes: &ObjectAttributes,
    source: Vec<u16>,
    layer: Option<u32>,
) -> Option<Box<Redirected>> {
    let mut buffer: Vec<u16> = NT_PREFIX.iter().copied().chain(source).collect();
    let length = u16::try_from(buffer.len() * 2).ok()?;
    let mut redirected = Box::new(Redirected {
        layer,
        attributes: ObjectAttributes {
            object_name: std::ptr::null_mut(),
            root_directory: std::ptr::null_mut(), // (the new name is a full path)
            ..*attributes
        },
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
static NT_QUERY_INFORMATION_BY_NAME: OnceLock<usize> = OnceLock::new();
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
type NtQueryInformationByName =
    unsafe extern "system" fn(*const ObjectAttributes, *mut c_void, *mut c_void, u32, u32) -> NTSTATUS;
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
pub(crate) unsafe fn original<F: Copy>(original: &OnceLock<usize>) -> F {
    // SAFETY: the caller's; a function pointer is a usize wide.
    unsafe { std::mem::transmute_copy(original.get().unwrap_unchecked()) }
}

/// Where `attributes` point in the game's folder (if they do), and the attributes to open instead (if a mod has it).
///
/// # Safety
/// As [`inside_game`].
unsafe fn resolve(attributes: *const ObjectAttributes) -> (Option<String>, Option<Box<Redirected>>) {
    let Some(state) = STATE.get() else { return (None, None) };
    // SAFETY: as `maps::redirect` asks: this function's own promise.
    if let Some(mapped) = unsafe { maps::redirect(attributes) } {
        // (a mapped folder's: opened in the one that takes its place, as it is; in the game's folder that is where the mods'
        // files are)
        // SAFETY: as `inside_game` asks: `redirected` made these attributes, name and all.
        let Some(inside) = (unsafe { inside_game(state, &raw const mapped.attributes) }) else {
            return (None, Some(mapped));
        };
        let of_mods =
            redirect(state, &inside, &mapped.attributes).or_else(|| from_game(state, &inside, &mapped.attributes));
        return (Some(inside), Some(of_mods.unwrap_or(mapped)));
    }
    // SAFETY: as `inside_game` asks: this function's own promise.
    let Some(inside) = (unsafe { inside_game(state, attributes) }) else { return (None, None) };
    // SAFETY: as above: null or valid.
    let redirected = unsafe { attributes.as_ref() }
        .and_then(|a| redirect(state, &inside, a).or_else(|| from_game(state, &inside, a)));
    (Some(inside), redirected)
}

/// The game's own `inside`, asked for relative to a folder that was opened elsewhere (one in `Game Output\`, or a
/// mod's): only the game's folder has it, so it is named in full. A program's current folder is such a handle, and
/// every relative name is opened against it.
///
/// Only what the game's folder has (or a folder of it that would hold it: the answer is then "no such file", not "no
/// such folder"). Anything else stays with the handle: a file another process wrote to `Game Output\` since this one
/// started, a file's stream, a file asked for by its number.
fn from_game(state: &State, inside: &str, attributes: &ObjectAttributes) -> Option<Box<Redirected>> {
    let root = attributes.root_directory as usize;
    if !names::is_named(root) || details::real_info(&in_output(state, inside)?).is_some() {
        return None;
    }
    let target = listing::in_game(state, inside);
    let in_its_folder = || {
        let parent = stroma_vfs::name::split(inside).0;
        listing::path_of(root).is_some_and(|folder| !stroma_vfs::name::compare(&folder, parent).is_eq())
            && details::real_info(&listing::in_game(state, parent)).is_some_and(|info| info.is_dir())
    };
    if details::real_info(&target).is_none() && !in_its_folder() {
        return None;
    }
    redirected(attributes, target, None)
}

/// The attributes to pass on: the redirected ones, or the caller's.
fn chosen(redirected: Option<&Redirected>, attributes: *const ObjectAttributes) -> *const ObjectAttributes {
    redirected.map_or(attributes, |r| &raw const r.attributes)
}

/// `handle` is a new one: what is remembered of an earlier handle with its number is forgotten (one can be closed past
/// `NtClose`: `DuplicateHandle` with `DUPLICATE_CLOSE_SOURCE`).
///
/// # Safety
/// `handle` points at the handle the open wrote, when `status` says it succeeded.
unsafe fn is_new(status: NTSTATUS, handle: *mut c_void) {
    if status.is_ok() {
        // SAFETY: the caller's promise.
        let handle = unsafe { handle.cast::<usize>().read() };
        listing::forget(handle);
        names::forget(handle);
        let _ = deletes::take(handle);
        if let Some(copy) = cow::forget(handle) {
            cow::close(copy);
        }
    }
}

/// After an open: logs a mod's file opened; remembers the handle when it is a folder a mod adds to, for its listing.
///
/// # Safety
/// `handle` points at the handle the open wrote.
unsafe fn opened(
    status: NTSTATUS,
    inside: Option<String>,
    redirected: Option<&Redirected>,
    options: u32,
    handle: *mut c_void,
) {
    let (Some(state), Some(inside)) = (STATE.get(), inside) else { return };
    if !status.is_ok() {
        return;
    }
    if redirected.is_some() {
        // SAFETY: the open succeeded, so it wrote the handle `handle` points at (the caller's promise).
        names::name(unsafe { handle.cast::<usize>().read() }, inside.clone());
    }
    if let Some(layer) = redirected.and_then(|r| r.layer) {
        state.log_opened(layer, &inside);
        return;
    }
    // (perhaps a folder: not opened as a file only, as `CreateFileW` opens every file; a file taken for one costs
    // nothing: it is never listed or opened from)
    let folder =
        options & FILE_DIRECTORY_FILE != 0 || options & FILE_NON_DIRECTORY_FILE == 0 || state.index.has_folder(&inside);
    if folder {
        // SAFETY: as above: the handle the successful open wrote.
        listing::track(unsafe { handle.cast::<usize>().read() }, inside);
    }
}

/// Whether folder `path`'s listing is answered from the index: a mod adds to it, or this session made or deleted
/// something in it, or it is in `Game Output\`, empty (that is the folder open then, not the game's). Else the real
/// folder's listing stands.
pub(crate) fn merged(state: &State, path: &str) -> bool {
    state.index.has_folder(path)
        || output::find(path).is_some()
        || !output::children(path).is_empty()
        || output::has_deleted_children(path)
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
    // SAFETY: `attributes` are the caller's to ntdll: null or a valid OBJECT_ATTRIBUTES, as `resolve` asks.
    let (inside, mut redirected) = unsafe { resolve(attributes) };
    let mut disposition = disposition;
    // SAFETY: as above.
    let made = match (STATE.get(), inside.as_deref(), unsafe { attributes.as_ref() }) {
        (Some(state), Some(path), Some(caller)) => match make(state, path, caller, disposition) {
            Ok(made) => made,
            Err(status) => return status,
        },
        _ => None,
    };
    let making = made.is_some();
    if let Some((into, attributes)) = made {
        (disposition, redirected) = (into, Some(attributes));
    } else if let Some(gone) = gone(inside.as_deref()) {
        return gone;
    }
    let plan = plan_open(inside.as_deref(), access, share, options, disposition, making);
    let (access, share, options) = (plan.access, plan.share, plan.options);
    let attributes = chosen(redirected.as_deref(), attributes);
    // SAFETY: the detour runs, so its trampoline is set, of this signature; the caller's arguments,
    // the attributes perhaps an equal-shaped copy that lives until the call returns.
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
        if let (Some(path), Some(state)) = (&inside, STATE.get()) {
            if output::add(path, options & FILE_DIRECTORY_FILE != 0) {
                state.log(&stroma_vfs::access::restored(path));
            }
        }
    }
    // SAFETY: `handle` is the caller's pointer the open writes its handle to.
    unsafe { is_new(result, handle) };
    // SAFETY: `handle` is the caller's pointer the open writes its handle to (both read it only after a success).
    unsafe { plan.track(result, handle) };
    // SAFETY: as above.
    unsafe { opened(result, inside, redirected.as_deref(), options, handle) };
    result
}

/// `NTSTATUS` values the hooks answer with themselves.
const STATUS_OBJECT_NAME_NOT_FOUND: NTSTATUS = NTSTATUS(0xC000_0034_u32.cast_signed());
const STATUS_OBJECT_NAME_COLLISION: NTSTATUS = NTSTATUS(0xC000_0035_u32.cast_signed());
const STATUS_OBJECT_PATH_NOT_FOUND: NTSTATUS = NTSTATUS(0xC000_003A_u32.cast_signed());
const STATUS_ACCESS_DENIED: NTSTATUS = NTSTATUS(0xC000_0022_u32.cast_signed());
const STATUS_DIRECTORY_NOT_EMPTY: NTSTATUS = NTSTATUS(0xC000_0101_u32.cast_signed());

/// What a lookup of `inside` answers when it was deleted this session (or a folder above it was).
fn gone(inside: Option<&str>) -> Option<NTSTATUS> {
    Some(match output::gone(inside?)? {
        output::Gone::Name => STATUS_OBJECT_NAME_NOT_FOUND,
        output::Gone::Path => STATUS_OBJECT_PATH_NOT_FOUND,
    })
}

/// What an open of a path in the game's folder passes on (rights, share mode, options), and what it remembers about
/// the handle: a write to copy first ([`cow`]), a delete or rename to keep off the real file ([`deletes`]).
struct OpenPlan {
    access: u32,
    share: u32,
    options: u32,
    cow: Option<cow::Cow>,
    doomed: Option<deletes::Doomed>,
}

/// The plan for an open of `inside` (when `making`, at its new place in `Game Output\`).
fn plan_open(inside: Option<&str>, access: u32, share: u32, options: u32, disposition: u32, making: bool) -> OpenPlan {
    let mut plan = OpenPlan { access, share, options, cow: None, doomed: None };
    let (Some(state), Some(path)) = (STATE.get(), inside) else { return plan };
    if path.is_empty() || state.output.is_none() {
        return plan;
    }
    plan.cow = copy_on_write(Some(path), access, share, options, disposition);
    if plan.cow.is_some() {
        (plan.access, plan.share) = (cow::read_only(access), cow::share(share));
    }
    if access & deletes::DELETE != 0 || options & cow::FILE_DELETE_ON_CLOSE != 0 {
        let real = making || output::find(path).is_some();
        if !real {
            // (reading its attributes kept: an open that asked only to delete still opens)
            plan.access = (plan.access & !deletes::DELETE) | FILE_READ_ATTRIBUTES;
            plan.options &= !cow::FILE_DELETE_ON_CLOSE;
        }
        let dir = if making { options & FILE_DIRECTORY_FILE != 0 } else { exists(state, path) == Some(true) };
        let pending = options & cow::FILE_DELETE_ON_CLOSE != 0;
        plan.doomed = Some(deletes::Doomed { path: path.to_owned(), dir, real, pending });
    }
    plan
}

impl OpenPlan {
    /// After the open: remembers the handle as planned.
    ///
    /// # Safety
    /// `handle` points at the handle the open wrote.
    unsafe fn track(self, result: NTSTATUS, handle: *mut c_void) {
        if !result.is_ok() || (self.cow.is_none() && self.doomed.is_none()) {
            return;
        }
        // SAFETY: the open succeeded, so it wrote the handle `handle` points at (this function's promise).
        let handle = unsafe { handle.cast::<usize>().read() };
        if let Some(cow) = self.cow {
            cow::track(handle, cow);
        }
        if let Some(doomed) = self.doomed {
            deletes::track(handle, doomed);
        }
    }
}

/// `NtCreateFile`'s options: a folder, not a folder.
const FILE_DIRECTORY_FILE: u32 = 1;
const FILE_NON_DIRECTORY_FILE: u32 = 0x40;
/// The access right to read attributes (what a stripped open keeps).
const FILE_READ_ATTRIBUTES: u32 = 0x80;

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
    let real = state.index.file(path).map_or_else(|| listing::in_game(state, path), |hit| hit.source);
    let output = in_output(state, "")?;
    let under = stroma_vfs::name::key(&String::from_utf16_lossy(&real));
    let mut folder = stroma_vfs::name::key(&String::from_utf16_lossy(&output));
    folder.push(u16::from(b'\\'));
    if under.starts_with(&folder) {
        return None; // (Game Output's own file, from an earlier session: written where it is)
    }
    Some(cow::Cow::new(path.to_owned(), real, in_output(state, path)?, access, share, options))
}

/// The disposition and attributes to make something in `Game Output\` with, when an open does.
type Made = Option<(u32, Box<Redirected>)>;

/// When an open with `disposition` makes `path` (new, or a file replaced whole: [`output::plan`]): the disposition and
/// attributes to make it in `Game Output\` with, its folder made there first. None: the usual lookup. An error when it
/// can't be made there: the open fails, and never makes or empties the file in the game's folder instead.
fn make(state: &State, path: &str, caller: &ObjectAttributes, disposition: u32) -> Result<Made, NTSTATUS> {
    let Some(target) = in_output(state, path).filter(|_| !path.is_empty()) else { return Ok(None) };
    let output::Plan::Make(into) = output::plan(disposition, exists(state, path)) else { return Ok(None) };
    let parent = stroma_vfs::name::split(path).0;
    if exists(state, parent) != Some(true) {
        return Err(STATUS_OBJECT_PATH_NOT_FOUND);
    }
    let folder = in_output(state, parent).ok_or(STATUS_ACCESS_DENIED)?;
    std::fs::create_dir_all(String::from_utf16_lossy(&folder)).map_err(|_| STATUS_ACCESS_DENIED)?;
    let attributes = redirected(caller, target, None).ok_or(STATUS_ACCESS_DENIED)?;
    Ok(Some((into, attributes)))
}

unsafe extern "system" fn nt_open_file(
    handle: *mut c_void,
    access: u32,
    attributes: *const ObjectAttributes,
    status: *mut c_void,
    share: u32,
    options: u32,
) -> NTSTATUS {
    // SAFETY: the caller's attributes to ntdll, as `resolve` asks.
    let (inside, redirected) = unsafe { resolve(attributes) };
    if let Some(gone) = gone(inside.as_deref()) {
        return gone;
    }
    let attributes = chosen(redirected.as_deref(), attributes);
    let plan = plan_open(inside.as_deref(), access, share, options, output::FILE_OPEN, false);
    let (access, share, options) = (plan.access, plan.share, plan.options);
    // SAFETY: the detour runs, so its trampoline is set, of this signature; the caller's arguments.
    let result = unsafe { original::<NtOpenFile>(&NT_OPEN_FILE)(handle, access, attributes, status, share, options) };
    // SAFETY: `handle` is the caller's pointer the open writes its handle to.
    unsafe { is_new(result, handle) };
    // SAFETY: as in `nt_create_file`: the caller's pointer for the handle, read only after a success.
    unsafe { plan.track(result, handle) };
    // SAFETY: as above.
    unsafe { opened(result, inside, redirected.as_deref(), options, handle) };
    result
}

unsafe extern "system" fn nt_query_attributes_file(attributes: *const ObjectAttributes, info: *mut c_void) -> NTSTATUS {
    // SAFETY: the caller's attributes to ntdll, as `resolve` asks.
    let (inside, redirected) = unsafe { resolve(attributes) };
    if let Some(gone) = gone(inside.as_deref()) {
        return gone;
    }
    // SAFETY: the detour runs, so its trampoline is set, of this signature; the caller's arguments.
    unsafe { original::<NtQueryAttributes>(&NT_QUERY_ATTRIBUTES_FILE)(chosen(redirected.as_deref(), attributes), info) }
}

unsafe extern "system" fn nt_query_full_attributes_file(
    attributes: *const ObjectAttributes,
    info: *mut c_void,
) -> NTSTATUS {
    // SAFETY: the caller's attributes to ntdll, as `resolve` asks.
    let (inside, redirected) = unsafe { resolve(attributes) };
    if let Some(gone) = gone(inside.as_deref()) {
        return gone;
    }
    let attributes = chosen(redirected.as_deref(), attributes);
    // SAFETY: the detour runs, so its trampoline is set, of this signature; the caller's arguments.
    unsafe { original::<NtQueryAttributes>(&NT_QUERY_FULL_ATTRIBUTES_FILE)(attributes, info) }
}

unsafe extern "system" fn nt_query_information_by_name(
    attributes: *const ObjectAttributes,
    status: *mut c_void,
    info: *mut c_void,
    length: u32,
    class: u32,
) -> NTSTATUS {
    // SAFETY: the caller's attributes to ntdll, as `resolve` asks.
    let (inside, redirected) = unsafe { resolve(attributes) };
    if let Some(gone) = gone(inside.as_deref()) {
        return gone;
    }
    let attributes = chosen(redirected.as_deref(), attributes);
    // SAFETY: the detour runs, so its trampoline is set, of this signature; the caller's arguments.
    unsafe {
        original::<NtQueryInformationByName>(&NT_QUERY_INFORMATION_BY_NAME)(attributes, status, info, length, class)
    }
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
    // SAFETY: the detour runs, so its trampoline is set, of this signature; the caller's arguments.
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
    // SAFETY: the detour runs, so its trampoline is set, of this signature; the caller's arguments.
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
    names::forget(handle.0 as usize);
    // SAFETY: this detour runs, so its hook is enabled and the trampoline set; NtClose's signature.
    let close = unsafe { original::<NtClose>(&NT_CLOSE) };
    if let Some(copy) = cow::forget(handle.0 as usize) {
        cow::close(copy);
    }
    if let (Some(doomed), Some(state)) = (deletes::take(handle.0 as usize), STATE.get()) {
        if doomed.pending {
            // (a copy made by a write is ours: deleted for real; a handle at its real place deletes itself)
            if !doomed.real && output::find(&doomed.path).is_some() {
                if let Some(copy) = in_output(state, &doomed.path) {
                    let _ = std::fs::remove_file(String::from_utf16_lossy(&copy));
                }
            }
            output::delete(&doomed.path);
            state.log(&stroma_vfs::access::deleted(&doomed.path));
        }
    }
    // SAFETY: the caller's handle, closed as asked.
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
                // SAFETY: the detour runs, so its hook is enabled and the trampoline set, of `$type`; the caller's
                // arguments, the handle perhaps the copy's (an open handle of ours to the same kind of file).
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
forwarded!(nt_flush_buffers_file_on, NT_FLUSH_BUFFERS_FILE, NtFlushBuffersFile, false; status: Ptr);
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

/// `NtFlushBuffersFile`: a file made for this start alone isn't forced onto the disk ([`maps::made_for_this_start`]).
unsafe extern "system" fn nt_flush_buffers_file(handle: HANDLE, status: Ptr) -> NTSTATUS {
    if maps::made_for_this_start(handle.0 as usize) {
        // SAFETY: the caller's `status`: null or an IO_STATUS_BLOCK.
        return unsafe { succeeded(status) };
    }
    // SAFETY: the caller's arguments, passed on.
    unsafe { nt_flush_buffers_file_on(handle, status) }
}

/// Whether `NtSetInformationFile` with `class` changes the file: its times or attributes, allocation, end or valid
/// data length (`FileBasicInformation`, `FileAllocationInformation`, `FileEndOfFileInformation`,
/// `FileValidDataLengthInformation`).
fn changes_file(class: u32) -> bool {
    matches!(class, 4 | 19 | 20 | 39)
}

/// `NtSetInformationFile`: a completion port bound before the first write is bound to the copy too; a rename into a
/// mapped folder goes to the folder that takes its place (`maps`), one into the game's folder to `Game Output\`
/// (`arrive`; a hard link too).
unsafe extern "system" fn nt_set_information_file(
    handle: HANDLE,
    status: Ptr,
    info: Ptr,
    length: u32,
    class: u32,
) -> NTSTATUS {
    let mut remapped = None;
    if matches!(class, 10 | 65) && !info.is_null() && STATE.get().is_some() {
        // SAFETY: `info` is the caller's, `length` readable bytes (NtSetInformationFile's contract).
        let bytes = unsafe { std::slice::from_raw_parts(info.cast::<u8>(), length as usize) };
        remapped = maps::rename_info(bytes);
    }
    let (info, length) = match remapped.as_mut() {
        Some(new) => (new.as_mut_ptr().cast(), u32::try_from(new.len()).unwrap_or(length)),
        None => (info, length),
    };
    if class == cow::FILE_COMPLETION_INFORMATION {
        // SAFETY: `info` is the caller's, `length` readable bytes (NtSetInformationFile's contract).
        unsafe { cow::note_completion(handle.0 as usize, info, length) };
    }
    if let (Some(state), 10 | 11 | 65 | 72, false) = (STATE.get(), class, info.is_null()) {
        // SAFETY: as above.
        let bytes = unsafe { std::slice::from_raw_parts(info.cast::<u8>(), length as usize) };
        let answer = rename::Rename::read(bytes).and_then(|asked| {
            if matches!(class, 11 | 72) {
                // SAFETY: the caller's open handle and IO_STATUS_BLOCK.
                unsafe { arrive::linked(state, handle, &asked, status, class) }
            } else if deletes::get(handle.0 as usize).is_none() {
                // SAFETY: as above.
                unsafe { arrive::moved(state, handle, &asked, status, class) }
            } else {
                None // (from the game's folder: below)
            }
        });
        if let Some(answer) = answer {
            return answer;
        }
    }
    if let (Some(doomed), Some(state)) = (deletes::get(handle.0 as usize), STATE.get()) {
        let answer = match class {
            // SAFETY: as above: `info` holds `length` readable bytes; `status` is the caller's IO_STATUS_BLOCK.
            13 | 64 => unsafe { set_delete(state, handle, &doomed, status, info, length, class) },
            // SAFETY: as above.
            10 | 65 => unsafe { rename(state, handle, &doomed, status, info, length, class) },
            _ => None,
        };
        if let Some(answer) = answer {
            return answer;
        }
    }
    // SAFETY: the caller's arguments as they came.
    unsafe { nt_set_information_file_on(handle, status, info, length, class) }
}

/// Writes a successful `IO_STATUS_BLOCK` (status 0, nothing returned).
///
/// # Safety
/// `status` is null or points at an `IO_STATUS_BLOCK`.
unsafe fn succeeded(status: Ptr) -> NTSTATUS {
    if !status.is_null() {
        // SAFETY: not null, so an IO_STATUS_BLOCK (this function's promise): a status and a count, two words.
        unsafe { status.cast::<[usize; 2]>().write_unaligned([0, 0]) };
    }
    NTSTATUS(0)
}

/// `FileDispositionInformation(Ex)` on a tracked handle: the delete is noted, done when the handle closes. A folder
/// must be empty as the game sees it. A handle at its real place (in `Game Output\`) is passed on as well.
///
/// # Safety
/// `info` points at `length` readable bytes.
unsafe fn set_delete(
    state: &State,
    handle: HANDLE,
    doomed: &deletes::Doomed,
    status: Ptr,
    info: Ptr,
    length: u32,
    class: u32,
) -> Option<NTSTATUS> {
    if length == 0 {
        return None;
    }
    // (FileDispositionInformation: a BOOLEAN; FileDispositionInformationEx: flags, FILE_DISPOSITION_DELETE = 1)
    let delete = if class == 13 {
        // SAFETY: `length` (not 0) readable bytes at `info`: the first.
        unsafe { info.cast::<u8>().read() != 0 }
    } else {
        // SAFETY: four readable bytes, `length` checked.
        length >= 4 && unsafe { info.cast::<u32>().read_unaligned() } & 1 != 0
    };
    if delete && doomed.dir && !folder_is_empty(state, &doomed.path) {
        return Some(STATUS_DIRECTORY_NOT_EMPTY);
    }
    let real = cow::handle_for(handle, false).ok().filter(|h| doomed.real || *h != handle);
    let answer = match real {
        // SAFETY: the hook on NtSetInformationFile runs (this is called from it), so its trampoline is set; the
        // caller's arguments, on the real file's handle.
        Some(real) => unsafe {
            original::<NtSetInformationFile>(&NT_SET_INFORMATION_FILE)(real, status, info, length, class)
        },
        // SAFETY: the caller's `status`: null or an IO_STATUS_BLOCK.
        None => unsafe { succeeded(status) },
    };
    if answer.is_ok() {
        deletes::set_pending(handle.0 as usize, delete);
    }
    Some(answer)
}

/// Whether folder `path` (in the game's folder) has nothing in it, as the game sees it.
fn folder_is_empty(state: &State, path: &str) -> bool {
    let folder = String::from_utf16_lossy(&listing::in_game(state, path));
    // (read through the hooks: the listing the game would get)
    std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none())
}

/// `FileRenameInformation(Ex)` on a tracked handle. Into the game's folder: a file this session made (or copied on
/// a write) is moved for real inside `Game Output\`; a mod's or the game's is copied there under its new name; either
/// way the old name goes on the deleted list. Out of the game's folder: moved for real, or copied. Renaming a folder a
/// mod or the game has is refused for now.
///
/// # Safety
/// `info` points at `length` readable bytes.
#[allow(clippy::too_many_arguments)]
unsafe fn rename(
    state: &State,
    handle: HANDLE,
    doomed: &deletes::Doomed,
    status: Ptr,
    info: Ptr,
    length: u32,
    class: u32,
) -> Option<NTSTATUS> {
    // SAFETY: `length` readable bytes at `info` (this function's promise), only read while the call lasts.
    let bytes = unsafe { std::slice::from_raw_parts(info.cast::<u8>(), length as usize) };
    let asked = rename::Rename::read(bytes)?;
    let (replace, target) = (asked.replaces(class), rename_target(state, Some(&doomed.path), &asked));
    let real = cow::handle_for(handle, false).ok().filter(|h| doomed.real || *h != handle);
    let source_made = real.is_some();
    match target {
        Target::Unknown => Some(STATUS_ACCESS_DENIED),
        Target::Inside(to) => {
            let parent = stroma_vfs::name::split(&to).0;
            if exists(state, parent) != Some(true) {
                return Some(STATUS_OBJECT_PATH_NOT_FOUND);
            }
            match exists(state, &to) {
                Some(true) => return Some(STATUS_ACCESS_DENIED),
                Some(false) if !replace => return Some(STATUS_OBJECT_NAME_COLLISION),
                _ => {}
            }
            if doomed.dir && !source_made {
                return Some(STATUS_ACCESS_DENIED);
            }
            let destination = in_output(state, &to)?;
            std::fs::create_dir_all(String::from_utf16_lossy(&in_output(state, parent)?)).ok()?;
            let answer = if let Some(real) = real {
                // SAFETY: `real` is the open handle `handle_for` gave; `status` the caller's IO_STATUS_BLOCK.
                unsafe { rename_real(real, &asked, &destination, status, class)? }
            } else {
                let source = source_of(state, &doomed.path);
                // SAFETY: the caller's `status`: null or an IO_STATUS_BLOCK.
                unsafe { arrive::copied(&source, &String::from_utf16_lossy(&destination), replace, status) }
            };
            if answer.is_ok() {
                output::moved(&doomed.path, &to);
                output::delete(&doomed.path);
                state.log(&stroma_vfs::access::deleted(&doomed.path));
                if output::add(&to, doomed.dir) {
                    state.log(&stroma_vfs::access::restored(&to));
                }
                deletes::moved(handle.0 as usize, to);
            }
            Some(answer)
        }
        Target::Outside(to) => {
            let answer = match real {
                // SAFETY: as in `set_delete`: the trampoline is set; the caller's arguments, on the real handle.
                Some(real) => unsafe {
                    original::<NtSetInformationFile>(&NT_SET_INFORMATION_FILE)(real, status, info, length, class)
                },
                None if doomed.dir => STATUS_ACCESS_DENIED,
                None if !replace && std::path::Path::new(&to).exists() => STATUS_OBJECT_NAME_COLLISION,
                // SAFETY: as above: null or an IO_STATUS_BLOCK.
                None => unsafe { arrive::copied(&source_of(state, &doomed.path), &to, replace, status) },
            };
            if answer.is_ok() {
                output::delete(&doomed.path);
                state.log(&stroma_vfs::access::deleted(&doomed.path));
            }
            Some(answer)
        }
    }
}

/// Where `asked` sends the file at `from` (its path in the game's folder, when it is in it).
fn rename_target(state: &State, from: Option<&str>, asked: &rename::Rename) -> Target {
    if let Some(full) = asked.full() {
        return match in_game(state, &full) {
            Some(inside) => Target::Inside(inside),
            None => Target::Outside(String::from_utf16_lossy(&full)),
        };
    }
    match from {
        Some(from) if asked.is_name_alone() => {
            let (folder, _) = stroma_vfs::name::split(from);
            Target::Inside(stroma_vfs::name::join(folder, &String::from_utf16_lossy(&asked.name)))
        }
        _ => Target::Unknown,
    }
}

/// Renames the file `real` has open (made this session, in `Game Output\`) for real, to `destination`, with the
/// caller's flags (`asked`).
///
/// # Safety
/// `real` is an open file handle; `status` an `IO_STATUS_BLOCK`.
unsafe fn rename_real(
    real: HANDLE,
    asked: &rename::Rename,
    destination: &[u16],
    status: Ptr,
    class: u32,
) -> Option<NTSTATUS> {
    let mut moved = asked.to(NT_PREFIX.iter().chain(destination).copied())?;
    let length = u32::try_from(moved.len()).ok()?;
    // SAFETY: the trampoline is set (a hook on NtSetInformationFile runs); `real` an open handle and `status` an
    // IO_STATUS_BLOCK (this function's promise); `moved` is ours, `length` bytes, alive for the call.
    Some(unsafe {
        original::<NtSetInformationFile>(&NT_SET_INFORMATION_FILE)(
            real,
            status,
            moved.as_mut_ptr().cast(),
            length,
            class,
        )
    })
}

/// Where a rename sends a file: a path in the game's folder, or a real path outside it.
enum Target {
    Inside(String),
    Outside(String),
    /// It can't be told: a name in the same folder outside the game's, or relative to a handle without a path.
    Unknown,
}

/// The real file the game sees at `path` (in the game's folder): what this session made, a mod's, or the game's.
fn source_of(state: &State, path: &str) -> Vec<u16> {
    if output::find(path).is_some() {
        if let Some(made) = in_output(state, path) {
            return made;
        }
    }
    state.index.file(path).map_or_else(|| listing::in_game(state, path), |hit| hit.source)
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
        // SAFETY: this detour runs, so its hook is enabled and the trampoline set, of this signature; the caller's
        // arguments, the file perhaps the copy's handle.
        Ok(file) => unsafe {
            original::<NtCreateSection>(&NT_CREATE_SECTION)(
                section, access, attributes, size, protection, allocation, file,
            )
        },
        Err(status) => status,
    }
}
