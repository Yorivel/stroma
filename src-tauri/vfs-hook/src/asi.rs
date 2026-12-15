//! ASI mods (docs/VFS.md, "Root files and DLL loaders"): the game's exe named by `ASI_EXE_VAR` (a path in the
//! game's folder, `bin64\CrimsonDesert.exe`) loads every `.asi` in its folder as the game sees it (the mods' and the
//! game's own, through the hooks), in name order, as ASI loaders do. No ASI loader mod is needed.
//!
//! They load as the exe's entry point is called: Windows has loaded and started every DLL the exe imports by then
//! (loading more while it is busy with them would hold its loader lock), and none of the game's own code has run.
//! The entry point is hooked with `MinHook` as the DLL starts, and the hook calls the real entry point after.
//! Programs the game starts inherit the variable but aren't that exe: they load nothing.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, LoadLibraryW};

/// The real entry point's trampoline, and the folder to load from.
static ENTRY: OnceLock<usize> = OnceLock::new();
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Hooks this process's entry point when it is the exe named by `ASI_EXE_VAR` (`game`: the game's folder, spelt long).
pub(crate) fn hook_entry(game: &str) {
    let Some(wanted) = std::env::var_os(stroma_vfs::launch::ASI_EXE_VAR) else { return };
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
    // SAFETY: the exe's own headers, as Windows mapped them: `e_lfanew` at 0x3C, then the optional header's
    // `AddressOfEntryPoint` 0x28 past the PE signature; the detour has the entry point's signature.
    unsafe {
        let Ok(base) = GetModuleHandleW(PCWSTR::null()) else { return };
        let base = base.0 as *const u8;
        let nt = base.add(base.add(0x3C).cast::<u32>().read_unaligned() as usize);
        let entry = base.add(nt.add(0x28).cast::<u32>().read_unaligned() as usize);
        if let Ok(trampoline) = minhook::MinHook::create_hook(entry as *mut c_void, entry_hook as *mut c_void) {
            let _ = ENTRY.set(trampoline as usize);
        }
    }
}

/// The exe's entry point, hooked: the ASIs load, then the real one runs.
extern "system" fn entry_hook(peb: *mut c_void) -> u32 {
    if let Some(folder) = FOLDER.get() {
        load_all(folder);
    }
    let Some(&entry) = ENTRY.get() else { return 0 };
    // SAFETY: the trampoline MinHook made for the entry point, which has this signature.
    let entry: extern "system" fn(*mut c_void) -> u32 = unsafe { std::mem::transmute(entry) };
    entry(peb)
}

/// Loads every `.asi` in `folder`, in name order (the folder as the game sees it: the hooks are on).
fn load_all(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("asi")) && p.is_file())
        .collect();
    found.sort_by_key(|p| stroma_vfs::name::key(&p.file_name().unwrap_or_default().to_string_lossy()));
    for path in found {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: a NUL-terminated path, alive for the call; loading is what an ASI loader does.
        let loaded = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }.is_ok();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Some(state) = crate::STATE.get() {
            state.log(&stroma_vfs::access::asi(&name, loaded));
        }
    }
}
