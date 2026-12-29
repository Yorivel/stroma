//! The sizes, times and attributes of real files, as a listing's entries carry them and as they answer whether a file is
//! there. A listing asks for many at once ([`of`]): those that lie in one folder are read from that folder's own listing,
//! as asking Windows for each file by itself took nearly all of a listing's time (#137).

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::AsRawHandle as _;

use stroma_vfs::name;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FileFullDirectoryInfo, GetFileInformationByHandleEx, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY,
};

use crate::{ObjectAttributes, UnicodeString, NT_PREFIX};

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const OBJ_CASE_INSENSITIVE: u32 = 0x40;

/// From how many files on their folder is read instead of each of them: opening and reading a small folder takes less time than
/// asking for two files (measured).
const WORTH_A_FOLDER: usize = 2;
/// How many entries of a folder are read at most for each file wanted of it: about as long as asking for them one by one.
const READ_FOR_EACH: usize = 32;

/// `FILE_NETWORK_OPEN_INFORMATION`: what `NtQueryFullAttributesFile` returns, and every field a listing entry needs.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct NetworkOpenInfo {
    pub creation: i64,
    pub access: i64,
    pub write: i64,
    pub change: i64,
    pub allocation: i64,
    pub end: i64,
    pub attributes: u32,
    pub reserved: u32,
}

impl NetworkOpenInfo {
    pub(crate) fn is_dir(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_DIRECTORY != 0
    }
}

/// The information of each of the real `files` (with whether each is a folder), in their order.
pub(crate) fn of(files: &[(Vec<u16>, bool)]) -> Vec<NetworkOpenInfo> {
    let mut found: Vec<Option<NetworkOpenInfo>> = vec![None; files.len()];
    let mut folders: HashMap<&[u16], Vec<usize>> = HashMap::new();
    for (at, (file, _)) in files.iter().enumerate() {
        folders.entry(split(file).0).or_default().push(at);
    }
    for (folder, inside) in folders.into_iter().filter(|(_, inside)| inside.len() >= WORTH_A_FOLDER) {
        let wanted: HashMap<Vec<u16>, usize> = inside.iter().map(|&at| (key(split(&files[at].0).1), at)).collect();
        let most = wanted.len() * READ_FOR_EACH;
        crate::short::past_the_hooks(|| {
            read_folder(folder, most, |name, info| {
                // (a link's own entry says nothing of what it leads to: that is asked for itself)
                if info.attributes & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
                    if let Some(&at) = wanted.get(&key(name)) {
                        found[at] = Some(info);
                    }
                }
            });
        });
    }
    found.into_iter().zip(files).map(|(info, (file, dir))| info.unwrap_or_else(|| one(file, *dir))).collect()
}

/// The real file's information (a plain folder or file when it can't be read).
pub(crate) fn one(real: &[u16], dir: bool) -> NetworkOpenInfo {
    real_info(real).unwrap_or(NetworkOpenInfo {
        attributes: if dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL },
        ..NetworkOpenInfo::default()
    })
}

/// `path`'s folder and its name in it.
fn split(path: &[u16]) -> (&[u16], &[u16]) {
    let at = path.iter().rposition(|&unit| unit == u16::from(b'\\')).unwrap_or(0);
    (&path[..at], path.get(at + 1..).unwrap_or_default())
}

fn key(name: &[u16]) -> Vec<u16> {
    name.iter().map(|&unit| name::upcase_unit(unit)).collect()
}

/// Gives `each` the name and information of the entries of the real `folder`, about the first `most` of them; none when it
/// can't be read.
fn read_folder(folder: &[u16], most: usize, mut each: impl FnMut(&[u16], NetworkOpenInfo)) {
    // (a drive's root needs its backslash: `D:` alone is the current folder there)
    let path: Vec<u16> = folder.iter().copied().chain([u16::from(b'\\')]).collect();
    let mut open = std::fs::OpenOptions::new();
    open.access_mode(FILE_LIST_DIRECTORY.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0);
    let Ok(folder) = open.open(OsString::from_wide(&path)) else { return };
    let mut buffer = vec![0u64; 8 * 1024]; // (64 KB, aligned as the entries are)
    let size = u32::try_from(std::mem::size_of_val(buffer.as_slice())).unwrap_or(0);
    let mut read = 0;
    while read < most {
        // SAFETY: the handle is `folder`'s, open for the call; `buffer` is `size` writable bytes.
        let more = unsafe {
            GetFileInformationByHandleEx(
                HANDLE(folder.as_raw_handle()),
                FileFullDirectoryInfo,
                buffer.as_mut_ptr().cast(),
                size,
            )
        };
        if more.is_err() {
            return; // (the end, too)
        }
        // SAFETY: the same `size` bytes, which nothing writes while they are read here.
        let bytes = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), size as usize) };
        read += entries(bytes, &mut each);
    }
}

/// Gives `each` the entries in `bytes`, filled with `FILE_FULL_DIR_INFO`s; how many there were.
fn entries(bytes: &[u8], each: &mut impl FnMut(&[u16], NetworkOpenInfo)) -> usize {
    const NAME: usize = 68;
    let (mut at, mut count) = (0, 0);
    while let Some(entry) = bytes.get(at..).filter(|entry| entry.len() >= NAME) {
        let four = |at: usize| u32::from_le_bytes([entry[at], entry[at + 1], entry[at + 2], entry[at + 3]]);
        let eight = |at: usize| (u64::from(four(at + 4)) << 32 | u64::from(four(at))).cast_signed();
        let info = NetworkOpenInfo {
            creation: eight(8),
            access: eight(16),
            write: eight(24),
            change: eight(32),
            end: eight(40),
            allocation: eight(48),
            attributes: four(56),
            reserved: 0,
        };
        let name = entry.get(NAME..NAME + four(60) as usize).unwrap_or_default();
        let name: Vec<u16> = name.as_chunks().0.iter().copied().map(u16::from_le_bytes).collect();
        each(&name, info);
        count += 1;
        match four(0) {
            0 => break,
            next => at += next as usize,
        }
    }
    count
}

/// The real file's information, read past the hooks; None when it isn't there.
pub(crate) fn real_info(real: &[u16]) -> Option<NetworkOpenInfo> {
    let &original = crate::NT_QUERY_FULL_ATTRIBUTES_FILE.get()?;
    // SAFETY: the trampoline to ntdll's NtQueryFullAttributesFile, set before any hook ran.
    let original: crate::NtQueryAttributes = unsafe { std::mem::transmute(original) };
    let mut units: Vec<u16> = NT_PREFIX.iter().copied().chain(real.iter().copied()).collect();
    let length = u16::try_from(units.len() * 2).ok()?;
    let mut name = UnicodeString { length, maximum_length: length, buffer: units.as_mut_ptr() };
    let attributes = ObjectAttributes {
        length: u32::try_from(std::mem::size_of::<ObjectAttributes>()).unwrap_or(0),
        root_directory: std::ptr::null_mut(),
        object_name: &raw mut name,
        attributes: OBJ_CASE_INSENSITIVE,
        security_descriptor: std::ptr::null_mut(),
        security_quality_of_service: std::ptr::null_mut(),
    };
    let mut info = NetworkOpenInfo::default();
    // SAFETY: the attributes, name and info are locals that outlive the call.
    let status = unsafe { original(&raw const attributes, (&raw mut info).cast()) };
    status.is_ok().then_some(info)
}

#[cfg(test)]
mod tests {
    use std::os::windows::ffi::OsStrExt as _;
    use std::os::windows::fs::MetadataExt as _;
    use std::path::Path;

    use super::*;

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().collect()
    }

    /// (There is no ntdll to ask for one file here, so an answer can only be from the folder.)
    #[test]
    fn many_files_of_a_folder_are_read_from_it() {
        let tmp = tempfile::tempdir().unwrap();
        for name in 0..2000 {
            std::fs::write(tmp.path().join(format!("a file {name}.txt")), "1".repeat(name % 7)).unwrap();
        }
        let file = |name: &str| (wide(&tmp.path().join(name)), false);
        let wanted: Vec<_> = (0..2000).map(|name| file(&format!("A FILE {name}.txt"))).collect();
        for (at, info) in of(&wanted).into_iter().enumerate() {
            let own = std::fs::metadata(tmp.path().join(format!("a file {at}.txt"))).unwrap();
            assert_eq!(
                (info.end.cast_unsigned(), info.write.cast_unsigned(), info.creation.cast_unsigned(), info.attributes),
                (own.file_size(), own.last_write_time(), own.creation_time(), own.file_attributes()),
                "{at}"
            );
        }
        let few = of(&wanted[..WORTH_A_FOLDER - 1]);
        assert!(few.iter().all(|info| info.write == 0), "few aren't worth the folder");
        let missing = of(&(0..5).map(|name| file(&format!("none {name}"))).collect::<Vec<_>>());
        assert!(missing.iter().all(|info| info.attributes == FILE_ATTRIBUTE_NORMAL));
    }
}
