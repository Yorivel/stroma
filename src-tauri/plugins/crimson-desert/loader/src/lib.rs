//! `StromaCrimsonDesert.dll`, the loader of Crimson Desert's plugin: serves the game the mods' packed files.
//!
//! Crimson Desert reads its data from packs (`0012\0.paz`, indexed by `0.pamt`), not as files, so the virtual file
//! system alone can't give it a mod's `ui\hud.css`. `StromaVFS.dll` loads this DLL into the game before the ASI mods.
//! It reads the same compiled index, finds the game's own pack lookups ([`locate`]) and hooks them with `MinHook`.
//! For a path a mod provides ([`served`]) they answer:
//!
//! - **find** (which pack holds it, and where): the mod's file itself is the pack, the data at offset 0, as long as the
//!   file, not compressed nor encrypted. The engine then opens and reads it with its own code.
//! - **the index lookup** (does it exist): yes, also for a file the game's packs don't have.
//! - **the size calls**: the mod's file's size.
//! - **the direct read** takes the entry the index lookup names from the game's own pack, so for it the file isn't there.
//!
//! Nothing on disk changes. When a game update changed one of them, none is hooked: the session log says so
//! (`access::loader`) and Stroma tells the user once the game has ended.
#![allow(non_snake_case)] // (named as the DLL is)

mod image;
mod locate;
#[path = "../../src/place.rs"]
mod place;
mod served;

use std::ffi::{c_char, c_void, CStr};
use std::io::Write as _;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use stroma_vfs::access;
use stroma_vfs::launch::{INDEX_VAR, LOG_VAR};
use stroma_vfs::stored::Stored;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

use image::Image;
use served::{Files, Served, Text};

/// What the hooks need, set before they go in.
struct State {
    files: Files,
    log: Option<std::fs::File>,
}

static STATE: OnceLock<State> = OnceLock::new();

/// Windows calls this as `StromaVFS.dll` loads it, before the game's own code runs.
#[unsafe(no_mangle)]
pub extern "system" fn DllMain(_module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        start();
    }
    BOOL(1)
}

/// Serves the packed files of the index to this process's exe; the session log gets what it does.
fn start() {
    let Some(bytes) = std::env::var_os(INDEX_VAR).and_then(|path| std::fs::read(path).ok()) else { return };
    let Ok(index) = Stored::new(&bytes) else { return };
    let log = std::env::var_os(LOG_VAR).map(PathBuf::from);
    // SAFETY: no name: this process's exe, mapped for as long as it runs.
    let Ok(base) = (unsafe { GetModuleHandleW(PCWSTR::null()) }) else { return };
    serve(base.0 as usize, &index, log.as_deref());
}

/// Hooks the lookups of the exe at `base` when the index has packed files.
fn serve(base: usize, index: &Stored, log: Option<&Path>) {
    let write = |line: &str| {
        if let Some(log) = log {
            access::tell(log, line);
        }
    };
    let say = |ok: bool, text: &str| write(&access::loader(ok, text));
    let files = Files::of(index);
    for file in &files.left_out {
        say(false, &format!("left out {file}"));
    }
    if files.len() == 0 {
        return;
    }
    let count = files.len();
    write(&access::part(1, 2, "Finding the game's file lookups"));
    // SAFETY: an exe mapped for good, as the callers have it.
    let found = match unsafe { mapped(base) } {
        Some(image) => locate::locate(&image),
        None => Err("its exe can't be read".into()),
    };
    let found = match found {
        Ok(found) => found,
        Err(why) => {
            return say(false, &format!("the game changed, so its mods' {count} packed files weren't served ({why})"))
        }
    };
    DIRECT_READ[0].store(base + found.direct_read.start, Ordering::Relaxed);
    DIRECT_READ[1].store(found.direct_read.len(), Ordering::Relaxed);
    if STATE
        .set(State {
            files,
            log: log.and_then(|path| std::fs::OpenOptions::new().create(true).append(true).open(path).ok()),
        })
        .is_err()
    {
        return;
    }
    let hooks = [
        (found.find, find as *mut c_void, &FIND),
        (found.index, index_lookup as *mut c_void, &INDEX),
        (found.sizes[0], size::<0> as *mut c_void, &SIZES[0]),
        (found.sizes[1], size::<1> as *mut c_void, &SIZES[1]),
    ];
    match hook(base, hooks) {
        Ok(()) => {
            say(true, &format!("serves {count} packed files ({found:X?})"));
            write(&access::mounted(&format!("{count} packed {}", if count == 1 { "file" } else { "files" })));
        }
        Err(why) => say(false, &format!("the game's lookups can't be hooked: {why}")),
    }
}

/// Puts every hook in, or none.
fn hook(base: usize, hooks: [(usize, *mut c_void, &'static OnceLock<usize>); 4]) -> Result<(), String> {
    for (target, detour, original) in hooks {
        // SAFETY: a function `locate` recognised, and a detour of its signature; its original is kept before the
        // hooks go on.
        let trampoline = unsafe { minhook::MinHook::create_hook((base + target) as *mut c_void, detour) };
        let trampoline = trampoline.map_err(|e| format!("{e:?}"))?;
        let _ = original.set(trampoline as usize);
    }
    // SAFETY: each has its original.
    unsafe { minhook::MinHook::enable_all_hooks() }.map_err(|e| format!("{e:?}"))
}

/// The running exe, its readable parts only.
///
/// # Safety
/// `base` is where a 64-bit exe is mapped, for good.
unsafe fn mapped(base: usize) -> Option<Image<'static>> {
    // (SizeOfImage: 56 bytes into the optional header, which follows the signature and the file header)
    // SAFETY: the DOS header's e_lfanew and the optional header's SizeOfImage, both inside the headers of the mapped
    // exe (the caller's promise), which are always readable; aligned as the PE format lays them out.
    let nt = unsafe { ((base + 0x3C) as *const u32).read() } as usize;
    // SAFETY: as above.
    let size = unsafe { ((base + nt + 24 + 56) as *const u32).read() } as usize;
    // SAFETY: the image's address range; `Image` reads only the parts given as readable.
    let bytes = unsafe { std::slice::from_raw_parts(base as *const u8, size) };
    Image::new(bytes, base as u64, |section| {
        let (mut parts, mut at): (Vec<Range<usize>>, usize) = (Vec::new(), section.start);
        while at < section.end {
            let mut about = MEMORY_BASIC_INFORMATION::default();
            let length = size_of::<MEMORY_BASIC_INFORMATION>();
            // SAFETY: asks about an address; writes into a local of the length given.
            if unsafe { VirtualQuery(Some((base + at) as *const c_void), &raw mut about, length) } == 0 {
                break;
            }
            let end = (about.BaseAddress as usize + about.RegionSize - base).min(section.end);
            if about.State == MEM_COMMIT && (about.Protect & (PAGE_NOACCESS | PAGE_GUARD)).0 == 0 {
                match parts.last_mut() {
                    Some(last) if last.end == at => last.end = end,
                    _ => parts.push(at..end),
                }
            }
            at = end;
        }
        parts
    })
}

/// The mods' file for a key of the game's (its path is `**key`).
///
/// # Safety
/// `key` is null or a key of the game's.
unsafe fn served(key: *const *const *const c_char) -> Option<(&'static State, &'static Served, &'static CStr)> {
    let state = STATE.get()?;
    // SAFETY: `key` is null or the game's key (the caller's promise), whose first pointer is null or to its text.
    let text = unsafe { key.as_ref()?.as_ref()? };
    if text.is_null() {
        return None;
    }
    // SAFETY: the engine's strings end with a zero.
    let path = unsafe { CStr::from_ptr(*text) };
    Some((state, state.files.get(path.to_bytes())?, path))
}

type Key = *const *const *const c_char;

/// Where a file's data is in its pack.
#[repr(C)]
struct Record {
    offset: u32,
    stored: u32,
    size: u32,
    /// (bits: 2 compressed, 0x30 encrypted; then three bytes of the pack's)
    flags: u32,
    hash: u32,
}

type Find = unsafe extern "system" fn(*mut c_void, Key, *mut *const Text, *mut Record) -> bool;
type Index = unsafe extern "system" fn(*mut c_void, Key, *mut u8, *mut u64, *mut u32) -> bool;
type Size = unsafe extern "system" fn(*mut c_void, Key, *mut u64) -> bool;

static FIND: OnceLock<usize> = OnceLock::new();
static INDEX: OnceLock<usize> = OnceLock::new();
static SIZES: [OnceLock<usize>; 2] = [OnceLock::new(), OnceLock::new()];

/// The hooked function behind `original`.
///
/// # Safety
/// `F` is its signature, and its hook is in.
unsafe fn original<F: Copy>(original: &OnceLock<usize>) -> F {
    // SAFETY: the caller's; a function pointer is a usize wide.
    unsafe { std::mem::transmute_copy(original.get().unwrap_unchecked()) }
}

unsafe extern "system" fn find(map: *mut c_void, key: Key, pack: *mut *const Text, out: *mut Record) -> bool {
    // SAFETY: the game calls this with a key of its own (or null), as `served` takes.
    let Some((state, file, path)) = (unsafe { served(key) }) else {
        // SAFETY: this detour runs, so its hook is in; `Find` is the function's signature; the game's arguments.
        return unsafe { original::<Find>(&FIND)(map, key, pack, out) };
    };
    let size = file.size();
    // SAFETY: what the game passes its own function: a string of its own to set (the empty one, which isn't
    // counted, so nothing is let go) and a record to fill.
    unsafe {
        pack.write(&raw const file.text);
        out.write(Record { offset: 0, stored: size, size, flags: 0, hash: 0 });
    }
    if !file.told.swap(true, Ordering::Relaxed) {
        if let Some(mut log) = state.log.as_ref() {
            let path = path.to_string_lossy().trim_start_matches('/').replace('/', "\\");
            let _ = log.write_all(access::opened(file.layer, &path).as_bytes());
        }
    }
    true
}

/// The direct read's code: where it starts, and how long it is.
static DIRECT_READ: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

/// The index lookup's hook: goes on to [`index_for_direct_read`] when the direct read called it (the address it returns
/// to is in [`DIRECT_READ`]), else to [`index_for_the_rest`]. It leaves the arguments and the stack as they came.
#[unsafe(naked)]
unsafe extern "system" fn index_lookup(_: *mut c_void, _: Key, _: *mut u8, _: *mut u64, _: *mut u32) -> bool {
    std::arch::naked_asm!(
        "lea r10, [rip + {direct}]",
        "mov rax, [rsp]",
        "sub rax, [r10]",
        "cmp rax, [r10 + 8]",
        "jb {for_direct_read}",
        "jmp {for_the_rest}",
        direct = sym DIRECT_READ,
        for_direct_read = sym index_for_direct_read,
        for_the_rest = sym index_for_the_rest,
    )
}

/// The direct read would take the entry named from the game's own pack: a mod's file isn't there for it.
unsafe extern "system" fn index_for_direct_read(
    map: *mut c_void,
    key: Key,
    group: *mut u8,
    extra: *mut u64,
    entry: *mut u32,
) -> bool {
    // SAFETY: the game's key, as `served` takes; the hook is in (`index_lookup` runs), `Index` its signature, and the
    // game's arguments go on as they came.
    unsafe { served(key).is_none() && original::<Index>(&INDEX)(map, key, group, extra, entry) }
}

/// A mod's file exists, in the packs or not. (The answer names no real entry: the callers that read one are answered
/// by the other hooks, and `locate` makes sure there are no more. Where the entry is a pointer the caller's is null
/// already, and stays so.)
unsafe extern "system" fn index_for_the_rest(
    map: *mut c_void,
    key: Key,
    group: *mut u8,
    extra: *mut u64,
    entry: *mut u32,
) -> bool {
    // SAFETY: as in `index_for_direct_read`.
    if unsafe { served(key) }.is_none() {
        // SAFETY: as in `index_for_direct_read`.
        return unsafe { original::<Index>(&INDEX)(map, key, group, extra, entry) };
    }
    // SAFETY: each is null or the game's own to write.
    unsafe {
        if let Some(group) = group.as_mut() {
            *group = 0;
        }
        if let Some(extra) = extra.as_mut() {
            *extra = 0;
        }
        if let Some(entry) = entry.as_mut() {
            *entry = 0;
        }
    }
    true
}

unsafe extern "system" fn size<const I: usize>(map: *mut c_void, key: Key, out: *mut u64) -> bool {
    // SAFETY: the game's key, as `served` takes.
    let Some((_, file, _)) = (unsafe { served(key) }) else {
        // SAFETY: this detour runs, so hook `I` is in; `Size` is its signature; the game's arguments.
        return unsafe { original::<Size>(&SIZES[I])(map, key, out) };
    };
    // SAFETY: the game's own to write.
    if let Some(out) = unsafe { out.as_mut() } {
        *out = u64::from(file.size());
    }
    true
}

#[cfg(test)]
mod tests {
    use stroma_vfs::Layer;

    use super::*;

    /// The game's direct read: asks the index lookup itself.
    #[inline(never)]
    unsafe extern "system" fn direct_read(key: Key) -> bool {
        let mut entry = 7;
        // SAFETY: the hook as the game calls it: a key of the test's, the outputs null or a local.
        let there = unsafe {
            index_lookup(std::ptr::null_mut(), key, std::ptr::null_mut(), std::ptr::null_mut(), &raw mut entry)
        };
        std::hint::black_box(entry) == 0 && there
    }

    unsafe extern "system" fn not_found(_: *mut c_void, _: Key, _: *mut *const Text, _: *mut Record) -> bool {
        false
    }

    unsafe extern "system" fn no_size(_: *mut c_void, _: Key, _: *mut u64) -> bool {
        false
    }

    #[test]
    fn the_hooks_answer_for_the_mods_files_and_pass_the_rest_on() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let dir = tmp.path().join("Mod");
        std::fs::create_dir_all(dir.join("ui")).expect("(made)");
        std::fs::write(dir.join("ui\\hud.css"), "12345").expect("(written)");
        let layer = Layer { name: "Mod".into(), dir, target: String::new(), skip: Vec::new() };
        let bytes = stroma_vfs::Index::compile(tmp.path(), &[layer]).expect("(it compiles)").to_bytes();
        let log = tmp.path().join("Session.log");
        DIRECT_READ[0].store(direct_read as *const () as usize, Ordering::Relaxed);
        DIRECT_READ[1].store(0x100, Ordering::Relaxed);
        let state = State {
            files: Files::of(&Stored::new(&bytes).expect("(it reads back)")),
            log: std::fs::File::create(&log).ok(),
        };
        assert!(STATE.set(state).is_ok());
        FIND.set(not_found as *const () as usize).expect("(once)");
        SIZES[0].set(no_size as *const () as usize).expect("(once)");

        let (ours, other) = (c"/ui/Hud.css".as_ptr(), c"ui/other.css".as_ptr());
        let (ours, other) = (&raw const ours, &raw const other);
        let (ours, other) = (&raw const ours, &raw const other);
        let map = std::ptr::null_mut();
        let mut pack = std::ptr::null();
        let mut record = Record { offset: 9, stored: 9, size: 9, flags: 9, hash: 9 };
        let mut length = 0;
        let (mut group, mut entry) = (9, 9);
        // SAFETY: keys and answers laid out as the game's, all locals.
        unsafe {
            for _ in 0..2 {
                assert!(find(map, ours, &raw mut pack, &raw mut record));
            }
            assert!(!find(map, other, &raw mut pack, &raw mut record));
            assert!(size::<0>(map, ours, &raw mut length) && !size::<0>(map, other, &raw mut length));
            assert!(index_lookup(map, ours, &raw mut group, std::ptr::null_mut(), &raw mut entry));
            assert!(!direct_read(ours), "not there for the direct read");
            DIRECT_READ[1].store(0, Ordering::Relaxed);
            assert!(direct_read(ours), "(it is for any other caller)");
        }
        assert_eq!((record.offset, record.stored, record.size, record.flags), (0, 5, 5, 0));
        assert_eq!((length, group, entry), (5, 0, 0));
        assert!(!pack.is_null());
        assert_eq!(std::fs::read_to_string(log).expect("(written)"), "0\tui\\Hud.css\n", "told once");
    }

    /// On the game itself: its exe (`STROMA_GAME_EXE`) mapped here, none of its code run, the hooks put in and called.
    /// Run it by itself after each game update (`--ignored`).
    #[test]
    #[ignore = "needs the game"]
    fn the_installed_games_lookups_are_hooked() {
        use std::os::windows::ffi::OsStrExt as _;
        use windows::Win32::System::LibraryLoader::{LoadLibraryExW, DONT_RESOLVE_DLL_REFERENCES};
        let exe = std::env::var_os("STROMA_GAME_EXE").expect("STROMA_GAME_EXE names the game's exe");
        let exe: Vec<u16> = exe.encode_wide().chain([0]).collect();
        // SAFETY: a NUL-terminated path; mapped only, as the flag says.
        let base = unsafe { LoadLibraryExW(PCWSTR(exe.as_ptr()), None, DONT_RESOLVE_DLL_REFERENCES) };
        let base = base.expect("(it maps)").0 as usize;
        // SAFETY: mapped for as long as the test runs.
        let locate = || locate::locate(&unsafe { mapped(base) }.expect("an exe"));
        let found = locate().expect("known");
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let dir = tmp.path().join("Mod");
        std::fs::create_dir_all(dir.join("ui")).expect("(made)");
        std::fs::write(dir.join("ui\\hud.css"), "12345").expect("(written)");
        let layer = Layer { name: "Mod".into(), dir, target: String::new(), skip: Vec::new() };
        let bytes = stroma_vfs::Index::compile(tmp.path(), &[layer]).expect("(it compiles)").to_bytes();
        let log = tmp.path().join("Session.log");
        serve(base, &Stored::new(&bytes).expect("(it reads back)"), Some(&log));
        let said = std::fs::read_to_string(&log).expect("(written)");
        println!("{said}");
        assert!(
            said.contains("\nloader\tserves 1 packed files") && said.ends_with("mounted\t1 packed file\n"),
            "{said}"
        );

        assert!(locate().expect_err("hooked").contains("another tool"), "the game's own functions have the hooks");
        let key = c"ui/hud.css".as_ptr();
        let key = &raw const key;
        let (mut pack, mut length, mut entry) = (std::ptr::null(), 0, 9);
        let mut record = Record { offset: 9, stored: 9, size: 9, flags: 9, hash: 9 };
        let map = std::ptr::null_mut();
        // SAFETY: the hooked functions, called for the mod's file, which the hooks answer by themselves.
        unsafe {
            let at = |rva: usize| (base + rva) as *const ();
            let find: Find = std::mem::transmute(at(found.find));
            let index: Index = std::mem::transmute(at(found.index));
            let size: Size = std::mem::transmute(at(found.sizes[1]));
            assert!(find(map, &raw const key, &raw mut pack, &raw mut record));
            assert!(index(map, &raw const key, std::ptr::null_mut(), std::ptr::null_mut(), &raw mut entry));
            assert!(size(map, &raw const key, &raw mut length));
        }
        assert_eq!((record.size, length, entry), (5, 5, 0));
    }
}
