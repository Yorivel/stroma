//! The order in which the game takes its mods: `mods.settings`, a table for each folder in `Mods` with its priority, 0 the
//! first. The first one wins, in packed files as in scripts. Without the file the folders' names say it.
//!
//! In Stroma the mod list does: the one further down wins, so its folders come first, unless a rule of the user's lets
//! another mod win. Two kinds of folder have their place whatever the list says: merged scripts come first, and the
//! libraries other mods' scripts build on (`modzzz...`) last, as the game has to know them before the mods that use them.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use stroma_game_api::order::arrange;
use stroma_game_api::ModFile;

/// The game's list on this PC.
pub const LIST: &str = r"%DOCUMENTS%\The Witcher 3\mods.settings";
/// Where Stroma puts the scripts it merges.
pub const MERGED: &str = "mod0000_StromaMerged";

/// A folder in the game's `Mods`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    /// Its name.
    pub name: String,
    /// The mod it is of ([`stroma_game_api::ModCopy::order`]): the last that has a file in it.
    pub order: usize,
    /// The mods whose files it wins over by the user's rules.
    over: Vec<usize>,
}

/// The folder in `Mods` that the file at `path` is in, and its path there.
pub fn split(path: &str) -> Option<(&str, &str)> {
    let (top, rest) = path.split_once('\\')?;
    rest.split_once('\\').filter(|_| top.eq_ignore_ascii_case("Mods"))
}

/// Whether the folder holds the scripts a merging program made (Script Merger's, or Stroma's).
pub fn is_merged(folder: &str) -> bool {
    folder.to_ascii_lowercase().starts_with("mod0000_mergedfiles") || folder.eq_ignore_ascii_case(MERGED)
}

/// The folders the mods have in `Mods`, the one that wins first.
pub fn folders(files: &[ModFile]) -> Vec<Folder> {
    let mut found: BTreeMap<String, Folder> = BTreeMap::new();
    for file in files {
        let (Some((name, _)), Some(copy)) = (split(file.path), file.copies.last()) else { continue };
        let folder = found.entry(name.to_lowercase()).or_insert_with(|| Folder {
            name: name.to_owned(),
            order: copy.order,
            over: copy.over.to_vec(),
        });
        if copy.order > folder.order {
            (folder.order, folder.over) = (copy.order, copy.over.to_vec());
        }
    }
    let rank = |folder: &Folder| {
        let library = folder.name.to_ascii_lowercase().starts_with("modzzz");
        if is_merged(&folder.name) {
            0
        } else {
            1 + u8::from(library)
        }
    };
    // (the last to win first, as rules are kept; one mod's folders by their names, as the game takes them)
    let mut all: Vec<Folder> = found.into_values().rev().collect();
    all.sort_by_key(|folder| (std::cmp::Reverse(rank(folder)), folder.order));
    let over = |a: usize, b: usize| rank(&all[a]) == rank(&all[b]) && all[a].over.contains(&all[b].order);
    arrange(all.len(), over).into_iter().rev().map(|at| all[at].clone()).collect()
}

/// The place `list` gives the folder that the file at `path` is in. (By the priorities: the game writes the list in any order.)
pub fn place(list: &[u8], path: &str) -> Option<usize> {
    let (folder, _) = split(path)?;
    let text = String::from_utf8_lossy(list);
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| {
        line.strip_prefix('[')
            .and_then(|name| name.strip_suffix(']'))
            .is_some_and(|name| name.eq_ignore_ascii_case(folder))
    })?;
    let priority = lines.take_while(|line| !line.starts_with('[')).filter_map(|line| line.split_once('='));
    priority
        .filter(|(key, _)| key.trim().eq_ignore_ascii_case("Priority"))
        .find_map(|(_, value)| value.trim().parse().ok())
}

/// The folders the game switched off in `list`: it does so with mods whose scripts it can't use, one after another until the
/// rest works. (It then says `Enabled=false` under the folder's name in lower case, beside what the list had.)
pub fn off(list: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(list);
    let (mut folder, mut all) = ("", Vec::new());
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|name| name.strip_suffix(']')) {
            folder = name;
        } else if let Some((key, value)) = line.split_once('=') {
            let is_off = key.trim().eq_ignore_ascii_case("Enabled")
                && ["false", "0"].iter().any(|off| value.trim().eq_ignore_ascii_case(off));
            let path = format!(r"Mods\{folder}");
            if is_off && !folder.is_empty() && !all.contains(&path) {
                all.push(path);
            }
        }
    }
    all
}

/// `made`, Stroma's list, with what the user's own (`users`) says of the folders in the game's folder itself: installed by hand,
/// they come after the mods in the order they had, and what was off stays off.
pub fn with(made: &[u8], users: &[u8], game: &Path) -> Vec<u8> {
    let of = |list: &[u8], name: &str| place(list, &format!(r"Mods\{name}\"));
    let there = std::fs::read_dir(game.join("Mods")).into_iter().flatten().flatten();
    let mut own: Vec<(usize, String)> = there
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| of(made, name).is_none())
        .filter_map(|name| Some((of(users, &name)?, name)))
        .collect();
    own.sort();
    let off = off(users);
    let first = String::from_utf8_lossy(made).matches("Priority=").count();
    let mut text = String::new();
    for (at, (_, name)) in own.iter().enumerate() {
        let is_off = off.iter().any(|path| path.eq_ignore_ascii_case(&format!(r"Mods\{name}")));
        let _ = write!(text, "[{name}]\r\nEnabled={}\r\nPriority={}\r\n\r\n", u8::from(!is_off), first + at);
    }
    [made, text.as_bytes()].concat()
}

/// The game's list for `folders`; with `merged`, Stroma's own folder before them.
pub fn list(folders: &[Folder], merged: bool) -> Vec<u8> {
    let own = merged.then_some(MERGED);
    let names = own.into_iter().chain(folders.iter().map(|folder| folder.name.as_str()));
    let mut text = String::new();
    for (at, name) in names.enumerate() {
        let _ = write!(text, "[{name}]\r\nEnabled=1\r\nPriority={at}\r\n\r\n");
    }
    text.into_bytes()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn what_the_user_installed_by_hand_comes_after_the_mods_as_it_was() {
        let game = tempfile::tempdir().unwrap();
        for name in ["modHand", "modOff", "modA", "modNew"] {
            std::fs::create_dir_all(game.path().join("Mods").join(name)).unwrap();
        }
        let made = b"[modA]\r\nEnabled=1\r\nPriority=0\r\n\r\n";
        let users = b"[modHand]\nEnabled=1\nPriority=7\n[modOff]\nEnabled=0\nPriority=3\n[modA]\nPriority=9\n[modGone]\nPriority=1\n";
        let all = String::from_utf8(with(made, users, game.path())).unwrap();
        let own = "[modOff]\r\nEnabled=0\r\nPriority=1\r\n\r\n[modHand]\r\nEnabled=1\r\nPriority=2\r\n\r\n";
        assert_eq!(all, format!("{}{own}", String::from_utf8_lossy(made)));
    }
    use stroma_game_api::ModCopy;

    /// Files of mods: path, the mod's place, and those it wins over.
    pub(crate) fn files<'a>(all: &[(&'a str, usize, &'a [usize])]) -> Vec<ModFile<'a>> {
        let copy = |order, over| ModCopy { order, from: "Mod", source: PathBuf::new(), over };
        all.iter().map(|&(path, order, over)| ModFile { path, copies: vec![copy(order, over)] }).collect()
    }

    fn names(all: &[(&str, usize, &[usize])]) -> Vec<String> {
        folders(&files(all)).into_iter().map(|folder| folder.name).collect()
    }

    #[test]
    fn the_lower_in_the_list_the_earlier() {
        let mods: &[(&str, usize, &[usize])] = &[
            (r"Mods\modA\content\a.bundle", 0, &[]),
            (r"mods\modB\content\a.bundle", 1, &[]),
            (r"Mods\modB2\content\a.bundle", 1, &[]),
            (r"mods\modzzz_library\content\a.ws", 3, &[]),
            (r"Mods\mod0000_MergedFiles\content\a.ws", 0, &[]),
            (r"bin\config\a.xml", 2, &[]),
            (r"Mods\readme.txt", 2, &[]),
        ];
        assert_eq!(names(mods), ["mod0000_MergedFiles", "modB", "modB2", "modA", "modzzz_library"]);
        let text = String::from_utf8(list(&folders(&files(&mods[..2])), true)).unwrap();
        assert!(text.starts_with("[mod0000_StromaMerged]\r\nEnabled=1\r\nPriority=0\r\n\r\n[modB]\r\n"), "{text}");
        assert!(text.ends_with("[modA]\r\nEnabled=1\r\nPriority=2\r\n\r\n"), "{text}");
    }

    #[test]
    fn a_rule_puts_one_mod_before_another() {
        let mods: &[(&str, usize, &[usize])] =
            &[(r"Mods\modA\content\a", 0, &[2]), (r"Mods\modB\content\a", 1, &[]), (r"Mods\modC\content\a", 2, &[])];
        assert_eq!(names(mods), ["modA", "modC", "modB"], "right before the one it wins over");
        let first: &[(&str, usize, &[usize])] = &[(r"Mods\modA\content\a", 0, &[1]), (r"Mods\modB\content\a", 1, &[])];
        assert_eq!(names(first), ["modA", "modB"]);
        let circle: &[(&str, usize, &[usize])] =
            &[(r"Mods\modA\content\a", 0, &[1]), (r"Mods\modB\content\a", 1, &[0])];
        assert_eq!(names(circle), ["modB", "modA"]);
    }

    #[test]
    fn the_games_list_says_a_folders_place() {
        let list = b"[modB]\r\nEnabled=1\r\nPriority=7\r\n\r\n[modA]\r\nEnabled=1\r\n[modC]\nPriority = 2\nVK=1";
        let at = |folder: &str| place(list, &format!(r"mods\{folder}\content\a.bundle"));
        assert_eq!((at("MODB"), at("modA"), at("modC"), at("modD")), (Some(7), None, Some(2), None));
        assert_eq!(off(list), Vec::<String>::new());
        let after = b"[modB]\r\nPriority=7\r\nEnabled=1\r\n\r\n[modb]\r\nEnabled=false\r\n[modC]\r\nEnabled = 0\r\n";
        assert_eq!(off(after), [r"Mods\modb", r"Mods\modC"]);
    }
}
