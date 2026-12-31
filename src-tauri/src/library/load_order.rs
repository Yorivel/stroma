//! `Load order.toml`: one profile's order of mods and separators, and which mods are on. Mods lower in the list win
//! over mods above them (as in MO2: the list reads top to bottom, later overrides earlier).
//!
//! Every name in a load order has been checked: a mod's is a valid folder name ([`FolderName`]), a separator's a
//! valid label ([`files::label`]). Both are unique without regard to case: a hand-edited file with a mod or a
//! separator twice loses the later one in [`LoadOrder::sync`] (and says so), since the interface tells entries apart
//! by name.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files::{self, name_key, same_name, Document, FolderName};
use crate::library::rules::{Rule, Scope};

/// The file's name inside a profile's folder.
pub const FILE: &str = "Load order.toml";

/// One line of the load order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawEntry", into = "RawEntry")]
pub enum Entry {
    /// A heading that groups the mods below it (until the next separator).
    Separator {
        /// Its label.
        label: String,
    },
    /// A mod: its folder in `Mods\`.
    Mod {
        /// The mod's folder name.
        name: FolderName,
        /// Whether the game gets it.
        enabled: bool,
        /// For a mod with parts (`Mod.toml`), which of them this profile uses; none: what it was installed with.
        choice: Option<Choice>,
    },
}

/// An entry as the interface names it: never by its position, which may have changed since it was shown.
#[derive(Debug, Clone, Deserialize)]
pub struct EntryRef {
    /// Its name or label.
    pub name: String,
    /// Whether it is a separator (one may be named like a mod).
    pub separator: bool,
}

/// A place in the list something new was given, by its neighbours: the list may be another by the time it is there.
#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    /// The entry right below it (none: the end).
    pub above: Option<EntryRef>,
    /// The separator it is under (none: above the first).
    pub group: Option<String>,
    /// The Nexus Mods pages of the mods that need it: right before the first of them that is in the list, else as above.
    #[serde(default)]
    pub before: Vec<u64>,
}

/// Which parts of a mod with parts a profile uses (their folder names).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    /// The modules that are on.
    Modules(Vec<String>),
    /// The variant used.
    Variant(String),
}

/// An entry as the file has it: `separator = "..."`, or `mod = "..."` with `enabled = true / false` (and for a mod
/// with parts `modules = [...]` or `variant = "..."`).
#[derive(Serialize, Deserialize)]
struct RawEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    separator: Option<String>,
    #[serde(default, rename = "mod", skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    modules: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    variant: Option<String>,
    /// (until 0.52: the mods it wins over inside packed files, now rules)
    #[serde(default, rename = "wins-over", skip_serializing)]
    wins_over: Vec<String>,
}

/// An entry as it is read: with the rules older versions kept in it.
#[derive(Deserialize)]
#[serde(try_from = "RawEntry")]
struct ReadEntry(Entry, Vec<Rule>);

impl TryFrom<RawEntry> for ReadEntry {
    type Error = String;

    fn try_from(mut raw: RawEntry) -> std::result::Result<Self, String> {
        let over = std::mem::take(&mut raw.wins_over);
        let entry = Entry::try_from(raw)?;
        let rule = |loser| Rule { winner: entry.name().to_owned(), loser, scope: Scope::Archives };
        let rules = over.into_iter().filter(|loser| !same_name(loser, entry.name())).map(rule).collect();
        Ok(Self(entry, rules))
    }
}

/// A load order as it is read.
#[derive(Deserialize)]
struct ReadOrder {
    #[serde(default, rename = "entry")]
    entries: Vec<ReadEntry>,
    #[serde(default, rename = "rule")]
    rules: Vec<Rule>,
    #[serde(default, rename = "ignored-conflict")]
    ignored: Vec<IgnoredConflict>,
    #[serde(default, rename = "plugin")]
    plugins: Vec<PluginEntry>,
}

impl From<ReadOrder> for LoadOrder {
    fn from(ReadOrder { entries, mut rules, ignored, plugins }: ReadOrder) -> Self {
        let mut own = Vec::with_capacity(entries.len());
        for ReadEntry(entry, its) in entries {
            own.push(entry);
            for rule in its {
                if !rules.iter().any(|known| known.is_about_the_same(&rule)) {
                    rules.push(rule);
                }
            }
        }
        Self { entries: own, rules, ignored, plugins }
    }
}

impl TryFrom<RawEntry> for Entry {
    type Error = String;

    /// A mod without `enabled` is off; an entry that is both or neither is refused (the message names the keys).
    fn try_from(raw: RawEntry) -> std::result::Result<Self, String> {
        match (raw.separator, raw.name) {
            (Some(label), None) => Ok(Self::Separator { label: files::label(&label).map_err(|e| e.to_string())? }),
            (None, Some(name)) => Ok(Self::Mod {
                name: FolderName::new(&name).map_err(|e| e.to_string())?,
                enabled: raw.enabled.unwrap_or(false),
                choice: match (raw.modules, raw.variant) {
                    (None, None) => None,
                    (Some(on), None) => Some(Choice::Modules(on)),
                    (None, Some(variant)) => Some(Choice::Variant(variant)),
                    (Some(_), Some(_)) => return Err("a mod has modules or a variant, not both".into()),
                },
            }),
            (Some(_), Some(_)) => Err("an entry is a separator or a mod, not both".into()),
            (None, None) => Err("an entry needs separator = \"...\" or mod = \"...\"".into()),
        }
    }
}

impl From<Entry> for RawEntry {
    fn from(entry: Entry) -> Self {
        match entry {
            Entry::Separator { label } => Self {
                separator: Some(label),
                name: None,
                enabled: None,
                modules: None,
                variant: None,
                wins_over: Vec::new(),
            },
            Entry::Mod { name, enabled, choice } => {
                let (modules, variant) = match choice {
                    None => (None, None),
                    Some(Choice::Modules(on)) => (Some(on), None),
                    Some(Choice::Variant(v)) => (None, Some(v)),
                };
                let (name, enabled) = (Some(name.into()), Some(enabled));
                Self { separator: None, name, enabled, modules, variant, wins_over: Vec::new() }
            }
        }
    }
}

impl Entry {
    /// The mod's folder name, for a mod entry.
    pub fn mod_name(&self) -> Option<&FolderName> {
        match self {
            Self::Mod { name, .. } => Some(name),
            Self::Separator { .. } => None,
        }
    }

    /// The separator's label, for a separator.
    pub fn separator(&self) -> Option<&str> {
        match self {
            Self::Separator { label } => Some(label),
            Self::Mod { .. } => None,
        }
    }

    /// The name the entry is known by: a mod's folder name or a separator's label.
    pub fn name(&self) -> &str {
        match self {
            Self::Separator { label } => label,
            Self::Mod { name, .. } => name,
        }
    }

    /// What tells entries apart: whether it is a separator (mods and separators each have their own names), and its
    /// name without regard to case.
    pub(super) fn key(&self) -> (bool, String) {
        (self.separator().is_some(), name_key(self.name()))
    }
}

/// A profile's load order, top to bottom.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "ReadOrder")]
pub struct LoadOrder {
    /// The lines, top to bottom.
    #[serde(default, rename = "entry")]
    pub entries: Vec<Entry>,
    /// Which mod wins where another than the list says (#89). Rules of mods that are gone stay.
    #[serde(default, rename = "rule", skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    /// The conflicts the user doesn't want to see (#84).
    #[serde(default, rename = "ignored-conflict", skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<IgnoredConflict>,
    /// The order of the game's own plugin files, those of its mods (`plugin_files.rs`): empty until the user changes it.
    #[serde(default, rename = "plugin", skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<PluginEntry>,
}

/// A plugin file (Skyrim's `.esp`) at its place in the order the game loads them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginEntry {
    /// The file's name.
    pub name: String,
    /// Whether the game loads it.
    pub enabled: bool,
}

/// A conflict over one file between two mods that isn't shown (#84). Which mod wins stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IgnoredConflict {
    /// The file's path in the game's folder, or inside the mods' archives.
    pub file: String,
    /// The two mods (or a mod and `Game Output`).
    pub mods: [String; 2],
}

/// What a conflict is told apart by, without regard to case or to which mod is named first: its file and its mods.
type ConflictKey = (String, String, String);

fn conflict_key(file: &str, one: &str, other: &str) -> ConflictKey {
    let (one, other) = (name_key(one), name_key(other));
    let (first, second) = if one <= other { (one, other) } else { (other, one) };
    (name_key(file), first, second)
}

/// A load order's ignored conflicts, to look many up in.
pub struct IgnoredConflicts(HashSet<ConflictKey>);

impl IgnoredConflicts {
    /// Whether the conflict over `file` between the two mods is ignored.
    pub fn has(&self, file: &str, one: &str, other: &str) -> bool {
        !self.0.is_empty() && self.0.contains(&conflict_key(file, one, other))
    }
}

impl Document for LoadOrder {
    const HEADER: &'static str =
        "This profile's load order, top to bottom: mods lower in the list win over mods above them.
Each [[entry]] is a separator (a heading for the mods below it) or a mod: the name of its folder in Mods,
and whether the game gets it (enabled = true or false; a mod without it is off). You can edit this while
Stroma is closed: move entries to reorder, flip enabled, add or rename separators. Each name may appear once.
Each [[rule]] is an exception: its winner wins over its loser whatever their places in the list, for all files both have, or
only in a folder = \"...\" or for a file = \"...\" of the game's, or (archives = true) only inside packed files, where the
game's own order decides instead of this one. The more exact rule counts.
Each [[ignored-conflict]] is a file two mods share that the Conflicts view and the mod list don't show; the game still
gets the winner's.
Each [[plugin]] is a plugin file of the game (Skyrim's .esp), in the order the game loads them: later ones win.";
}

impl LoadOrder {
    /// Reads `Load order.toml` from a profile's folder; a missing file is an empty load order.
    pub fn load(profile_dir: &Path) -> Result<Self> {
        Ok(Self::read(&profile_dir.join(FILE))?.unwrap_or_default())
    }

    /// Writes `Load order.toml` into a profile's folder, with comments for people who open it.
    pub fn save(&self, profile_dir: &Path) -> Result<()> {
        self.write(&profile_dir.join(FILE))
    }

    /// How many mods are on.
    pub fn enabled_count(&self) -> usize {
        self.entries.iter().filter(|e| matches!(e, Entry::Mod { enabled: true, .. })).count()
    }

    /// The position of a separator.
    pub fn position_of_separator(&self, label: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.separator().is_some_and(|l| same_name(l, label)))
    }

    /// Puts the first mod of each pair above the second (which then wins where both have a file: a collection's
    /// rules, #64), moving it up only as far as that. Pairs naming a mod that isn't in the list are left out; pairs
    /// that ask for a loop can't all be met (as many passes as there are pairs, then it stops).
    pub fn put_before(&mut self, pairs: &[(String, String)]) {
        let at =
            |o: &Self, name: &str| o.entries.iter().position(|e| e.separator().is_none() && same_name(e.name(), name));
        for _ in 0..=pairs.len() {
            let mut moved = false;
            for (first, second) in pairs {
                let (Some(from), Some(to)) = (at(self, first), at(self, second)) else { continue };
                if from > to {
                    let entry = self.entries.remove(from);
                    self.entries.insert(to, entry);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
    }

    /// Turns a mod on or off.
    pub fn set_enabled(&mut self, name: &str, on: bool) -> Result<()> {
        *self.mod_entry(name)?.0 = on;
        Ok(())
    }

    /// Sets which parts of a mod this profile uses.
    pub fn set_choice(&mut self, name: &str, choice: Choice) -> Result<()> {
        *self.mod_entry(name)?.1 = Some(choice);
        Ok(())
    }

    /// A mod's entry: whether it is on and its choice of parts.
    fn mod_entry(&mut self, name: &str) -> Result<(&mut bool, &mut Option<Choice>)> {
        self.entries
            .iter_mut()
            .find_map(|e| match e {
                Entry::Mod { name: n, enabled, choice, .. } if same_name(n, name) => Some((enabled, choice)),
                _ => None,
            })
            .ok_or_else(|| Error::not_found("mod", name))
    }

    /// Lets a mod win over the mods `over` inside packed files (none of them wins over it any more), or with `win` off
    /// leaves it to the game's order again.
    pub fn set_wins_over(&mut self, name: &str, over: &[String], win: bool) -> Result<()> {
        self.mod_entry(name)?;
        for loser in over.iter().filter(|loser| !same_name(loser, name)) {
            let rule = Rule { winner: name.to_owned(), loser: loser.clone(), scope: Scope::Archives };
            self.rules.retain(|known| !known.is_about_the_same(&rule) || (!win && same_name(&known.winner, loser)));
            if win {
                self.rules.push(rule);
            }
        }
        Ok(())
    }

    /// Adds a rule, in the place of `instead` and of those about the same files of the two mods.
    pub fn set_rule(&mut self, rule: Rule, instead: Option<&Rule>) {
        let old = |known: &Rule| known.is_about_the_same(&rule) || instead.is_some_and(|i| i.is_about_the_same(known));
        let at = self.rules.iter().position(old).unwrap_or(self.rules.len());
        self.rules.retain(|known| !old(known));
        self.rules.insert(at.min(self.rules.len()), rule);
    }

    /// Takes rules out.
    pub fn remove_rules(&mut self, rules: &[Rule]) {
        self.rules.retain(|known| !rules.contains(known));
    }

    /// Hides the conflicts over `file` between mod `name` and each of `others`, or with `ignore` off shows them again
    /// (#84). Only what is shown changes: the same mod wins.
    pub fn ignore_conflict(&mut self, file: &str, name: &str, others: &[String], ignore: bool) {
        let keys: HashSet<ConflictKey> = others.iter().map(|other| conflict_key(file, name, other)).collect();
        self.ignored.retain(|i| !keys.contains(&conflict_key(&i.file, &i.mods[0], &i.mods[1])));
        if ignore {
            let ignored = |other: &String| IgnoredConflict { file: file.into(), mods: [name.into(), other.clone()] };
            self.ignored.extend(others.iter().map(ignored));
        }
    }

    /// The ignored conflicts, to look many up in.
    pub fn ignored_conflicts(&self) -> IgnoredConflicts {
        IgnoredConflicts(self.ignored.iter().map(|i| conflict_key(&i.file, &i.mods[0], &i.mods[1])).collect())
    }

    /// Gives a mod's entry its new folder name (its place, on / off and parts stay); none: nothing to do. With the name of a
    /// mod that is gone, whose rules are still there, it can come to stand on both sides of one, or have two about the
    /// same: a rule needs two mods, and the first of the two stays.
    pub fn rename_mod(&mut self, old: &str, new: &FolderName) {
        for entry in &mut self.entries {
            if let Entry::Mod { name, .. } = entry {
                if same_name(name, old) {
                    *name = new.clone();
                }
            }
        }
        let of_rules = self.rules.iter_mut().flat_map(|rule| [&mut rule.winner, &mut rule.loser]);
        for name in of_rules.chain(self.ignored.iter_mut().flat_map(|i| &mut i.mods)).filter(|n| same_name(n, old)) {
            *name = new.to_string();
        }
        self.ignored.retain(|i| !same_name(&i.mods[0], &i.mods[1]));
        for rule in std::mem::take(&mut self.rules) {
            let of_it = [&rule.winner, &rule.loser].into_iter().any(|name| same_name(name, new));
            let again = of_it && self.rules.iter().any(|known| known.is_about_the_same(&rule));
            if !again && !same_name(&rule.winner, &rule.loser) {
                self.rules.push(rule);
            }
        }
    }

    /// Moves the mod `name` right below the mod `other`.
    pub fn put_below(&mut self, name: &str, other: &str) -> Result<()> {
        let entry = |name: &str| EntryRef { name: name.to_owned(), separator: false };
        let next = self.position(&entry(other))? + 1;
        let above =
            self.entries.get(next).map(|e| EntryRef { name: e.name().to_owned(), separator: e.separator().is_some() });
        if above.as_ref().is_some_and(|a| !a.separator && same_name(&a.name, name)) {
            return Ok(());
        }
        self.move_entries(&[entry(name)], above.as_ref())
    }

    /// The second mod of each pair goes right below the first, whose newer version it is. One that is on has its place, and a
    /// pair naming a mod that isn't in the list is left out.
    pub fn take_places(&mut self, pairs: &[(String, String)]) {
        for (old, new) in pairs {
            let is_off = self
                .entries
                .iter()
                .any(|e| matches!(e, Entry::Mod { name, enabled: false, .. } if same_name(name, new)));
            if is_off && !same_name(old, new) {
                // (fails only without `old`)
                let _ = self.put_below(new, old);
            }
        }
    }

    /// The mod `new` takes the place of `old`: right below it, on and with its parts and rules as that one was, which is off
    /// from now on. Without `old` in the list nothing changes.
    pub fn use_instead(&mut self, old: &str, new: &FolderName) {
        let Some(Entry::Mod { enabled, choice, .. }) =
            self.entries.iter().find(|e| e.mod_name().is_some_and(|n| same_name(n, old))).cloned()
        else {
            return;
        };
        self.entries.retain(|e| !e.mod_name().is_some_and(|n| same_name(n, new)));
        // (what names the old one is about the new one; the old one's entry stays for itself)
        self.rename_mod(old, new);
        let Some(at) = self.entries.iter().position(|e| e.mod_name().is_some_and(|n| same_name(n, new))) else {
            return;
        };
        let Ok(old) = FolderName::new(old) else { return };
        self.entries[at] = Entry::Mod { name: old, enabled: false, choice: choice.clone() };
        self.entries.insert(at + 1, Entry::Mod { name: new.clone(), enabled, choice });
    }

    /// Drops a mod's entry (its mod deleted). Rules that name it stay: they count again when it comes back.
    pub fn remove_mod(&mut self, name: &str) {
        self.entries.retain(|e| !e.mod_name().is_some_and(|n| same_name(n, name)));
        self.ignored.retain(|i| !i.mods.iter().any(|n| same_name(n, name)));
    }

    /// Where `entry` is.
    fn position(&self, entry: &EntryRef) -> Result<usize> {
        let found = |e: &Entry| e.separator().is_some() == entry.separator && same_name(e.name(), &entry.name);
        let what = if entry.separator { "separator" } else { "mod" };
        self.entries.iter().position(found).ok_or_else(|| Error::not_found(what, entry.name.as_str()))
    }

    /// The position above the entry `above`, or the end.
    pub fn place_above(&self, above: Option<&EntryRef>) -> Result<usize> {
        above.map_or(Ok(self.entries.len()), |entry| self.position(entry))
    }

    /// Moves `moving` together above `above` (none: to the end), in the order they are in the list now. A separator takes
    /// its mods along (up to the next separator), and goes only to a group's edge (above a separator or the end):
    /// anywhere else it would take over the mods below it there.
    pub fn move_entries(&mut self, moving: &[EntryRef], above: Option<&EntryRef>) -> Result<()> {
        let to = self.place_above(above)?;
        let mut moves = vec![false; self.entries.len()];
        for entry in moving {
            let at = self.position(entry)?;
            moves[at] = true;
            if entry.separator {
                let own = self.entries[at + 1..].iter().take_while(|e| e.separator().is_none()).count();
                moves[at + 1..=at + own].fill(true);
            }
        }
        if let Some(group) = moving.iter().find(|e| e.separator) {
            let next = (to..self.entries.len()).find(|&i| !moves[i]);
            if next.is_some_and(|i| self.entries[i].separator().is_none()) {
                return Err(Error::SplitsGroup { label: group.name.clone() });
            }
        }
        let at = moves[..to].iter().filter(|moves| !**moves).count();
        let mut each = moves.into_iter();
        let (block, mut rest): (Vec<Entry>, Vec<Entry>) =
            self.entries.drain(..).partition(|_| each.next().unwrap_or_default());
        rest.splice(at..at, block);
        self.entries = rest;
        Ok(())
    }

    /// Moves the mods `names` together to `place`: above the entry that was below it, or, with that one gone, to the end
    /// of its group (or the list's, with that gone too).
    /// `page`: a mod's page on Nexus Mods.
    pub fn put_at(&mut self, names: &[&str], place: &Place, page: impl Fn(&str) -> Option<u64>) -> Result<()> {
        let moving: Vec<EntryRef> =
            names.iter().map(|&name| EntryRef { name: name.to_owned(), separator: false }).collect();
        let needs_it = |name: &&str| {
            !names.iter().any(|n| same_name(n, name)) && page(name).is_some_and(|page| place.before.contains(&page))
        };
        let mut mods = self.entries.iter().filter_map(|e| match e {
            Entry::Mod { name, .. } => Some(name.as_str()),
            Entry::Separator { .. } => None,
        });
        let first = if place.before.is_empty() { None } else { mods.find(needs_it) };
        if let Some(first) = first.map(|name| EntryRef { name: name.to_owned(), separator: false }) {
            return self.move_entries(&moving, Some(&first));
        }
        let above = match &place.above {
            Some(above) if self.position(above).is_err() => place.group.as_deref().and_then(|group| self.after(group)),
            above => above.clone(),
        };
        self.move_entries(&moving, above.as_ref())
    }

    /// Puts the mod `name` right below the last of the others from its page on Nexus Mods (`page`), when there is one: a page's
    /// further file wins over those before it.
    pub fn put_below_page(&mut self, name: &str, page: impl Fn(&str) -> Option<u64>) -> Result<()> {
        let Some(own) = page(name) else { return Ok(()) };
        let of_page = |m: &FolderName| !same_name(m, name) && page(m.as_str()) == Some(own);
        let last = self.entries.iter().rfind(|e| e.mod_name().is_some_and(of_page)).map(|e| e.name().to_owned());
        last.map_or(Ok(()), |last| self.put_below(name, &last))
    }

    /// The separator after the group of `label` (none: it is the last, or isn't there).
    fn after(&self, label: &str) -> Option<EntryRef> {
        let at = self.position_of_separator(label)?;
        let next = self.entries[at + 1..].iter().find_map(Entry::separator)?;
        Some(EntryRef { name: next.to_owned(), separator: true })
    }

    /// Adds a separator at `at` (the end if past it).
    pub fn add_separator(&mut self, label: &str, at: usize) -> Result<()> {
        let label = self.free_label(label, None)?;
        let at = at.min(self.entries.len());
        self.entries.insert(at, Entry::Separator { label });
        Ok(())
    }

    /// Renames a separator (a change of case only is fine).
    pub fn rename_separator(&mut self, old: &str, new: &str) -> Result<()> {
        let i = self.position_of_separator(old).ok_or_else(|| Error::not_found("separator", old))?;
        let label = self.free_label(new, Some(i))?;
        self.entries[i] = Entry::Separator { label };
        Ok(())
    }

    /// Removes a separator; the mods under it stay where they are (under the separator above, if any).
    pub fn remove_separator(&mut self, label: &str) -> Result<()> {
        let i = self.position_of_separator(label).ok_or_else(|| Error::not_found("separator", label))?;
        self.entries.remove(i);
        Ok(())
    }

    /// `label` checked ([`files::label`]) and not taken by another separator than the one at `except`.
    fn free_label(&self, label: &str, except: Option<usize>) -> Result<String> {
        let label = files::label(label)?;
        match self.position_of_separator(&label) {
            Some(i) if Some(i) != except => Err(Error::exists("separator", label)),
            _ => Ok(label),
        }
    }

    /// Brings the load order in step with the mod folders that exist: a folder the list doesn't have yet is added
    /// at the bottom, turned off; an entry whose folder is gone stays (so a mod moved away and back keeps its place)
    /// and is reported; a mod or separator listed twice keeps its first entry.
    pub fn sync(&mut self, mod_folders: &[FolderName]) -> SyncReport {
        let mut report = SyncReport::default();
        let mut seen = HashSet::new();
        self.entries.retain(|e| {
            let first = seen.insert(e.key());
            if !first {
                report.duplicates.push(e.name().to_owned());
            }
            first
        });
        for name in mod_folders {
            if seen.insert((false, name_key(name))) {
                self.entries.push(Entry::Mod { name: name.clone(), enabled: false, choice: None });
                report.added.push(name.to_string());
            }
        }
        let on_disk: HashSet<String> = mod_folders.iter().map(|n| name_key(n)).collect();
        report.missing = self
            .entries
            .iter()
            .filter_map(Entry::mod_name)
            .filter(|n| !on_disk.contains(&name_key(n)))
            .map(ToString::to_string)
            .collect();
        report
    }
}

/// What [`LoadOrder::sync`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// Mod folders that weren't in the load order (now at the bottom, off).
    pub added: Vec<String>,
    /// Entries whose mod folder is gone (named as the load order has them).
    pub missing: Vec<String>,
    /// Entries that were in the list twice; the later ones were dropped.
    pub duplicates: Vec<String>,
}

impl SyncReport {
    /// Whether the sync changed the load order (so it needs saving).
    pub fn changed(&self) -> bool {
        !self.added.is_empty() || !self.duplicates.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> FolderName {
        FolderName::new(name).unwrap()
    }

    fn folders(names: &[&str]) -> Vec<FolderName> {
        names.iter().map(|n| folder(n)).collect()
    }

    fn a_mod(name: &str, enabled: bool) -> Entry {
        Entry::Mod { name: folder(name), enabled, choice: None }
    }

    fn separator(label: &str) -> Entry {
        Entry::Separator { label: label.into() }
    }

    fn names(order: &LoadOrder) -> Vec<String> {
        order
            .entries
            .iter()
            .map(|e| match e {
                Entry::Separator { label } => format!("[{label}]"),
                Entry::Mod { name, enabled, .. } => format!("{name}{}", if *enabled { "" } else { "(off)" }),
            })
            .collect()
    }

    #[test]
    fn a_version_that_was_there_already_takes_the_old_ones_place() {
        let entries = vec![a_mod("A", true), a_mod("B", true), a_mod("A (2)", false), a_mod("B (2)", true)];
        let mut order = LoadOrder { entries, ..LoadOrder::default() };
        let pair = |old: &str, new: &str| (old.to_owned(), new.to_owned());
        // (one that is on stays where it is; what isn't in the list is left out)
        order.take_places(&[pair("A", "a (2)"), pair("B", "B (2)"), pair("C", "A (2)"), pair("A", "C")]);
        assert_eq!(names(&order), ["A", "A (2)(off)", "B", "B (2)"]);
    }

    #[test]
    fn readable_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut order = LoadOrder {
            entries: vec![
                separator("Core"),
                a_mod("Outfit Manager", true),
                a_mod("Splash Screen Swap", false),
                a_mod("Double Jump", true),
                a_mod("Body", true),
            ],
            ..LoadOrder::default()
        };
        order.set_choice("double jump", Choice::Modules(vec!["Main".into(), "Kliff".into()])).unwrap();
        order.set_choice("Body", Choice::Variant("02 - Human".into())).unwrap();
        order.save(dir.path()).unwrap();
        let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(
            text.contains("modules = [\n    \"Main\",\n    \"Kliff\",\n]")
                || text.contains("modules = [\"Main\", \"Kliff\"]"),
            "{text}"
        );
        assert!(text.contains("variant = \"02 - Human\""), "{text}");
        assert!(text.contains("[[entry]]\nseparator = \"Core\""), "{text}");
        assert!(text.contains("mod = \"Outfit Manager\"\nenabled = true"), "{text}");
        assert_eq!(LoadOrder::load(dir.path()).unwrap(), order);
        assert_eq!(order.position_of_separator("core"), Some(0));
        assert_eq!(order.enabled_count(), 3);
    }

    /// The mods `name` is let win over inside packed files.
    fn won(order: &LoadOrder, name: &str) -> Vec<String> {
        let its = |rule: &&Rule| rule.scope == Scope::Archives && same_name(&rule.winner, name);
        order.rules.iter().filter(its).map(|rule| rule.loser.clone()).collect()
    }

    #[test]
    fn a_rule_takes_the_place_of_those_about_the_same_files() {
        let rule = |winner: &str, loser: &str, folder: &str| Rule {
            winner: winner.into(),
            loser: loser.into(),
            scope: Scope::Folder(folder.into()),
        };
        let mut order = LoadOrder { rules: vec![rule("A", "B", "x"), rule("A", "C", "x")], ..LoadOrder::default() };
        order.set_rule(rule("b", "a", "X"), None);
        assert_eq!(order.rules, [rule("b", "a", "X"), rule("A", "C", "x")], "the opposite one, at its place");
        order.set_rule(rule("A", "C", "y"), Some(&rule("A", "C", "x")));
        assert_eq!(order.rules, [rule("b", "a", "X"), rule("A", "C", "y")], "changed");
        order.set_rule(rule("A", "C", "z"), None);
        order.remove_rules(&[rule("b", "a", "X"), rule("A", "C", "y")]);
        assert_eq!(order.rules, [rule("A", "C", "z")]);
    }

    #[test]
    fn a_mod_wins_over_others_until_they_win_or_go() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C"]));
        order.set_wins_over("A", &["B".into(), "C".into()], true).unwrap();
        let text = toml::to_string(&order).unwrap();
        assert!(text.contains("[[rule]]\nwinner = \"A\"\nloser = \"C\"\narchives = true"), "{text}");
        assert_eq!(toml::from_str::<LoadOrder>(&text).unwrap(), order);
        let over = |order: &LoadOrder| ["A", "B", "New"].map(|name| won(order, name).join(" "));
        order.set_wins_over("b", &["A".into()], true).unwrap();
        assert_eq!(over(&order), ["C", "A", ""], "B wins now");
        order.rename_mod("A", &folder("New"));
        order.remove_mod("C");
        assert_eq!(over(&order), ["", "New", "C"], "C may come back");
        order.set_wins_over("New", &["B".into()], false).unwrap();
        assert_eq!(over(&order)[1], "New", "only its own choice");
        order.set_wins_over("B", &["new".into()], false).unwrap();
        assert_eq!(over(&order), ["", "", "C"]);
        assert!(order.set_wins_over("Nope", &[], true).is_err());
    }

    #[test]
    fn a_mod_renamed_to_one_that_is_gone_leaves_rules_that_can_be_read() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B"]));
        let rule = |winner: &str, loser: &str| Rule { winner: winner.into(), loser: loser.into(), scope: Scope::Mod };
        order.rules = vec![rule("Gone", "B"), rule("A", "Gone"), rule("B", "A"), rule("X", "Y")];
        order.ignore_conflict("a.txt", "A", &["Gone".into(), "B".into()], true);
        order.rename_mod("A", &folder("gone"));
        assert_eq!(order.rules, [rule("Gone", "B"), rule("X", "Y")], "none over itself, no two about the same");
        assert_eq!(order.ignored.len(), 1);
        assert_eq!(toml::from_str::<LoadOrder>(&toml::to_string(&order).unwrap()).unwrap(), order);
    }

    #[test]
    fn the_winners_of_older_versions_are_rules_now() {
        let text = "[[entry]]\nmod = 'A'\nenabled = true\nwins-over = ['B', 'a', 'C']\n[[entry]]\nmod = 'B'\n\
                    [[rule]]\nwinner = 'C'\nloser = 'A'\narchives = true\n";
        let order: LoadOrder = toml::from_str(text).unwrap();
        assert_eq!((won(&order, "a"), won(&order, "C")), (vec!["B".into()], vec!["A".into()]));
        assert_eq!(order.enabled_count(), 1);
        let again = toml::to_string(&order).unwrap();
        assert!(!again.contains("wins-over"), "{again}");
        assert_eq!(toml::from_str::<LoadOrder>(&again).unwrap(), order);
        let wrong = "[[entry]]\nmod = 'A'\n\n[[entry]]\nenabled = true\n";
        let said = toml::from_str::<LoadOrder>(wrong).unwrap_err().to_string();
        assert!(said.contains("an entry needs"), "{said}");
        let entries = toml::from_str::<std::collections::HashMap<String, Vec<Entry>>>(wrong).unwrap_err();
        assert_eq!(said, entries.to_string(), "as an entry by itself says it");
    }

    #[test]
    fn an_ignored_conflict_is_one_files_between_two_mods() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C"]));
        assert!(!toml::to_string(&order).unwrap().contains("ignored"), "nothing to say, nothing written");
        order.ignore_conflict("Docs\\readme.txt", "A", &["B".into(), "C".into()], true);
        order.ignore_conflict("docs\\README.txt", "b", &["a".into()], true);
        assert_eq!(order.ignored.len(), 2, "the same one from the other mod's side isn't added twice");
        let text = toml::to_string(&order).unwrap();
        assert!(text.contains("[[ignored-conflict]]"), "{text}");
        assert_eq!(toml::from_str::<LoadOrder>(&text).unwrap(), order);

        let has =
            |order: &LoadOrder, file: &str, one: &str, other: &str| order.ignored_conflicts().has(file, one, other);
        assert!(has(&order, "docs\\readme.txt", "B", "A") && has(&order, "docs\\readme.txt", "A", "C"));
        assert!(!has(&order, "docs\\readme.txt", "B", "C"), "not between the other two");
        assert!(!has(&order, "docs\\other.txt", "A", "B"), "nor another file");
        order.rename_mod("B", &folder("New"));
        assert!(has(&order, "docs\\readme.txt", "new", "A"), "it follows a rename");
        order.remove_mod("C");
        assert_eq!(order.ignored.len(), 1, "and goes with its mod");
        order.ignore_conflict("docs\\readme.txt", "New", &["A".into()], false);
        assert_eq!(order.ignored, []);
    }

    #[test]
    fn hand_edited_entries_are_checked() {
        let read = |text: &str| toml::from_str::<LoadOrder>(text);
        let order = read("[[entry]]\nmod = \"A\"").unwrap();
        assert_eq!(order.entries, [a_mod("A", false)], "a mod without enabled is off");
        for (bad, says) in [
            ("[[entry]]\nmod = \"A\"\nseparator = \"S\"", "not both"),
            ("[[entry]]\nenabled = true", "needs separator"),
            ("[[entry]]\nmod = '..\\..\\Windows'", "slash"),
            ("[[entry]]\nseparator = \"  \"", "empty"),
            ("[[entry]]\nmod = \"A\"\nmodules = []\nvariant = \"B\"", "modules or a variant"),
        ] {
            let e = read(bad).unwrap_err().to_string();
            assert!(e.contains(says), "{bad:?}: {e}");
        }
    }

    #[test]
    fn edits() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C"]));
        assert_eq!(names(&order), ["A(off)", "B(off)", "C(off)"]);
        order.set_enabled("b", true).unwrap();
        order.add_separator(" Core ", 0).unwrap();
        assert_eq!(names(&order), ["[Core]", "A(off)", "B", "C(off)"]);
        let at = |name: &str| EntryRef { name: name.into(), separator: false };
        order.move_entries(&[at("C")], Some(&at("A"))).unwrap(); // C up under the separator
        assert_eq!(names(&order), ["[Core]", "C(off)", "A(off)", "B"]);
        order.move_entries(&[at("C")], None).unwrap(); // and to the end again
        assert_eq!(names(&order), ["[Core]", "A(off)", "B", "C(off)"]);
        order.rename_separator("Core", "Base").unwrap();
        order.rename_separator("Base", "BASE").unwrap(); // (case only)
        assert!(matches!(order.add_separator("base", 9), Err(Error::Exists { .. })));
        assert!(matches!(order.add_separator("", 0), Err(Error::InvalidName { .. })));
        assert!(matches!(order.set_enabled("Nope", true), Err(Error::NotFound { .. })));
        order.add_separator("Last", 99).unwrap();
        assert_eq!(names(&order).last().unwrap(), "[Last]", "past the end means the end");
        order.remove_separator("base").unwrap();
        order.remove_separator("Last").unwrap();
        assert_eq!(names(&order), ["A(off)", "B", "C(off)"]);
    }

    #[test]
    fn pairs_put_the_first_above_the_second() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C", "D"]));
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        order.put_before(&[pair("d", "B"), pair("C", "A"), pair("Gone", "A"), pair("A", "D")]);
        assert_eq!(names(&order), ["C(off)", "A(off)", "D(off)", "B(off)"]);
        order.put_before(&[pair("A", "B"), pair("B", "A")]); // (a loop: it stops)
        assert_eq!(names(&order).len(), 4);
    }

    #[test]
    fn a_separator_moves_with_its_mods() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C", "D", "E"]));
        let at = |name: &str, separator| EntryRef { name: name.into(), separator };
        let mut named = order.clone();
        named.move_entries(&[at("a", false)], Some(&at("C", false))).unwrap();
        assert_eq!(named.entries.iter().map(Entry::name).collect::<Vec<_>>(), ["B", "A", "C", "D", "E"]);
        let missing = |moving, above: Option<&EntryRef>| {
            matches!(order.clone().move_entries(&[at("B", false), moving], above), Err(Error::NotFound { .. }))
        };
        assert!(missing(at("A", true), None), "(no separator)");
        assert!(missing(at("A", false), Some(&at("Z", false))));

        order.add_separator("X", 1).unwrap();
        order.add_separator("Y", 4).unwrap();
        let first = ["A(off)", "[X]", "B(off)", "C(off)", "[Y]", "D(off)", "E(off)"];
        let swapped = ["A(off)", "[Y]", "D(off)", "E(off)", "[X]", "B(off)", "C(off)"];
        assert_eq!(names(&order), first);
        let (x, y) = (at("X", true), at("Y", true));
        order.move_entries(std::slice::from_ref(&x), None).unwrap();
        assert_eq!(names(&order), swapped);
        order.move_entries(std::slice::from_ref(&x), Some(&y)).unwrap();
        assert_eq!(names(&order), first);
        order.move_entries(std::slice::from_ref(&y), Some(&x)).unwrap();
        assert_eq!(names(&order), swapped);
        for into in [Some(&x), Some(&at("B", false)), Some(&at("C", false)), None] {
            order.move_entries(std::slice::from_ref(&x), into).unwrap(); // (into or just after itself: nothing moves)
        }
        assert_eq!(names(&order), swapped);
        let splits = |moving: &EntryRef, above: &str| {
            let moved = order.clone().move_entries(std::slice::from_ref(moving), Some(&at(above, false)));
            matches!(moved, Err(Error::SplitsGroup { .. }))
        };
        assert!(splits(&x, "D"), "into Y's mods");
        assert!(splits(&y, "A"), "above the mods before any group");
    }

    #[test]
    fn what_a_mod_needs_goes_before_it() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C", "New"]));
        let place = |before: &[u64]| Place { above: None, group: None, before: before.to_vec() };
        // (page 1 is of two mods, one of them the new one)
        let page = |name: &str| [("B", 1), ("New", 1), ("C", 2)].iter().find(|(n, _)| *n == name).map(|(_, id)| *id);
        let mods = |order: &LoadOrder| order.entries.iter().map(Entry::name).collect::<Vec<_>>().join(" ");
        order.put_at(&["New"], &place(&[2, 1]), page).unwrap();
        assert_eq!(mods(&order), "A New B C", "before the first of them");
        order.put_at(&["New"], &place(&[7]), page).unwrap();
        assert_eq!(mods(&order), "A B C New", "none is there: where it was given");
    }

    #[test]
    fn a_pages_further_file_goes_below_the_last_one() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C", "D", "New"]));
        order.add_separator("X", 3).unwrap(); // A B C [X] D New
        let put = |pages: &'static [(&str, u64)]| {
            let mut order = order.clone();
            let page = |name: &str| pages.iter().find(|(n, _)| *n == name).map(|(_, id)| *id);
            order.put_below_page("New", page).unwrap();
            order.entries.iter().map(Entry::name).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(put(&[("A", 1), ("B", 1), ("C", 2), ("New", 1)]), "A B New C X D");
        assert_eq!(put(&[("C", 1), ("New", 1)]), "A B C New X D", "the last under its separator");
        assert_eq!(put(&[("A", 2), ("New", 1)]), "A B C X D New", "the page's first");
        assert_eq!(put(&[("A", 1)]), "A B C X D New", "its page isn't known");
    }

    #[test]
    fn what_is_new_goes_to_the_place_it_was_given() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C", "New"]));
        order.add_separator("X", 1).unwrap();
        order.add_separator("Y", 3).unwrap(); // A [X] B [Y] C New
        let put = |above: Option<(&str, bool)>, group: Option<&str>| {
            let mut order = order.clone();
            let above = above.map(|(name, separator)| EntryRef { name: name.into(), separator });
            order
                .put_at(&["New"], &Place { above, group: group.map(Into::into), before: Vec::new() }, |_| None)
                .unwrap();
            order.entries.iter().map(Entry::name).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(put(Some(("B", false)), Some("X")), "A X New B Y C");
        assert_eq!(put(Some(("Gone", false)), Some("X")), "A X B New Y C", "its neighbour is gone: its group's end");
        assert_eq!(put(Some(("Gone", false)), Some("Y")), "A X B Y C New");
        assert_eq!(put(Some(("Gone", false)), Some("Gone too")), "A X B Y C New");
        assert_eq!(put(None, None), "A X B Y C New");
    }

    #[test]
    fn several_move_together_in_their_order() {
        let mut order = LoadOrder::default();
        order.sync(&folders(&["A", "B", "C", "D", "E"]));
        order.add_separator("X", 3).unwrap(); // A B C [X] D E
        let at = |name: &str| EntryRef { name: name.into(), separator: name == "X" };
        let moved = |moving: &[&str], above: Option<&str>| {
            let mut order = order.clone();
            let moving: Vec<EntryRef> = moving.iter().map(|&n| at(n)).collect();
            order.move_entries(&moving, above.map(at).as_ref()).unwrap();
            order.entries.iter().map(Entry::name).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(moved(&["E", "A", "C"], Some("D")), "B X A C E D", "from both sides, as the list has them");
        assert_eq!(moved(&["A", "B"], Some("B")), "A B C X D E", "above one of themselves: they stay");
        assert_eq!(moved(&["A", "C"], Some("C")), "B A C X D E");
        assert_eq!(moved(&["X", "D", "A"], None), "B C A X D E", "a separator's own mod moves once");
    }

    #[test]
    fn sync_adds_new_folders_off_reports_missing_ones_and_drops_duplicates() {
        let mut order = LoadOrder {
            entries: vec![
                a_mod("Gone", true),
                separator("S"),
                a_mod("Kept", true),
                a_mod("kept", false),
                separator("s"),
            ],
            ..LoadOrder::default()
        };
        let report = order.sync(&folders(&["kept", "New"]));
        assert_eq!(report.added, ["New"]);
        assert_eq!(report.missing, ["Gone"]);
        assert_eq!(report.duplicates, ["kept", "s"]);
        assert!(report.changed());
        assert_eq!(names(&order), ["Gone", "[S]", "Kept", "New(off)"]);
        assert!(!order.sync(&folders(&["kept", "New"])).changed());
    }
}
