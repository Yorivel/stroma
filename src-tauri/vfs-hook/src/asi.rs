//! ASI mods (docs/VFS.md, "Root files and DLL loaders"): the game's exe named by `ASI_EXE_VAR` (a path in the
//! game's folder, `bin64\CrimsonDesert.exe`) loads every `.asi` in its folder as the game sees it (the mods' and the
//! game's own, through the hooks), in name order, as ASI loaders do. No ASI loader mod is needed.
//!
//! They load at the exe's first call of a function its C runtime calls as it starts ([`FIRST_CALLS`]), as ASI
//! loaders do: Windows has loaded and started every DLL the exe imports by then (loading more while it is busy with
//! them would hold its loader lock), and none of the game's own code has run. Each of those functions it imports has
//! its address in the exe's import table swapped; the first call puts them all back and loads the game plugin's
//! loader ([`load_loader`]), then the ASIs. The exe's code
//! is never changed, which a protected exe checks (Crimson Desert quit at once, exit code 1, when its entry point was
//! hooked; 2026-12-15). Several, because which one comes first depends on the C runtime: since Windows 8 the loader
//! sets the security cookie, so `GetSystemTimeAsFileTime` isn't called at all. Programs the game starts inherit the
//! variable but aren't that exe: they load nothing.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Once, OnceLock};

use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, LoadLibraryW};
use windows::Win32::System::Memory::{VirtualProtect, PAGE_PROTECTION_FLAGS, PAGE_READWRITE};

/// A function taking one pointer and returning nothing (all of [`FIRST_CALLS`] but `IsProcessorFeaturePresent`).
type Pointer = extern "system" fn(*mut c_void);

/// The functions the C runtime's start-up calls (the CRT's `__isa_available_init` and `__scrt_initialize_type_info`,
/// `GetStartupInfoW` for older runtimes, the security cookie's on Windows 7), each with its stand-in.
const FIRST_CALLS: [(&[u8], usize); 4] = [
    (b"IsProcessorFeaturePresent", 0),
    (b"InitializeSListHead", 1),
    (b"GetStartupInfoW", 2),
    (b"GetSystemTimeAsFileTime", 3),
];

/// Each swapped slot of the import table, with the function it held (by [`FIRST_CALLS`]' index).
static SLOTS: OnceLock<[Option<(usize, usize)>; 4]> = OnceLock::new();
static FOLDER: OnceLock<PathBuf> = OnceLock::new();
static LOADED: Once = Once::new();

/// Swaps the [`FIRST_CALLS`] in this process's import table when it is the exe named by `ASI_EXE_VAR` (`game`: the
/// game's folder, spelt long).
pub(crate) fn hook_first_call(game: &str) {
    let Some(wanted) = std::env::var_os(stroma_vfs::launch::ASI_EXE_VAR) else {
        return say(&stroma_vfs::access::step(0, 0, "")); // (nothing to load: the mods' files are all in)
    };
    let wanted = Path::new(game).join(wanted);
    let mut buffer = [0u16; 1024];
    // SAFETY: no module: this process's exe; the buffer is a local.
    let length = unsafe { GetModuleFileNameW(None, &mut buffer) } as usize;
    let exe = String::from_utf16_lossy(&buffer[..length]);
    let exe = crate::short::long_form(&buffer[..length]).map_or(exe, |long| String::from_utf16_lossy(&long));
    if stroma_vfs::name::key(&exe) != stroma_vfs::name::key(&wanted.to_string_lossy()) {
        return;
    }
    let Some(folder) = wanted.parent() else { return };
    let _ = FOLDER.set(folder.to_path_buf());
    // SAFETY: the exe as Windows mapped it, its imports bound (this runs as a DLL the exe imports starts).
    let Ok(base) = (unsafe { GetModuleHandleW(PCWSTR::null()) }) else { return };
    let base = base.0 as usize;
    let stand_ins: [usize; 4] = [
        is_processor_feature_present as *const () as usize,
        stand_in::<1> as *const () as usize,
        stand_in::<2> as *const () as usize,
        stand_in::<3> as *const () as usize,
    ];
    let mut slots = [None; 4];
    for (name, i) in FIRST_CALLS {
        // SAFETY: the exe's image, as above; a slot found holds a function's address.
        if let Some(slot) = unsafe { import_slot(base, name) } {
            slots[i] = Some((slot, unsafe { (slot as *const usize).read() }));
        }
    }
    if SLOTS.set(slots).is_ok() {
        for (i, found) in slots.iter().enumerate() {
            if let Some((slot, _)) = found {
                // SAFETY: a slot of the import table, written while its page is writable.
                unsafe { write_slot(*slot, stand_ins[i]) };
            }
        }
    }
}

/// The first of the swapped functions the exe calls: every slot gets its function back and the ASIs load (once).
fn first_call() {
    LOADED.call_once(|| {
        for (slot, original) in SLOTS.get().into_iter().flatten().flatten() {
            // SAFETY: a slot swapped in `hook_first_call`, given back the address it held.
            unsafe { write_slot(*slot, *original) };
        }
        let asi_mods = FOLDER.get().map_or_default(|folder| asi_mods(folder));
        let loader = std::env::var_os(stroma_vfs::launch::LOADER_VAR);
        let before = usize::from(loader.is_some());
        let all = before + asi_mods.len();
        if let Some(loader) = loader {
            say(&stroma_vfs::access::step(0, all, "Mounting the mods' files"));
            load_loader(Path::new(&loader));
        }
        for (i, asi) in asi_mods.iter().enumerate() {
            load(asi, &|name| stroma_vfs::access::step(before + i, all, &format!("Loading {name}")));
        }
        say(&stroma_vfs::access::step(all, all, ""));
    });
}

/// The function [`FIRST_CALLS`]' entry `i` held.
fn original(i: usize) -> usize {
    SLOTS.get().and_then(|slots| slots[i]).map_or(0, |(_, original)| original)
}

/// Stands in for the [`Pointer`] functions of [`FIRST_CALLS`] (entry `I`).
extern "system" fn stand_in<const I: usize>(argument: *mut c_void) {
    first_call();
    // SAFETY: the function the slot held, of this signature.
    let original: Pointer = unsafe { std::mem::transmute(original(I)) };
    original(argument);
}

/// Stands in for `IsProcessorFeaturePresent`.
extern "system" fn is_processor_feature_present(feature: u32) -> i32 {
    first_call();
    // SAFETY: the function the slot held, of this signature.
    let original: extern "system" fn(u32) -> i32 = unsafe { std::mem::transmute(original(0)) };
    original(feature)
}

/// The import table slot of the function `wanted` (any DLL's) in the image at `base`, if it imports it by name.
///
/// # Safety
/// `base` is a mapped PE32+ image with its imports bound.
unsafe fn import_slot(base: usize, wanted: &[u8]) -> Option<usize> {
    let at = |offset: usize| (base + offset) as *const u8;
    let read_u32 = |offset: usize| at(offset).cast::<u32>().read_unaligned() as usize;
    let nt = read_u32(0x3C);
    // (the optional header follows the 4-byte signature and the 20-byte file header; its data directory starts
    // 112 bytes in for PE32+, the import table's entry second)
    let imports = read_u32(nt + 24 + 112 + 8);
    if imports == 0 {
        return None;
    }
    let mut descriptor = imports;
    loop {
        let (names, name, bound) = (read_u32(descriptor), read_u32(descriptor + 12), read_u32(descriptor + 16));
        if name == 0 {
            return None;
        }
        let names = if names == 0 { bound } else { names };
        for i in 0.. {
            let entry = at(names + i * 8).cast::<usize>().read_unaligned(); // (PE32+: 8 bytes, as usize here)
            if entry == 0 {
                break;
            }
            if entry >> (usize::BITS - 1) == 0 {
                // (IMAGE_IMPORT_BY_NAME: a 2-byte hint, then the name)
                let name = std::ffi::CStr::from_ptr(at(entry + 2).cast());
                if name.to_bytes() == wanted {
                    return Some(base + bound + i * 8);
                }
            }
        }
        descriptor += 20;
    }
}

/// Writes `value` into an import table slot, its page made writable for it.
///
/// # Safety
/// `slot` is an import table slot of a mapped image.
unsafe fn write_slot(slot: usize, value: usize) {
    let mut old = PAGE_PROTECTION_FLAGS(0);
    if VirtualProtect(slot as *const c_void, 8, PAGE_READWRITE, &raw mut old).is_ok() {
        (slot as *mut usize).write(value);
        let _ = VirtualProtect(slot as *const c_void, 8, old, &raw mut old);
    }
}

/// Writes `line` to the session log, for Stroma to see now.
fn say(line: &str) {
    if let Some(log) = std::env::var_os(stroma_vfs::launch::LOG_VAR) {
        stroma_vfs::access::tell(Path::new(&log), line);
    }
}

/// Loads the game plugin's loader (`LOADER_VAR`), before the ASI mods. It says itself in the session log what it does.
fn load_loader(path: &Path) {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a NUL-terminated path, alive for the call.
    if let Err(e) = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) } {
        let text = format!("Windows wouldn't load {}: {}", path.display(), e.message());
        say(&stroma_vfs::access::loader(false, &text));
    }
}

/// Every `.asi` in `folder`, in name order (the folder as the game sees it: the hooks are on).
fn asi_mods(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("asi")) && p.is_file())
        .collect();
    found.sort_by_key(|p| stroma_vfs::name::key(&p.file_name().unwrap_or_default().to_string_lossy()));
    found
}

/// Loads the ASI mod at `path`; `step` is the session log's line before it, for its name.
fn load(path: &Path, step: &dyn Fn(&str) -> String) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    say(&step(&name));
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a NUL-terminated path, alive for the call; loading is what an ASI loader does.
    let loaded = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }.is_ok();
    say(&stroma_vfs::access::asi(&name, loaded));
}
