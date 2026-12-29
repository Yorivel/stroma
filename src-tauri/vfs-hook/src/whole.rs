//! A file copied whole or not at all (#136): the copy is made beside its place under a name of its own, written to the
//! disk, and only then given its name. A program that ends in the middle leaves no half file that a later session takes
//! for a good one, only a leftover ([`stroma_vfs::COPYING`]), which the next start clears.
//!
//! The copy stays open, for nobody else, until it has its name: so a leftover can be told from a copy being made, as only
//! that one can't be deleted.

use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{HANDLE, NTSTATUS};
use windows::Win32::Storage::FileSystem::{
    FileBasicInfo, FileRenameInfo, GetFileInformationByHandleEx, SetFileInformationByHandle, FILE_BASIC_INFO,
};

/// `GENERIC_READ`, `GENERIC_WRITE` and `DELETE` (a rename asks for it).
const ACCESS: u32 = 0x8000_0000 | 0x4000_0000 | 0x1_0000;
/// Reading, writing and deleting by others.
const SHARE_ALL: u32 = 1 | 2 | 4;
/// How much is read at a time.
const PIECE: usize = 1024 * 1024;

/// Copies the file `from` to `to`, with its times and attributes. One that is at `to` already is replaced once the copy
/// is whole when `replace`, else the answer is `AlreadyExists`.
pub(crate) fn copy(from: &Path, to: &Path, replace: bool) -> io::Result<()> {
    let part = part_of(to);
    let mut source = OpenOptions::new().read(true).share_mode(SHARE_ALL).open(from)?;
    let mut copy = OpenOptions::new().write(true).access_mode(ACCESS).share_mode(0).create_new(true).open(&part)?;
    let done = fill(&mut source, &mut copy).and_then(|()| name(&copy, to, replace));
    drop(copy);
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// What a copy for `to` is called until it is whole: another for every copy.
fn part_of(to: &Path) -> PathBuf {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let mut name = to.as_os_str().to_owned();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".{}-{count}{}", std::process::id(), stroma_vfs::COPYING));
    name.into()
}

/// Writes `source` to `copy`, all the way to the disk, then its times and attributes.
fn fill(source: &mut File, copy: &mut File) -> io::Result<()> {
    let mut piece = vec![0u8; PIECE];
    loop {
        let read = source.read(&mut piece)?;
        if read == 0 {
            break;
        }
        copy.write_all(&piece[..read])?;
    }
    // (else the name could be on the disk before the contents, and a power cut leave a file of zeros)
    copy.sync_all()?;
    let mut info = FILE_BASIC_INFO::default();
    let size = u32::try_from(std::mem::size_of::<FILE_BASIC_INFO>()).unwrap_or(0);
    // SAFETY: two open files, and a local of the class' type and size, for both calls.
    unsafe {
        GetFileInformationByHandleEx(HANDLE(source.as_raw_handle()), FileBasicInfo, (&raw mut info).cast(), size)?;
        SetFileInformationByHandle(HANDLE(copy.as_raw_handle()), FileBasicInfo, (&raw const info).cast(), size)?;
    }
    Ok(())
}

/// Gives the open file `copy` the name `to`.
fn name(copy: &File, to: &Path, replace: bool) -> io::Result<()> {
    let plain = !to.as_os_str().as_encoded_bytes().starts_with(br"\\");
    let prefix = if plain { r"\\?\" } else { "" }; // (longer than 260 letters works too)
    let units: Vec<u16> = prefix.encode_utf16().chain(to.as_os_str().encode_wide()).collect();
    // `FILE_RENAME_INFO`: whether it replaces, a folder's handle (none), the name's length in bytes, the name
    let pointer = std::mem::size_of::<usize>();
    let (length_at, name_at) = (2 * pointer, 2 * pointer + 4);
    let mut info = vec![0usize; (name_at + units.len() * 2 + 2).div_ceil(pointer)];
    // SAFETY: the vector's own memory, as bytes, its only use while the slice lives.
    let bytes = unsafe { std::slice::from_raw_parts_mut(info.as_mut_ptr().cast::<u8>(), info.len() * pointer) };
    bytes[0] = u8::from(replace);
    let length = u32::try_from(units.len() * 2).map_err(io::Error::other)?;
    bytes[length_at..name_at].copy_from_slice(&length.to_le_bytes());
    for (at, unit) in units.iter().enumerate() {
        bytes[name_at + at * 2..name_at + at * 2 + 2].copy_from_slice(&unit.to_le_bytes());
    }
    let size = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    // SAFETY: an open file with the right to delete, and `size` bytes laid out as the class asks.
    unsafe { SetFileInformationByHandle(HANDLE(copy.as_raw_handle()), FileRenameInfo, info.as_ptr().cast(), size) }
        .map_err(|e| of_windows(&e))
}

/// What the game is told when its file couldn't be copied: that the drive is full, as Windows says it, else no access.
pub(crate) fn refused(error: &io::Error) -> NTSTATUS {
    const STATUS_DISK_FULL: NTSTATUS = NTSTATUS(0xC000_007F_u32.cast_signed());
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => STATUS_DISK_FULL,
        _ => crate::STATUS_ACCESS_DENIED,
    }
}

/// Windows' error with its own number again, by which `io::Error` knows its kind (its `From` keeps the HRESULT).
fn of_windows(error: &windows::core::Error) -> io::Error {
    windows::Win32::Foundation::WIN32_ERROR::from_error(error)
        .map_or_else(|| io::Error::other(error.clone()), |code| io::Error::from_raw_os_error(code.0.cast_signed()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_drive_is_named() {
        const ERROR_DISK_FULL: i32 = 112;
        const ERROR_SHARING_VIOLATION: i32 = 32;
        let told = |error: i32| refused(&io::Error::from_raw_os_error(error)).0.cast_unsigned();
        assert_eq!((told(ERROR_DISK_FULL), told(ERROR_SHARING_VIOLATION)), (0xC000_007F, 0xC000_0022));
    }

    #[test]
    fn a_copy_that_fails_leaves_the_file_there_as_it_was() {
        let tmp = tempfile::tempdir().unwrap();
        let at = |name: &str| tmp.path().join(name);
        let text = |name: &str| std::fs::read_to_string(at(name)).unwrap();
        std::fs::write(at("patch.esp"), "last").unwrap();
        assert!(copy(&at("missing.esp"), &at("patch.esp"), true).is_err());
        assert_eq!(text("patch.esp"), "last");

        std::fs::write(at("new.esp"), "new").unwrap();
        let then = std::time::SystemTime::now() - std::time::Duration::from_hours(24);
        OpenOptions::new().write(true).open(at("new.esp")).unwrap().set_modified(then).unwrap();
        let taken = copy(&at("new.esp"), &at("patch.esp"), false).unwrap_err();
        assert_eq!((taken.kind(), text("patch.esp").as_str()), (io::ErrorKind::AlreadyExists, "last"));
        copy(&at("new.esp"), &at("patch.esp"), true).unwrap();
        assert_eq!(text("patch.esp"), "new");
        let modified = |name: &str| std::fs::metadata(at(name)).unwrap().modified().unwrap();
        assert_eq!(modified("patch.esp"), modified("new.esp"), "its time comes along");
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 2, "nothing else stays");
    }
}
