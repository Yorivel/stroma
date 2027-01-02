//! Puts the hooks in (#172): all that the file system can't do without, or none. With a part of them the game would see
//! some of the mods' files only, or write over its own, which the file system is there to prevent.
//!
//! One that doesn't go in is most likely where a security program guards `ntdll`, or on a build of Windows nobody tried.

use std::ffi::c_void;
use std::sync::OnceLock;

use minhook::MinHook;
use windows::core::PCSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::GetProcAddress;

/// What it means when a hook doesn't go in.
#[derive(Clone, Copy)]
pub(crate) enum Need {
    /// No file system without it.
    Always,
    /// The same, but older versions of Windows don't have the function: then nothing can call it either.
    WhereWindowsHasIt,
    /// The mods' files are there without it; what isn't, in words for the user.
    Without(&'static str),
}

/// A function to hook.
pub(crate) struct Hook {
    /// The DLL that exports it.
    pub module: HMODULE,
    /// Its name there.
    pub name: PCSTR,
    /// What runs in its place, with its exact signature.
    pub detour: *mut c_void,
    /// Where the way to the function itself goes, for the detour.
    pub original: &'static OnceLock<usize>,
    /// What it means when it doesn't go in.
    pub need: Need,
}

/// Puts `hooks` in and switches them on. What the program has to do without, in words for the user; an error, with no
/// hook left in, when one of those it needs can't be had.
///
/// # Safety
/// Each detour has its function's signature, and goes through untouched while `STATE` isn't set.
pub(crate) unsafe fn put_in(hooks: &[Hook]) -> Result<Vec<String>, String> {
    let (mut targets, mut without) = (Vec::new(), Vec::new());
    for hook in hooks {
        // SAFETY: this function's contract.
        match (unsafe { make(hook) }, hook.need) {
            (Ok(target), _) => targets.push(target),
            (Err(Why::NotThere), Need::WhereWindowsHasIt) => {}
            (Err(why), Need::Without(what)) => without.push(format!("{what}: {}", said(hook, &why))),
            (Err(why), _) => {
                take_out(&targets);
                return Err(said(hook, &why));
            }
        }
    }
    // SAFETY: made above, each trampoline stored before, so a detour never runs without its original.
    if let Err(why) = unsafe { MinHook::enable_all_hooks() } {
        take_out(&targets);
        return Err(format!("the hooks can't be switched on ({why:?})"));
    }
    Ok(without)
}

/// Why a hook can't be made.
enum Why {
    /// Windows doesn't have the function.
    NotThere,
    /// `MinHook` can't change it.
    Refused(minhook::MH_STATUS),
}

fn said(hook: &Hook, why: &Why) -> String {
    // SAFETY: a NUL-terminated name, a constant of this DLL's.
    let name = unsafe { hook.name.display() };
    match why {
        Why::NotThere => format!("this Windows has no {name}"),
        Why::Refused(why) => format!("{name} can't be hooked ({why:?})"),
    }
}

/// Makes `hook`, not switched on yet. The function's address.
///
/// # Safety
/// As [`put_in`].
unsafe fn make(hook: &Hook) -> Result<*mut c_void, Why> {
    // SAFETY: a loaded module and a NUL-terminated name; the function is code, the detour has its signature.
    unsafe {
        let target = GetProcAddress(hook.module, hook.name).ok_or(Why::NotThere)? as *mut c_void;
        let trampoline = MinHook::create_hook(target, hook.detour).map_err(Why::Refused)?;
        let _ = hook.original.set(trampoline as usize);
        Ok(target)
    }
}

/// Takes the hooks on `targets` out again. One that stays in does no harm: without `STATE` its detour goes through.
fn take_out(targets: &[*mut c_void]) {
    for target in targets {
        // SAFETY: made by `make` in this start; no other code of this program runs yet that could be in a detour.
        let _ = unsafe { MinHook::remove_hook(*target) };
    }
}
