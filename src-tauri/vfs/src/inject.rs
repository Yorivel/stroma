//! Putting the virtual file system's DLL into a program that is still paused ([`put_in`]), in one of two ways:
//!
//! - **The import table** (docs/VFS.md, #40 Q3), for ordinary programs: it is rewritten in memory with the DLL as the
//!   first import (a copy of the table, ours in front, placed after the image so 32-bit offsets reach it). Windows'
//!   loader loads the DLL before every DLL the program imports itself (ASI loaders, `ReShade`'s `dxgi.dll`) and before
//!   its code. The import names the DLL by its file name only: the folder it is in goes first in the program's `PATH`,
//!   so a user folder with any letters in it works (import names are ANSI). A program that limits where its imports
//!   load from (its load configuration's `DependentLoadFlags`, as .NET's launcher does: System32 only) would never look
//!   in `PATH`: that limit is lifted in its memory, so it searches as an ordinary program does. Once it is loaded, the DLL
//!   makes the program's header what it was ([`put_back`]), before any of the program's code runs: Steam's DRM wrapper
//!   refuses to start a changed exe (Skyrim 1.5.97: "Application load error 3:0000065432").
//! - **A queued call**, for programs of .NET Framework: Windows doesn't read their import table, and .NET refuses one
//!   that was changed. The program's first thread is given a call of `LoadLibraryW` to do before anything of its own.
//!   The function's address is this program's, which holds for every program of the same kind (Windows' own DLLs are at
//!   one place in all of them until it restarts).
//!
//! What this program can't do to one of the other kind, a small one of that kind does (`StromaLoad.exe`, crate
//! `stroma-vfs-load`): the queued call, and anything a 32-bit program wants of a 64-bit one, whose memory it can't reach.
#![allow(unsafe_code)] // (Win32 process and memory calls; each block says why it is sound)

use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use windows::core::{s, w, BOOL};
use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{
    VirtualAllocEx, VirtualProtectEx, MEM_COMMIT, MEM_RESERVE, PAGE_PROTECTION_FLAGS, PAGE_READWRITE,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessId, GetThreadId, IsWow64Process, QueueUserAPC, WaitForSingleObject, CREATE_NO_WINDOW,
    PROCESS_BASIC_INFORMATION,
};

use crate::launch::{wide, Machine, EXPORT};

/// How long the loader of the other kind may take, in milliseconds: it does a few calls, and the program waits for it.
const LOADER_TIME: u32 = 10_000;

/// Puts the DLL of `dll_dir` that is the kind of the paused `process` into it, to be loaded when its first thread,
/// `thread`, runs. Also used by the DLL for the programs a game starts.
///
/// # Errors
/// It isn't a program of a kind Stroma has a DLL for, or its memory can't be read or written: nothing was changed then,
/// unless the last write failed.
///
/// # Safety
/// `process` is a paused process this one may read, write and allocate in, and `thread` its first thread, which hasn't
/// run yet.
pub unsafe fn put_in(process: HANDLE, thread: HANDLE, dll_dir: &Path) -> io::Result<()> {
    // (what it runs as: a .NET Framework program says 32-bit in its file and runs as 64-bit when it can do both)
    let mut wow64 = BOOL::default();
    // SAFETY: the caller's process; the answer goes into a local.
    unsafe { IsWow64Process(process, &raw mut wow64).map_err(io::Error::other)? };
    let kind = if wow64.as_bool() { Machine::X86 } else { Machine::X64 };
    if kind != Machine::OWN && Machine::OWN == Machine::X86 {
        return by_loader(process, thread, dll_dir, kind);
    }
    // SAFETY: the caller's paused process, of this one's kind or 32-bit under 64-bit: all of its memory can be reached.
    let image = unsafe { Image::of(process)? };
    if !image.framework {
        // SAFETY: as above, with the image just read from it.
        unsafe { add_import(process, &image) }
    } else if kind == Machine::OWN {
        // SAFETY: as above, and of this program's kind.
        unsafe { queue_load(process, thread, &dll_dir.join(kind.dll())) }
    } else {
        by_loader(process, thread, dll_dir, kind)
    }
}

/// Has the loader of `kind` in `dll_dir` do [`put_in`]: it is given the ids of the process and its thread.
fn by_loader(process: HANDLE, thread: HANDLE, dll_dir: &Path, kind: Machine) -> io::Result<()> {
    // SAFETY: plain questions about the caller's handles.
    let ids = unsafe { [GetProcessId(process), GetThreadId(thread)] };
    let mut loader = Command::new(dll_dir.join(kind.loader()))
        .args(ids.map(|id| id.to_string()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    // SAFETY: the loader's handle, open as long as `loader` is.
    if unsafe { WaitForSingleObject(HANDLE(loader.as_raw_handle()), LOADER_TIME) } != WAIT_OBJECT_0 {
        loader.kill()?;
        return Err(io::Error::other("its loader didn't end"));
    }
    match loader.wait()? {
        status if status.success() => Ok(()),
        status => Err(io::Error::other(format!("its loader failed ({status})"))),
    }
}

/// Gives the paused process's first thread a call of `LoadLibraryW` with `dll`'s path to do first (see the module notes).
///
/// # Safety
/// `process` is a paused process of this program's kind it may allocate and write in, `thread` its first thread, which
/// hasn't run yet.
unsafe fn queue_load(process: HANDLE, thread: HANDLE, dll: &Path) -> io::Result<()> {
    let path: Vec<u8> = wide(dll.as_os_str()).into_iter().flat_map(u16::to_le_bytes).collect();
    // SAFETY: memory of the path's size is allocated in the caller's paused process and filled with it.
    let at = unsafe {
        let at = VirtualAllocEx(process, None, path.len(), MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        if at.is_null() {
            return Err(io::Error::last_os_error());
        }
        write(process, at as usize, &path)?;
        at as usize
    };
    // SAFETY: names an exported function of a DLL every program has loaded.
    let load =
        unsafe { GetProcAddress(GetModuleHandleW(w!("kernel32.dll")).map_err(io::Error::other)?, s!("LoadLibraryW")) }
            .ok_or_else(io::Error::last_os_error)?;
    // SAFETY: LoadLibraryW takes one pointer, as a queued call does (its result is dropped); the pointer is the path just
    // written, NUL-terminated and never freed. Its address is the same in the other process (module notes).
    let queued = unsafe {
        let load: unsafe extern "system" fn(usize) = std::mem::transmute(load);
        QueueUserAPC(Some(load), thread, at)
    };
    if queued == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// A paused process's program, as its header in memory says.
struct Image {
    base: usize,
    /// The kind its file is (a .NET Framework one may run as another).
    machine: Machine,
    /// Where its data directories are.
    directories: usize,
    /// How much memory it takes.
    size: usize,
    /// It is a program of .NET Framework (it has .NET's header; .NET's later programs start through an ordinary one).
    framework: bool,
}

impl Image {
    /// `process`'s program.
    ///
    /// # Safety
    /// This program may read `process`, and reaches all of its memory.
    unsafe fn of(process: HANDLE) -> io::Result<Self> {
        const NET_HEADER: usize = 14;
        // SAFETY: `process` is the caller's, readable (this function's contract).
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
        let machine = Machine::from_header(u16::from_le_bytes(machine))
            .ok_or_else(|| io::Error::other("neither a 64-bit nor a 32-bit program"))?;
        let optional = nt + 24;
        let directories = optional + machine.directories();
        Ok(Self {
            base,
            machine,
            directories,
            size: read_u32(optional + 56)? as usize,
            framework: read_u32(directories + NET_HEADER * 8)? != 0,
        })
    }
}

/// Where a program's directories have its imports, and its bound imports.
const IMPORTS: usize = 8;
const BOUND_IMPORTS: usize = 11 * 8;
/// What lies before the new import table, for [`put_back`]: this mark, then both directory entries as they were.
const MARK: [u8; 8] = *b"StromaIm";
const KEPT: usize = MARK.len() + 2 * 8;

/// Makes the header of the program this runs in what it was before [`put_in`] added the DLL to its imports: Windows has
/// loaded them by the time the DLL starts, and doesn't look again. Nothing happens in a program that wasn't changed.
///
/// # Errors
/// The header can't be read or written.
pub fn put_back() -> io::Result<()> {
    // SAFETY: a handle to this process, which needs no closing. Its header is read where Windows mapped it; written are
    // the two entries inside it that `add_import` wrote, its page made writable and put back as it was. A place that
    // can't be read or written fails the call.
    unsafe {
        let process = GetCurrentProcess();
        let Image { base, directories, size, .. } = Image::of(process)?;
        let mut table = [0u8; 4];
        read(process, directories + IMPORTS, &mut table)?;
        let table = u32::from_le_bytes(table) as usize;
        let mut kept = [0u8; KEPT];
        if table < size + KEPT || read(process, base + table - KEPT, &mut kept).is_err() || kept[..8] != MARK {
            return Ok(()); // (its own table: ours lies after the image)
        }
        set_entries(process, directories, &kept[8..16], &kept[16..])
    }
}

/// Writes the directory entries of the program's `imports` and `bound` imports.
///
/// # Safety
/// `directories` is where the data directories of `process`'s program are, and nothing reads them meanwhile.
unsafe fn set_entries(process: HANDLE, directories: usize, imports: &[u8], bound: &[u8]) -> io::Result<()> {
    let header = directories as *const c_void;
    let mut was = PAGE_PROTECTION_FLAGS::default();
    // SAFETY: the header's page is made writable for the two entries and put back as it was; `was` is a local.
    unsafe {
        VirtualProtectEx(process, header, 128, PAGE_READWRITE, &raw mut was).map_err(io::Error::other)?;
        write(process, directories + IMPORTS, imports)?;
        write(process, directories + BOUND_IMPORTS, bound)?;
        VirtualProtectEx(process, header, 128, was, &raw mut was).map_err(io::Error::other)
    }
}

/// An import descriptor's size (`IMAGE_IMPORT_DESCRIPTOR`).
const DESCRIPTOR: usize = 20;

/// Rewrites the paused process's import table with the DLL's import first (see the module notes).
///
/// # Safety
/// `process` is a paused process this one may read, write and allocate in, and `image` its program.
unsafe fn add_import(process: HANDLE, image: &Image) -> io::Result<()> {
    let &Image { base, machine, directories, size: size_of_image, .. } = image;
    let dll = machine.dll();
    let read_u32 = |at: usize| -> io::Result<u32> {
        let mut b = [0u8; 4];
        // SAFETY: into a local of the length read; only the other process's memory is read.
        unsafe { read(process, at, &mut b)? };
        Ok(u32::from_le_bytes(b))
    };
    let (import_rva, import_size) =
        (read_u32(directories + IMPORTS)? as usize, read_u32(directories + IMPORTS + 4)? as usize);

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

    // The block: the entries as they are now (`put_back`), descriptors (ours, the game's, the end), our name thunks (lookup and address tables, each a thunk
    // and the zero that ends it), the export's hint and name, the DLL's name.
    let descriptors = (old.len() + 2) * DESCRIPTOR;
    let lookup = (KEPT + descriptors).next_multiple_of(8);
    let address = lookup + 16;
    let hint_name = address + 16;
    let dll_name = hint_name + (2 + EXPORT.len() + 1).next_multiple_of(2);
    let size = dll_name + dll.len() + 1;
    // SAFETY: allocates in the caller's paused process, which this one may allocate in; ours is untouched.
    let block_at = unsafe { allocate_near(process, base, size_of_image, size)? };
    let rva = |offset: usize| u32::try_from(block_at - base + offset).map_err(|_| io::Error::other("too far"));
    let mut block = vec![0u8; size];
    block[..8].copy_from_slice(&MARK);
    // SAFETY: into the block, eight bytes each; only the other process's memory is read.
    unsafe {
        read(process, directories + IMPORTS, &mut block[8..16])?;
        read(process, directories + BOUND_IMPORTS, &mut block[16..KEPT])?;
    }
    let ours = [rva(lookup)?, 0, 0, rva(dll_name)?, rva(address)?];
    for (k, v) in ours.iter().enumerate() {
        block[KEPT + k * 4..KEPT + k * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    for (k, d) in old.iter().enumerate() {
        block[KEPT + (k + 1) * DESCRIPTOR..KEPT + (k + 2) * DESCRIPTOR].copy_from_slice(d);
    }
    let thunk = u64::from(rva(hint_name)?).to_le_bytes();
    let thunk = &thunk[..machine.pointer()]; // (little-endian: a 32-bit thunk is the first four bytes)
    block[lookup..lookup + thunk.len()].copy_from_slice(thunk);
    block[address..address + thunk.len()].copy_from_slice(thunk);
    block[hint_name + 2..hint_name + 2 + EXPORT.len()].copy_from_slice(EXPORT.as_bytes());
    block[dll_name..dll_name + dll.len()].copy_from_slice(dll.as_bytes());
    // SAFETY: the block goes into the memory just allocated for it, `size` bytes, in the paused process.
    unsafe { write(process, block_at, &block)? };

    // The header's import directory points at the new table; bound imports (dated promises about the old one) go.
    let mut entry = [0u8; 8];
    entry[..4].copy_from_slice(&rva(KEPT)?.to_le_bytes());
    entry[4..].copy_from_slice(&u32::try_from(descriptors).unwrap_or(0).to_le_bytes());
    // SAFETY: the directories of the caller's program; it is paused, so nothing reads them meanwhile.
    unsafe { set_entries(process, directories, &entry, &[0u8; 8])? };

    // A limit on where its imports load from would keep the DLL (found through `PATH`) out: lifted (module notes).
    let (config_rva, config_size) = (read_u32(directories + 10 * 8)? as usize, read_u32(directories + 10 * 8 + 4)?);
    let dependent_load_flags = machine.dependent_load_flags();
    if config_rva != 0 && config_size as usize >= dependent_load_flags + 2 {
        let flags = base + config_rva + dependent_load_flags;
        let mut now = [0u8; 2];
        // SAFETY: as `read_u32`: a local buffer, the other process's memory only read.
        unsafe { read(process, flags, &mut now)? };
        if read_u32(base + config_rva)? as usize >= dependent_load_flags + 2 && now != [0, 0] {
            let at = flags as *const c_void;
            let mut was = PAGE_PROTECTION_FLAGS::default();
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

/// A pointer's size in this program.
const POINTER: usize = std::mem::size_of::<usize>();

/// The process's image base, from its PEB (as this program sees it: a 64-bit one reads a 32-bit game's native PEB,
/// which has the image base too).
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
    // (two pointers in: after the flags, padded to a pointer, and the Mutant handle; 0x10 for 64-bit, 0x8 for 32-bit)
    let mut base = [0u8; POINTER];
    // SAFETY: into a local of the length read: the image base, in the PEB the call above found.
    unsafe { read(process, info.PebBaseAddress as usize + 2 * POINTER, &mut base)? };
    Ok(usize::from_le_bytes(base))
}

/// Memory for `size` bytes after the image (within 4 GB of `base`, so 32-bit offsets reach it).
unsafe fn allocate_near(process: HANDLE, base: usize, size_of_image: usize, size: usize) -> io::Result<usize> {
    const GRANULE: usize = 0x1_0000;
    let mut at = (base + size_of_image).next_multiple_of(GRANULE);
    // (a 32-bit address space ends sooner: checked, not wrapped)
    while at - base < 0xFFFF_0000 - size && at.checked_add(size).is_some() {
        // SAFETY: asks for memory at a free address in the paused process; failure just means taken.
        let got = unsafe {
            VirtualAllocEx(process, Some(at as *const c_void), size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE)
        };
        if !got.is_null() {
            return Ok(got as usize);
        }
        let Some(next) = at.checked_add(GRANULE) else { break };
        at = next;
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
