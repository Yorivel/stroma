//! Writes down when each picture of a game came, so that a test sees every stutter: `%TEMP%\stroma-frames.bin`, one little-endian
//! `f64` per picture, in seconds since 1970. For the tests' own profiles only. Loads as a plugin of SKSE or as an `.asi`; it replaces
//! the function every Direct3D 11 and 12 game shows its pictures with by one that notes the time first.
//! `rustc --edition 2024 --crate-type cdylib -O frame_times.rs -o StromaFrames.dll`.

use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn VirtualProtect(at: *mut c_void, size: usize, new: u32, old: *mut u32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExA(
        extended: u32,
        class: *const u8,
        title: *const u8,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: *mut c_void,
        menu: *mut c_void,
        module: *mut c_void,
        with: *mut c_void,
    ) -> *mut c_void;
    fn DestroyWindow(window: *mut c_void) -> i32;
}

/// `DXGI_SWAP_CHAIN_DESC`.
#[repr(C)]
struct Chain {
    width: u32,
    height: u32,
    rate: [u32; 2],
    format: u32,
    lines: u32,
    scaling: u32,
    samples: [u32; 2],
    usage: u32,
    buffers: u32,
    window: *mut c_void,
    windowed: i32,
    effect: u32,
    flags: u32,
}

type Create = unsafe extern "system" fn(
    *mut c_void,
    u32,
    *mut c_void,
    u32,
    *const u32,
    u32,
    u32,
    *const Chain,
    *mut *mut *mut usize,
    *mut *mut *mut usize,
    *mut u32,
    *mut *mut *mut usize,
) -> i32;
type Present = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;
type Present1 = unsafe extern "system" fn(*mut c_void, u32, u32, *const c_void) -> i32;
type Release = unsafe extern "system" fn(*mut c_void) -> u32;

const ATTACHED: u32 = 1;
const PAGE_READWRITE: u32 = 0x04;
/// Windows' own renderer: it needs no driver.
const WARP: u32 = 5;
const SDK: u32 = 7;
const RGBA8: u32 = 28;
const RENDER_TARGET: u32 = 0x20;
/// Where `Present` and `Present1` are in the table of a swap chain's functions, and `Release` in every such table.
const PRESENT: usize = 8;
const PRESENT1: usize = 22;
const RELEASE: usize = 2;

static WAS: AtomicUsize = AtomicUsize::new(0);
static WAS1: AtomicUsize = AtomicUsize::new(0);
static OUT: Mutex<Option<(File, Vec<u8>)>> = Mutex::new(None);

fn note() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64());
    if let Ok(mut out) = OUT.lock()
        && let Some((file, waiting)) = out.as_mut()
    {
        waiting.extend(now.to_le_bytes());
        if waiting.len() >= 256 {
            let _ = file.write_all(waiting);
            waiting.clear();
        }
    }
}

unsafe extern "system" fn present(chain: *mut c_void, wait: u32, flags: u32) -> i32 {
    note();
    // SAFETY: `WAS` is the function that was in this place, set before this one could be called.
    unsafe { std::mem::transmute::<usize, Present>(WAS.load(Ordering::Acquire))(chain, wait, flags) }
}

unsafe extern "system" fn present1(chain: *mut c_void, wait: u32, flags: u32, how: *const c_void) -> i32 {
    note();
    // SAFETY: as in `present`.
    unsafe { std::mem::transmute::<usize, Present1>(WAS1.load(Ordering::Acquire))(chain, wait, flags, how) }
}

/// Puts `new` into a table of functions, and what was there into `was`.
///
/// # Safety
/// `table` has a function of `new`'s kind at `place`.
unsafe fn put(table: *mut usize, place: usize, new: usize, was: &AtomicUsize) {
    // SAFETY: as above.
    unsafe {
        let at = table.add(place);
        let mut old = 0;
        if VirtualProtect(at.cast(), size_of::<usize>(), PAGE_READWRITE, &mut old) != 0 {
            was.store(at.read_volatile(), Ordering::Release);
            at.write_volatile(new);
            VirtualProtect(at.cast(), size_of::<usize>(), old, &mut old);
        }
    }
}

/// Makes a swap chain that shows nothing: all of a process have the same table of functions.
fn watch() {
    let Ok(file) = File::create(std::env::temp_dir().join("stroma-frames.bin")) else { return };
    // SAFETY: the structures are the ones Windows documents, and everything made here is given back.
    unsafe {
        let create = GetProcAddress(
            LoadLibraryA(c"d3d11.dll".as_ptr().cast()),
            c"D3D11CreateDeviceAndSwapChain".as_ptr().cast(),
        );
        let none = std::ptr::null_mut::<c_void>;
        let window = CreateWindowExA(
            0,
            c"STATIC".as_ptr().cast(),
            c"".as_ptr().cast(),
            0,
            0,
            0,
            8,
            8,
            none(),
            none(),
            none(),
            none(),
        );
        if create.is_null() || window.is_null() {
            return;
        }
        let chain = Chain {
            width: 8,
            height: 8,
            rate: [0, 1],
            format: RGBA8,
            lines: 0,
            scaling: 0,
            samples: [1, 0],
            usage: RENDER_TARGET,
            buffers: 1,
            window,
            windowed: 1,
            effect: 0,
            flags: 0,
        };
        let mut made = [std::ptr::null_mut::<*mut usize>(); 3];
        let [swap, device, context] = &mut made;
        let create = std::mem::transmute::<*mut c_void, Create>(create);
        create(none(), WARP, none(), 0, std::ptr::null(), 0, SDK, &chain, swap, device, std::ptr::null_mut(), context);
        if !swap.is_null() {
            if let Ok(mut out) = OUT.lock() {
                *out = Some((file, Vec::new()));
            }
            put(**swap, PRESENT, present as *const () as usize, &WAS);
            put(**swap, PRESENT1, present1 as *const () as usize, &WAS1);
        }
        for one in made {
            if !one.is_null() {
                std::mem::transmute::<usize, Release>(*(*one).add(RELEASE))(one.cast());
            }
        }
        DestroyWindow(window);
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(_module: *mut c_void, reason: u32, _: *mut c_void) -> i32 {
    if reason == ATTACHED {
        std::thread::spawn(watch); // (it runs once this is over: nothing may be loaded from in here)
    }
    1
}

/// What SKSE asks a plugin about itself: this one uses nothing of the game's, so every version is right.
#[repr(C)]
pub struct About {
    layout: u32,
    version: u32,
    name: [u8; 256],
    author: [u8; 256],
    support: [u8; 252],
    more: u32,
    independent: u32,
    fits: [u32; 16],
    needs: u32,
}

const fn text<const N: usize>(from: &str) -> [u8; N] {
    let (mut to, mut at) = ([0; N], 0);
    while at < from.len() {
        to[at] = from.as_bytes()[at];
        at += 1;
    }
    to
}

#[unsafe(no_mangle)]
pub static SKSEPlugin_Version: About = About {
    layout: 1,
    version: 1,
    name: text("StromaFrames"),
    author: text("Stroma tests"),
    support: [0; 252],
    more: 1,        // (it uses none of the game's structures)
    independent: 7, // (and none of its addresses)
    fits: [0; 16],
    needs: 0,
};

/// `PluginInfo`, for the SKSE of the game's older versions.
#[repr(C)]
pub struct Info {
    layout: u32,
    name: *const u8,
    version: u32,
}

/// # Safety
/// Only SKSE calls it, with a place to write to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn SKSEPlugin_Query(_: *const c_void, info: *mut Info) -> bool {
    // SAFETY: as above.
    unsafe { info.write(Info { layout: 1, name: c"StromaFrames".as_ptr().cast(), version: 1 }) };
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn SKSEPlugin_Load(_: *const c_void) -> bool {
    true
}
