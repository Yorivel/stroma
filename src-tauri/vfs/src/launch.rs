//! Starting a game with `StromaVFS.dll` loaded before any of its own code (docs/VFS.md, #40 Q3: the import table).
//!
//! The game is created paused; its import table is rewritten in memory with the DLL as the first import (a copy of
//! the table, ours in front, placed after the image so 32-bit offsets reach it); then it runs. Windows' loader loads
//! the DLL before every DLL the game imports itself (ASI loaders, `ReShade`'s `dxgi.dll`) and before the game's code.
//! Nothing on disk changes. The import names the DLL by its file name only: the folder it is in goes first in the
//! game's `PATH`, so a user folder with any letters in it works (import names are ANSI). A program that limits where
//! its imports load from (its load configuration's `DependentLoadFlags`, as .NET's launcher does: System32 only) would
//! never look in `PATH`: that limit is lifted in its memory, so it searches as an ordinary program does.
//!
//! The DLL reads where its index is, which folder is the game's and where to write its access log from the
//! environment ([`INDEX_VAR`], [`GAME_VAR`], [`LOG_VAR`], [`OUTPUT_VAR`]). 64-bit games only.
#![allow(unsafe_code)] // (Win32 process and memory calls; each block says why it is sound)

use std::ffi::{c_void, OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::{PCWSTR, PWSTR};
use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{
    VirtualAllocEx, VirtualProtectEx, MEM_COMMIT, MEM_RESERVE, PAGE_PROTECTION_FLAGS, PAGE_READWRITE,
};
use windows::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, ResumeThread, TerminateProcess, WaitForSingleObject, CREATE_SUSPENDED,
    CREATE_UNICODE_ENVIRONMENT, INFINITE, PROCESS_BASIC_INFORMATION, PROCESS_INFORMATION, STARTUPINFOW,
};

/// The DLL's file name, as the import names it.
pub const DLL: &str = "StromaVFS.dll";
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
    /// The folder `StromaVFS.dll` is in.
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
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: closed once, here.
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

/// Starts `exe` with `args` in `dir`, `StromaVFS.dll` loaded first as `vfs` says; its environment is this program's
/// and `vars`.
///
/// # Errors
/// The exe can't be started, isn't a 64-bit program, or its memory can't be read or written (it is then ended).
pub fn launch(exe: &Path, args: &[&OsStr], dir: &Path, vars: &[(&str, &str)], vfs: &Vfs) -> io::Result<Process> {
    let mut command = quote(exe.as_os_str());
    for arg in args {
        command.push(" ");
        command.push(quote(arg));
    }
    let mut command: Vec<u16> = command.encode_wide().chain([0]).collect();
    let set = |name: &OsStr| vars.iter().any(|(var, _)| name.eq_ignore_ascii_case(var));
    let inherited = std::env::vars_os().filter(|(name, _)| !set(name));
    let environment =
        environment_block(inherited.chain(vars.iter().map(|(var, value)| (var.into(), value.into()))), vfs);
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
            CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT,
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
        let added = add_import(info.hProcess);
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

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

/// An import descriptor's size (`IMAGE_IMPORT_DESCRIPTOR`).
const DESCRIPTOR: usize = 20;

/// Rewrites the paused process's import table with the DLL's import first (see the module notes). Also used by the
/// DLL for the programs a game starts (milestone 6).
///
/// # Errors
/// It isn't a 64-bit Windows program, or its memory can't be read or written: nothing was changed then, unless the
/// last write failed.
///
/// # Safety
/// `process` is a paused process this one may read, write and allocate in.
pub unsafe fn add_import(process: HANDLE) -> io::Result<()> {
    // SAFETY: `process` is the caller's paused process, readable (this function's contract).
    let base = unsafe { image_base(process)? };
    let read_u32 = |at: usize| -> io::Result<u32> {
        let mut b = [0u8; 4];
        // SAFETY: into a local of the length read; only the other process's memory is read.
        unsafe { read(process, at, &mut b)? };
        Ok(u32::from_le_bytes(b))
    };
    let nt = base + read_u32(base + 0x3c)? as usize;
    if read_u32(nt)? != 0x4550 {
        return Err(io::Error::other("not a Windows program"));
    }
    let mut machine = [0u8; 2];
    // SAFETY: as `read_u32`: a local buffer, the other process's memory only read.
    unsafe { read(process, nt + 4, &mut machine)? };
    if u16::from_le_bytes(machine) != 0x8664 {
        return Err(io::Error::other("not a 64-bit program"));
    }
    let optional = nt + 24;
    let size_of_image = read_u32(optional + 56)? as usize;
    let directories = optional + 112;
    let (import_rva, import_size) = (read_u32(directories + 8)? as usize, read_u32(directories + 12)? as usize);

    // The game's own descriptors, up to the empty one that ends them.
    let mut old = Vec::new();
    if import_rva != 0 {
        let mut table = vec![0u8; import_size.max(DESCRIPTOR)];
        // SAFETY: into `table`, the length read; only the other process's memory is read.
        unsafe { read(process, base + import_rva, &mut table)? };
        for d in table.as_chunks::<DESCRIPTOR>().0 {
            if d.iter().all(|&b| b == 0) {
                break;
            }
            old.push(d.to_vec());
        }
    }

    // The block: descriptors (ours, the game's, the end), our name thunks (lookup and address tables), the export's
    // hint and name, the DLL's name.
    let descriptors = (old.len() + 2) * DESCRIPTOR;
    let lookup = descriptors.next_multiple_of(8);
    let address = lookup + 16;
    let hint_name = address + 16;
    let dll_name = hint_name + (2 + EXPORT.len() + 1).next_multiple_of(2);
    let size = dll_name + DLL.len() + 1;
    // SAFETY: allocates in the caller's paused process, which this one may allocate in; ours is untouched.
    let block_at = unsafe { allocate_near(process, base, size_of_image, size)? };
    let rva = |offset: usize| u32::try_from(block_at - base + offset).map_err(|_| io::Error::other("too far"));
    let mut block = vec![0u8; size];
    let ours = [rva(lookup)?, 0, 0, rva(dll_name)?, rva(address)?];
    for (k, v) in ours.iter().enumerate() {
        block[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    for (k, d) in old.iter().enumerate() {
        block[(k + 1) * DESCRIPTOR..(k + 2) * DESCRIPTOR].copy_from_slice(d);
    }
    let thunk = u64::from(rva(hint_name)?).to_le_bytes();
    block[lookup..lookup + 8].copy_from_slice(&thunk);
    block[address..address + 8].copy_from_slice(&thunk);
    block[hint_name + 2..hint_name + 2 + EXPORT.len()].copy_from_slice(EXPORT.as_bytes());
    block[dll_name..dll_name + DLL.len()].copy_from_slice(DLL.as_bytes());
    // SAFETY: the block goes into the memory just allocated for it, `size` bytes, in the paused process.
    unsafe { write(process, block_at, &block)? };

    // The header's import directory points at the new table; bound imports (dated promises about the old one) go.
    let mut entry = [0u8; 8];
    entry[..4].copy_from_slice(&rva(0)?.to_le_bytes());
    entry[4..].copy_from_slice(&u32::try_from(descriptors).unwrap_or(0).to_le_bytes());
    let header = directories as *const c_void;
    let mut was = PAGE_PROTECTION_FLAGS::default();
    // SAFETY: the header's page is made writable for the two entries (inside the optional header's directories) and
    // put back as it was; the process is paused, so nothing reads the header meanwhile. `was` is a local.
    unsafe {
        VirtualProtectEx(process, header, 128, PAGE_READWRITE, &raw mut was).map_err(io::Error::other)?;
        write(process, directories + 8, &entry)?;
        write(process, directories + 11 * 8, &[0u8; 8])?;
        VirtualProtectEx(process, header, 128, was, &raw mut was).map_err(io::Error::other)?;
    }

    // A limit on where its imports load from would keep the DLL (found through `PATH`) out: lifted (module notes).
    let (config_rva, config_size) = (read_u32(directories + 10 * 8)? as usize, read_u32(directories + 10 * 8 + 4)?);
    if config_rva != 0 && config_size as usize >= DEPENDENT_LOAD_FLAGS + 2 {
        let flags = base + config_rva + DEPENDENT_LOAD_FLAGS;
        let mut now = [0u8; 2];
        // SAFETY: as `read_u32`: a local buffer, the other process's memory only read.
        unsafe { read(process, flags, &mut now)? };
        if read_u32(base + config_rva)? as usize >= DEPENDENT_LOAD_FLAGS + 2 && now != [0, 0] {
            let at = flags as *const c_void;
            // SAFETY: the two bytes are inside the image's load configuration (its size checked above); their page is
            // made writable for the write and put back as it was, while the process is paused. `was` is a local.
            unsafe {
                VirtualProtectEx(process, at, 2, PAGE_READWRITE, &raw mut was).map_err(io::Error::other)?;
                write(process, flags, &[0, 0])?;
                VirtualProtectEx(process, at, 2, was, &raw mut was).map_err(io::Error::other)?;
            }
        }
    }
    Ok(())
}

/// Where `DependentLoadFlags` is in a 64-bit load configuration (`IMAGE_LOAD_CONFIG_DIRECTORY64`).
const DEPENDENT_LOAD_FLAGS: usize = 0x4E;

/// The process's image base, from its PEB.
unsafe fn image_base(process: HANDLE) -> io::Result<usize> {
    let mut info = PROCESS_BASIC_INFORMATION::default();
    let mut len = 0u32;
    // SAFETY: `info` and `len` are locals, `info` of the size given; `process` is the caller's.
    let status = unsafe {
        NtQueryInformationProcess(
            process,
            ProcessBasicInformation,
            (&raw mut info).cast(),
            u32::try_from(std::mem::size_of::<PROCESS_BASIC_INFORMATION>()).unwrap_or(0),
            &raw mut len,
        )
    };
    if status.is_err() {
        return Err(io::Error::other(format!("can't read the process: {status:?}")));
    }
    let mut base = [0u8; 8];
    // SAFETY: into a local of the length read: the image base, 0x10 into the PEB the call above found.
    unsafe { read(process, info.PebBaseAddress as usize + 0x10, &mut base)? };
    usize::try_from(u64::from_le_bytes(base)).map_err(io::Error::other)
}

/// Memory for `size` bytes after the image (within 4 GB of `base`, so 32-bit offsets reach it).
unsafe fn allocate_near(process: HANDLE, base: usize, size_of_image: usize, size: usize) -> io::Result<usize> {
    const GRANULE: usize = 0x1_0000;
    let mut at = (base + size_of_image).next_multiple_of(GRANULE);
    while at - base < 0xFFFF_0000 - size {
        // SAFETY: asks for memory at a free address in the paused process; failure just means taken.
        let got = unsafe {
            VirtualAllocEx(process, Some(at as *const c_void), size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE)
        };
        if !got.is_null() {
            return Ok(got as usize);
        }
        at += GRANULE;
    }
    Err(io::Error::other("no free memory near the game's image"))
}

unsafe fn read(process: HANDLE, at: usize, into: &mut [u8]) -> io::Result<()> {
    // SAFETY: writes only into `into`, ours and `into.len()` bytes long; an address the other process hasn't fails.
    unsafe {
        ReadProcessMemory(process, at as *const c_void, into.as_mut_ptr().cast(), into.len(), None)
            .map_err(io::Error::other)
    }
}

unsafe fn write(process: HANDLE, at: usize, bytes: &[u8]) -> io::Result<()> {
    // SAFETY: reads only `bytes`, ours; what changes is the other process's memory, as the caller (add_import) means.
    unsafe {
        WriteProcessMemory(process, at as *const c_void, bytes.as_ptr().cast(), bytes.len(), None)
            .map_err(io::Error::other)
    }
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
}
