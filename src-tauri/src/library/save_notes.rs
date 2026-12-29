//! Which mods each save was made with (#128): the mods that were on when the game started, in their order and with their
//! versions, noted for every save that the run wrote. So the Saves view can say what is different now for every game, also
//! where nobody knows the saves' format. A save that no run Stroma saw has written has no note.
//!
//! One file for a game and not one for a profile: profiles share saves, and a save copied to another one keeps its note.
//! A save is known by its name and when it was written, which a copy keeps and playing on in it changes.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use stroma_game_api::GamePlugin;

use super::load_order::{Entry, LoadOrder};
use super::GameSetup;
use crate::error::Result;
use crate::files::{same_name, Document, FolderName};
use crate::profile_folders::{every_save, Item};

/// The file, in the game's library folder.
const FILE: &str = "Save Notes.toml";
/// Between a name and what belongs to it: no name of a file has it.
const BETWEEN: &str = " | ";

/// Held while the file is changed: a run may end while a mod is being renamed.
static CHANGING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct SaveNotes {
    /// Each list of mods that a save is there from, and the one that is being played.
    played: Vec<Played>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Played {
    #[serde(skip_serializing_if = "Option::is_none")]
    running_since: Option<u64>,
    /// Name and version, in their order.
    mods: Vec<String>,
    /// Name and when it was written.
    saves: Vec<String>,
}

impl Document for SaveNotes {
    const HEADER: &'static str =
        "Which mods each save was made with, for the Saves & Settings view. Stroma writes this \
                                  file each time the game ends;\nwithout it, it only no longer knows that.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("played", "One list of mods the game was played with."),
        ("running-since", "The game runs with these mods, since then (in seconds since 1970)."),
        ("mods", "The mods that were on, the first loaded first, each with its version."),
        ("saves", "The saves made with them, each with when it was written (in seconds since 1970)."),
    ];
}

/// What is different now from when a save was made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MadeThen {
    /// How many mods were on.
    pub mods: usize,
    /// Those that are off now.
    pub off: Vec<String>,
    /// Those that are no longer there.
    pub gone: Vec<String>,
    /// Those that have another version now.
    pub changed: Vec<Changed>,
    /// Those that are on now and weren't.
    pub added: Vec<String>,
    /// The ones on both then and now load in another order.
    pub reordered: bool,
}

/// A mod with another version than then; none: it says none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    pub name: String,
    pub then: Option<String>,
    pub now: Option<String>,
}

/// A name with what belongs to it, as the file has it.
fn joined(name: &str, with: &str) -> String {
    if with.is_empty() {
        name.to_owned()
    } else {
        format!("{name}{BETWEEN}{with}")
    }
}

fn parted(line: &str) -> (&str, &str) {
    line.split_once(BETWEEN).unwrap_or((line, ""))
}

fn save_line(save: &Item) -> String {
    joined(&save.name, &save.modified.unwrap_or_default().to_string())
}

/// The mods that are on in `order` (none: played without mods), as the file has them.
fn mods_on(setup: &GameSetup, order: Option<&LoadOrder>) -> Vec<String> {
    let entries = order.map_or(&[][..], |order| &order.entries);
    let on = entries.iter().filter_map(|entry| match entry {
        Entry::Mod { name, enabled: true, .. } => Some(name),
        _ => None,
    });
    on.map(|name| joined(name, setup.mod_info(name).version.as_deref().unwrap_or_default().trim())).collect()
}

impl SaveNotes {
    /// The game starts with `mods`. A run whose end nobody saw is forgotten: whose saves came after it isn't known.
    fn begin(&mut self, mods: Vec<String>, since: u64) {
        self.stop();
        match self.played.iter_mut().find(|played| played.mods == mods) {
            Some(played) => played.running_since = Some(since),
            None => self.played.push(Played { running_since: Some(since), mods, saves: Vec::new() }),
        }
    }

    fn stop(&mut self) {
        self.played.iter_mut().for_each(|played| played.running_since = None);
        self.played.retain(|played| !played.saves.is_empty());
    }

    /// The game has ended: the saves `there` that were written since its start are this run's, and those that are gone
    /// lose their notes.
    fn end(&mut self, there: &[Item]) {
        let Some(at) = self.played.iter().position(|played| played.running_since.is_some()) else { return };
        let since = self.played[at].running_since.unwrap_or_default();
        let lines: HashSet<String> = there.iter().map(save_line).collect();
        let written = there.iter().filter(|save| save.modified.is_some_and(|written| written >= since));
        let mut new: Vec<String> = written.map(save_line).collect();
        new.sort_unstable();
        new.dedup();
        for played in &mut self.played {
            played.saves.retain(|save| lines.contains(save) && new.binary_search(save).is_err());
        }
        self.played[at].saves.extend(new);
        self.stop();
    }

    fn rename_mod(&mut self, old: &str, new: &str) -> bool {
        let mut any = false;
        for line in self.played.iter_mut().flat_map(|played| &mut played.mods) {
            let (name, version) = parted(line);
            if same_name(name, old) {
                *line = joined(new, version);
                any = true;
            }
        }
        any
    }
}

impl Played {
    /// What is different in `now`, the profile's mods with whether they are on.
    fn against(&self, now: &[(String, bool)]) -> MadeThen {
        let mut then = MadeThen { mods: self.mods.len(), ..MadeThen::default() };
        let place: HashMap<String, usize> =
            now.iter().enumerate().map(|(at, (line, _))| (parted(line).0.to_lowercase(), at)).collect();
        let mut last = None;
        let mut were_on = HashSet::new();
        for (name, version) in self.mods.iter().map(|line| parted(line)) {
            let Some(&at) = place.get(&name.to_lowercase()) else {
                then.gone.push(name.to_owned());
                continue;
            };
            were_on.insert(at);
            let (line, on) = &now[at];
            if !on {
                then.off.push(name.to_owned());
                continue;
            }
            let version_now = parted(line).1;
            if version_now != version {
                let said = |version: &str| (!version.is_empty()).then(|| version.to_owned());
                then.changed.push(Changed { name: name.to_owned(), then: said(version), now: said(version_now) });
            }
            then.reordered |= last.is_some_and(|last| last > at);
            last = Some(at);
        }
        let added = now.iter().enumerate().filter(|(at, (_, on))| *on && !were_on.contains(at));
        then.added = added.map(|(_, (line, _))| parted(line).0.to_owned()).collect();
        then
    }
}

/// Changes the file. What goes wrong is only logged: no launch and no renaming fails for a note.
fn change(setup: &GameSetup, change: impl FnOnce(&mut SaveNotes) -> Result<()>) {
    let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let path = setup.dir.join(FILE);
    let changed = SaveNotes::read_to_change(&path).and_then(|before| {
        let mut notes = before.clone();
        change(&mut notes)?;
        if notes == before {
            return Ok(());
        }
        notes.write(&path)
    });
    if let Err(e) = changed {
        log::warn!("which mods the saves are made with isn't noted: {e}");
    }
}

/// The game starts at `since` (seconds since 1970) with the mods that are on in `order`; none: without mods.
pub fn begin(setup: &GameSetup, order: Option<&LoadOrder>, since: u64) {
    let mods = mods_on(setup, order);
    change(setup, |notes| {
        notes.begin(mods, since);
        Ok(())
    });
}

/// Nothing is known of the run that begins now, or it didn't begin after all.
pub fn forget_run(setup: &GameSetup) {
    change(setup, |notes| {
        notes.stop();
        Ok(())
    });
}

/// The game has ended: notes the saves written since [`begin`].
pub fn end(setup: &GameSetup, plugin: &dyn GamePlugin) {
    change(setup, |notes| {
        if notes.played.iter().all(|played| played.running_since.is_none()) {
            return Ok(());
        }
        let mut profiles: Vec<_> = setup.profile_names()?.iter().map(|name| setup.profile_dir(name)).collect();
        // (laid out as a profile's own: the copies keep their notes)
        profiles.extend(super::save_copies::sets(setup)?);
        // (one place that can't be read: nothing is noted, or its saves would lose their notes. The run stays open)
        notes.end(&every_save(plugin, &profiles)?);
        Ok(())
    });
}

/// The notes follow a renamed mod.
pub fn rename_mod(setup: &GameSetup, old: &str, new: &FolderName) {
    change(setup, |notes| {
        notes.rename_mod(old, new);
        Ok(())
    });
}

/// What is different now for a save that the game itself names the mods of, `named` by a folder of theirs (`Mods\modA`): it
/// says neither their versions nor their order, and it may leave some out.
fn against_named(setup: &GameSetup, order: &LoadOrder, named: &[String]) -> MadeThen {
    let mut then = MadeThen { mods: named.len(), ..MadeThen::default() };
    let there = |folder: &str| {
        let with = order.entries.iter().filter_map(|entry| match entry {
            Entry::Mod { name, enabled, .. } if setup.mods_dir().join(name).join(folder).is_dir() => {
                Some((name.to_string(), *enabled))
            }
            _ => None,
        });
        with.max_by_key(|(_, enabled)| *enabled)
    };
    for folder in named {
        match there(folder) {
            Some((_, true)) => {}
            Some((name, false)) if then.off.contains(&name) => {} // (a mod of several folders)
            Some((name, false)) => then.off.push(name),
            None => then.gone.push(folder.rsplit('\\').next().unwrap_or(folder).to_owned()),
        }
    }
    then
}

/// For each of `saves` that has a note, by its path: what is different in `order` from when it was made.
pub fn noted(setup: &GameSetup, order: &LoadOrder, saves: &[Item]) -> Result<HashMap<PathBuf, MadeThen>> {
    let notes = SaveNotes::read(&setup.dir.join(FILE))?.unwrap_or_default();
    let now: Vec<(String, bool)> = order
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Mod { name, enabled, .. } => {
                let version = setup.mod_info(name).version.unwrap_or_default();
                Some((joined(name, version.trim()), *enabled))
            }
            Entry::Separator { .. } => None,
        })
        .collect();
    let mut found = HashMap::new();
    for played in &notes.played {
        let lines: HashSet<&String> = played.saves.iter().collect();
        let mut of_run = saves.iter().filter(|save| lines.contains(&save_line(save))).peekable();
        if of_run.peek().is_some() {
            let then = played.against(&now);
            found.extend(of_run.map(|save| (save.path.clone(), then.clone())));
        }
    }
    Ok(found)
}

/// As [`noted`]; for a save without a note, what the game itself says of it.
pub fn made_then(
    setup: &GameSetup,
    plugin: &dyn GamePlugin,
    order: &LoadOrder,
    saves: &[Item],
) -> Result<HashMap<PathBuf, MadeThen>> {
    let mut found = noted(setup, order, saves)?;
    // (many saves have the same list)
    let mut lists: HashMap<Vec<String>, MadeThen> = HashMap::new();
    for save in saves {
        if found.contains_key(&save.path) {
            continue;
        }
        if let Some(named) = plugin.mods_in_save(&save.path) {
            let then = lists.entry(named).or_insert_with_key(|named| against_named(setup, order, named));
            found.insert(save.path.clone(), then.clone());
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(name: &str, written: u64) -> Item {
        Item {
            name: name.into(),
            path: name.into(),
            folder: false,
            modified: Some(written),
            size: 1,
            parts: Vec::new(),
        }
    }

    fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn a_run_notes_the_saves_it_wrote() {
        let mut notes = SaveNotes::default();
        notes.begin(lines(&["A | 1.0", "B"]), 100);
        notes.end(&[save("old", 50), save("one", 100), save("auto", 120)]);
        assert_eq!(
            notes.played,
            [Played {
                running_since: None,
                mods: lines(&["A | 1.0", "B"]),
                saves: lines(&["auto | 120", "one | 100"])
            }]
        );

        // (another list: the save written over is its own now, the one that is gone has no note any more)
        notes.begin(lines(&["A | 1.1"]), 200);
        notes.end(&[save("old", 50), save("one", 100), save("auto", 220)]);
        assert_eq!(notes.played[0].saves, ["one | 100"]);
        assert_eq!((&notes.played[1].mods, &notes.played[1].saves), (&lines(&["A | 1.1"]), &lines(&["auto | 220"])));

        // (the first list again: no second copy of it)
        notes.begin(lines(&["A | 1.0", "B"]), 300);
        notes.end(&[save("one", 100), save("auto", 320)]);
        assert_eq!(notes.played.len(), 1);
        assert_eq!(notes.played[0].saves, ["one | 100", "auto | 320"]);
    }

    #[test]
    fn a_run_whose_end_nobody_saw_claims_nothing() {
        let mut notes = SaveNotes::default();
        notes.begin(lines(&["A"]), 100);
        notes.begin(lines(&["B"]), 200);
        notes.end(&[save("first", 150), save("second", 250)]);
        assert_eq!(
            notes.played,
            [Played { mods: lines(&["B"]), saves: lines(&["second | 250"]), ..Played::default() }]
        );
        notes.end(&[]);
        assert_eq!(notes.played.len(), 1, "(an end without a start changes nothing)");
        notes.begin(lines(&["C"]), 300);
        notes.stop();
        assert_eq!(notes.played.len(), 1, "(one that didn't begin after all)");
    }

    #[test]
    fn says_what_is_different_now() {
        let played = Played { mods: lines(&["A | 1.0", "B | 2", "C", "D", "E"]), ..Played::default() };
        let now = [("d", true), ("New", true), ("a | 1.1", true), ("B | 3", false), ("C", true), ("Off", false)];
        let now = now.map(|(line, on)| (line.to_owned(), on));
        assert_eq!(
            played.against(&now),
            MadeThen {
                mods: 5,
                off: lines(&["B"]),
                gone: lines(&["E"]),
                changed: vec![Changed { name: "A".into(), then: Some("1.0".into()), now: Some("1.1".into()) }],
                added: lines(&["New"]),
                reordered: true,
            }
        );
        let same = Played { mods: lines(&["A | 1.0"]), ..Played::default() };
        assert_eq!(same.against(&[("A | 1.0".into(), true)]), MadeThen { mods: 1, ..MadeThen::default() });
    }

    /// A game that says which mods the save `named` was made with.
    struct Says;
    impl GamePlugin for Says {
        fn game(&self) -> &stroma_game_api::Game {
            &stroma_crimson_desert::GAME
        }
        fn mods_in_save(&self, save: &std::path::Path) -> Option<Vec<String>> {
            let named = [r"Mods\moda", r"Mods\modb", r"Mods\modc", r"Mods\modd"];
            (save.as_os_str() == "named").then(|| named.map(str::to_owned).to_vec())
        }
    }

    #[test]
    fn a_save_without_a_note_has_what_the_game_says() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path());
        for folder in [r"On\Mods\modA", r"Off\Mods\modB", r"Off\Mods\modC", r"Other\Mods\modE"] {
            std::fs::create_dir_all(setup.mods_dir().join(folder)).unwrap();
        }
        let mut order = LoadOrder::default();
        order.sync(&setup.mod_names().unwrap());
        order.set_enabled("On", true).unwrap();
        let then = made_then(&setup, &Says, &order, &[save("named", 1), save("unnamed", 1)]).unwrap();
        let wanted = MadeThen { mods: 4, off: lines(&["Off"]), gone: lines(&["modd"]), ..MadeThen::default() };
        assert_eq!(then, [("named".into(), wanted)].into());
    }

    #[test]
    fn the_notes_are_kept_in_a_file_and_follow_a_renamed_mod() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path());
        setup.create_folders().unwrap();
        std::fs::create_dir(setup.mods_dir().join("Swords")).unwrap();
        setup.edit_mod_info("Swords", |info| info.version = Some("1.2".into())).unwrap();
        let mut order = LoadOrder::default();
        order.sync(&setup.mod_names().unwrap());
        order.set_enabled("Swords", true).unwrap();
        begin(&setup, Some(&order), 100);
        change(&setup, |notes| {
            notes.end(&[save("one", 150)]);
            Ok(())
        });
        let new = setup.rename_mod("Swords", "Blades").unwrap();
        order.rename_mod("Swords", &new);
        let then = made_then(&setup, &Says, &order, &[save("one", 150), save("one", 151)]).unwrap();
        assert_eq!(then, [("one".into(), MadeThen { mods: 1, ..MadeThen::default() })].into());

        // (a file that can't be read stays as it is)
        std::fs::write(tmp.path().join(FILE), "played = 5").unwrap();
        begin(&setup, Some(&order), 200);
        assert_eq!(std::fs::read_to_string(tmp.path().join(FILE)).unwrap(), "played = 5");
    }
}
