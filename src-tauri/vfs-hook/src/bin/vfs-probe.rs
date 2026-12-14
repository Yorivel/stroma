//! Opens files the ways a game can, and prints what it got, one line each: `<way>\t<path>\t<result>`. Started through
//! the VFS by tests/inject.rs (docs/VFS.md milestone 2: "a test program that opens files through every Win32 path").
//!
//! `vfs-probe <out file> <folder> <path>...`: the lines go into the out file. Each path inside the folder is read with
//! `CreateFileW` + `ReadFile`, with Rust's `std::fs` (also `CreateFileW` underneath, other flags), its attributes asked
//! with `GetFileAttributesW` and its size with `GetFileAttributesExW`. A path with a wildcard is listed instead
//! (milestone 3): with `FindFirstFileW` (`find`: each entry `name/` or `name:size`, `|` between) and, when it ends in
//! `\*`, with `std::fs::read_dir` on its folder (`readdir`: names only).

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FindClose, FindFirstFileW, FindNextFileW, GetFileAttributesExW, GetFileAttributesW,
    GetFileExInfoStandard, ReadFile, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ,
    INVALID_FILE_ATTRIBUTES, OPEN_EXISTING, WIN32_FILE_ATTRIBUTE_DATA, WIN32_FIND_DATAW,
};

use std::fmt::Write as _;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, folder, paths @ ..] = args.as_slice() else { return };
    let mut lines = String::new();
    for path in paths {
        let full = Path::new(folder).join(path);
        let wide: Vec<u16> = full.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
        if path.contains(['*', '?']) {
            let _ = writeln!(lines, "find\t{path}\t{}", find(&wide));
            if let Some(folder) = path.strip_suffix("\\*") {
                let names = std::fs::read_dir(Path::new(&full).parent().expect("(a folder)")).map_or_else(
                    |_| "(none)".to_owned(),
                    |entries| {
                        entries
                            .filter_map(Result::ok)
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .collect::<Vec<_>>()
                            .join("|")
                    },
                );
                let _ = writeln!(lines, "readdir\t{folder}\t{names}");
            }
            continue;
        }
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

/// The entries `FindFirstFileW` / `FindNextFileW` give for the pattern, or "(none)".
fn find(wide: &[u16]) -> String {
    let mut data = WIN32_FIND_DATAW::default();
    // SAFETY: `wide` is NUL-terminated; `data` is a local; the search handle is closed after use.
    unsafe {
        let Ok(search) = FindFirstFileW(PCWSTR(wide.as_ptr()), &raw mut data) else { return "(none)".into() };
        let mut entries = Vec::new();
        loop {
            let length = data.cFileName.iter().position(|&u| u == 0).unwrap_or(data.cFileName.len());
            let name = String::from_utf16_lossy(&data.cFileName[..length]);
            entries.push(if data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
                format!("{name}:{}", data.nFileSizeLow)
            } else {
                format!("{name}/")
            });
            if FindNextFileW(search, &raw mut data).is_err() {
                break;
            }
        }
        let _ = FindClose(search);
        entries.join("|")
    }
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
