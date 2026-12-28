//! What a program moves or links into the game's folder from elsewhere: a tool writes its result in a folder of its own
//! and renames it into `Data` when it is whole (Wrye Bash's patch). The file or folder goes to `Game Output\`, at that
//! path. When that is on another drive, a file is copied there and deleted where it was: the program knows its folder and
//! the game's to be on one drive, and may have no other way.
//!
//! A hard link between the game's folder and anywhere else, or within it, is a copy: through a real one, a later write
//! would change the mod's or the game's file.

use std::path::Path;

use windows::Win32::Foundation::{HANDLE, NTSTATUS};

use crate::rename::Rename;
use crate::{
    deletes, exists, in_game, in_output, names, original, output, rename_real, source_of, succeeded, Ptr, State,
    Target, STATUS_ACCESS_DENIED, STATUS_OBJECT_NAME_COLLISION, STATUS_OBJECT_PATH_NOT_FOUND,
};

/// `STATUS_NOT_SAME_DEVICE`: a rename from one drive to another.
const STATUS_NOT_SAME_DEVICE: NTSTATUS = NTSTATUS(0xC000_00D4_u32.cast_signed());
/// `FileDispositionInformation`: whether the file is deleted when it is closed.
const FILE_DISPOSITION_INFORMATION: u32 = 13;

/// Where `to` (in the game's folder) is made in `Game Output\`, its folder there made too. Err: what the rename or link
/// answers instead.
fn place(state: &State, to: &str, replace: bool) -> Result<Vec<u16>, NTSTATUS> {
    let parent = stroma_vfs::name::split(to).0;
    if exists(state, parent) != Some(true) {
        return Err(STATUS_OBJECT_PATH_NOT_FOUND);
    }
    match exists(state, to) {
        Some(true) => return Err(STATUS_ACCESS_DENIED),
        Some(false) if !replace => return Err(STATUS_OBJECT_NAME_COLLISION),
        _ => {}
    }
    let (Some(folder), Some(destination)) = (in_output(state, parent), in_output(state, to)) else {
        return Err(STATUS_ACCESS_DENIED);
    };
    std::fs::create_dir_all(String::from_utf16_lossy(&folder)).map_err(|_| STATUS_ACCESS_DENIED)?;
    Ok(destination)
}

/// `to` is in `Game Output\` now.
fn there(state: &State, to: &str, dir: bool) {
    if output::add(to, dir) {
        state.log(&stroma_vfs::access::restored(to));
    }
}

/// `FileRenameInformation(Ex)` on a handle of a file or folder outside the game's folder. None: it stays outside.
///
/// # Safety
/// `handle` is the caller's open handle, `status` null or its `IO_STATUS_BLOCK`.
pub(crate) unsafe fn moved(state: &State, handle: HANDLE, asked: &Rename, status: Ptr, class: u32) -> Option<NTSTATUS> {
    state.output.as_ref()?;
    let to = in_game(state, &asked.full()?)?;
    let destination = match place(state, &to, asked.replaces(class)) {
        Ok(destination) => destination,
        Err(refused) => return Some(refused),
    };
    let from = String::from_utf16_lossy(&names::real_path(handle.0 as usize)?);
    let dir = Path::new(&from).is_dir();
    // SAFETY: the caller's open handle and `status`, as `rename_real` asks.
    let mut answer = unsafe { rename_real(handle, asked, &destination, status, class)? };
    if answer == STATUS_NOT_SAME_DEVICE && !dir {
        // SAFETY: the caller's open handle and `status`.
        answer = unsafe { across_drives(handle, &from, &destination, status) };
    }
    if answer.is_ok() {
        there(state, &to, dir);
        if dir {
            output::add_below(Path::new(&String::from_utf16_lossy(&destination)), &to);
        }
        deletes::track(handle.0 as usize, deletes::Doomed { path: to, dir, real: true, pending: false });
    }
    Some(answer)
}

/// Copies the file `from`, open as `handle`, to `destination`, and has it deleted when it is closed.
///
/// # Safety
/// `handle` is an open handle with the right to delete, `status` null or an `IO_STATUS_BLOCK`.
unsafe fn across_drives(handle: HANDLE, from: &str, destination: &[u16], status: Ptr) -> NTSTATUS {
    let destination = String::from_utf16_lossy(destination);
    if copy_whole(from, &destination).is_err() {
        return STATUS_ACCESS_DENIED;
    }
    let mut own = [0usize; 2];
    let mut delete = 1u8;
    // SAFETY: a hook on NtSetInformationFile runs, so its trampoline is set; an open handle (this function's promise),
    // and locals that outlive the call; then the caller's `status`.
    unsafe {
        let set = original::<crate::NtSetInformationFile>(&crate::NT_SET_INFORMATION_FILE);
        // (when it stays where it was as well, nothing is lost)
        let _ = set(handle, own.as_mut_ptr().cast(), (&raw mut delete).cast(), 1, FILE_DISPOSITION_INFORMATION);
        succeeded(status)
    }
}

/// `FileLinkInformation(Ex)`: a copy, when either end is in the game's folder. None: neither is.
///
/// # Safety
/// `handle` is the caller's open handle, `status` null or its `IO_STATUS_BLOCK`.
pub(crate) unsafe fn linked(
    state: &State,
    handle: HANDLE,
    asked: &Rename,
    status: Ptr,
    class: u32,
) -> Option<NTSTATUS> {
    state.output.as_ref()?;
    let from = names::real_path(handle.0 as usize)?;
    let inside = in_game(state, &from);
    let to = match crate::rename_target(state, inside.as_deref(), asked) {
        Target::Inside(to) => to,
        Target::Outside(to) => {
            let source = source_of(state, inside.as_deref()?);
            let taken = !asked.replaces(class) && Path::new(&to).exists();
            // SAFETY: the caller's `status`.
            return Some(if taken { STATUS_OBJECT_NAME_COLLISION } else { unsafe { copied(&source, &to, status) } });
        }
        Target::Unknown => return None,
    };
    let destination = match place(state, &to, asked.replaces(class)) {
        Ok(destination) => String::from_utf16_lossy(&destination),
        Err(refused) => return Some(refused),
    };
    let source = inside.map_or(from, |inside| source_of(state, &inside));
    // SAFETY: the caller's `status`.
    let answer = unsafe { copied(&source, &destination, status) };
    if answer.is_ok() {
        there(state, &to, false);
    }
    Some(answer)
}

/// Copies `source` to `destination`, both real paths, and answers for it.
///
/// # Safety
/// `status` is null or an `IO_STATUS_BLOCK`.
unsafe fn copied(source: &[u16], destination: &str, status: Ptr) -> NTSTATUS {
    match copy_whole(&String::from_utf16_lossy(source), destination) {
        // SAFETY: this function's promise.
        Ok(()) => unsafe { succeeded(status) },
        Err(_) => STATUS_ACCESS_DENIED,
    }
}

/// Copies the file `from` to `to`, where one is only replaced once the new one is whole.
fn copy_whole(from: &str, to: &str) -> std::io::Result<()> {
    let part = format!("{to}.stroma-{}", std::process::id());
    let copied = std::fs::copy(from, &part).and_then(|_| std::fs::rename(&part, to));
    if copied.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    copied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_fails_leaves_the_file_there_as_it_was() {
        let dir = std::env::temp_dir().join(format!("stroma-arrive-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = |name: &str| dir.join(name).to_string_lossy().into_owned();
        std::fs::write(at("patch.esp"), "last").unwrap();
        assert!(copy_whole(&at("missing.esp"), &at("patch.esp")).is_err());
        assert_eq!(std::fs::read_to_string(at("patch.esp")).unwrap(), "last");
        std::fs::write(at("new.esp"), "new").unwrap();
        copy_whole(&at("new.esp"), &at("patch.esp")).unwrap();
        assert_eq!(std::fs::read_to_string(at("patch.esp")).unwrap(), "new");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "nothing else stays");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
