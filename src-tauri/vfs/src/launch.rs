//! Starting a game with the virtual file system's DLL in it (docs/VFS.md): the program is created paused, the DLL is
//! put into it ([`crate::inject`]), then it runs. Nothing on disk changes.
//!
//! The DLL reads where its index is, which folder is the game's and where to write its access log from the
//! environment ([`INDEX_VAR`], [`GAME_VAR`], [`LOG_VAR`], [`OUTPUT_VAR`]). 64-bit and 32-bit games ([`Machine`]): the
//! DLL must be the game's kind, so Stroma carries one of each. Both lie in one folder under names of their own
//! ([`Machine::dll`]), which goes first in the program's `PATH`: a program's child of the other kind finds its own.
#![allow(unsafe_code)] // (Win32 process and memory calls; each block says why it is sound)

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::Path;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, OpenProcess, ResumeThread, TerminateProcess, WaitForSingleObject,
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, INFINITE, PROCESS_CREATION_FLAGS,
    PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, STARTUPINFOW,
};

/// The function the import asks of it (it does nothing: the DLL's work starts when it loads).
pub const EXPORT: &str = "StromaVFS";
/// The environment variable with the stored index's path.
pub const INDEX_VAR: &str = "STROMA_VFS_INDEX";
/// The environment variable with the game's folder.
pub const GAME_VAR: &str = "STROMA_VFS_GAME";
/// The environment variable with the access log's path ([`crate::access`]).
pub const LOG_VAR: &str = "STROMA_VFS_LOG";
/// The environment variable with `Game Output\`'s path: where what the game makes goes.
pub const OUTPUT_VAR: &str = "STROMA_VFS_OUTPUT";
/// The environment variable naming the exe that loads the ASI mods in its folder (a path in the game's folder,
/// `bin64\CrimsonDesert.exe`; programs it starts inherit it but load nothing).
pub const ASI_EXE_VAR: &str = "STROMA_VFS_ASI_EXE";

/// The environment variable naming the game plugin's loader, a DLL [`ASI_EXE_VAR`]'s exe loads before the ASI mods.
pub const LOADER_VAR: &str = "STROMA_VFS_LOADER";

/// The environment variable naming the store's overlay, a DLL [`ASI_EXE_VAR`]'s exe loads before anything of the mods',
/// where the store has it when it starts the game itself. Left to the game, it comes after `ReShade` and both hook the
/// same Direct3D calls: Cyberpunk 2077 crashed at every start (2026-12-21).
pub const OVERLAY_VAR: &str = "STROMA_VFS_OVERLAY";

/// The environment variable naming a program's place in the game's folder when it was started from a mod's (a tool
/// whose files go into the game, #56): it answers that as its own path. The DLL takes it out of the environment as it
/// starts, so the programs it starts don't inherit it.
pub const SELF_VAR: &str = "STROMA_VFS_SELF";
/// The environment variable naming the folder such a program starts in, in the game's folder (it may be there only
/// through the mods, so it can't be the folder it is created in). Taken out as [`SELF_VAR`] is.
pub const DIR_VAR: &str = "STROMA_VFS_DIR";

/// The environment variable mapping folders outside the game's onto others (#74: a profile's own saves and settings):
/// what a program opens in such a folder, or under it, it opens in the other instead, which takes its place whole (no
/// merging, no copy on write). Written by [`folders_value`], read by [`folders`]. Programs started through the VFS
/// inherit it.
pub const FOLDERS_VAR: &str = "STROMA_VFS_FOLDERS";

/// The environment variable naming the session: the DLL of its first program sets it, and the programs that one starts
/// inherit it, so they know of each other's changes. Never passed on by a launch, which begins a new one.
pub const SESSION_VAR: &str = "STROMA_VFS_SESSION";

/// A folder or file mapped onto another ([`FOLDERS_VAR`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    /// The real one, a full path.
    pub from: String,
    /// The one that takes its place.
    pub to: String,
    /// It is a file: the files beside it whose names go on from its name (`a.json.tmp` for `a.json`: what a program
    /// writes first and renames to it) are mapped with it, so they are on the same drive as it.
    pub file: bool,
}

/// [`FOLDERS_VAR`]'s value for `maps`: `from>to`, a file's `from*>to`, `|` between them, as no path can hold any.
pub fn folders_value(maps: &[Mapping]) -> OsString {
    let pair = |m: &Mapping| format!("{}{}>{}", m.from.trim_end_matches('\\'), if m.file { "*" } else { "" }, m.to);
    maps.iter().map(pair).collect::<Vec<_>>().join("|").into()
}

/// What [`FOLDERS_VAR`]'s `value` maps; a part that isn't a pair of full paths is left out.
pub fn folders(value: &str) -> Vec<Mapping> {
    let full = |path: &str| path.len() > 2 && path.as_bytes()[1] == b':';
    value
        .split('|')
        .filter_map(|pair| pair.split_once('>'))
        .map(|(from, to)| {
            let (from, file) = from.strip_suffix('*').map_or((from, false), |from| (from, true));
            let trim = |path: &str| path.trim_end_matches('\\').to_owned();
            Mapping { from: trim(from), to: trim(to), file }
        })
        .filter(|m| full(&m.from) && full(&m.to))
        .collect()
}

/// What the DLL is told: where it is, the stored index, the game's folder, the access log and `Game Output\`.
#[derive(Debug, Clone, Copy)]
pub struct Vfs<'a> {
    /// The folder the DLLs and their loaders are in.
    pub dll_dir: &'a Path,
    /// The stored index.
    pub index: &'a Path,
    /// The game's folder.
    pub game: &'a Path,
    /// The access log (appended to; made when missing).
    pub log: &'a Path,
    /// `Game Output\`: what the game makes goes there.
    pub output: &'a Path,
    /// The exe that loads the ASI mods in its folder (a path in the game's folder), if the game has them.
    pub asi_exe: Option<&'a OsStr>,
}

/// The first `N` bytes of the PE header of the program `exe`.
fn header<const N: usize>(exe: &Path) -> io::Result<[u8; N]> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(exe)?;
    let mut dos = [0u8; 0x40];
    file.read_exact(&mut dos)?;
    let nt = u32::from_le_bytes([dos[0x3C], dos[0x3D], dos[0x3E], dos[0x3F]]);
    let mut head = [0u8; N];
    file.seek(SeekFrom::Start(u64::from(nt)))?;
    file.read_exact(&mut head)?;
    if dos[..2] != *b"MZ" || head[..4] != *b"PE\0\0" {
        return Err(io::Error::other("not a Windows program"));
    }
    Ok(head)
}

/// Whether `exe` is a console program (its PE header's `Subsystem`), not one with windows of its own.
///
/// # Errors
/// It can't be read, or isn't a Windows program.
pub fn is_console(exe: &Path) -> io::Result<bool> {
    const CONSOLE: u16 = 3;
    // (at the same place in a 64-bit and a 32-bit program)
    let head: [u8; 0x5E] = header(exe)?;
    Ok(u16::from_le_bytes([head[0x5C], head[0x5D]]) == CONSOLE)
}

/// What kind of code a program is (its PE header's `Machine`): the DLL put into it must be the same kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    /// 64-bit (x64, PE32+).
    X64,
    /// 32-bit (x86, PE32): The Witcher's and other older games' exes.
    X86,
}

impl Machine {
    /// This program's own kind (the DLL's, for the programs a game starts).
    pub const OWN: Self = if cfg!(target_pointer_width = "64") { Self::X64 } else { Self::X86 };

    pub(crate) fn from_header(machine: u16) -> Option<Self> {
        match machine {
            0x8664 => Some(Self::X64),
            0x14C => Some(Self::X86),
            _ => None,
        }
    }

    /// What kind `exe` is, read from its file's header.
    ///
    /// # Errors
    /// It can't be read, or isn't a Windows program of a kind Stroma has a DLL for.
    pub fn of_exe(exe: &Path) -> io::Result<Self> {
        let head: [u8; 6] = header(exe)?;
        Self::from_header(u16::from_le_bytes([head[4], head[5]]))
            .ok_or_else(|| io::Error::other("neither a 64-bit nor a 32-bit Windows program"))
    }

    /// The DLL's file name for it, as the import names it.
    pub const fn dll(self) -> &'static str {
        match self {
            Self::X64 => "StromaVFS.dll",
            Self::X86 => "StromaVFS.x86.dll",
        }
    }

    /// The loader's file name for it (crate `stroma-vfs-load`), beside the DLL.
    pub const fn loader(self) -> &'static str {
        match self {
            Self::X64 => "StromaLoad.exe",
            Self::X86 => "StromaLoad.x86.exe",
        }
    }

    /// The size of its pointers, and so of an import thunk.
    pub(crate) const fn pointer(self) -> usize {
        match self {
            Self::X64 => 8,
            Self::X86 => 4,
        }
    }

    /// Where the data directories start in its optional header.
    pub(crate) const fn directories(self) -> usize {
        match self {
            Self::X64 => 112,
            Self::X86 => 96,
        }
    }

    /// Where `DependentLoadFlags` is in its load configuration (`IMAGE_LOAD_CONFIG_DIRECTORY64` / `...32`).
    pub(crate) const fn dependent_load_flags(self) -> usize {
        match self {
            Self::X64 => 0x4E,
            Self::X86 => 0x36,
        }
    }
}

/// A process started with the DLL.
#[derive(Debug)]
pub struct Process {
    handle: HANDLE,
    /// Its id.
    pub pid: u32,
}

// SAFETY: a process handle may be used from any thread.
unsafe impl Send for Process {}

impl Process {
    /// Waits until it ends; its exit code.
    ///
    /// # Errors
    /// Windows can't wait for it or read its exit code.
    pub fn wait(&self) -> io::Result<u32> {
        // SAFETY: the handle is ours until dropped.
        unsafe {
            if WaitForSingleObject(self.handle, INFINITE) != WAIT_OBJECT_0 {
                return Err(io::Error::last_os_error());
            }
            let mut code = 0;
            GetExitCodeProcess(self.handle, &raw mut code).map_err(io::Error::other)?;
            Ok(code)
        }
    }

    /// The process of an exe called `name` that this one started and that still runs: a loader's game. Also once this
    /// one has ended: its id stays its own while its handle is open.
    pub fn started(&self, name: &OsStr) -> Option<Self> {
        let mut entry = PROCESSENTRY32W {
            dwSize: u32::try_from(std::mem::size_of::<PROCESSENTRY32W>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: the snapshot's handle is closed once, here; the entry is an initialised local of the size it says.
        let pid = unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
            let mut more = Process32FirstW(snapshot, &raw mut entry).is_ok();
            let mut found = None;
            while more && found.is_none() {
                let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                let exe = OsString::from_wide(&entry.szExeFile[..end]);
                if entry.th32ParentProcessID == self.pid && exe.eq_ignore_ascii_case(name) {
                    found = Some(entry.th32ProcessID);
                }
                more = Process32NextW(snapshot, &raw mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
            found?
        };
        // SAFETY: a plain call; the handle is closed when the process is dropped.
        let handle =
            unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        Some(Self { handle, pid })
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: closed once, here.
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

/// Starts `exe` with `args` in `dir`, the DLL put into it as `vfs` says; its environment is this program's and `vars`.
///
/// # Errors
/// The exe can't be started, isn't a program of a kind Stroma has a DLL for, or its memory can't be read or written
/// (it is then ended).
pub fn launch(exe: &Path, args: &[&OsStr], dir: &Path, vars: &[(&str, &str)], vfs: &Vfs) -> io::Result<Process> {
    with_vfs(exe, args, dir, vars, vfs, PROCESS_CREATION_FLAGS::default())
}

/// [`launch`] for a game: a loader that is a console program (SKSE's) opens no window for its few moments.
///
/// # Errors
/// As [`launch`].
pub fn launch_game(exe: &Path, args: &[&OsStr], dir: &Path, vars: &[(&str, &str)], vfs: &Vfs) -> io::Result<Process> {
    with_vfs(exe, args, dir, vars, vfs, CREATE_NO_WINDOW)
}

fn with_vfs(
    exe: &Path,
    args: &[&OsStr],
    dir: &Path,
    vars: &[(&str, &str)],
    vfs: &Vfs,
    flags: PROCESS_CREATION_FLAGS,
) -> io::Result<Process> {
    Machine::of_exe(exe)?; // (said before anything runs)
    let inherited = inherited(vars);
    let environment =
        environment_block(inherited.chain(vars.iter().map(|(var, value)| (var.into(), value.into()))), vfs);
    create((exe, place_in(vars)), args, dir, &environment, Some(vfs.dll_dir), flags)
}

/// Starts `exe` with `args` in `dir` as it is, its environment this program's and `vars`: a game whose folder DLL
/// starts the virtual file system in it (nothing of the exe changed, which a DRM wrapper checks). No console window, as in
/// [`launch_game`].
///
/// # Errors
/// The exe can't be started.
pub fn start(exe: &Path, args: &[&OsStr], dir: &Path, vars: &[(&str, &str)]) -> io::Result<Process> {
    let inherited = inherited(vars);
    let mut environment = Vec::new();
    for (k, v) in inherited.chain(vars.iter().map(|(var, value)| (var.into(), value.into()))) {
        environment.extend(k.encode_wide());
        environment.push(u16::from(b'='));
        environment.extend(v.encode_wide());
        environment.push(0);
    }
    environment.push(0);
    create((exe, place_in(vars)), args, dir, &environment, None, CREATE_NO_WINDOW)
}

/// The place in the game's folder that `vars` give a program started from a mod's.
fn place_in<'a>(vars: &[(&str, &'a str)]) -> Option<&'a OsStr> {
    vars.iter().find(|(var, _)| *var == SELF_VAR).map(|(_, place)| OsStr::new(*place))
}

/// This program's environment for one it launches: without what `vars` sets, and without a session, which is new.
fn inherited<'a>(vars: &'a [(&str, &str)]) -> impl Iterator<Item = (OsString, OsString)> + use<'a> {
    let set = |name: &OsStr| vars.iter().any(|(var, _)| name.eq_ignore_ascii_case(var));
    std::env::vars_os().filter(move |(name, _)| !set(name) && !name.eq_ignore_ascii_case(SESSION_VAR))
}

/// Creates the process (paused while the DLL of `inject`, the folder they are in, goes into it) and lets it run. With a
/// place, its command line names that and not the `exe`: some look for their files by it (the Creation Kit).
fn create(
    (exe, place): (&Path, Option<&OsStr>),
    args: &[&OsStr],
    dir: &Path,
    environment: &[u16],
    inject: Option<&Path>,
    flags: PROCESS_CREATION_FLAGS,
) -> io::Result<Process> {
    let mut command = quote(place.unwrap_or(exe.as_os_str()));
    for arg in args {
        command.push(" ");
        command.push(quote(arg));
    }
    let mut command: Vec<u16> = command.encode_wide().chain([0]).collect();
    let exe_w = wide(exe.as_os_str());
    let dir_w = wide(dir.as_os_str());
    let startup =
        STARTUPINFOW { cb: u32::try_from(std::mem::size_of::<STARTUPINFOW>()).unwrap_or(0), ..Default::default() };
    let mut info = PROCESS_INFORMATION::default();
    // SAFETY: every string is NUL-terminated and outlives the call; the environment block is double-NUL-terminated
    // UTF-16, as CREATE_UNICODE_ENVIRONMENT says; the structs are initialised locals.
    unsafe {
        CreateProcessW(
            PCWSTR(exe_w.as_ptr()),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT | flags,
            Some(environment.as_ptr().cast()),
            PCWSTR(dir_w.as_ptr()),
            &raw const startup,
            &raw mut info,
        )
        .map_err(io::Error::other)?;
    }
    let process = Process { handle: info.hProcess, pid: info.dwProcessId };
    // SAFETY: the process and thread handles are the ones CreateProcessW just gave; the thread is resumed (or the
    // process ended) and its handle closed once.
    unsafe {
        let added = inject.map_or(Ok(()), |dll_dir| crate::inject::put_in(info.hProcess, info.hThread, dll_dir));
        if added.is_err() {
            let _ = TerminateProcess(info.hProcess, 1);
        } else {
            ResumeThread(info.hThread);
        }
        let _ = CloseHandle(info.hThread);
        added?;
    }
    Ok(process)
}

/// An environment block (UTF-16, as `CREATE_UNICODE_ENVIRONMENT` wants it) of `vars` with the DLL's folder first in
/// `PATH` and the DLL's variables set to `vfs`'s.
pub fn environment_block(vars: impl IntoIterator<Item = (OsString, OsString)>, vfs: &Vfs) -> Vec<u16> {
    let ours = [INDEX_VAR, GAME_VAR, LOG_VAR, OUTPUT_VAR, ASI_EXE_VAR];
    let mut vars: Vec<(OsString, OsString)> =
        vars.into_iter().filter(|(k, _)| !ours.iter().any(|v| k.eq_ignore_ascii_case(v))).collect();
    let mut path = vfs.dll_dir.as_os_str().to_owned();
    match vars.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case("PATH")) {
        // (a program that has it already passes its own on)
        Some((_, value)) if std::env::split_paths(&*value).next().is_some_and(|first| first == vfs.dll_dir) => {}
        Some((_, value)) => {
            path.push(";");
            path.push(&*value);
            *value = path;
        }
        None => vars.push(("PATH".into(), path)),
    }
    for (var, value) in ours.into_iter().zip([vfs.index, vfs.game, vfs.log, vfs.output]) {
        vars.push((var.into(), value.as_os_str().to_owned()));
    }
    if let Some(exe) = vfs.asi_exe {
        vars.push((ASI_EXE_VAR.into(), exe.to_owned()));
    }
    let mut block = Vec::new();
    for (k, v) in vars {
        block.extend(k.encode_wide());
        block.push(u16::from(b'='));
        block.extend(v.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}

/// One argument as the C runtime's command-line parser reads it back (quotes and the backslashes before them).
fn quote(arg: &OsStr) -> OsString {
    let text = arg.to_string_lossy();
    if !text.is_empty() && !text.contains([' ', '\t', '"']) {
        return arg.to_owned();
    }
    let mut out = String::from('"');
    let mut slashes = 0;
    for c in text.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                out.push('"');
                slashes = 0;
                continue;
            }
            _ => {}
        }
        if c != '\\' {
            out.extend(std::iter::repeat_n('\\', slashes));
            slashes = 0;
            out.push(c);
        }
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out.into()
}

pub(crate) fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_quoted_as_the_c_runtime_reads_them() {
        let q = |s: &str| quote(OsStr::new(s)).into_string().expect("(text)");
        assert_eq!(q("plain"), "plain");
        assert_eq!(q("two words"), "\"two words\"");
        assert_eq!(q(r"C:\Games\My Game\"), r#""C:\Games\My Game\\""#);
        assert_eq!(q(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(q(""), "\"\"");
    }

    #[test]
    fn mapped_folders_go_through_their_variable_and_back() {
        let map = |from: &str, to: &str, file| Mapping { from: from.into(), to: to.into(), file };
        let saves = map(r"C:\Users\a\Saved Games\Game", r"D:\Library\Game\Profiles\P\Saves", false);
        let settings = map(r"C:\Users\a\AppData\Local\Game\a.json", r"D:\P\Settings\a.json", true);
        let value = folders_value(&[map(r"C:\Users\a\Saved Games\Game\", &saves.to, false), settings.clone()]);
        assert_eq!(folders(&value.to_string_lossy()), [saves, settings]);
        assert!(folders(r"nonsense|relative>C:\y|C:\x>").is_empty(), "(only pairs of full paths)");
    }

    #[test]
    fn the_game_a_loader_started_is_followed_after_the_loader_ended() {
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").expect("(Windows)")).join("System32");
        let args = ["/c", "start", "/b", "ping.exe", "-n", "4", "127.0.0.1"].map(OsStr::new);
        let loader = start(&system.join("cmd.exe"), &args, &system, &[]).expect("(it starts)");
        loader.wait().expect("(it ends)");
        assert!(loader.started(OsStr::new("other.exe")).is_none());
        let game = loader.started(OsStr::new("PING.EXE")).expect("(still running)");
        assert_eq!(game.wait().expect("(it ends)"), 0);
        assert!(loader.started(OsStr::new("ping.exe")).is_none(), "(over)");
    }
}
