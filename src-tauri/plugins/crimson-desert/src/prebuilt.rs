//! Prebuilt packs: a mod that comes as a pack group of its own (`0036\0.pamt` and `0.paz`), often with the game's list
//! of packs beside it (`meta\0.papgt`), as if the game were to load it itself.
//!
//! Neither fits another version of the game, and two mods with a `0036` couldn't be used together. So at the install the
//! files in the pack are taken out of it, to their game paths: from then on they are files like any other mod's, which
//! merge, show in Conflicts and are checked against the game. A changed copy of one of the game's groups (`0012\0.pamt`
//! with a `7.paz` of the mod's) gives only what is in the `.paz` files it brings.

use std::path::{Path, PathBuf};

use stroma_game_api::{io, Error, Result};

use crate::packs::{self, Packed};
use crate::place::PACK_LIST;

/// Where a pack's files are put until all of them are there.
const ASIDE: &str = "Stroma unpacks";

/// Unpacks every pack under `root`. `homes` gives where the files of a pack in the folder it is told go to, and the game
/// paths (lower case, `/` between parts) the mod has there without the pack: those stay.
///
/// A pack that can't be read, being damaged or laid out in a way this version doesn't know, stays as it is.
///
/// # Errors
/// A file or folder that can't be read, written or removed.
pub fn unpack(
    root: &Path,
    home: impl Fn(&Path) -> PathBuf,
    paths: impl Fn(&Path) -> Result<Vec<String>>,
) -> Result<()> {
    let mut groups = groups(root)?;
    // (as the game looks for a file: in the newest group first)
    groups.sort();
    for group in groups.iter().rev() {
        let home = home(group);
        let index = group.join("0.pamt");
        let bytes = std::fs::read(&index).map_err(io("read", &index))?;
        let Some(files) = packs::list(&bytes, group).filter(|files| files.iter().all(is_sound)) else { continue };
        let there = paths(&home)?;
        let aside = home.join(ASIDE);
        let written = files
            .iter()
            .filter(|file| !there.contains(&file.path.replace('\\', "/")))
            .try_for_each(|file| write(&aside.join(&file.path), &file.read()?));
        match written {
            // (what couldn't be read, not what couldn't be written)
            Err(Error::Refused { .. }) => {
                std::fs::remove_dir_all(&aside).or_else(gone).map_err(io("remove", &aside))?;
                continue;
            }
            written => written?,
        }
        for entry in std::fs::read_dir(group).map_err(io("read", group))?.flatten().map(|e| e.path()) {
            if entry.extension().is_some_and(|x| x.eq_ignore_ascii_case("paz") || x.eq_ignore_ascii_case("pamt")) {
                std::fs::remove_file(&entry).map_err(io("remove", &entry))?;
            }
        }
        let list = home.join(PACK_LIST);
        std::fs::remove_file(&list).or_else(gone).map_err(io("remove", &list))?;
        // (the folders left empty, as far as they are)
        for folder in [group.as_path(), &home.join("meta")] {
            for folder in folder.ancestors().take_while(|f| *f != home && f.starts_with(&home)) {
                if std::fs::remove_dir(folder).is_err() {
                    break;
                }
            }
        }
        if aside.is_dir() {
            join(&aside, &home)?;
        }
    }
    Ok(())
}

/// The folders under `root` with a pack's index and at least one `.paz`.
fn groups(root: &Path) -> Result<Vec<PathBuf>> {
    let (mut groups, mut pending) = (Vec::new(), vec![root.to_owned()]);
    while let Some(dir) = pending.pop() {
        let (mut index, mut paz) = (false, false);
        for entry in std::fs::read_dir(&dir).map_err(io("read", &dir))? {
            let entry = entry.map_err(io("read", &dir))?;
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if entry.file_type().map_err(io("read", &dir))?.is_dir() {
                pending.push(entry.path());
            } else {
                index |= name == "0.pamt";
                paz |= name.rsplit_once('.').is_some_and(|(_, end)| end == "paz");
            }
        }
        if index && paz && dir != root {
            groups.push(dir);
        }
    }
    Ok(groups)
}

/// Whether a file can be taken out: its content is known, and its path stays inside the mod.
fn is_sound(file: &Packed) -> bool {
    let is_name = |name: &str| {
        !name.trim_end_matches(['.', ' ']).is_empty()
            && !name.ends_with(['.', ' '])
            && !name.contains(|c: char| c.is_control() || r#"/:*?"<>|"#.contains(c))
    };
    file.is_whole() && file.path.split('\\').all(is_name)
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let folder = path.parent().unwrap_or(path);
    std::fs::create_dir_all(folder).map_err(io("create", folder))?;
    std::fs::write(path, bytes).map_err(io("write", path))
}

/// Moves what is in `from` into `into`, and removes `from`; no file is in both.
fn join(from: &Path, into: &Path) -> Result<()> {
    for entry in std::fs::read_dir(from).map_err(io("read", from))?.flatten() {
        let (source, target) = (entry.path(), into.join(entry.file_name()));
        if target.is_dir() && source.is_dir() {
            join(&source, &target)?;
        } else {
            std::fs::rename(&source, &target).map_err(io("move", &source))?;
        }
    }
    std::fs::remove_dir(from).map_err(io("remove", from))
}

fn gone(e: std::io::Error) -> std::io::Result<()> {
    if e.kind() == std::io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(e)
    }
}
