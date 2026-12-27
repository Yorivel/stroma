//! The game's scripts that mods bring changed copies of (`Mods\<mod>\content\scripts\game\r4Player.ws`): the game takes the
//! first mod's alone. What several mods change goes into one copy ([`merge`]), in a folder of Stroma's that comes first.
//! Scripts of a mod's own, also those that add to the game's by annotations, need nothing.
//!
//! What Script Merger made (`mod0000_MergedFiles`) stays in use where a mod in the list has it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stroma_game_api::{io, Clash, ClashSide, Clashes, Content, Made, Making, ModFile, Result, Settled};

use crate::merge::{merge, text_of, Merged};
use crate::order::{self, split, Folder, MERGED};

/// Where the game has its own.
const OWN: &str = r"content\content0\scripts";

/// A mod's copy of a script.
struct Copy<'a> {
    order: usize,
    path: &'a str,
    source: PathBuf,
}

/// A script that several mods bring, the first one's winning.
struct Shared<'a> {
    /// Its path among the game's scripts, as the first mod writes it.
    name: &'a str,
    copies: Vec<Copy<'a>>,
}

/// The scripts several of `folders` have, but for those a merging program put together.
fn shared<'a>(files: &'a [ModFile<'a>], folders: &[Folder]) -> Vec<Shared<'a>> {
    const SCRIPTS: &str = r"content\scripts\";
    let mut found: BTreeMap<String, Vec<(usize, &str, Copy)>> = BTreeMap::new();
    for file in files.iter().filter(|file| file.path.to_ascii_lowercase().ends_with(".ws")) {
        let Some((folder, inside)) = split(file.path) else { continue };
        let name = inside
            .get(SCRIPTS.len()..)
            .filter(|_| inside.get(..SCRIPTS.len()).is_some_and(|start| start.eq_ignore_ascii_case(SCRIPTS)));
        let place = folders.iter().position(|one| one.name.eq_ignore_ascii_case(folder));
        let (Some(name), Some(place), Some(copy)) = (name, place, file.copies.last()) else { continue };
        let copy = Copy { order: copy.order, path: file.path, source: copy.source.clone() };
        found.entry(name.to_lowercase()).or_default().push((place, name, copy));
    }
    let each = found.into_values().filter_map(|mut copies| {
        copies.sort_by_key(|(place, ..)| *place);
        let merged = copies.iter().any(|(place, ..)| order::is_merged(&folders[*place].name));
        let name = copies[0].1;
        let copies: Vec<Copy> = copies.into_iter().map(|(.., copy)| copy).collect();
        (copies.len() > 1 && !merged).then_some(Shared { name, copies })
    });
    each.collect()
}

fn read(path: &Path) -> Result<String> {
    std::fs::read(path).map(|bytes| text_of(&bytes)).map_err(io("read", path))
}

/// `script` made into one; None: the game has no such script, so the first mod's is used.
fn merged(game: &Path, script: &Shared) -> Result<Option<Merged>> {
    let own = game.join(OWN).join(script.name);
    if !own.is_file() {
        return Ok(None);
    }
    let copies = script.copies.iter().map(|copy| read(&copy.source)).collect::<Result<Vec<_>>>()?;
    Ok(Some(merge(&read(&own)?, &copies.iter().map(String::as_str).collect::<Vec<_>>())))
}

/// Puts the merged scripts into `making`; whether there are any.
///
/// # Errors
/// A script that can't be read.
pub fn make(game: &Path, files: &[ModFile], folders: &[Folder], making: &mut Making) -> Result<bool> {
    let mut any = false;
    for script in shared(files, folders) {
        let Some(merged) = merged(game, &script)? else { continue };
        any = true;
        making.made.push(Made {
            path: format!(r"Mods\{MERGED}\content\scripts\{}", script.name),
            content: Content::Bytes(merged.text.into_bytes()),
            from: vec![format!(r"{OWN}\{}", script.name)],
        });
    }
    Ok(any)
}

/// Where the mods' scripts contradict each other.
pub fn clashes(game: &Path, files: &[ModFile]) -> Clashes {
    let mut all = Clashes::default();
    for script in shared(files, &order::folders(files)) {
        let side = |at: usize| ClashSide { order: script.copies[at].order, path: script.copies[at].path.to_owned() };
        let mut tell = |at: Option<String>, won: (usize, &str), lost: (usize, &str)| {
            let (won_by, lost_by) = (side(won.0), side(lost.0));
            if won_by.order == lost_by.order {
                return; // (one mod's own folders)
            }
            let settled = if won_by.order > lost_by.order { Settled::Later } else { Settled::First };
            all.found.push(Clash {
                file: format!(r"scripts\{}", script.name),
                at,
                gets: won.1.to_owned(),
                instead: lost.1.to_owned(),
                lost: lost_by,
                won: won_by,
                settled,
            });
        };
        match merged(game, &script) {
            Ok(Some(merged)) => {
                for clash in merged.clashes {
                    let line = clash.line;
                    let at = clash.function.map_or(format!("line {line}"), |name| format!("{name}, line {line}"));
                    let at = (line > 0).then_some(at);
                    let (first, others) = (&clash.mods[0], &clash.mods[1..]);
                    for other in others {
                        tell(at.clone(), (first.0, &first.1), (other.0, &other.1));
                    }
                }
            }
            Ok(None) => {
                let same = |at: usize| {
                    let bytes = |copy: &Copy| std::fs::read(&copy.source).ok();
                    bytes(&script.copies[0]) == bytes(&script.copies[at])
                };
                for at in (1..script.copies.len()).filter(|&at| !same(at)) {
                    tell(None, (0, ""), (at, ""));
                }
            }
            Err(e) => all.unread.push(e.to_string()),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pair of the mods in the folder `STROMA_W3_MODS` (each mod a folder) against the game in `STROMA_W3_GAME`.
    #[test]
    #[ignore = "needs the game and a folder of mods"]
    fn real_mods() {
        let folder = |name: &str| PathBuf::from(std::env::var_os(name).unwrap());
        let (game, mods) = (folder("STROMA_W3_GAME").join(OWN), folder("STROMA_W3_MODS"));
        let mut found: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        let mut folders = vec![mods.clone()];
        while let Some(dir) = folders.pop() {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let (path, lower) = (entry.path(), entry.path().to_string_lossy().to_lowercase());
                if path.is_dir() {
                    folders.push(path);
                } else if let Some((_, name)) = lower.split_once(r"\content\scripts\") {
                    if game.join(name).is_file() && !lower.contains("mergedfiles") {
                        let of = path.strip_prefix(&mods).unwrap().to_string_lossy().into_owned();
                        found.entry(name.to_owned()).or_default().push((of, read(&path).unwrap()));
                    }
                }
            }
        }
        let (mut pairs, mut clean) = (0, 0);
        for (name, copies) in &found {
            let own = read(&game.join(name)).unwrap();
            for (at, (one, first)) in copies.iter().enumerate() {
                for (other, second) in &copies[at + 1..] {
                    for (a, b) in [(first, second), (second, first)] {
                        let made = merge(&own, &[a, b]);
                        let even = [a, b].iter().all(|text| crate::merge::depth(text) == 0);
                        assert!(!even || crate::merge::depth(&made.text) == 0, "{name}: {one} and {other}");
                        (pairs, clean) = (pairs + 1, clean + usize::from(made.clashes.is_empty()));
                        let shown = made.clashes.iter().map(|c| (c.line, c.function.as_deref()));
                        if !made.clashes.is_empty() {
                            println!("{name}: {one} / {other}: {:?}", shown.collect::<Vec<_>>());
                        }
                    }
                }
            }
        }
        println!("{pairs} merges of {} scripts, {clean} without a contradiction", found.len());
    }
}
