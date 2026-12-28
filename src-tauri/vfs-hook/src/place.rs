//! Programs started by their place in the game's folder, where only the mods (or `Game Output\`) have them: a tool that
//! runs `Data\Tools\compiler.exe`, a command prompt in a mod's folder.
//!
//! Windows opens a program itself, past the hooks, so it would find none there, or the game's own where a mod replaces it.
//! But its search for the program (the command line taken apart, `PATH`, the current folder) goes through the hooks and
//! ends in ntdll's `NtCreateUserProcess` with the place it found. That call is hooked: such a place is noted and the call
//! refused, and `child.rs` starts the mod's own file as if from there ([`stroma_vfs::launch::SELF_VAR`]). The search
//! stays Windows' own that way.
//!
//! A program started so finds the DLLs it imports beside its own file, not those another mod puts at its place.

use std::cell::RefCell;
use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::sync::OnceLock;

use windows::Win32::Foundation::{HANDLE, NTSTATUS};

use crate::{gone, in_game, in_output, original, output, State, NT_PREFIX, STATE, STATUS_OBJECT_NAME_NOT_FOUND};

/// A program found at a place in the game's folder that isn't really there.
pub(crate) struct Found {
    /// The place, a full path.
    pub place: Vec<u16>,
    /// The file it is.
    pub source: Vec<u16>,
}

impl Found {
    /// Whether it is a batch file: the program that runs is the command prompt then, which reads the file at its place.
    pub(crate) fn is_batch(&self) -> bool {
        let path = std::path::PathBuf::from(std::ffi::OsString::from_wide(&self.place));
        path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"))
    }
}

enum Watch {
    /// Calls go through.
    Off,
    /// A program is being started on this thread.
    On,
    /// It is this one.
    Found(Found),
}

thread_local! {
    static WATCH: RefCell<Watch> = const { RefCell::new(Watch::Off) };
}

/// Runs `start` (Windows' own way of starting a program); the program, when it is one Windows can't open itself. Then
/// `start` failed.
pub(crate) fn watched<T>(start: impl FnOnce() -> T) -> (T, Option<Found>) {
    let before = WATCH.replace(Watch::On);
    let started = start();
    let found = match WATCH.replace(before) {
        Watch::Found(found) => Some(found),
        Watch::On | Watch::Off => None,
    };
    (started, found)
}

pub(crate) static NT_CREATE_USER_PROCESS: OnceLock<usize> = OnceLock::new();
type NtCreateUserProcess = unsafe extern "system" fn(
    *mut HANDLE,
    *mut HANDLE,
    u32,
    u32,
    *const c_void,
    *const c_void,
    u32,
    u32,
    *mut c_void,
    *mut c_void,
    *const AttributeList,
) -> NTSTATUS;

/// `PS_ATTRIBUTE_LIST`: its length in bytes, then the attributes.
#[repr(C)]
pub(crate) struct AttributeList {
    total_length: usize,
    first: Attribute,
}

/// `PS_ATTRIBUTE`.
#[repr(C)]
struct Attribute {
    kind: usize,
    size: usize,
    value: *const c_void,
    return_length: *mut usize,
}

/// The attribute with the program's path (`\??\D:\...`).
const PS_ATTRIBUTE_IMAGE_NAME: usize = 0x0002_0005;

#[allow(clippy::too_many_arguments)] // (NtCreateUserProcess' own)
pub(crate) unsafe extern "system" fn nt_create_user_process(
    process: *mut HANDLE,
    thread: *mut HANDLE,
    process_access: u32,
    thread_access: u32,
    process_attributes: *const c_void,
    thread_attributes: *const c_void,
    process_flags: u32,
    thread_flags: u32,
    parameters: *mut c_void,
    create_info: *mut c_void,
    attributes: *const AttributeList,
) -> NTSTATUS {
    // SAFETY: the caller's attribute list, as Windows takes it.
    if let Some(refused) = unsafe { image_name(attributes) }.and_then(note) {
        return refused;
    }
    // SAFETY: set before the hook was enabled, with this signature; the caller's arguments as they came.
    unsafe {
        original::<NtCreateUserProcess>(&NT_CREATE_USER_PROCESS)(
            process,
            thread,
            process_access,
            thread_access,
            process_attributes,
            thread_attributes,
            process_flags,
            thread_flags,
            parameters,
            create_info,
            attributes,
        )
    }
}

/// The program's path among `attributes`.
///
/// # Safety
/// `attributes` is null or a `PS_ATTRIBUTE_LIST`, which lives as long as the answer is used.
unsafe fn image_name<'a>(attributes: *const AttributeList) -> Option<&'a [u16]> {
    // SAFETY: null or a valid list (this function's contract).
    let list = unsafe { attributes.as_ref()? };
    let count = list.total_length.checked_sub(std::mem::size_of::<usize>())? / std::mem::size_of::<Attribute>();
    // SAFETY: as many attributes as the list's length says follow it.
    let all = unsafe { std::slice::from_raw_parts((&raw const (*attributes).first), count) };
    let name = all.iter().find(|a| a.kind == PS_ATTRIBUTE_IMAGE_NAME && !a.value.is_null())?;
    // SAFETY: this attribute's value is a path of `size` bytes, in UTF-16.
    Some(unsafe { std::slice::from_raw_parts(name.value.cast::<u16>(), name.size / 2) })
}

/// What to answer instead of starting the program at `path`, when Windows can't open it there itself: it is noted for
/// [`watched`]. None: the call goes through.
fn note(path: &[u16]) -> Option<NTSTATUS> {
    WATCH.with_borrow_mut(|watch| match watch {
        Watch::Off => None,
        // (an unquoted command line with spaces: Windows tries a longer name after the one that was refused)
        Watch::Found(_) => Some(STATUS_OBJECT_NAME_NOT_FOUND),
        Watch::On => {
            let place = path.strip_prefix(&NT_PREFIX[..])?;
            let state = STATE.get()?;
            let inside = in_game(state, place)?;
            if let Some(gone) = gone(Some(&inside)) {
                return Some(gone);
            }
            let source = elsewhere(state, &inside)?;
            *watch = Watch::Found(Found { place: place.to_vec(), source });
            Some(STATUS_OBJECT_NAME_NOT_FOUND)
        }
    })
}

/// The file the program sees at `inside` (a path in the game's folder), when it isn't the game's own.
fn elsewhere(state: &State, inside: &str) -> Option<Vec<u16>> {
    if output::find(inside).is_some() {
        return in_output(state, inside);
    }
    state.index.file(inside).map(|hit| hit.source)
}
