//! `FILE_RENAME_INFORMATION(Ex)`, what a program hands `NtSetInformationFile` to rename a file, and
//! `FILE_LINK_INFORMATION(Ex)`, which has the same fields and makes a hard link: read and written in one
//! place, its fields where this build has them (`RootDirectory` is a handle, so a 32-bit program's are elsewhere than a
//! 64-bit one's).

use std::mem::offset_of;

/// The structure's start; the name goes on past its end.
#[repr(C)]
struct Layout {
    /// A BOOLEAN (`ReplaceIfExists`) in `FileRenameInformation`, flags in `FileRenameInformationEx`.
    flags: u32,
    /// `RootDirectory`: null, or the folder's handle the name is relative to.
    root: usize,
    /// `FileNameLength`, in bytes.
    name_length: u32,
    /// `FileName`.
    name: [u16; 1],
}

const ROOT: usize = offset_of!(Layout, root);
const NAME_LENGTH: usize = offset_of!(Layout, name_length);
const NAME: usize = offset_of!(Layout, name);

/// A rename, as a program asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rename {
    flags: [u8; 4],
    root: usize,
    /// The new name as given: a full path, a name alone (in the same folder), or one relative to another handle.
    pub(crate) name: Vec<u16>,
}

impl Rename {
    /// Read from the structure's `bytes`; None: too short.
    pub(crate) fn read(bytes: &[u8]) -> Option<Self> {
        let length = u32::from_le_bytes(bytes.get(NAME_LENGTH..NAME_LENGTH + 4)?.try_into().ok()?) as usize;
        let name = bytes.get(NAME..NAME.checked_add(length)?)?;
        Some(Self {
            flags: bytes.get(..4)?.try_into().ok()?,
            root: usize::from_le_bytes(bytes.get(ROOT..ROOT + size_of::<usize>())?.try_into().ok()?),
            name: name.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect(),
        })
    }

    /// Whether what is there is replaced; `class`: the information class it came with.
    pub(crate) fn replaces(&self, class: u32) -> bool {
        // (FileRenameInformation and FileLinkInformation, 10 and 11: a BOOLEAN; the Ex ones: 1 is REPLACE_IF_EXISTS)
        if matches!(class, 10 | 11) {
            self.flags[0] != 0
        } else {
            self.flags[0] & 1 != 0
        }
    }

    /// Whether the name is relative to another open handle.
    pub(crate) fn is_relative(&self) -> bool {
        self.root != 0
    }

    /// Whether the name is one in the folder the file is in.
    pub(crate) fn is_name_alone(&self) -> bool {
        !self.is_relative() && !self.name.contains(&u16::from(b'\\'))
    }

    /// The full Win32 path (`C:\...`) it asks for. None: a name alone, or relative to a handle without a path.
    pub(crate) fn full(&self) -> Option<Vec<u16>> {
        if self.is_relative() {
            let mut full = crate::names::real_path(self.root)?;
            full.push(u16::from(b'\\'));
            full.extend(&self.name);
            return Some(full);
        }
        (!self.is_name_alone()).then(|| self.name.strip_prefix(&crate::NT_PREFIX[..]).unwrap_or(&self.name).to_vec())
    }

    /// The structure for the same rename to `name`, a full NT path.
    pub(crate) fn to(&self, name: impl Iterator<Item = u16>) -> Option<Vec<u8>> {
        let mut bytes = vec![0; NAME];
        bytes[..4].copy_from_slice(&self.flags);
        bytes.extend(name.flat_map(u16::to_le_bytes));
        let length = u32::try_from(bytes.len() - NAME).ok()?;
        bytes[NAME_LENGTH..NAME_LENGTH + 4].copy_from_slice(&length.to_le_bytes());
        Some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_is_read_where_windows_has_it() {
        use windows::Win32::Storage::FileSystem::FILE_RENAME_INFO;
        assert_eq!(ROOT, offset_of!(FILE_RENAME_INFO, RootDirectory));
        assert_eq!(NAME_LENGTH, offset_of!(FILE_RENAME_INFO, FileNameLength));
        assert_eq!(NAME, offset_of!(FILE_RENAME_INFO, FileName));
        let rename = Rename { flags: [1, 0, 0, 0], root: 0, name: Vec::new() };
        let bytes = rename.to(r"\??\C:\é.txt".encode_utf16()).expect("(short)");
        let read = Rename::read(&bytes).expect("(whole)");
        assert_eq!(String::from_utf16_lossy(&read.name), r"\??\C:\é.txt");
        assert!(read.replaces(10) && read.replaces(65) && !read.is_relative());
        assert_eq!(Rename::read(&bytes[..bytes.len() - 1]), None, "(cut short)");
        assert_eq!(Rename::read(&bytes[..6]), None);
    }
}
