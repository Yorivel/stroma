//! Opens files the ways a game can, and prints what it got, one line each: `<way>\t<path>\t<result>`. Started through
//! the VFS by tests/inject.rs (docs/VFS.md milestone 2: "a test program that opens files through every Win32 path").
//!
//! `vfs-probe <out file> <folder> <path>...`: the lines go into the out file. Each path inside the folder is read with
//! `CreateFileW` + `ReadFile`, with Rust's `std::fs` (also `CreateFileW` underneath, other flags), its attributes asked
//! with `GetFileAttributesW` and its size with `GetFileAttributesExW` and `GetFileInformationByName` (`byname`; Windows 11
//! 24H2, `(no such call)` before; Python's `os.path.exists`). A path with a wildcard is listed instead
//! (milestone 3): with `FindFirstFileW` (`find`: each entry `name/` or `name:size`, `|` between) and, when it ends in
//! `\*`, with `std::fs::read_dir` on its folder (`readdir`: names only). `write:<path>` writes `written!` to the path
//! with `CreateFileW` (`CREATE_ALWAYS`: replaced whole), `relwrite:<path>` writes it by its name relative to the
//! current folder, which the probe starts in (a command prompt's `echo x> file`), and `mkdir:<path>` makes a folder
//! (milestone 5). Writes to a
//! file that exists: `stdwrite:` (`std::fs::write`: opened, truncated, written), `append:` (appends `+more`), `rw:`
//! (reads it all through a read-write handle, then writes `!`: the position carries over), `map:` (a writable mapping
//! puts `V` first), `touch:` (opened for writing, closed without a write) and `flush:` (forced onto the disk through a
//! handle that only reads, which Windows refuses: `ok` when the VFS answered). Deletes and renames: `del:` (a file),
//! `rmdir:` (a folder), `rmtree:` (`std::fs::remove_dir_all`: opens relative to a folder handle), `mv:<from>><to>` (`std::fs::rename`, replacing), `mvat:<from>><to>` (the same, the
//! new name told relative to its folder's handle) and `ln:<from>><to>` (`std::fs::hard_link`). Child processes (milestone 6): `child:<path>`
//! runs the probe again on the path, with this environment, and `childenv:<path>` with one of its own (only
//! `SystemRoot`), `childof:<path>` the program that the variable `PROBE_CHILD` names (a copy of the probe); the child's
//! lines follow, their way prefixed `child.`, `childenv.` or `childof.`. `module:<name>` says whether a
//! DLL of that name is loaded (an ASI mod); `import:<path>` whether the function the probe imports from version.dll is
//! the one of the DLL at the path; `entry:` whether the code at the exe's entry point is as in its file (a protected
//! exe checks it), `header:` whether its header's directories are. Each `ok` or `failed`; paths are taken in order. `canon:<path>` prints the path Windows names the
//! opened file by (`std::fs::canonicalize`: `GetFinalPathNameByHandleW`), relative to the folder when inside it.
//! A program started from a mod's folder as if from the game's (#56): `where:self` prints its own path
//! (`GetModuleFileNameW`), `where:self-ansi` the same by `GetModuleFileNameA`, `where:cut` that call's answer with a
//! buffer of four, `where:command` the program its command line names, and `where:cwd` its current folder, relative to the folder when inside it; `beside:<name>`
//! reads a file beside its own exe; `cd:<path>` makes a folder the current one, `relread:<path>` reads a file by its name
//! relative to that, `relerror:<path>` prints the error Windows gives for it and `rellist:<pattern>` lists
//! it; `env:<name>` prints an environment variable (`unset` when there is none). `details:<folder>` names the entries whose
//! size, times or attributes in the folder's listing aren't those of the file itself (`right` when all are), and
//! `walk:<folder>` lists it and all below it three times: the entries of each round, and its milliseconds.
//!
//! Several on one file (#136), opened to read and write: `two:<path>` two handles, `threads:<path>` 16 threads with one,
//! `helper:<path>` this program and one it starts, `reused:<path>` a handle closed by `DuplicateHandle` whose number the next
//! file gets; each prints what the file has. `cut:<path>` ends the program in the middle of the first write's copy, and
//! `work:<folder>` does random work on files in it, by the numbers its name gives. `again:<folder>` uses its files thousands of
//! times, and says by how many KB the program grew.
//!
//! `guard:<function>` makes a function of ntdll's one that can't be hooked, as a security program may (#172), and `vfs:<path>` loads
//! the DLL at the full path into the running program.

use std::ffi::OsStr;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FindClose, FindFirstFileW, FindNextFileW, GetFileAttributesExW, GetFileAttributesW,
    GetFileExInfoStandard, ReadFile, WriteFile, CREATE_ALWAYS, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL,
    FILE_SHARE_READ, INVALID_FILE_ATTRIBUTES, OPEN_EXISTING, WIN32_FILE_ATTRIBUTE_DATA, WIN32_FIND_DATAW,
};

use std::fmt::Write as _;
use std::io::{Read as _, Write as _};
use std::os::windows::fs::FileExt as _;
use std::os::windows::io::{AsRawHandle as _, IntoRawHandle as _};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Memory::{
    CreateFileMappingW, FlushViewOfFile, MapViewOfFile, UnmapViewOfFile, FILE_MAP_WRITE, PAGE_READWRITE,
};

// (the probe imports pdh.dll, as Crimson Desert does, so a folder DLL by that name loads into it: tests/inject.rs)
#[link(name = "pdh")]
extern "system" {
    fn PdhCloseQuery(query: *mut std::ffi::c_void) -> u32;
}

// (and version.dll, which a mod brings a copy of)
#[link(name = "version")]
extern "system" {
    fn GetFileVersionInfoSizeW(file: PCWSTR, handle: *mut u32) -> u32;
}

/// Whether [`GetFileVersionInfoSizeW`] is, as this exe's import table has it, the DLL's at `dll`.
fn imports_from(dll: &Path) -> Result<(), String> {
    use windows::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };
    let function = (GetFileVersionInfoSizeW as *const ()).cast::<u8>();
    // SAFETY: the function's code in this exe: the linker's `jmp [slot]` (FF 25 and the slot's distance from the next
    // instruction) unless it took the slot's address itself; then the module any code address is in.
    unsafe {
        let function = if std::slice::from_raw_parts(function, 2) == [0xFF, 0x25] {
            let distance = function.add(2).cast::<i32>().read_unaligned();
            let slot = (function as usize + 6).wrapping_add_signed(distance as isize) as *const *const u8;
            slot.read()
        } else {
            function
        };
        let mut module = windows::Win32::Foundation::HMODULE::default();
        let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        if GetModuleHandleExW(flags, PCWSTR(function.cast()), &raw mut module).is_err() {
            return Err(format!("no module holds {function:?}"));
        }
        let mut path = [0u16; 1024];
        let length = GetModuleFileNameW(Some(module), &mut path) as usize;
        let from = String::from_utf16_lossy(&path[..length]);
        // (compared resolved: a folder given by its short name, as GitHub's runner's temp folder, is the same one)
        let resolved = |p: &Path| std::fs::canonicalize(p).map(|p| p.to_string_lossy().to_lowercase()).ok();
        if resolved(Path::new(&from)).is_none() || resolved(Path::new(&from)) != resolved(dll) {
            return Err(format!("the function is {from}'s"));
        }
        if GetFileVersionInfoSizeW(windows::core::w!("C:\\Windows\\System32\\ntdll.dll"), std::ptr::null_mut()) == 0 {
            return Err("the function doesn't work".into());
        }
        Ok(())
    }
}

/// The line of a way that only prints something: `canon:`, `details:`, `walk:`, and `where:`, `beside:` and `env:` (a program started as if
/// from its place in the game, #56).
fn printed(folder: &str, path: &str) -> Option<String> {
    if let Some(target) = path.strip_prefix("canon:") {
        return Some(format!("canon\t{target}\t{}", named(folder, target)));
    }
    let wide = |path: &str| -> Vec<u16> { path.encode_utf16().chain([0]).collect() };
    if let Some(target) = path.strip_prefix("cd:") {
        let done = std::env::set_current_dir(Path::new(folder).join(target));
        return Some(format!("cd\t{target}\t{}", if done.is_ok() { "ok" } else { "failed" }));
    }
    if let Some(target) = path.strip_prefix("details:") {
        let found = wrong_details(&Path::new(folder).join(target)).unwrap_or_else(|e| e.to_string());
        return Some(format!("details\t{target}\t{found}"));
    }
    if let Some(target) = path.strip_prefix("walk:") {
        let rounds = [(); 3].map(|()| {
            let since = std::time::Instant::now();
            let count = walk(&Path::new(folder).join(target)).unwrap_or(0);
            format!("{count} in {:.1} ms", since.elapsed().as_secs_f64() * 1000.0)
        });
        return Some(format!("walk\t{target}\t{}", rounds.join(", ")));
    }
    if let Some(target) = path.strip_prefix("relerror:") {
        let found = std::fs::metadata(target).map_or_else(|e| e.raw_os_error().unwrap_or_default(), |_| 0);
        return Some(format!("relerror\t{target}\t{found}"));
    }
    if let Some(target) = path.strip_prefix("relread:") {
        return Some(format!("relread\t{target}\t{}", create_file(&wide(target))));
    }
    if let Some(target) = path.strip_prefix("rellist:") {
        return Some(format!("rellist\t{target}\t{}", find(&wide(target))));
    }
    if path == "where:cut" {
        let mut buffer = [b'x'; 4];
        // SAFETY: the buffer's length is passed on by the call; no module: this program.
        let length = unsafe { windows::Win32::System::LibraryLoader::GetModuleFileNameA(None, &mut buffer) };
        let error = std::io::Error::last_os_error().raw_os_error().unwrap_or_default();
        return Some(format!("where\tcut\t{length} {error} {}", buffer.escape_ascii()));
    }
    if let Some(what) = path.strip_prefix("where:") {
        let at = match what {
            "self" => std::env::current_exe(),
            "self-ansi" => {
                let mut buffer = [0; 1024];
                // SAFETY: as above.
                let length = unsafe { windows::Win32::System::LibraryLoader::GetModuleFileNameA(None, &mut buffer) };
                Ok(String::from_utf8_lossy(&buffer[..length as usize]).into_owned().into())
            }
            "command" => Ok(std::env::args_os().next().unwrap_or_default().into()),
            "cwd" => std::env::current_dir(),
            _ => Err(std::io::ErrorKind::InvalidInput.into()),
        };
        let shown =
            at.map_or_else(|_| "failed".to_owned(), |at| at.strip_prefix(folder).unwrap_or(&at).display().to_string());
        return Some(format!("where\t{what}\t{shown}"));
    }
    if let Some(name) = path.strip_prefix("beside:") {
        let beside = std::env::current_exe().map(|exe| exe.with_file_name(name));
        let text = beside.and_then(std::fs::read_to_string).unwrap_or_else(|_| "failed".to_owned());
        return Some(format!("beside\t{name}\t{text}"));
    }
    let name = path.strip_prefix("env:")?;
    Some(format!("env\t{name}\t{}", std::env::var(name).unwrap_or_else(|_| "unset".to_owned())))
}

/// What `way` does with the DLL `target` (with ntdll's function of that name: `guard`).
fn on_dll(way: &str, target: &str) -> windows::core::Result<()> {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
    let name: Vec<u16> = target.encode_utf16().chain([0]).collect();
    let name = PCWSTR(name.as_ptr());
    match way {
        // SAFETY: a NUL-terminated name, alive for the call.
        "module" => unsafe { GetModuleHandleW(name) }.map(drop),
        // SAFETY: as above.
        "vfs" => unsafe { LoadLibraryW(name) }.map(drop),
        _ => guard(target),
    }
}

/// Writes a return and a byte no compiler leaves after one over the start of ntdll's `name`: too short to be hooked.
/// Nothing calls it meanwhile.
fn guard(name: &str) -> windows::core::Result<()> {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READWRITE, PAGE_PROTECTION_FLAGS};
    let name = format!("{name}\0");
    // SAFETY: NUL-terminated names; the function's first two bytes, its page made writable before.
    unsafe {
        let ntdll = GetModuleHandleW(windows::core::w!("ntdll.dll"))?;
        let function = GetProcAddress(ntdll, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(windows::core::Error::from_thread)? as *mut [u8; 2];
        let mut old = PAGE_PROTECTION_FLAGS::default();
        VirtualProtect(function.cast(), 2, PAGE_EXECUTE_READWRITE, &raw mut old)?;
        function.write([0xC3, 0xAA]);
        VirtualProtect(function.cast(), 2, old, &raw mut old)
    }
}

/// The path Windows names `target` (in `folder`) by when opened: relative to the folder when inside it, else where it
/// really is.
fn named(folder: &str, target: &str) -> String {
    std::fs::canonicalize(Path::new(folder).join(target)).map_or_else(
        |_| "failed".to_owned(),
        |named| {
            let base = std::fs::canonicalize(folder).unwrap_or_default();
            named.strip_prefix(&base).unwrap_or(&named).display().to_string()
        },
    )
}

/// Runs the probe again on `target`, the way `way` says, and puts its lines among `lines`.
fn run_child(way: &str, out: &str, folder: &str, target: &str, lines: &mut String) -> std::io::Result<()> {
    let child_out = format!("{out}.{way}");
    let other = std::env::var_os("PROBE_CHILD").filter(|_| way == "childof").map(Into::into);
    let own = || std::env::current_exe().expect("(its own path)");
    let mut command = std::process::Command::new(other.unwrap_or_else(own));
    command.args([child_out.as_str(), folder, target]);
    if way == "childenv" {
        command.env_clear().env("SystemRoot", std::env::var_os("SystemRoot").unwrap_or_default());
    }
    let ran = command.status().map(|s| s.success());
    for line in std::fs::read_to_string(&child_out).unwrap_or_default().lines() {
        let _ = writeln!(lines, "{way}.{line}");
    }
    let _ = std::fs::remove_file(&child_out);
    ran.and_then(|ok| if ok { Ok(()) } else { Err(std::io::ErrorKind::Other.into()) })
}

/// The virtual file system's DLL for a program of this kind.
const DLL: windows::core::PCWSTR = if cfg!(target_pointer_width = "64") {
    windows::core::w!("StromaVFS.dll")
} else {
    windows::core::w!("StromaVFS.x86.dll")
};

/// The entries of `folder` whose listing says something else than the file itself, `right` when there are none.
fn wrong_details(folder: &Path) -> std::io::Result<String> {
    use std::os::windows::fs::MetadataExt as _;
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let all = |m: &std::fs::Metadata| {
            // (a folder's entry gets its new time later than the folder, without the VFS too)
            let (size, written) = if m.is_dir() { (0, 0) } else { (m.file_size(), m.last_write_time()) };
            (size, m.creation_time(), written, m.file_attributes())
        };
        let (listed, own) = (all(&entry.metadata()?), all(&std::fs::metadata(entry.path())?));
        if listed != own {
            wrong.push(format!("{}: {listed:?}, not {own:?}", entry.file_name().to_string_lossy()));
        }
    }
    Ok(if wrong.is_empty() { "right".into() } else { wrong.join("|") })
}

/// How many entries are in `folder` and below it.
fn walk(folder: &Path) -> std::io::Result<usize> {
    let mut count = 0;
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        count += 1;
        if entry.file_type()?.is_dir() {
            count += walk(&entry.path())?;
        }
    }
    Ok(count)
}

/// The line of a way that has several handles, threads or programs on one file, or ends in the middle (#136).
fn several(folder: &str, path: &str) -> Option<String> {
    let (way, target) = path.split_once(':')?;
    let full = Path::new(folder).join(target);
    let open = |path: &Path| std::fs::OpenOptions::new().read(true).write(true).open(path);
    let done = match way {
        "two" => (|| {
            let (one, other) = (open(&full)?, open(&full)?);
            one.seek_write(b"A", 0)?;
            let between = all(&other)?;
            other.seek_write(b"B", 1)?;
            Ok(format!("{between}|{}|{}", all(&one)?, all(&other)?))
        })(),
        "threads" => open(&full).and_then(|file| {
            let start = std::sync::Barrier::new(16);
            let write = |n: u8| {
                start.wait();
                file.seek_write(&[b'a' + n], u64::from(n)).is_ok()
            };
            let written = std::thread::scope(|scope| {
                let writers: Vec<_> = (0..16).map(|n| scope.spawn(move || write(n))).collect();
                writers.into_iter().filter_map(|writer| writer.join().ok()).filter(|done| *done).count()
            });
            Ok(format!("{written} {}", all(&file)?))
        }),
        "reused" => (|| {
            let file = open(&full)?;
            file.seek_write(b"X", 0)?;
            let number = closed_by_a_duplicate(file)?;
            let mut others = Vec::new();
            loop {
                let other = open(&full.with_extension("other"))?;
                if other.as_raw_handle() == number {
                    return all(&other);
                }
                others.push(other);
                if others.len() > 1000 {
                    return Ok("(its number doesn't come back)".into());
                }
            }
        })(),
        "helper" => (|| {
            let file = open(&full)?;
            let ran = std::process::Command::new(std::env::current_exe()?)
                .args([OsStr::new("NUL"), OsStr::new(folder), OsStr::new(&format!("append:{target}"))])
                .status()?;
            let between = all(&file)?;
            file.seek_write(b"P", 0)?;
            Ok(format!("{} {between}|{}", ran.success(), all(&file)?))
        })(),
        "cut" => open(&full).and_then(|file| {
            std::thread::spawn(end_in_a_copy);
            file.seek_write(b"X", 0).map(|_| "it ended too late".into())
        }),
        "work" => Ok(work(&full, target)),
        "again" => grown_by(&full).map(|kilobytes| kilobytes.to_string()),
        _ => return None,
    };
    Some(format!("{way}\t{target}\t{}", done.unwrap_or_else(|e: std::io::Error| format!("failed: {e}"))))
}

/// The first letters of `file`, whatever its position.
fn all(file: &std::fs::File) -> std::io::Result<String> {
    let mut text = [0; 100];
    let read = file.seek_read(&mut text, 0)?;
    Ok(String::from_utf8_lossy(&text[..read]).into_owned())
}

/// Closes `file` without `CloseHandle`; the number its handle had.
fn closed_by_a_duplicate(file: std::fs::File) -> std::io::Result<std::os::windows::io::RawHandle> {
    use windows::Win32::Foundation::{DuplicateHandle, DUPLICATE_CLOSE_SOURCE};
    let number = file.into_raw_handle();
    // SAFETY: this program's own handle, given up by `file`: closed by the call, and the number used only to compare.
    unsafe {
        let own = windows::Win32::System::Threading::GetCurrentProcess();
        let mut copy = HANDLE::default();
        DuplicateHandle(own, HANDLE(number), own, &raw mut copy, 0, false, DUPLICATE_CLOSE_SOURCE)?;
        windows::Win32::Foundation::CloseHandle(copy)?;
    }
    Ok(number)
}

/// Ends this program, as a crash would, once a copy is being made in `Game Output\`.
fn end_in_a_copy() {
    let Some(output) = std::env::var_os(stroma_vfs::launch::OUTPUT_VAR) else { return };
    loop {
        let copying = |entry: std::fs::DirEntry| entry.file_name().to_string_lossy().ends_with(stroma_vfs::COPYING);
        if std::fs::read_dir(&output).is_ok_and(|mut entries| entries.any(|e| e.is_ok_and(copying))) {
            // SAFETY: this program itself.
            let _ = unsafe {
                windows::Win32::System::Threading::TerminateProcess(
                    windows::Win32::System::Threading::GetCurrentProcess(),
                    7,
                )
            };
        }
    }
}

/// By how many KB this program grows while it uses the files in `folder` 1,500 times: opens them to read and to write,
/// asks for some that aren't there, and lists them. (The first rounds don't count: what is kept once is kept.)
fn grown_by(folder: &Path) -> std::io::Result<i64> {
    let files: Vec<_> = std::fs::read_dir(folder)?.filter_map(Result::ok).map(|entry| entry.path()).collect();
    let round = |number: usize| -> std::io::Result<()> {
        let file = &files[number % files.len()];
        std::fs::read(file)?;
        drop(std::fs::OpenOptions::new().read(true).write(true).open(file)?);
        std::fs::metadata(file)?;
        let _ = std::fs::metadata(folder.join("not there"));
        let _ = std::fs::File::open(folder.join("not there either"));
        std::fs::canonicalize(file)?;
        std::fs::read_dir(folder)?.for_each(drop);
        // (a listing that isn't read to its end)
        drop(std::fs::read_dir(folder)?.next());
        Ok(())
    };
    (0..500).try_for_each(round)?;
    let before = private_memory();
    (0..1500).try_for_each(round)?;
    Ok((private_memory() - before) / 1024)
}

/// The bytes only this program has.
fn private_memory() -> i64 {
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    let size = u32::try_from(std::mem::size_of::<PROCESS_MEMORY_COUNTERS>()).unwrap_or(0);
    // SAFETY: this program, and a local of the size given.
    let _ = unsafe {
        K32GetProcessMemoryInfo(windows::Win32::System::Threading::GetCurrentProcess(), &raw mut counters, size)
    };
    i64::try_from(counters.PagefileUsage).unwrap_or(i64::MAX)
}

/// Works on eight files in `folder` with several handles, as the random numbers from `seed` have it, and says what each step
/// gave: the same steps in a plain folder and through the VFS have to give the same.
fn work(folder: &Path, seed: &str) -> String {
    use std::fs::OpenOptions;
    use std::io::Seek as _;
    let mut state = seed.bytes().fold(0x9E37_79B9_7F4A_7C15_u64, |s, b| s.rotate_left(7) ^ u64::from(b)) | 1;
    let mut random = |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) % below
    };
    let place = |file: u64| folder.join(format!("f{file}.txt"));
    let mut open: Vec<(u64, std::fs::File)> = Vec::new();
    let mut said = Vec::new();
    for step in 0..150 {
        let (what, file, other) = (random(16), random(8), random(8));
        let is_open = |file: u64| open.iter().any(|(of, _)| *of == file);
        let letters = vec![b'a' + u8::try_from(random(26)).unwrap_or(0); usize::try_from(random(20)).unwrap_or(0) + 1];
        let at = random(40);
        let (free, other_free) = (!is_open(file), !is_open(other));
        let one = if open.is_empty() { 0 } else { usize::try_from(random(open.len() as u64)).unwrap_or(0) };
        let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).replace('\0', "0");
        let mut keep = |opened: std::io::Result<std::fs::File>| {
            opened.map(|handle| {
                open.push((file, handle));
                String::new()
            })
        };
        let (name, done) = match what {
            0 | 1 => ("open", keep(OpenOptions::new().read(true).write(true).open(place(file)))),
            2 => (
                "open or make",
                keep(OpenOptions::new().read(true).write(true).create(true).truncate(false).open(place(file))),
            ),
            3 => ("append", keep(OpenOptions::new().read(true).append(true).open(place(file)))),
            4 => {
                ("empty", keep(OpenOptions::new().read(true).write(true).create(true).truncate(true).open(place(file))))
            }
            5 => ("make", keep(OpenOptions::new().read(true).write(true).create_new(true).open(place(file)))),
            6 if free => ("delete", std::fs::remove_file(place(file)).map(|()| String::new())),
            7 if free && other_free => {
                ("rename", std::fs::rename(place(file), place(other)).map(|()| format!("to {other}")))
            }
            8 => ("read by name", std::fs::read(place(file)).map(text)),
            9 => ("size", std::fs::metadata(place(file)).map(|m| m.len().to_string())),
            10 => (
                "list",
                std::fs::read_dir(folder).map(|entries| {
                    let entries = entries.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned());
                    entries.collect::<Vec<_>>().join(" ")
                }),
            ),
            _ if open.is_empty() => continue,
            11 => {
                let (of, _) = open.swap_remove(one);
                ("close", Ok(of.to_string()))
            }
            12 => ("write", open[one].1.seek_write(&letters, at).map(|n| format!("{}: {n} at {at}", open[one].0))),
            13 => ("write on", open[one].1.write(&letters).map(|n| format!("{}: {n}", open[one].0))),
            14 => ("cut", open[one].1.set_len(at).map(|()| format!("{}: {at}", open[one].0))),
            _ => {
                let (of, handle) = &mut open[one];
                let mut read = Vec::new();
                let done = handle.seek(std::io::SeekFrom::Start(at / 2)).and_then(|_| handle.read_to_end(&mut read));
                ("read", done.map(|_| format!("{of}: {}", text(read))))
            }
        };
        let done = done.unwrap_or_else(|e| format!("{:?}", e.kind()));
        said.push(format!("{step} {name} {file}: {done}"));
    }
    drop(open);
    let left = (0..8).map(|file| {
        std::fs::read(place(file))
            .map_or_else(|e| format!("{:?}", e.kind()), |b| String::from_utf8_lossy(&b).replace('\0', "0"))
    });
    said.extend(left.enumerate().map(|(file, text)| format!("in the end {file}: {text}")));
    said.join("|")
}

fn main() {
    // SAFETY: no query to close: it answers an error.
    let _ = unsafe { PdhCloseQuery(std::ptr::null_mut()) };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, folder, paths @ ..] = args.as_slice() else { return };
    let mut lines = String::new();
    // (whether the VFS is in this process: what a failing test prints says so)
    // SAFETY: a NUL-terminated name.
    let vfs = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(DLL) };
    let _ = writeln!(lines, "vfs\t\t{}", if vfs.is_ok() { "loaded" } else { "not loaded" });
    for path in paths {
        if let Some(line) = printed(folder, path).or_else(|| several(folder, path)) {
            let _ = writeln!(lines, "{line}");
            continue;
        }
        if let Some((way, target)) = path.split_once(':') {
            let full = Path::new(folder).join(target);
            let done = match way {
                "write" => write(&full),
                // (CreateFileW itself: std::fs makes a relative path full first)
                "relwrite" => write(Path::new(target)),
                "mkdir" => std::fs::create_dir(&full),
                "stdwrite" => std::fs::write(&full, "written!"),
                "append" => {
                    std::fs::OpenOptions::new().append(true).open(&full).and_then(|mut f| f.write_all(b"+more"))
                }
                "rw" => std::fs::OpenOptions::new().read(true).write(true).open(&full).and_then(|mut f| {
                    let mut text = String::new();
                    f.read_to_string(&mut text)?;
                    f.write_all(b"!")
                }),
                "map" => std::fs::OpenOptions::new().read(true).write(true).open(&full).and_then(|f| map_first(&f)),
                "flush" => std::fs::File::open(&full).and_then(|file| file.sync_all()),
                "del" => std::fs::remove_file(&full),
                "rmdir" => std::fs::remove_dir(&full),
                "rmtree" => std::fs::remove_dir_all(&full),
                "child" | "childenv" | "childof" => run_child(way, out, folder, target, &mut lines),
                "module" | "vfs" | "guard" => on_dll(way, target).map_err(std::io::Error::other),
                "import" => imports_from(&full).map_err(std::io::Error::other),
                "header" => directories_unchanged()
                    .then_some(())
                    .ok_or_else(|| std::io::Error::other("the header's directories changed")),
                "entry" => entry_unchanged()
                    .then_some(())
                    .ok_or_else(|| std::io::Error::other("the entry point's code changed")),
                "mv" | "mvat" | "ln" => match target.split_once('>') {
                    Some((from, to)) => {
                        let (from, to) = (Path::new(folder).join(from), Path::new(folder).join(to));
                        match way {
                            "mv" => std::fs::rename(from, to),
                            "mvat" => rename_at(&from, &to),
                            _ => std::fs::hard_link(from, to),
                        }
                    }
                    None => Err(std::io::ErrorKind::InvalidInput.into()),
                },
                _ => std::fs::OpenOptions::new().write(true).open(&full).map(drop),
            };
            let _ = writeln!(lines, "{way}\t{target}\t{}", if done.is_ok() { "ok" } else { "failed" });
            if let Err(why) = &done {
                let _ = writeln!(lines, "{way}.why\t{target}\t{why}"); // (printed when a test fails)
            }
            continue;
        }
        let full = Path::new(folder).join(path);
        let wide: Vec<u16> = full.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
        if path.contains(['*', '?']) {
            let _ = writeln!(lines, "find\t{path}\t{}", find(&wide));
            if let Some(folder) = path.strip_suffix("\\*") {
                let names = std::fs::read_dir(Path::new(&full).parent().expect("(a folder)")).map_or_else(
                    |_| "(none)".to_owned(),
                    |entries| {
                        entries
                            .filter_map(Result::ok)
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join("|")
                    },
                );
                let _ = writeln!(lines, "readdir\t{folder}\t{names}");
            }
            continue;
        }
        let _ = writeln!(lines, "createfile\t{path}\t{}", create_file(&wide));
        let _ = writeln!(lines, "std\t{path}\t{}", std::fs::read_to_string(&full).unwrap_or_else(|_| "(none)".into()));
        // SAFETY: `wide` is NUL-terminated and outlives the calls; the data struct is a local of the right type.
        unsafe {
            let attributes = GetFileAttributesW(PCWSTR(wide.as_ptr()));
            let _ = writeln!(
                lines,
                "attributes\t{path}\t{}",
                if attributes == INVALID_FILE_ATTRIBUTES { "(none)" } else { "found" }
            );
            let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
            let size = GetFileAttributesExW(PCWSTR(wide.as_ptr()), GetFileExInfoStandard, (&raw mut data).cast())
                .map_or_else(|_| "(none)".to_owned(), |()| data.nFileSizeLow.to_string());
            let _ = writeln!(lines, "attributesex\t{path}\t{size}");
        }
        let _ = writeln!(lines, "byname\t{path}\t{}", size_by_name(&wide));
    }
    std::fs::write(out, lines).expect("(the out file can be written)");
}

/// The size that `GetFileInformationByName` tells, which asks without opening the file.
fn size_by_name(wide: &[u16]) -> String {
    use windows::core::{s, w};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    type GetFileInformationByName = unsafe extern "system" fn(PCWSTR, i32, *mut std::ffi::c_void, u32) -> i32;
    /// Where `FILE_STAT_INFORMATION` has the file's end: after its id, four times and the size on the disk.
    const END: usize = 6;
    let mut stat = [0u64; 9];
    // SAFETY: the function's own signature; `wide` is NUL-terminated; `stat` is as large as `FILE_STAT_INFORMATION`, its
    // size passed; 0 asks for that one (`FileStatByNameInfo`).
    let found = unsafe {
        let Ok(kernelbase) = GetModuleHandleW(w!("kernelbase.dll")) else { return "(none)".into() };
        let Some(ask) = GetProcAddress(kernelbase, s!("GetFileInformationByName")) else {
            return "(no such call)".into();
        };
        let ask: GetFileInformationByName = std::mem::transmute(ask);
        ask(PCWSTR(wide.as_ptr()), 0, stat.as_mut_ptr().cast(), 72)
    };
    if found == 0 {
        "(none)".into()
    } else {
        stat[END].to_string()
    }
}

/// The entries `FindFirstFileW` / `FindNextFileW` give for the pattern, or "(none)".
fn find(wide: &[u16]) -> String {
    let mut data = WIN32_FIND_DATAW::default();
    // SAFETY: `wide` is NUL-terminated; `data` is a local; the search handle is closed after use.
    unsafe {
        let Ok(search) = FindFirstFileW(PCWSTR(wide.as_ptr()), &raw mut data) else { return "(none)".into() };
        let mut entries = Vec::new();
        loop {
            let length = data.cFileName.iter().position(|&u| u == 0).unwrap_or(data.cFileName.len());
            let name = String::from_utf16_lossy(&data.cFileName[..length]);
            entries.push(if data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
                format!("{name}:{}", data.nFileSizeLow)
            } else {
                format!("{name}/")
            });
            if FindNextFileW(search, &raw mut data).is_err() {
                break;
            }
        }
        let _ = FindClose(search);
        entries.join("|")
    }
}

/// Renames `from` to `to`, whose name is told relative to its folder, opened first: only ntdll takes such a name.
fn rename_at(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt as _;
    use windows::core::{s, w};
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_RENAME_INFO};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    type Set = unsafe extern "system" fn(HANDLE, *mut [usize; 2], *const FILE_RENAME_INFO, u32, u32) -> i32;
    const DELETE: u32 = 0x1_0000;
    const FILE_RENAME_INFORMATION: u32 = 10;
    let (Some(parent), Some(name)) = (to.parent(), to.file_name()) else {
        return Err(std::io::ErrorKind::InvalidInput.into());
    };
    let folder = std::fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(parent)?;
    let file = std::fs::OpenOptions::new().access_mode(DELETE).open(from)?;
    let name: Vec<u16> = name.to_string_lossy().encode_utf16().collect();
    let size = std::mem::size_of::<FILE_RENAME_INFO>() + name.len() * 2;
    let mut buffer = vec![0u64; size.div_ceil(8)];
    let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    let mut status = [0usize; 2];
    // SAFETY: the buffer is aligned for the structure and has room for it and the name after it; both handles are open;
    // the function has NtSetInformationFile's signature.
    let answer = unsafe {
        (*info).Anonymous.ReplaceIfExists = true;
        (*info).RootDirectory = HANDLE(folder.as_raw_handle());
        (*info).FileNameLength = u32::try_from(name.len() * 2).expect("(short)");
        std::ptr::copy_nonoverlapping(name.as_ptr(), (&raw mut (*info).FileName).cast::<u16>(), name.len());
        let size = u32::try_from(size).expect("(short)");
        let set = GetProcAddress(GetModuleHandleW(w!("ntdll.dll"))?, s!("NtSetInformationFile"));
        let set: Set = std::mem::transmute(set.ok_or(std::io::ErrorKind::NotFound)?);
        set(HANDLE(file.as_raw_handle()), &raw mut status, info, size, FILE_RENAME_INFORMATION)
    };
    if answer < 0 {
        Err(std::io::Error::other(format!("{answer:x}")))
    } else {
        Ok(())
    }
}

/// Puts `V` at the start of `file` through a writable mapping.
fn map_first(file: &std::fs::File) -> std::io::Result<()> {
    // SAFETY: the file's handle is open; the mapping and view are closed after use; the view is at least one byte.
    unsafe {
        let mapping = CreateFileMappingW(HANDLE(file.as_raw_handle()), None, PAGE_READWRITE, 0, 0, None)?;
        let view = MapViewOfFile(mapping, FILE_MAP_WRITE, 0, 0, 0);
        if view.Value.is_null() {
            let _ = CloseHandle(mapping);
            return Err(std::io::Error::last_os_error());
        }
        view.Value.cast::<u8>().write(b'V');
        let _ = FlushViewOfFile(view.Value, 0);
        let _ = UnmapViewOfFile(view);
        let _ = CloseHandle(mapping);
    }
    Ok(())
}

/// Writes `written!` to `path` as a game replacing a file does: `CreateFileW` with `CREATE_ALWAYS`, then `WriteFile`.
/// (Rust's `std::fs::write` opens an existing file and truncates it instead: a write to the file that exists.)
fn write(path: &Path) -> std::io::Result<()> {
    let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    // SAFETY: `wide` is NUL-terminated; the handle is closed after use.
    unsafe {
        let file = CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_READ,
            None,
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )?;
        let mut written = 0u32;
        let done = WriteFile(file, Some(b"written!"), Some(&raw mut written), None);
        let _ = CloseHandle(file);
        done.map_err(Into::into)
    }
}

/// The file's text read through `CreateFileW` and `ReadFile`, or "(none)".
fn create_file(wide: &[u16]) -> String {
    // SAFETY: `wide` is NUL-terminated; the handle is closed after use; the buffer is a local.
    unsafe {
        let Ok(file) = CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_READ,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) else {
            return "(none)".into();
        };
        let mut buffer = [0u8; 256];
        let mut read = 0u32;
        let text = match ReadFile(file, Some(&mut buffer), Some(&raw mut read), None) {
            Ok(()) => String::from_utf8_lossy(&buffer[..read as usize]).into_owned(),
            Err(_) => "(unreadable)".into(),
        };
        let _ = CloseHandle(file);
        text
    }
}

/// Whether this exe's data directories (where its imports are, among others) are as its file has them.
fn directories_unchanged() -> bool {
    const SIZE: usize = 16 * 8;
    let Ok(exe) = std::env::current_exe().and_then(std::fs::read) else { return false };
    let nt = u32::from_le_bytes(exe[0x3C..0x40].try_into().unwrap_or_default()) as usize;
    let at = nt + 24 + if cfg!(target_pointer_width = "64") { 112 } else { 96 };
    // SAFETY: this process's exe as Windows mapped it, its header first, at the same offsets as in its file.
    let mapped = unsafe {
        let Ok(base) = windows::Win32::System::LibraryLoader::GetModuleHandleW(PCWSTR::null()) else { return false };
        std::slice::from_raw_parts((base.0 as *const u8).add(at), SIZE)
    };
    exe.get(at..at + SIZE) == Some(mapped)
}

/// Whether the first 32 bytes at this exe's entry point are as its file has them.
fn entry_unchanged() -> bool {
    let Ok(exe) = std::env::current_exe().and_then(std::fs::read) else { return false };
    let read = |at: usize| u32::from_le_bytes(exe[at..at + 4].try_into().unwrap_or_default()) as usize;
    let nt = read(0x3C);
    let entry = read(nt + 0x28);
    let sections = nt + 24 + usize::from(u16::from_le_bytes([exe[nt + 20], exe[nt + 21]]));
    let count = usize::from(u16::from_le_bytes([exe[nt + 6], exe[nt + 7]]));
    // (the entry point's place in the file: its section's raw data, as far in as the entry is in the section)
    let Some(offset) = (0..count).map(|i| sections + 40 * i).find_map(|s| {
        let (size, address, raw) = (read(s + 8), read(s + 12), read(s + 20));
        (address..address + size).contains(&entry).then(|| raw + entry - address)
    }) else {
        return false;
    };
    // SAFETY: this process's exe as Windows mapped it; the entry point and the 32 bytes after are its code.
    let mapped = unsafe {
        let Ok(base) = windows::Win32::System::LibraryLoader::GetModuleHandleW(PCWSTR::null()) else { return false };
        std::slice::from_raw_parts((base.0 as *const u8).add(entry), 32)
    };
    exe.get(offset..offset + 32) == Some(mapped)
}
