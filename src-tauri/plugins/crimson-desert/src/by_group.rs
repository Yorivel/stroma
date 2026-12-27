//! Script mods that look for their own folder through DMM's list ([`crate::make`]): they find a file of theirs in it by a
//! path with the number of its pack group (`\0014\sequencer\...`), take what is before that for their folder, and read and
//! write there while the game runs. Stroma keeps a mod's files without that number, so such a mod gets a folder as DMM has
//! it among the made files ([`FOLDERS`]):
//!
//! - its packed files under the group's number, as copies (or as Stroma made them for the game). The game is given these
//!   very files, so what the script writes into one is what the game reads next;
//! - the folders it brings beside its plugin (`bin64\LR_pool`), at the folder's top as in its archive, as copies too: what a
//!   script writes never reaches the mod's own files.
//!
//! Loading Screen Character Idle (Nexus 4819) is one: it puts another scene into its loading scene every few seconds.

use std::collections::{BTreeMap, BTreeSet};

use stroma_game_api::{is_under, Content, Made, ModCopy, ModFile, Result};

use crate::make::{read, Does, Target};
use crate::place::MOD_FOLDERS as FOLDERS;

/// Where a mod's plugins are.
const PLUGINS: &str = "bin64";

/// Gives each such mod its folder (into `made`, written in this order). The packed files that are in one: their paths in
/// the packs, lower case, and in the folder.
///
/// # Errors
/// A mod's plugin can't be read.
pub(crate) fn folders(
    files: &[ModFile],
    targets: &BTreeMap<String, Target>,
    made: &mut Vec<Made>,
) -> Result<BTreeMap<String, String>> {
    let mut listed = BTreeMap::new();
    let mut packed: BTreeMap<&str, Vec<(&String, &Target, &ModCopy)>> = BTreeMap::new();
    for (key, target) in targets {
        if let Some((copy, ..)) = target.files.iter().rev().find(|f| matches!(f.2, Does::Replace)) {
            packed.entry(mod_of(copy.from)).or_default().push((key, target, copy));
        }
    }
    for (name, own) in packed {
        let its =
            || files.iter().filter_map(|f| Some((f.path, f.copies.iter().rev().find(|c| mod_of(c.from) == name)?)));
        let mut looked_for = BTreeSet::new();
        for (_, copy) in its().filter(|(path, _)| path.to_ascii_lowercase().ends_with(".asi")) {
            looked_for.extend(groups_in(&read(&copy.source)?));
        }
        // (the closest of the folders it names)
        let group_of = |key: &str| {
            let around = looked_for.iter().filter(|(_, folder)| key.starts_with(folder));
            around.max_by_key(|(_, folder)| folder.len()).map(|(group, _)| group)
        };
        let folder = format!(r"{FOLDERS}\{name}");
        let before = listed.len();
        for (key, target, copy) in own {
            let Some(group) = group_of(key) else { continue };
            let path = format!(r"{folder}\{group}\{}", target.path);
            // (as it was made for the game, where it was)
            let was = made.iter().position(|m| m.path.eq_ignore_ascii_case(key)).map(|at| made.remove(at));
            let (content, from) = match was.map(|m| (m.content, m.from)) {
                Some((Content::Same(source), from)) => (Content::Copy(source), from),
                Some(as_made) => as_made,
                None => (Content::Copy(copy.source.clone()), Vec::new()),
            };
            made.push(Made { path: path.clone(), content, from });
            made.push(Made { path: target.path.clone(), content: Content::Made(path.clone()), from: Vec::new() });
            listed.insert(key.clone(), path);
        }
        if listed.len() == before {
            continue;
        }
        for (path, copy) in its().filter(|(path, _)| is_under(path, PLUGINS)) {
            let inner = &path[PLUGINS.len() + 1..];
            if inner.contains('\\') {
                let content = Content::Copy(copy.source.clone());
                made.push(Made { path: format!(r"{folder}\{inner}"), content, from: Vec::new() });
            }
        }
    }
    Ok(listed)
}

/// The mod a file is from: without its part (`Mod > Part`).
fn mod_of(from: &str) -> &str {
    from.split_once(" > ").map_or(from, |(name, _)| name)
}

/// The folders in the packs that a plugin's code (`bytes`) names with their group's number before them
/// (`\0014\sequencer\binary__\`): the number, and the folder with its last `\`, lower case.
fn groups_in(bytes: &[u8]) -> BTreeSet<(String, String)> {
    let mut found = BTreeSet::new();
    // (a text of the code's has one or two bytes a character)
    for wide in [1, 2] {
        let character = |at: usize| {
            let of = bytes.get(at..at + wide)?;
            let printable = (0x20..0x7F).contains(&of[0]) && of[1..].iter().all(|&b| b == 0);
            printable.then(|| if of[0] == b'/' { '\\' } else { char::from(of[0].to_ascii_lowercase()) })
        };
        for start in memchr::memchr2_iter(b'\\', b'/', bytes) {
            // (`\0014\`, before the rest is read)
            let digits = (1..5).all(|i| character(start + i * wide).is_some_and(|c| c.is_ascii_digit()));
            if !digits || character(start) != Some('\\') || character(start + 5 * wide) != Some('\\') {
                continue;
            }
            let text: String = (1..260).map_while(|i| character(start + i * wide)).collect();
            if let Some((folder, _)) = text[5..].rsplit_once('\\') {
                found.insert((text[..4].to_owned(), format!("{folder}\\")));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugins_code_names_the_folders_it_looks_for() {
        let wide = |text: &str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        let of = |bytes: &[u8]| groups_in(bytes).into_iter().collect::<Vec<_>>();
        let scenes = ("0014".to_owned(), r"sequencer\fx\".to_owned());
        assert_eq!(
            of(&[b"\x01".as_slice(), &wide(r"\0014\Sequencer\fx\"), b"\0\0"].concat()),
            std::slice::from_ref(&scenes)
        );
        assert_eq!(of(b"x/0014/sequencer/fx/one.paseq\0"), [scenes]);
        // (the game's own pack, a number alone, another text)
        for other in [r"\0012\0.pamt", r"\0012\", r"0014\sequencer\fx\", r"\001\a\b", r"\00144\a\b"] {
            assert!(of(other.as_bytes()).is_empty() && of(&wide(other)).is_empty(), "{other}");
        }
    }
}
