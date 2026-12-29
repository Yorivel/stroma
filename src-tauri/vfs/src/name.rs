//! Paths as NTFS compares them: case-insensitive through its upcase table, one UTF-16 unit to one, and sorted by
//! the upcased units (the order a folder listing comes in).

use std::cmp::Ordering;

/// One UTF-16 unit upcased as NTFS's `$UpCase` table does: one unit to one unit, so `ß` stays `ß` where Unicode's
/// full uppercase makes it `SS`. Uses each character's uppercase when that is a single unit (the table is built from
/// the same Unicode data); surrogates and the rest stay as they are.
pub fn upcase_unit(unit: u16) -> u16 {
    // (nearly all of them, and this runs for each letter of each path a game opens)
    if let Ok(byte @ 0..=0x7f) = u8::try_from(unit) {
        return u16::from(byte.to_ascii_uppercase());
    }
    let Some(c) = char::from_u32(u32::from(unit)) else { return unit };
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(one), None) => u16::try_from(u32::from(one)).unwrap_or(unit),
        _ => unit,
    }
}

/// A path written the one way the index keeps it: `\` between parts, none doubled, none at either end (`""`: the
/// game folder itself). `/` counts as `\`, as Windows takes it.
pub fn normalize(path: &str) -> String {
    path.split(['\\', '/']).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\\")
}

/// A path's key: normalized, in UTF-16, upcased. Two paths name the same file exactly when their keys are equal,
/// and keys sort as NTFS lists.
pub fn key(path: &str) -> Vec<u16> {
    let mut key = Vec::with_capacity(path.len());
    for part in path.split(['\\', '/']).filter(|part| !part.is_empty()) {
        if !key.is_empty() {
            key.push(u16::from(b'\\'));
        }
        key.extend(part.encode_utf16().map(upcase_unit));
    }
    key
}

/// How NTFS orders two names (or paths): by their upcased UTF-16 units.
pub fn compare(a: &str, b: &str) -> Ordering {
    a.encode_utf16().map(upcase_unit).cmp(b.encode_utf16().map(upcase_unit))
}

/// `path` with `name` under it (`""` is the game folder).
pub fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}\\{name}")
    }
}

/// The folder `path` is in and its last part (`"a\b"` -> `("a", "b")`, `"a"` -> `("", "a")`).
pub fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('\\').unwrap_or(("", path))
}

/// What a file's name in `Game Output\` ends with while the hook copies it there. One left over is half a copy: the next
/// start deletes it, and nothing serves it.
pub const COPYING: &str = ".stroma-copying";
/// The ending that hides a mod's file or folder from the game.
pub const HIDDEN: &str = ".stromahidden";
/// The endings that do: ours, and Mod Organizer 2's (mods copied from it).
const HIDDEN_ENDINGS: [&str; 2] = [HIDDEN, ".mohidden"];

/// A file or folder name without its hidden ending.
pub fn shown_name(name: &str) -> &str {
    HIDDEN_ENDINGS
        .iter()
        .find_map(|ending| {
            let cut = name.len().checked_sub(ending.len())?;
            (cut > 0 && name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(ending)).then(|| &name[..cut])
        })
        .unwrap_or(name)
}

/// Whether a mod's file or folder is hidden from the game (by its name's ending).
pub fn is_hidden(name: &str) -> bool {
    shown_name(name).len() < name.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_goes_as_ntfs_takes_it() {
        assert_eq!(key("Textures/sky.dds"), key("TEXTURES\\SKY.DDS"));
        assert_eq!(key("éa"), key("ÉA"));
        assert_ne!(key("ß"), key("SS"), "(one unit to one unit)");
        assert_eq!(key("//a\\\\é/B\\"), key(&normalize("//a\\\\é/B\\")));
        assert_eq!(key("a{|~z@[`"), "A{|~Z@[`".encode_utf16().collect::<Vec<_>>(), "(only letters)");
        assert_eq!(upcase_unit(0xD83D), 0xD83D, "(a surrogate stays)");
    }

    #[test]
    fn paths_are_written_one_way() {
        assert_eq!(normalize("\\a//b\\c\\"), "a\\b\\c");
        assert_eq!(normalize(""), "");
        assert_eq!(join("", "a"), "a");
        assert_eq!(join("a", "b"), "a\\b");
        assert_eq!(split("a\\b\\c"), ("a\\b", "c"));
        assert_eq!(split("a"), ("", "a"));
    }

    #[test]
    fn names_sort_as_ntfs_lists_them() {
        let mut names = vec!["b.txt", "A.txt", "_x", "a.dds", "Ä"];
        names.sort_by(|a, b| compare(a, b));
        assert_eq!(names, ["a.dds", "A.txt", "b.txt", "_x", "Ä"]);
    }
}
