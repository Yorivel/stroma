//! `StromaFolder.dll`: a game's folder DLL (docs/VFS.md, "The folder DLL"; `stroma_vfs::folder`). Stroma copies it into
//! the game's folder as a system DLL the game imports (Crimson Desert's `bin64\pdh.dll`, Cyberpunk 2077's
//! `bin\x64\hid.dll`; one build per name), so the game loads it as one of its own imports, before its code runs,
//! however it is started.
//!
//! - Every function of that DLL goes on to the real one in System32 ([`SYSTEM_DLL`]): a stub per export (`build.rs`,
//!   from `exports\`) jumps through [`REAL`], filled as the DLL loads.
//! - Then it starts the VFS as the note beside it says ([`start`]): the VFS's variables set for this process (and so
//!   for the programs it starts), and `StromaVFS.dll` loaded, which hooks the file calls and loads the ASI mods.
//! - A game that was updated since its mods were last played waits here while Stroma asks about it ([`ask`]).
#![allow(non_snake_case)] // (named as the DLL is)

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use stroma_vfs::access;
use stroma_vfs::folder::{fewer_processors, Answer, Known, Note, NOTICE_ARG, UPDATED_ARG};
use stroma_vfs::launch::{Machine, ASI_EXE_VAR, GAME_VAR, INDEX_VAR, LOADER_VAR, LOG_VAR, OUTPUT_VAR};
use windows::core::{BOOL, PCSTR, PCWSTR};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessAffinityMask, SetProcessAffinityMask, TerminateProcess,
};

include!(concat!(env!("OUT_DIR"), "/stubs.rs"));

/// The system DLL this build stands in for (`pdh.dll`).
const SYSTEM_DLL: &str = env!("STROMA_SYSTEM_DLL");

/// The real system DLL's functions, in [`EXPORTS`]' order (one it doesn't have: [`missing`]).
pub(crate) static REAL: [AtomicUsize; EXPORTS.len()] = [const { AtomicUsize::new(0) }; EXPORTS.len()];

/// Stands in for a function the system's DLL doesn't have (an older Windows): fails as "not supported".
extern "system" fn missing() -> usize {
    0
}

/// Windows calls this as the DLL loads, with the game's other imports, before the game's code runs.
#[unsafe(no_mangle)]
pub extern "system" fn DllMain(module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        connect();
        start(module);
    }
    BOOL(1)
}

/// Fills [`REAL`] from System32's [`SYSTEM_DLL`].
fn connect() {
    let mut dir = [0u16; 512];
    // SAFETY: the buffer is a local, its length given.
    let length = unsafe { GetSystemDirectoryW(Some(&mut dir)) } as usize;
    let path: Vec<u16> =
        dir[..length].iter().copied().chain(format!("\\{SYSTEM_DLL}").encode_utf16()).chain([0]).collect();
    // SAFETY: a NUL-terminated path, alive for the call.
    let real = unsafe { LoadLibraryW(PCWSTR(path.as_ptr())) }.ok();
    for (slot, (ordinal, name)) in REAL.iter().zip(EXPORTS) {
        let found = real.and_then(|module| {
            let name = name.map(|n| format!("{n}\0"));
            // (by ordinal: the pointer's value is the ordinal, as GetProcAddress takes it)
            let wanted = name.as_ref().map_or(PCSTR(usize::from(ordinal) as *const u8), |n| PCSTR(n.as_ptr()));
            // SAFETY: the module just loaded; the name is NUL-terminated and alive for the call.
            unsafe { GetProcAddress(module, wanted) }
        });
        slot.store(found.map_or(missing as *const () as usize, |f| f as usize), Ordering::Relaxed);
    }
}

/// Has Stroma ask about the game's update, if there was one since its mods were last played, and waits for the answer.
/// Only for the game itself started outside Stroma (a launch asked already), not the other programs in its folder.
fn ask(note: &Note) -> Answer {
    let Some(stroma) = &note.notice else { return Answer::Play };
    let same = |exe: PathBuf| {
        note.asi_exe.as_ref().is_none_or(|game| note.game.join(game).as_os_str().eq_ignore_ascii_case(exe.as_os_str()))
    };
    let updated = std::env::current_exe().is_ok_and(same)
        && Known::read(&note.index).is_some_and(|known| known.changed(&note.game));
    if !updated {
        return Answer::Play;
    }
    let asked = std::process::Command::new(stroma).arg(UPDATED_ARG).arg(std::process::id().to_string()).status();
    Answer::of(asked.ok().and_then(|status| status.code()))
}

/// Leaves this process `most` of the processors it may use, without the last ones: its programs get the same.
fn limit_processors(most: u32) {
    let (mut mine, mut all) = (0, 0);
    // SAFETY: this process, and two locals to write to.
    if unsafe { GetProcessAffinityMask(GetCurrentProcess(), &raw mut mine, &raw mut all) }.is_ok() {
        let fewer = fewer_processors(mine, most);
        if fewer != mine && fewer != 0 {
            // SAFETY: this process, with some of the processors it has.
            let _ = unsafe { SetProcessAffinityMask(GetCurrentProcess(), fewer) };
        }
    }
}

/// Starts the VFS as the note says: nothing when it asks for a run without mods (Play Vanilla), the VFS is loaded
/// already (the game started this program), or there is no note.
fn start(module: HINSTANCE) {
    let dll: Vec<u16> = Machine::OWN.dll().encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated name, alive for the call.
    if unsafe { GetModuleHandleW(PCWSTR(dll.as_ptr())) }.is_ok() {
        return;
    }
    let mut buffer = [0u16; 1024];
    // SAFETY: `module` is this DLL, as Windows passes it; the buffer is a local.
    let length = unsafe { GetModuleFileNameW(Some(module.into()), &mut buffer) } as usize;
    let me = PathBuf::from(String::from_utf16_lossy(&buffer[..length]));
    let Some(note) = me.parent().and_then(Note::read) else { return };
    if let Some(most) = note.most_processors {
        limit_processors(most); // (also without mods: the game wouldn't run otherwise)
    }
    if note.vanilla {
        return;
    }
    match ask(&note) {
        Answer::Play => {}
        Answer::WithoutMods => return,
        Answer::DontPlay => {
            // SAFETY: this process, whose own code hasn't run yet: nothing to save or tidy up.
            let _ = unsafe { TerminateProcess(GetCurrentProcess(), 0) };
        }
    }
    let _ = std::fs::remove_file(&note.log); // (the session log starts afresh)
    std::env::set_var(INDEX_VAR, &note.index);
    std::env::set_var(GAME_VAR, &note.game);
    std::env::set_var(OUTPUT_VAR, &note.output);
    std::env::set_var(LOG_VAR, &note.log);
    match &note.asi_exe {
        Some(exe) => std::env::set_var(ASI_EXE_VAR, exe),
        None => std::env::remove_var(ASI_EXE_VAR),
    }
    // (the profile's own saves and settings, as the index was made; none: whatever the game started with)
    match note.folders.as_ref().and_then(|file| std::fs::read_to_string(file).ok()) {
        Some(folders) => std::env::set_var(stroma_vfs::launch::FOLDERS_VAR, folders),
        None => std::env::remove_var(stroma_vfs::launch::FOLDERS_VAR),
    }
    match &note.loader {
        Some(loader) => std::env::set_var(LOADER_VAR, loader),
        None => std::env::remove_var(LOADER_VAR),
    }
    // (before the VFS, which follows the programs the game itself starts)
    if let Some(stroma) = &note.notice {
        let _ = std::process::Command::new(stroma).arg(NOTICE_ARG).arg(std::process::id().to_string()).spawn();
    }
    let vfs: Vec<u16> = note.vfs.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a NUL-terminated path, alive for the call. (A DLL loaded while Windows loads the game's imports: the
    // VFS's own start does only what it does when it is the first import.)
    if let Err(e) = unsafe { LoadLibraryW(PCWSTR(vfs.as_ptr())) } {
        let text = format!("Windows wouldn't load {}: {}", note.vfs.display(), e.message());
        let _ = std::fs::write(&note.log, access::loader(false, &text) + &access::step(0, 0, ""));
    }
}
