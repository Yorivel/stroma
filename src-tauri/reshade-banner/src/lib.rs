//! Hides the banner `ReShade` shows over a game at its start and while it compiles effects ("`ReShade` 6.9.1 / Press 'Home' to
//! open the configuration overlay."). It stays where it says that something is wrong: that line
//! is red. A yellow one only tells of an update, which Stroma does too, or that the mouse hasn't moved yet.
//!
//! An ASI mod, which Stroma loads after `ReShade`. It registers itself with `ReShade` as an add-on, which the standard build allows
//! too (that one only doesn't load add-on files). On `ReShade`'s event `reshade_overlay`, after it built its windows and before they
//! are drawn, it opens the banner's window again, takes its list of things to draw and empties it: `ImGui` passes over an empty one.
//! `ReShade`'s own state and settings aren't touched.
//!
//! It uses only what is part of `ReShade`'s interface for add-ons: a few exports, the event's number, and the table of `ImGui`'s
//! functions, where the three needed here have had the same place since `ReShade` 5. The table is asked for by `ImGui`'s version, the
//! newest first: a table for an older one than `ReShade` uses itself gives a stand-in for the list. The standard build has only its
//! own. A `ReShade` with a table that isn't in [`TABLES`] keeps its banner.
//!
//! The standard build turns all add-ons off while the game uses the network, against cheating. The banner shows then, as in
//! Skyrim's main menu while it gets its news. That protection is left alone.

#![allow(non_snake_case)] // (its file is named as the others Stroma puts into games)

use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::core::{s, BOOL, PCSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetProcAddress};
use windows::Win32::System::ProcessStatus::EnumProcessModules;
use windows::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};
use windows::Win32::System::Threading::GetCurrentProcess;

/// The versions of `ImGui` that `ReShade` has had tables for since 5.0, the newest first.
const TABLES: [u32; 9] = [19310, 19250, 19222, 19191, 19180, 19040, 19000, 18971, 18600];
/// Where the functions are in a table.
const BEGIN: usize = 3;
const END: usize = 4;
const GET_WINDOW_DRAW_LIST: usize = 12;
/// The version of the add-on interface that every `ReShade` since 5.0 takes.
const API_VERSION: u32 = 1;
/// `addon_event::reshade_overlay`.
const OVERLAY: u32 = 81;
const BANNER: &CStr = c"Splash Window";
/// The window's own flags. They count only where there is no banner, and this opens an empty window instead: one that shows
/// nothing and takes no input (no title bar, resizing, moving, scrollbar, collapsing, background, saved settings, mouse, focus or
/// navigation).
const FLAGS: c_int = 1 | 2 | 4 | 8 | 32 | 128 | 256 | 512 | 4096 | 1 << 16 | 1 << 17;
/// The text color of a banner that says something is wrong, as `ImGui` keeps it: `ReShade`'s red.
const RED: u32 = 0xFF64_64F0;

/// `ImGui`'s `ImVector`.
#[repr(C)]
struct Vector<T> {
    size: c_int,
    capacity: c_int,
    data: *const T,
}

/// `ImGui`'s `ImDrawVert`.
#[repr(C)]
struct Vertex {
    place: [f32; 2],
    texture: [f32; 2],
    color: u32,
}

/// The start of `ImGui`'s `ImDrawList`.
#[repr(C)]
struct DrawList {
    commands: Vector<c_void>,
    indices: Vector<c_void>,
    vertices: Vector<Vertex>,
}

type Table = *const *const c_void;
type Begin = unsafe extern "C" fn(*const c_char, *mut bool, c_int) -> bool;
type End = unsafe extern "C" fn();
type GetDrawList = unsafe extern "C" fn() -> *mut DrawList;
type GetTable = unsafe extern "C" fn(u32) -> Table;
type Register = unsafe extern "C" fn(*mut c_void, u32) -> bool;
type Unregister = unsafe extern "C" fn(*mut c_void);
type OnEvent = unsafe extern "C" fn(u32, *mut c_void);

/// The table of `ImGui`'s functions, once registered.
static IMGUI: AtomicPtr<*const c_void> = AtomicPtr::new(std::ptr::null_mut());
/// `ReShade`, once registered.
static RESHADE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// The name `ReShade` shows for it.
#[repr(transparent)]
pub struct Text(*const c_char);
// SAFETY: it points to text that never changes.
unsafe impl Sync for Text {}

/// Its name in `ReShade`'s list of add-ons.
#[no_mangle]
pub static NAME: Text = Text(c"Hide ReShade's Banner (Stroma)".as_ptr());
/// What that list says of it.
#[no_mangle]
pub static DESCRIPTION: Text = Text(
    c"Hides the banner at the start. It stays when something is wrong. Turn it off in Stroma, on ReShade's page."
        .as_ptr(),
);

/// `ReShade` built its windows for this frame.
unsafe extern "C" fn on_overlay(_runtime: *mut c_void) {
    let table = IMGUI.load(Ordering::Relaxed);
    if table.is_null() {
        return;
    }
    // SAFETY: the table `ReShade` gave for a version in `TABLES`, in all of which these functions have these places and types; called
    // where it calls add-ons for drawing, in a frame, each Begin with its End. The list lives until the next frame.
    unsafe {
        let begin: Begin = std::mem::transmute(*table.add(BEGIN));
        let end: End = std::mem::transmute(*table.add(END));
        let draw_list: GetDrawList = std::mem::transmute(*table.add(GET_WINDOW_DRAW_LIST));
        begin(BANNER.as_ptr(), std::ptr::null_mut(), FLAGS);
        let list = draw_list();
        end();
        if let Some(list) = list.as_mut().filter(|list| !warns(list)) {
            list.commands.size = 0;
            list.indices.size = 0;
            list.vertices.size = 0;
        }
    }
}

/// Whether the banner has a line in the color for what is wrong.
unsafe fn warns(list: &DrawList) -> bool {
    let count = usize::try_from(list.vertices.size).unwrap_or(0);
    if count == 0 || list.vertices.data.is_null() {
        return false;
    }
    // SAFETY: an ImVector's `size` elements at its `data`.
    let vertices = unsafe { std::slice::from_raw_parts(list.vertices.data, count) };
    vertices.iter().any(|vertex| vertex.color == RED)
}

/// The function `name` of `module`, as an `F`.
///
/// # Safety
/// `F` is the type of that function.
unsafe fn function<F: Copy>(module: HMODULE, name: PCSTR) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    // SAFETY: a loaded module and a NUL-terminated name; the type is the caller's promise.
    unsafe { GetProcAddress(module, name).map(|found| std::mem::transmute_copy(&found)) }
}

/// `ReShade` among the DLLs of this game, whatever it is called.
fn reshade() -> Option<HMODULE> {
    let mut modules = vec![HMODULE::default(); 2048];
    let mut bytes = 0;
    let room = u32::try_from(size_of_val(modules.as_slice())).ok()?;
    // SAFETY: room for as many handles as the call is told.
    unsafe { EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), room, &raw mut bytes) }.ok()?;
    modules.truncate(bytes as usize / size_of::<HMODULE>());
    // SAFETY: modules of this process, and names that end with a NUL.
    let is_it = |module: &HMODULE| unsafe {
        GetProcAddress(*module, s!("ReShadeRegisterAddon")).is_some()
            && GetProcAddress(*module, s!("ReShadeGetImGuiFunctionTable")).is_some()
    };
    modules.into_iter().find(is_it)
}

/// Registers with `ReShade`, if it is there and has a table this knows.
///
/// # Safety
/// Called as this DLL (`own`) is loaded.
unsafe fn register(own: HMODULE) -> Option<()> {
    let reshade = reshade()?;
    // SAFETY: `ReShade`'s exports with the types its headers give them; the functions handed to it stay as long as this DLL does.
    unsafe {
        let table: GetTable = function(reshade, s!("ReShadeGetImGuiFunctionTable"))?;
        let register: Register = function(reshade, s!("ReShadeRegisterAddon"))?;
        let on_event: OnEvent = function(reshade, s!("ReShadeRegisterEvent"))?;
        let imgui = TABLES.iter().map(|&version| table(version)).find(|table| !table.is_null())?;
        if !register(own.0, API_VERSION) {
            return None;
        }
        IMGUI.store(imgui.cast_mut(), Ordering::Relaxed);
        RESHADE.store(reshade.0, Ordering::Relaxed);
        on_event(OVERLAY, on_overlay as *mut c_void);
    }
    Some(())
}

/// Undoes [`register`].
///
/// # Safety
/// Called as this DLL (`own`) is unloaded while the game goes on.
unsafe fn unregister(own: HMODULE) -> Option<()> {
    let reshade = HMODULE(RESHADE.swap(std::ptr::null_mut(), Ordering::Relaxed));
    if reshade.is_invalid() {
        return None;
    }
    // SAFETY: as in `register`.
    unsafe {
        let off_event: OnEvent = function(reshade, s!("ReShadeUnregisterEvent"))?;
        off_event(OVERLAY, on_overlay as *mut c_void);
        let unregister: Unregister = function(reshade, s!("ReShadeUnregisterAddon"))?;
        unregister(own.0);
    }
    Some(())
}

/// Windows loads or unloads it.
///
/// # Safety
/// Only Windows calls it.
#[no_mangle]
unsafe extern "system" fn DllMain(own: HMODULE, reason: u32, reserved: *mut c_void) -> BOOL {
    match reason {
        DLL_PROCESS_ATTACH => {
            // SAFETY: this DLL's own handle, as it is loaded.
            unsafe {
                let _ = DisableThreadLibraryCalls(own);
                let _ = register(own);
            }
        }
        // (not where the whole game ends: `ReShade` may be gone by then)
        // SAFETY: this DLL's own handle, as it is unloaded.
        DLL_PROCESS_DETACH if reserved.is_null() => unsafe {
            let _ = unregister(own);
        },
        _ => {}
    }
    true.into()
}
