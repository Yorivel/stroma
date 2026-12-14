//! Opens files the ways a game can, and prints what it got, one line each: `<way>\t<path>\t<result>`. Started through
//! the VFS by tests/inject.rs (docs/VFS.md milestone 2: "a test program that opens files through every Win32 path").
//!
//! `vfs-probe <out file> <folder> <path>...`: the lines go into the out file; each path inside the folder is read with `CreateFileW` + `ReadFile`, with Rust's
//! `std::fs` (also `CreateFileW` underneath, other flags), its attributes asked with `GetFileAttributesW` and its size
//! with `GetFileAttributesExW`.

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetFileAttributesExW, GetFileAttributesW, GetFileExInfoStandard, ReadFile, FILE_ATTRIBUTE_NORMAL,
    FILE_SHARE_READ, INVALID_FILE_ATTRIBUTES, OPEN_EXISTING, WIN32_FILE_ATTRIBUTE_DATA,
};

use std::fmt::Write as _;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, folder, paths @ ..] = args.as_slice() else { return };
    let mut lines = String::new();
    for path in paths {
        let full = Path::new(folder).join(path);
        let wide: Vec<u16> = full.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
        let _ = writeln!(lines, "createfile\t{path}\t{}", create_file(&wide));
        let _ = writeln!(lines, "std\t{path}\t{}", std::fs::read_to_string(&full).unwrap_or_else(|_| "(none)".into()));
        // SAFETY: `wide` is NUL-terminated and outlives the calls; the data struct is a local of the right type.
        unsafe {
            let attributes = GetFileAttributesW(PCWSTR(wide.as_ptr()));
            let _ = writeln!(
                lines,
                "attributes\t{path}\t{}",
                if attributes == INVALID_FILE_ATTRIBUTES { "(none)" } else { "found" }
            );
            let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
            let size = GetFileAttributesExW(PCWSTR(wide.as_ptr()), GetFileExInfoStandard, (&raw mut data).cast())
                .map_or_else(|_| "(none)".to_owned(), |()| data.nFileSizeLow.to_string());
            let _ = writeln!(lines, "attributesex\t{path}\t{size}");
        }
    }
    std::fs::write(out, lines).expect("(the out file can be written)");
}

/// The file's text read through `CreateFileW` and `ReadFile`, or "(none)".
fn create_file(wide: &[u16]) -> String {
    // SAFETY: `wide` is NUL-terminated; the handle is closed after use; the buffer is a local.
    unsafe {
        let Ok(file) = CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_READ,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) else {
            return "(none)".into();
        };
        let mut buffer = [0u8; 256];
        let mut read = 0u32;
        let text = match ReadFile(file, Some(&mut buffer), Some(&raw mut read), None) {
            Ok(()) => String::from_utf8_lossy(&buffer[..read as usize]).into_owned(),
            Err(_) => "(unreadable)".into(),
        };
        let _ = CloseHandle(file);
        text
    }
}
