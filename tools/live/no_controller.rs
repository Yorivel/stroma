//! Keeps controllers from a game that a test plays: one somebody plays another game with reaches a hidden game as well.
//! A plugin (`.asi`) for the test's profile only. A game finds one in two ways, and in this process neither finds any: by
//! the id Windows gives for all such devices, and by XInput, where Steam offers any controller as an Xbox one. Built by the test that needs it:
//! `rustc --crate-type cdylib -O no_controller.rs -o StromaNoController.asi`.

use std::ffi::c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn VirtualProtect(at: *mut c_void, size: usize, new: u32, old: *mut u32) -> i32;
}

const ATTACHED: u32 = 1;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
/// `xorps xmm0, xmm0; movups [rcx], xmm0; ret`: the id it was asked for is all zeros.
const NO_ID: &[u8] = &[0x0f, 0x57, 0xc0, 0x0f, 0x11, 0x01, 0xc3];
/// `mov eax, 1167; ret`: the controller is not connected.
const NOT_CONNECTED: &[u8] = &[0xb8, 0x8f, 0x04, 0x00, 0x00, 0xc3];
/// `XInputGetState` as games mostly take it, by its number.
const GET_STATE: *const u8 = std::ptr::without_provenance(100);

/// Has a function of a library do only what `instead` says.
///
/// # Safety
/// Nobody may be calling it yet, and `name` is a C string or a number below 65536.
unsafe fn answer(library: &std::ffi::CStr, name: *const u8, instead: &[u8]) {
    // SAFETY: as above; the functions are longer than what is written over them.
    unsafe {
        let at = GetProcAddress(LoadLibraryA(library.as_ptr().cast()), name);
        let mut old = 0;
        if !at.is_null() && VirtualProtect(at, instead.len(), PAGE_EXECUTE_READWRITE, &mut old) != 0 {
            std::ptr::copy_nonoverlapping(instead.as_ptr(), at.cast(), instead.len());
            VirtualProtect(at, instead.len(), old, &mut old);
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(_module: *mut c_void, reason: u32, _: *mut c_void) -> i32 {
    if reason == ATTACHED {
        // SAFETY: the game is only starting.
        unsafe {
            answer(c"hid.dll", c"HidD_GetHidGuid".as_ptr().cast(), NO_ID);
            answer(c"xinput1_4.dll", GET_STATE, NOT_CONNECTED);
            for name in [c"XInputGetState", c"XInputGetCapabilities", c"XInputSetState", c"XInputGetKeystroke"] {
                answer(c"xinput1_4.dll", name.as_ptr().cast(), NOT_CONNECTED);
            }
        }
    }
    1
}
