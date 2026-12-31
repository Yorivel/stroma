//! ASI mods (docs/VFS.md, "Root files and DLL loaders"): the game's exe named by `ASI_EXE_VAR` (a path in the
//! game's folder, `bin64\CrimsonDesert.exe`) loads every `.asi` in its folder as the game sees it (the mods' and the
//! game's own, through the hooks), in name order, as ASI loaders do. No ASI loader mod is needed.
//!
//! They load at the exe's first call of a function its C runtime calls as it starts ([`FIRST_CALLS`]), as ASI
//! loaders do: Windows has loaded and started every DLL the exe imports by then (loading more while it is busy with
//! them would hold its loader lock), and none of the game's own code has run. Each of those functions it imports has
//! its address in the exe's import table swapped; the first call puts them back and loads the game plugin's
//! loader ([`load_loader`]), then the ASIs. Before those, the mods' copies of DLLs the game imports ([`Proxies`]). The
//! exe's code is never changed, which a protected exe checks (Crimson Desert quit at once, exit code 1, when its entry point was
//! hooked; 2026-12-15). Several, because which one comes first depends on the C runtime: since Windows 8 the loader
//! sets the security cookie, so `GetSystemTimeAsFileTime` isn't called at all. `_initterm_e` starts the runtime's own parts, the
//! others are called within it: mods' DLLs that wait for that very call (the preloader of Skyrim's Engine Fixes) have to be in before
//! it, and it is made as the import table has it once they are. Programs the game starts inherit the
//! variable but aren't that exe: they load nothing.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Once, OnceLock};

use stroma_vfs::access::Loaded;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{ERROR_MOD_NOT_FOUND, HMODULE};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Memory::{VirtualProtect, PAGE_PROTECTION_FLAGS, PAGE_READWRITE};
use windows::Win32::System::ProcessStatus::K32EnumProcessModules;
use windows::Win32::System::Threading::{GetCurrentProcess, SleepEx};

/// A function taking one pointer and returning nothing (what [`stand_in`] stands in for).
type Pointer = extern "system" fn(*mut c_void);
/// The C runtime's `_initterm_e`: runs the functions from the first place of a list up to the last, until one fails.
type RunAll = extern "C" fn(*const c_void, *const c_void) -> i32;

/// The functions the C runtime's start-up calls (the CRT's `__isa_available_init` and `__scrt_initialize_type_info`,
/// `GetStartupInfoW` for older runtimes, the security cookie's on Windows 7), and the one that starts the runtime.
const FIRST_CALLS: [&[u8]; 5] = [
    b"IsProcessorFeaturePresent",
    b"InitializeSListHead",
    b"GetStartupInfoW",
    b"GetSystemTimeAsFileTime",
    b"_initterm_e",
];

/// What stands in for each of [`FIRST_CALLS`].
fn stand_ins() -> [usize; FIRST_CALLS.len()] {
    [
        is_processor_feature_present as *const () as usize,
        stand_in::<1> as *const () as usize,
        stand_in::<2> as *const () as usize,
        stand_in::<3> as *const () as usize,
        run_all as *const () as usize,
    ]
}

/// Each swapped slot of the import table, with the function it held (by [`FIRST_CALLS`]' index).
static SLOTS: OnceLock<[Option<(usize, usize)>; FIRST_CALLS.len()]> = OnceLock::new();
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
    let mut slots = [None; FIRST_CALLS.len()];
    // SAFETY: the exe's image, as above.
    let imports = unsafe { imports(base) };
    for (i, name) in FIRST_CALLS.into_iter().enumerate() {
        if let Some(Import { slot, .. }) = imports.iter().find(|import| import.is(name)) {
            // SAFETY: an import table's slot holds a function's address.
            slots[i] = Some((*slot, unsafe { (*slot as *const usize).read() }));
        }
    }
    if SLOTS.set(slots).is_ok() {
        for (found, stand_in) in slots.iter().zip(stand_ins()) {
            if let Some((slot, _)) = found {
                // SAFETY: a slot of the import table, written while its page is writable.
                unsafe { write_slot(*slot, stand_in) };
            }
        }
    }
}

/// The exe calls [`FIRST_CALLS`]' entry `called`. The first time, the slots get their functions back and the ASIs load.
/// The function to go on with: the one the slot held, or what a DLL just loaded put there to be called in its place.
fn first_call(called: usize) -> usize {
    let mut next = original(called);
    LOADED.call_once(|| {
        for (i, (found, stand_in)) in SLOTS.get().into_iter().flatten().zip(stand_ins()).enumerate() {
            let Some((slot, original)) = *found else { continue };
            // (another DLL's own function in our place, as SKSE's, stays: it calls ours when it is done. The one that did so
            // now goes too, or what comes after it would lead back here)
            // SAFETY: a slot swapped in `hook_first_call`, given back the address it held.
            unsafe {
                if i == called || (slot as *const usize).read() == stand_in {
                    write_slot(slot, original);
                }
            }
        }
        load_overlay();
        let asi_mods = FOLDER.get().map_or_default(|folder| asi_mods(folder));
        let proxies = FOLDER.get().map_or_default(|folder| Proxies::find(folder));
        let loader = std::env::var_os(stroma_vfs::launch::LOADER_VAR);
        let before = proxies.dlls.len() + usize::from(loader.is_some());
        let all = before + asi_mods.len();
        proxies.load(&|done, name| stroma_vfs::access::step(done, all, &format!("Loading {name}")));
        if !proxies.dlls.is_empty() {
            deliver_queued();
        }
        if let Some(loader) = loader {
            say(&stroma_vfs::access::step(proxies.dlls.len(), all, "Mounting the mods' files"));
            load_loader(Path::new(&loader));
        }
        for (i, asi) in asi_mods.iter().enumerate() {
            let _ = load(asi, &|name| stroma_vfs::access::step(before + i, all, &format!("Loading {name}")));
        }
        say(&stroma_vfs::access::step(all, all, ""));
        if let Some((slot, _)) = SLOTS.get().and_then(|slots| slots[called]) {
            // SAFETY: an import table's slot holds a function's address.
            next = unsafe { (slot as *const usize).read() };
        }
    });
    next
}

/// Runs what the DLLs just loaded queued for this thread. A DLL that comes in with the exe's imports can put off its own start
/// until all of them are ready by queueing a call (`QueueUserAPC`), which Windows makes right before the exe's code runs; UE4SS does.
/// These came later than that, so their calls would wait forever.
fn deliver_queued() {
    // SAFETY: nothing is waited for; what runs is what Windows would have run in this thread a moment ago.
    unsafe { SleepEx(0, true) };
}

/// The function [`FIRST_CALLS`]' entry `i` held.
fn original(i: usize) -> usize {
    SLOTS.get().and_then(|slots| slots[i]).map_or(0, |(_, original)| original)
}

/// Stands in for the [`Pointer`] functions of [`FIRST_CALLS`] (entry `I`).
extern "system" fn stand_in<const I: usize>(argument: *mut c_void) {
    // SAFETY: the function for this slot, of this signature.
    let next: Pointer = unsafe { std::mem::transmute(first_call(I)) };
    next(argument);
}

/// Stands in for `_initterm_e`.
extern "C" fn run_all(first: *const c_void, last: *const c_void) -> i32 {
    // SAFETY: the function for this slot, of this signature.
    let next: RunAll = unsafe { std::mem::transmute(first_call(4)) };
    next(first, last)
}

/// Stands in for `IsProcessorFeaturePresent`.
extern "system" fn is_processor_feature_present(feature: u32) -> i32 {
    // SAFETY: the function for this slot, of this signature.
    let next: extern "system" fn(u32) -> i32 = unsafe { std::mem::transmute(first_call(0)) };
    next(feature)
}

/// One function an image imports.
struct Import {
    /// The DLL it asks for, as its import table names it.
    dll: String,
    /// The function: its name, or its ordinal as `GetProcAddress` takes it.
    function: PCSTR,
    /// Where the import table has the function's address.
    slot: usize,
}

impl Import {
    /// Whether it asks for the function `name`.
    fn is(&self, name: &[u8]) -> bool {
        // SAFETY: not an ordinal (those have no address, only 16 bits): a name in the image's import table.
        self.function.0 as usize >> 16 != 0 && unsafe { self.function.as_bytes() } == name
    }
}

/// An import table slot's size: a pointer.
const SLOT: usize = std::mem::size_of::<usize>();

/// What the image at `base` imports.
///
/// # Safety
/// `base` is a mapped image of this DLL's own kind (PE32+ in the 64-bit build, PE32 in the 32-bit one) with its
/// imports bound.
unsafe fn imports(base: usize) -> Vec<Import> {
    let at = |offset: usize| (base + offset) as *const u8;
    let read_u32 = |offset: usize| at(offset).cast::<u32>().read_unaligned() as usize;
    let nt = read_u32(0x3C);
    // (the optional header follows the 4-byte signature and the 20-byte file header; its data directory starts
    // 112 bytes in for PE32+, 96 for PE32, the import table's entry second)
    let directories = if cfg!(target_pointer_width = "64") { 112 } else { 96 };
    let table = read_u32(nt + 24 + directories + 8);
    let mut found = Vec::new();
    for descriptor in (table..).step_by(20).take_while(|_| table != 0) {
        let (names, dll, bound) = (read_u32(descriptor), read_u32(descriptor + 12), read_u32(descriptor + 16));
        if dll == 0 {
            break;
        }
        let dll = PCSTR(at(dll)).to_string().unwrap_or_default();
        let names = if names == 0 { bound } else { names };
        for i in 0.. {
            let entry = at(names + i * SLOT).cast::<usize>().read_unaligned(); // (a thunk is a pointer: usize here)
            if entry == 0 {
                break;
            }
            let by_ordinal = entry >> (usize::BITS - 1) != 0;
            // (IMAGE_IMPORT_BY_NAME: a 2-byte hint, then the name)
            let function = PCSTR(if by_ordinal { (entry & 0xFFFF) as *const u8 } else { at(entry + 2) });
            found.push(Import { dll: dll.clone(), function, slot: base + bound + i * SLOT });
        }
    }
    found
}

/// Writes `value` into an import table slot, its page made writable for it.
///
/// # Safety
/// `slot` is an import table slot of a mapped image.
unsafe fn write_slot(slot: usize, value: usize) {
    let mut old = PAGE_PROTECTION_FLAGS(0);
    if VirtualProtect(slot as *const c_void, SLOT, PAGE_READWRITE, &raw mut old).is_ok() {
        (slot as *mut usize).write(value);
        let _ = VirtualProtect(slot as *const c_void, SLOT, old, &raw mut old);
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
    let wide = wide(path);
    // SAFETY: a NUL-terminated path, alive for the call.
    if let Err(e) = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) } {
        let text = format!("Windows wouldn't load {}: {}", path.display(), e.message());
        say(&stroma_vfs::access::loader(false, &text));
    }
}

/// Loads the store's overlay (`OVERLAY_VAR`), if the launch names one. The log has it like an ASI mod when it is in;
/// the game runs without it otherwise.
fn load_overlay() {
    let Some(path) = std::env::var_os(stroma_vfs::launch::OVERLAY_VAR).map(PathBuf::from) else { return };
    let wide = wide(&path);
    // SAFETY: a NUL-terminated path, alive for the call; Windows has started every DLL the exe imports by now.
    if unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }.is_ok() {
        say(&stroma_vfs::access::asi(&path.file_name().unwrap_or_default().to_string_lossy(), &Loaded::Yes));
    }
}

/// The mods' copies of DLLs the game imports itself, such as `ReShade`'s `dxgi.dll` (docs/VFS.md, "Root files and DLL
/// loaders"): Windows had bound the game to System32's before the hooks were on.
#[derive(Default)]
struct Proxies {
    /// What the game's own images import, read before any of `dlls` is loaded (theirs stay as they are: a proxy calls
    /// the real DLL).
    imports: Vec<Import>,
    /// The DLLs in the exe's folder, as the game sees it, that they ask for and didn't get.
    dlls: Vec<PathBuf>,
}

impl Proxies {
    /// Those in `folder`, the exe's. One already loaded from there (a file of the game's own folder) stays; a mod's
    /// in its place can't be used then, which the session log says unless the two are the same DLL. The game's own file
    /// that isn't loaded stays out: Windows takes some of its DLLs from System32 whatever lies there (its known DLLs; The
    /// Witcher 3 comes with an old `Wldap32.dll`).
    fn find(folder: &Path) -> Self {
        let Some(state) = crate::STATE.get() else { return Self::default() };
        // SAFETY: the images are loaded, their imports bound, and the game keeps what it imports.
        let imports: Vec<Import> = own_images(state).into_iter().flat_map(|base| unsafe { imports(base) }).collect();
        let mut names: Vec<&str> = imports.iter().map(|import| import.dll.as_str()).collect();
        names.sort_by_key(|name| stroma_vfs::name::key(name));
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        let mut dlls: Vec<PathBuf> = names.iter().map(|name| folder.join(name)).filter(|dll| dll.is_file()).collect();
        dlls.retain(|dll| {
            let wide = wide(dll);
            // SAFETY: a NUL-terminated path, alive for the call.
            let loaded = unsafe { GetModuleHandleW(PCWSTR(wide.as_ptr())) };
            let path = &wide[..wide.len() - 1];
            let Ok(loaded) = loaded else { return crate::from_stroma(state, path) };
            if crate::from_a_mod(state, path) {
                // (what another mod manager left in the game's folder is often the very same DLL)
                // SAFETY: a loaded image.
                let same = std::fs::read(dll).is_ok_and(|file| unsafe { is_build_of(loaded.0 as usize, &file) });
                let loaded = if same { Loaded::Yes } else { Loaded::Theirs };
                say(&stroma_vfs::access::asi(&dll.file_name().unwrap_or_default().to_string_lossy(), &loaded));
            }
            false
        });
        Self { imports, dlls }
    }

    /// Loads them, and gives the game's images their functions in place of the system DLL's, as if Windows had found
    /// them first. `step` is the session log's line before one, for how many are done and its name.
    fn load(&self, step: &dyn Fn(usize, &str) -> String) {
        for (i, dll) in self.dlls.iter().enumerate() {
            let Some(module) = load(dll, &|name| step(i, name)) else { continue };
            let name = dll.file_name().unwrap_or_default().to_string_lossy();
            for import in self.imports.iter().filter(|import| import.dll.eq_ignore_ascii_case(&name)) {
                // SAFETY: the module just loaded; the name is in a loaded image; the slot is of its import table. (A
                // function the mod's DLL doesn't have stays the system's.)
                unsafe {
                    if let Some(function) = GetProcAddress(module, import.function) {
                        write_slot(import.slot, function as usize);
                    }
                }
            }
        }
    }
}

/// Whether the image loaded at `base` is the DLL whose file this is, by what the linker wrote into its head: when it was made,
/// where it starts, its size in memory and its checksum.
///
/// # Safety
/// `base` is a mapped image.
unsafe fn is_build_of(base: usize, file: &[u8]) -> bool {
    let in_file = |at: usize| file.get(at..at + 4).and_then(|four| four.try_into().ok()).map(u32::from_le_bytes);
    let Some(head) = in_file(0x3C).map(|at| at as usize) else { return false };
    let in_memory = |at: usize| ((base + at) as *const u32).read_unaligned();
    in_memory(0x3C) as usize == head
        && [8, 24 + 16, 24 + 56, 24 + 64].iter().all(|at| in_file(head + at) == Some(in_memory(head + at)))
}

/// The base of every loaded image from the game's folder: the exe and its own DLLs.
fn own_images(state: &crate::State) -> Vec<usize> {
    let mut modules = [HMODULE::default(); 1024];
    let mut bytes = 0;
    let size = u32::try_from(size_of_val(&modules)).unwrap_or_default();
    // SAFETY: the buffer is a local, its size given.
    if unsafe { K32EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), size, &raw mut bytes) }.0 == 0 {
        return Vec::new();
    }
    let count = (bytes as usize / size_of::<HMODULE>()).min(modules.len());
    let mut path = [0u16; 1024];
    let mut own = |module: &HMODULE| {
        // SAFETY: a loaded module; the buffer is a local.
        let length = unsafe { GetModuleFileNameW(Some(*module), &mut path) } as usize;
        crate::in_game(state, &path[..length]).is_some()
    };
    modules[..count].iter().filter(|module| own(module)).map(|module| module.0 as usize).collect()
}

/// `path` as Windows' functions take it.
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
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

/// Loads the ASI mod (or other DLL of a mod's) at `path`; `step` is the session log's line before it, for its name.
fn load(path: &Path, step: &dyn Fn(&str) -> String) -> Option<HMODULE> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    say(&step(&name));
    let wide = wide(path);
    // SAFETY: a NUL-terminated path, alive for the call; loading is what an ASI loader does.
    let loaded = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) };
    let is_in = loaded.as_ref().map_or_else(|e| Loaded::No(why_not(e)), |_| Loaded::Yes);
    say(&stroma_vfs::access::asi(&name, &is_in));
    loaded.ok()
}

/// Why Windows didn't load a DLL that is there, in words for the user.
fn why_not(e: &windows::core::Error) -> String {
    // (Windows says "The specified module could not be found" of the DLL it was asked for)
    if e.code() == ERROR_MOD_NOT_FOUND.to_hresult() {
        "a DLL it needs is missing".to_owned()
    } else {
        e.message()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::{GetCurrentThread, QueueUserAPC};

    #[test]
    fn a_call_that_a_dll_queued_as_it_loaded_is_made() {
        static CALLED: OnceLock<usize> = OnceLock::new();
        unsafe extern "system" fn start(with: usize) {
            let _ = CALLED.set(with);
        }
        // SAFETY: a function of the test's own, for its own thread.
        assert_ne!(unsafe { QueueUserAPC(Some(start), GetCurrentThread(), 7) }, 0);
        assert_eq!(CALLED.get(), None, "it waits");
        deliver_queued();
        assert_eq!(CALLED.get(), Some(&7));
    }
}
