//! DMM's mod format (#5 step 3), the format Crimson Desert's mods ship in: what Stroma does to an unpacked DMM mod so
//! its folder holds the files at their game paths, as every mod in `Mods\` does.
//!
//! Learnt from the mods themselves (DMM is closed; nothing of it or of other managers is used):
//!
//! - **Wrapper folders:** `files\` (a "browser" mod's files folder), `raw\`, and 4-digit pack groups (`0012\`, the
//!   game's group a file belongs to): `files\0012\ui\hud.css` is `ui\hud.css` in the game. The group isn't needed:
//!   the game's index finds a path in whichever group holds it. A folder holding packed archives (`.pamt` / `.paz`) is
//!   a prebuilt pack and stays as it is.
//! - **Metadata:** `manifest.json`, `mod.json` or `modinfo.json` at the mod's top: title, version, author,
//!   description. Read into `Mod.toml`, then dropped (every DMM mod has one: kept, they would all collide).
//!
//! Everything else (readmes, JSON patches, `.merge` / `.patch` partial files) stays where it is, wrappers removed.

use std::path::{Path, PathBuf};

use crate::error::{io, Error, Result};

/// DMM's metadata files, as mods name them.
const METADATA: &[&str] = &["manifest.json", "mod.json", "modinfo.json"];

/// Folders that only wrap game paths.
const WRAPPERS: &[&str] = &["files", "raw"];

/// What a DMM metadata file says about its mod.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
}

/// Prepares an unpacked DMM mod at `root`: its metadata read and removed, its wrapper folders flattened.
pub fn prepare(root: &Path) -> Result<Metadata> {
    let metadata = take_metadata(root)?;
    flatten(root)?;
    Ok(metadata)
}

/// Reads the first metadata file at `root` (unreadable ones are skipped) and removes them all.
fn take_metadata(root: &Path) -> Result<Metadata> {
    let mut found = None;
    for entry in std::fs::read_dir(root).map_err(io("read", root))?.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !METADATA.contains(&name.as_str()) || !entry.path().is_file() {
            continue;
        }
        if found.is_none() {
            found = std::fs::read(entry.path()).ok().and_then(|bytes| parse(&bytes));
        }
        std::fs::remove_file(entry.path()).map_err(io("remove", entry.path()))?;
    }
    Ok(found.unwrap_or_default())
}

/// A metadata file's facts (JSON, perhaps with a byte order mark; `title`, else `name`).
fn parse(bytes: &[u8]) -> Option<Metadata> {
    let text = String::from_utf8_lossy(bytes);
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let text_of = |key: &str| {
        value.get(key).and_then(|v| match v {
            serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
    };
    Some(Metadata {
        title: text_of("title").or_else(|| text_of("name")),
        version: text_of("version"),
        author: text_of("author"),
        description: text_of("description"),
    })
}

/// Moves the contents of every wrapper folder at `root` up into `root`, until none is left (`files\0012\` takes two
/// rounds).
fn flatten(root: &Path) -> Result<()> {
    loop {
        let wrappers: Vec<PathBuf> = std::fs::read_dir(root)
            .map_err(io("read", root))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && is_wrapper(p))
            .collect();
        if wrappers.is_empty() {
            return Ok(());
        }
        for wrapper in wrappers {
            merge_into(&wrapper, root, root)?;
            std::fs::remove_dir(&wrapper).map_err(io("remove", &wrapper))?;
        }
    }
}

/// Whether `dir` is a wrapper: `files`, `raw` or a 4-digit group, unless it holds packed archives.
fn is_wrapper(dir: &Path) -> bool {
    let name = dir.file_name().map_or_default(|n| n.to_string_lossy().to_ascii_lowercase());
    let named = WRAPPERS.contains(&name.as_str()) || (name.len() == 4 && name.bytes().all(|b| b.is_ascii_digit()));
    named && !holds_packs(dir)
}

fn holds_packs(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("pamt") || x.eq_ignore_ascii_case("paz"))
        })
    })
}

/// Moves everything in `from` into `into`, joining folders that are in both; a file in both is refused (two groups
/// holding the same game path: nothing says which one wins). `root` names files in the error.
fn merge_into(from: &Path, into: &Path, root: &Path) -> Result<()> {
    for entry in std::fs::read_dir(from).map_err(io("read", from))?.flatten() {
        let source = entry.path();
        let target = into.join(entry.file_name());
        if !target.exists() {
            std::fs::rename(&source, &target).map_err(io("move", &source))?;
        } else if source.is_dir() && target.is_dir() {
            merge_into(&source, &target, root)?;
            std::fs::remove_dir(&source).map_err(io("remove", &source))?;
        } else {
            let path = target.strip_prefix(root).unwrap_or(&target).display().to_string();
            return Err(Error::refused("File", path, "two of the archive's DMM folders hold it"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(root: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_owned()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap().flatten() {
                if e.path().is_dir() {
                    stack.push(e.path());
                } else {
                    out.push(e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        out.sort();
        out
    }

    fn write(root: &Path, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    #[test]
    fn flattens_files_and_groups_and_reads_the_manifest() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                (
                    "manifest.json",
                    r#"{"format":"crimson_browser_mod_v1","title":"Smaller Crosshair","author":"A","version":"1.2","files_dir":"files"}"#,
                ),
                ("files/0012/ui/hud.css", "css"),
                ("files/0009/character/a.pac_xml", "xml"),
                ("README.txt", "read me"),
            ],
        );
        let meta = prepare(dir.path()).unwrap();
        assert_eq!(meta.title.as_deref(), Some("Smaller Crosshair"));
        assert_eq!(meta.version.as_deref(), Some("1.2"));
        assert_eq!(tree(dir.path()), ["README.txt", "character/a.pac_xml", "ui/hud.css"]);
    }

    #[test]
    fn reads_modinfo_with_a_bom_and_keeps_game_paths_and_packs() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                ("modinfo.json", "\u{feff}{\"name\":\"DamiElf\",\"version\":2.4,\"description\":\"Body\"}"),
                ("character/model/x.pac", "pac"),
                ("0036/0.pamt", "pamt"),
                ("0036/0.paz", "paz"),
                ("Kliff.json", "{\"patches\":[]}"),
            ],
        );
        let meta = prepare(dir.path()).unwrap();
        assert_eq!(
            meta,
            Metadata {
                title: Some("DamiElf".into()),
                version: Some("2.4".into()),
                author: None,
                description: Some("Body".into()),
            }
        );
        assert_eq!(tree(dir.path()), ["0036/0.pamt", "0036/0.paz", "Kliff.json", "character/model/x.pac"]);
    }

    #[test]
    fn joins_groups_and_refuses_one_path_twice() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &[("0009/ui/a.css", "a"), ("0012/ui/b.css", "b")]);
        prepare(dir.path()).unwrap();
        assert_eq!(tree(dir.path()), ["ui/a.css", "ui/b.css"]);

        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &[("0009/ui/a.css", "a"), ("0012/ui/a.css", "b")]);
        let e = prepare(dir.path()).unwrap_err();
        assert_eq!(e.to_string(), "File \"ui\\a.css\": two of the archive's DMM folders hold it");
    }
}
