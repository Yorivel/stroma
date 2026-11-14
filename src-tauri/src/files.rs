//! File helpers the rest of the core shares: safe writes, TOML files, and names that are valid folder names on
//! Windows.

use std::fs;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{io, Error, Result};

/// Writes a file so that it is either fully the old or fully the new content, never half written: the content goes
/// to a temporary file next to it, which then replaces the file in one step.
pub fn write_atomic(path: &Path, content: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io("creating", dir))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, content).map_err(io("writing", &tmp))?;
    // (On Windows, rename replaces an existing file in one step: MoveFileEx with MOVEFILE_REPLACE_EXISTING.)
    fs::rename(&tmp, path).map_err(io("replacing", path))
}

/// Reads a TOML file into `T`. A missing file is `Ok(None)`; a broken one is an error naming the file.
pub fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io("reading", path)(e)),
    };
    toml::from_str(&text).map(Some).map_err(|e| Error::Parse { path: path.to_owned(), message: e.message().to_owned() })
}

/// Writes `value` as a TOML file people can read and edit by hand (safely, see [`write_atomic`]): `header` becomes
/// comment lines at the top (what the file is, whether editing it is fine), and each `(key, note)` puts the note as
/// comment lines above the first line that sets `key` (what the setting does, which values work).
///
/// Every file Stroma writes for people to see goes through here; the rule is in CONTRIBUTING.md.
pub fn write_toml<T: Serialize>(path: &Path, value: &T, header: &str, notes: &[(&str, &str)]) -> Result<()> {
    let body = toml::to_string_pretty(value)
        .map_err(|e| Error::Parse { path: path.to_owned(), message: format!("can't be written: {e}") })?;
    let mut text = String::new();
    push_comment(&mut text, header, "");
    if !header.is_empty() {
        text.push('\n');
    }
    let mut done = vec![false; notes.len()];
    for line in body.lines() {
        let indent = &line[..line.len() - line.trim_start().len()];
        let key = line.trim_start().split(['=', ' ']).next().unwrap_or("");
        if let Some(i) = notes.iter().position(|(k, _)| *k == key) {
            if !done[i] && line.contains('=') {
                done[i] = true;
                push_comment(&mut text, notes[i].1, indent);
            }
        }
        text.push_str(line);
        text.push('\n');
    }
    write_atomic(path, text.as_bytes())
}

/// Appends `comment` as `# ` lines with the given indent.
fn push_comment(text: &mut String, comment: &str, indent: &str) {
    for line in comment.lines() {
        text.push_str(indent);
        text.push_str(if line.is_empty() { "#" } else { "# " });
        text.push_str(line);
        text.push('\n');
    }
}

/// Names Windows reserves for devices, which can't be folder names (with or without an extension).
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Checks that `name` can be a folder name on Windows (mods and profiles are folders), and returns it trimmed.
pub fn folder_name(name: &str) -> Result<String> {
    let invalid = |reason| Error::InvalidName { name: name.to_owned(), reason };
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(invalid("it is empty"));
    }
    if let Some(c) = trimmed.chars().find(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')) {
        return Err(Error::InvalidName {
            name: name.to_owned(),
            reason: if c == '/' || c == '\\' { "it contains a slash" } else { "it contains < > : \" | ? or *" },
        });
    }
    if trimmed.chars().any(char::is_control) {
        return Err(invalid("it contains a control character"));
    }
    if trimmed.ends_with('.') {
        return Err(invalid("it ends with a dot"));
    }
    let stem = trimmed.split('.').next().unwrap_or(trimmed);
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
        return Err(invalid("Windows reserves it for a device"));
    }
    Ok(trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_and_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("a.txt");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        assert!(!dir.path().join("sub").join("a.txt.tmp").exists());
    }

    #[test]
    fn toml_round_trip_missing_and_broken() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct T {
            a: u32,
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.toml");
        assert_eq!(read_toml::<T>(&path).unwrap(), None);
        write_toml(&path, &T { a: 7 }, "header line", &[("a", "what a does\nand its values")]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "# header line\n\n# what a does\n# and its values\na = 7\n");
        assert_eq!(read_toml::<T>(&path).unwrap(), Some(T { a: 7 }));
        fs::write(&path, "a = \"seven\"").unwrap();
        assert!(matches!(read_toml::<T>(&path), Err(Error::Parse { .. })));
    }

    #[test]
    fn folder_names() {
        assert_eq!(folder_name("  Outfit Manager ").unwrap(), "Outfit Manager");
        assert_eq!(folder_name("NaiK Tattoo 2K (2.05 fix)").unwrap(), "NaiK Tattoo 2K (2.05 fix)");
        for bad in ["", "   ", "a/b", "a\\b", "what?", "con", "COM1.txt", "ends.", "tab\there"] {
            assert!(folder_name(bad).is_err(), "{bad:?} should be refused");
        }
    }
}
