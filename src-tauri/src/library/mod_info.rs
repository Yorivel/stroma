//! `Mod.toml`: what Stroma knows about one installed mod, kept in the mod's own folder.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::files::Document;
use crate::library::fomod;
use crate::library::layout::Layout;
use crate::library::load_order::Choice;
use crate::library::made_with::MadeWith;

/// The file's name inside a mod's folder.
pub const FILE: &str = "Mod.toml";

/// A mod's information. Every field is optional: a mod folder copied in by hand has none until it is filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ModInfo {
    /// The mod's version, as its author writes it ("0.7.1", "2.05 fix").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Who made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// What it does, in its author's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The mod's page id on Nexus Mods (the number in its address).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nexus_id: Option<u64>,
    /// Its file's id on that page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nexus_file_id: Option<u64>,
    /// Its picture (the Nexus page's), a file next to `Mod.toml`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// The archive it was installed from: its full path when it was installed (archives aren't copied or moved).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The folder it was copied from, when it came with another mod manager's setup (`crate::other_managers`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imported_from: Option<String>,
    /// Its files are still to come after a Lite backup was restored: its name there (`crate::backup::restore`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_restore: Option<String>,
    /// Its page, where that isn't on Nexus Mods (`https://`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// What it was in the game's own folder, its files and folders there, when it was moved out of it (`from_game.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub from_game: Vec<String>,
    /// When it was installed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed: Option<toml::value::Datetime>,
    /// Whether it needs a DLC of the game: without it, launches leave it out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub needs_dlc: bool,
    /// Whether its parts ([`Self::part`]) are modules or variants; none: the mod is one whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<PartsKind>,
    /// What Stroma does when its Nexus page has a newer file (none: shows the update; kept when it is updated).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updates: Option<Updates>,
    /// The user's own notes on it (kept when it is updated).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// A tool (#65): a program the user runs rather than files for the game, and where its files go (kept when it is
    /// updated). None: an ordinary mod.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<ToolFiles>,
    /// The Nexus pages among [`Self::requirement`] the user said not to warn about (kept when it is updated).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ignored_requirements: Vec<u64>,
    /// The mods among [`Self::relations`] the user said not to mind (kept when it is updated).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ignored_relations: Vec<String>,
    /// What its author says about other mods.
    #[serde(skip_serializing_if = "Relations::is_empty")]
    pub relations: Relations,
    /// What the user said about the page's other files, where Nexus doesn't say which of them is its update.
    #[serde(skip_serializing_if = "UpdateAnswers::is_empty")]
    pub update_answers: UpdateAnswers,
    /// The other files another mod manager merged into it (`[[merged]]` tables): no archive has all of it, so its update
    /// is asked about.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub merged: Vec<MergedFile>,
    /// Its parts, each a folder next to `Mod.toml` (`[[part]]` tables, written last).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub part: Vec<Part>,
    /// How the user sorted its archive's files; none: as Stroma found them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    /// The files the user edited or added (`[[edited]]` tables): an update doesn't simply replace them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub edited: Vec<Edited>,
    /// What the user moved, renamed or deleted in it, in that order (`[[moved]]` tables): an update does it again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<Moved>,
    /// The answers its FOMOD installer was given (`[[fomod]]` tables), for its next version and Change Options....
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fomod: Vec<fomod::Answer>,
    /// What its Nexus page lists as required (`[[requirement]]` tables), as Nexus last said.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requirement: Vec<Requirement>,
    /// It holds `ReShade`, which Stroma installed and keeps up to date (`crate::reshade`): its DLL here, and which build.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reshade: Option<crate::reshade::InMod>,
    /// What of the other mods a tool made it with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_with: Option<MadeWith>,
}

/// A file merged into a mod, by its page and number on Nexus Mods (0: not from there).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct MergedFile {
    /// The page's id.
    pub nexus_id: u64,
    /// The file's id.
    pub nexus_file_id: u64,
}

/// Something a mod's Nexus page lists as required: another page of the game's, a page elsewhere, or a DLC.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Requirement {
    /// Its name, as the page lists it.
    pub name: String,
    /// The page on Nexus Mods (the same game's), when it is one: only these are checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nexus_id: Option<u64>,
    /// Its address, when it is outside Nexus Mods.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// What the author says about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// A DLC of the game.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dlc: bool,
    /// A program whose work Stroma does itself (another mod manager, an ASI loader).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_stroma: bool,
    /// One of many its page lists, which nobody needs all of ([`one_of_many`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub of_many: bool,
}

/// Marks what a page called `page` lists for those who have it, not as needed by everyone: the mods a patch collection has
/// patches for, or a list so long that nobody needs all of it. What is noted as required stays so, as does the mod the
/// page is an addition to ("Cities of the North - Patch Collection").
pub fn one_of_many(page: &str, listed: &mut [Requirement]) {
    const PATCHES: [&str; 5] = ["patches", "patch collection", "patch hub", "patch compendium", "patch emporium"];
    const NEEDS: [&str; 5] = ["requir", "mandatory", "must", "necess", "needed"];
    let page = page.to_lowercase();
    let mods = listed.iter().filter(|r| !r.dlc).count();
    if mods < 4 || (mods < 15 && !PATCHES.iter().any(|p| page.contains(p))) {
        return;
    }
    for one in listed.iter_mut().filter(|r| !r.dlc) {
        let note = one.notes.as_deref().unwrap_or_default().to_lowercase();
        let name = one.name.trim().to_lowercase();
        one.of_many = !NEEDS.iter().any(|n| note.contains(n)) && (name.is_empty() || !page.starts_with(&name));
    }
}

impl Requirement {
    /// Whether its author's note says that not everyone needs it: "Optional - for better logging", "RECOMMENDED",
    /// "required only if you want to use the poses in AMM", "Pick one", "or Nemesis", "for VR version". Pages list such
    /// mods with the required ones. (The words are those of the 900 notes on the most endorsed mods' pages of Stroma's
    /// games, 2026-12-25. "Required for the MCM to work" counts as required: when in doubt it is.)
    pub fn optional(&self) -> bool {
        const SAYS: [&str; 42] = [
            // (it can be left out)
            "optional",
            "recommend",
            "suggest",
            "advised",
            "soft req",
            "not required",
            "not a requirement",
            "not a hard",
            "not needed",
            "not mandatory",
            "functions without",
            "works without",
            "need it unless",
            "need this unless",
            "no need for",
            "may or may not",
            // (some need it)
            "if you",
            "if u ",
            "if using",
            "if this",
            "if the",
            "needed if",
            "required if",
            "this if",
            "only for",
            "only if",
            "only when",
            "only needed",
            "only users",
            "needed only",
            "for users",
            "for mod makers",
            "compatibility",
            "inbuil",
            // (one of several does)
            "alternative",
            "pick one",
            "choose one",
            "only one",
            "one of ",
            "one or the other",
            "this or ",
            "or nemesis",
        ];
        // (what happens without it is no condition: "the game will crash if you don't have this")
        const WITHOUT: [&str; 9] = [
            "if you don't have",
            "if you dont have",
            "if you do not have",
            "if you don't install",
            "if you dont install",
            "if you do not install",
            "if this isn't installed",
            "if this is not installed",
            "if this is missing",
        ];
        const MUST: [&str; 4] = ["mandatory", "hard req", "must have", "essential"];
        // (one edition of the mod: "for the UV version", not "for the latest version")
        const EVERY: [&str; 16] = [
            "latest",
            "current",
            "new",
            "game",
            "your",
            "all",
            "any",
            "supported",
            "ae",
            "se",
            "sse",
            "special",
            "anniversary",
            "flat",
            "pancake",
            "normal",
        ];
        self.of_many
            || self.notes.as_deref().is_some_and(|n| {
                let n = n.to_lowercase().replace('\u{2019}', "'");
                let n = WITHOUT.iter().fold(n, |n, without| n.replace(without, "if missing"));
                let must = MUST.iter().any(|must| n.trim_start().starts_with(must));
                let words: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
                let is_for = |what: &str| words.contains(&"for") && words.contains(&what);
                let edition = match words[..] {
                    [.., which, "version" | "versions" | "edition" | "addon"] => {
                        is_for(which) && !EVERY.contains(&which)
                    }
                    _ => false,
                };
                // (a patch for another mod, not "for all patches", nor the game's "patch 2.3")
                let patch = !must
                    && words.iter().enumerate().any(|(i, word)| {
                        let number =
                            words.get(i + 1).is_some_and(|next| next.starts_with(|c: char| c.is_ascii_digit()));
                        matches!(*word, "patch" | "patches") && !number && (i == 0 || words[i - 1] != "all")
                    });
                let says = SAYS.iter().any(|s| n.contains(s));
                n.trim_start().starts_with("or ") || says || is_for("vr") || edition || patch
            })
    }

    /// Recognises it, as pages also name mods by an address: one of `domain`'s pages on Nexus Mods, a mod the game's
    /// `plugin` knows by its own site, or a program whose work Stroma does.
    pub fn recognised(mut self, domain: &str, plugin: Option<&dyn stroma_game_api::GamePlugin>) -> Self {
        let needs = plugin.and_then(stroma_game_api::GamePlugin::needs);
        if let Some(url) = self.url.as_deref().map(str::to_ascii_lowercase) {
            let known = || needs?.elsewhere.iter().find(|(site, _)| url.contains(site.as_str())).map(|(_, id)| *id);
            self.nexus_id = self.nexus_id.or_else(|| page_in(&url, domain)).or_else(known);
            // (Stroma's folder DLL loads ASI mods itself)
            let loads_asi =
                plugin.and_then(stroma_game_api::GamePlugin::folder_dll).is_some_and(|dll| dll.asi_exe.is_some());
            self.by_stroma = loads_asi && url.contains("/ultimate-asi-loader");
        }
        self.by_stroma |= self.nexus_id.is_some_and(|id| needs.is_some_and(|n| n.by_stroma.contains(&id)));
        self
    }
}

/// The number of the page of `domain`'s that `url` (lower case) opens on Nexus Mods.
fn page_in(url: &str, domain: &str) -> Option<u64> {
    let (_, path) = url.split_once("nexusmods.com/")?;
    let id = path.strip_prefix(domain)?.strip_prefix("/mods/")?;
    id[..id.find(|c: char| !c.is_ascii_digit()).unwrap_or(id.len())].parse().ok().filter(|&id| id > 0)
}

/// A file of the mod the user edited (`mod_texts.rs`) or put there (`mod_changes.rs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Edited {
    /// Its path in the mod.
    pub file: String,
    /// The SHA-256 of the mod's own version of it (empty: the mod has none, it is the user's).
    pub original: String,
}

impl Edited {
    /// Whether the mod's author has no such file.
    pub fn is_new(&self) -> bool {
        self.original.is_empty()
    }
}

/// A file or folder of the mod the user moved, renamed or deleted (`mod_changes.rs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Moved {
    /// Its path in the mod before.
    pub from: String,
    /// Its path after (none: deleted).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// A mod's updates as its menu sets them (VS Code's Auto Update, and Stroma's Ignore Updates).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Updates {
    /// Installed when found (a Premium account: free ones need the file's page).
    Auto,
    /// Not shown until turned off again.
    Ignore,
}

/// What the user said about files that could be a mod's update (`nexus/files.rs` `update_for`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct UpdateAnswers {
    /// The file that is its update, by its id on Nexus Mods. Goes once the mod is updated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update: Option<u64>,
    /// The files that are something else (kept when it is updated).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub different: Vec<DifferentFile>,
}

/// A file of the mod's page that isn't its update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct DifferentFile {
    /// Its id on Nexus Mods.
    pub file: u64,
    /// The group Nexus keeps its versions in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u64>,
    /// When it was uploaded, in seconds since 1970: only a later file is asked about again.
    pub date: u64,
    /// The page still offered the installed file: once it doesn't, the answer could be another one.
    pub installed_offered: bool,
}

impl UpdateAnswers {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Where a tool mod's files go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolFiles {
    /// Into the game's folder as its layout says, as any mod's (a tool that must sit beside the game).
    Game,
    /// Nowhere: it runs from its own folder, and the game gets none of them.
    Own,
}

// (a mod's parts come from its game's plugin, which lays the archive out: the types are the plugin interface's)
pub use stroma_game_api::{Part, Parts, PartsKind, Relations};

/// What a profile may choose of a mod's [`Parts`]: Stroma's own rules, on the plugin interface's type.
pub trait PartsChoice {
    /// What a profile uses when it hasn't chosen: every module (of a set the first), or the first variant.
    fn default_choice(&self) -> Choice;
    /// `choice` checked against these parts, in their order, required modules on and of a set only the first: a part
    /// that isn't one of them, or a choice of the other kind, is refused.
    ///
    /// # Errors
    /// A part that isn't one of them, or a choice of the other kind.
    fn check(&self, choice: Choice) -> Result<Choice>;
    /// What a profile's `choice` comes to: checked, or the default when there is none or it no longer fits.
    fn resolve(&self, choice: Option<&Choice>) -> Choice;
}

/// The modules of `list` that are `on`, of each set ([`Part::one_of`]) only the first.
fn on_of(list: &[Part], on: impl Fn(&Part) -> bool) -> Vec<String> {
    let mut sets: Vec<&str> = Vec::new();
    let mut all = Vec::new();
    for part in list.iter().filter(|part| on(part)) {
        if let Some(set) = part.one_of.as_deref() {
            if sets.contains(&set) {
                continue;
            }
            sets.push(set);
        }
        all.push(part.folder.clone());
    }
    all
}

impl PartsChoice for Parts {
    fn default_choice(&self) -> Choice {
        match self.kind {
            PartsKind::Modules => Choice::Modules(on_of(&self.list, |_| true)),
            PartsKind::Variants => Choice::Variant(self.list.first().map_or_default(|p| p.folder.clone())),
        }
    }

    fn check(&self, choice: Choice) -> Result<Choice> {
        let known = |folder: &str| self.list.iter().find(|p| p.folder.eq_ignore_ascii_case(folder));
        match (self.kind, choice) {
            (PartsKind::Modules, Choice::Modules(on)) => {
                if let Some(bad) = on.iter().find(|f| known(f).is_none()) {
                    return Err(Error::not_found("module", bad));
                }
                let is_on = |p: &Part| p.required || on.iter().any(|f| f.eq_ignore_ascii_case(&p.folder));
                Ok(Choice::Modules(on_of(&self.list, is_on)))
            }
            (PartsKind::Variants, Choice::Variant(v)) => {
                known(&v).map(|p| Choice::Variant(p.folder.clone())).ok_or_else(|| Error::not_found("variant", &v))
            }
            (PartsKind::Modules, Choice::Variant(v)) => Err(Error::refused("Variant", v, "the mod has modules")),
            (PartsKind::Variants, Choice::Modules(_)) => {
                Err(Error::refused("Modules", String::new(), "the mod has variants"))
            }
        }
    }

    fn resolve(&self, choice: Option<&Choice>) -> Choice {
        choice.and_then(|c| self.check(c.clone()).ok()).unwrap_or_else(|| self.default_choice())
    }
}

impl ModInfo {
    /// Its parts, if it has any.
    pub fn parts(&self) -> Option<Parts> {
        self.parts.filter(|_| !self.part.is_empty()).map(|kind| Parts { kind, list: self.part.clone() })
    }

    /// Gives it `parts` (or none).
    pub fn set_parts(&mut self, parts: Option<Parts>) {
        (self.parts, self.part) = parts.map_or((None, Vec::new()), |p| (Some(p.kind), p.list));
    }
}

impl Document for ModInfo {
    const HEADER: &'static str =
        "What Stroma knows about this mod. You can edit it while Stroma is closed; every line is optional.
The mod's own files sit next to this one, as the game will see them; a mod with parts (modules or variants) has
each part's files in its own folder, and the profiles say which parts are used.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("version", "The mod's version, as its author writes it."),
        ("author", "Who made it."),
        ("description", "What it does, in its author's words."),
        ("nexus-id", "The mod's page on Nexus Mods: the number in its address (nexusmods.com/<game>/mods/<number>)."),
        ("nexus-file-id", "The file it was installed from, on that page (its id there)."),
        ("picture", "Its picture, from its Nexus Mods page: a file next to this one."),
        ("source", "The archive it was installed from, where it was then (Stroma leaves archives where they are)."),
        ("imported-from", "The other mod manager's folder it was copied from: another import doesn't copy it again."),
        ("to-restore", "Its files are still to come after a Lite backup was restored; its name in that backup."),
        ("page", "Its page, when that isn't on Nexus Mods."),
        ("from-game", "It was in the game's own folder, as these files and folders: Move Back to the Game puts it there again."),
        ("installed", "When it was installed."),
        ("needs-dlc", "Its author says it needs the game's DLC (true): without the DLC, Stroma leaves it out."),
        (
            "updates",
            "When its Nexus Mods page has a newer file: \"auto\" installs it (Premium accounts), \"ignore\" doesn't show it.\n\
             Left out: the update shows, to install when you choose.",
        ),
        ("notes", "Your own notes on it, as the mod list and the mod's window show them; an update keeps them."),
        (
            "tool",
            "It is a tool, a program you run rather than files for the game: \"game\" puts its files into the game's folder\n\
             as its layout says (a tool that must sit beside the game), \"own\" leaves them in this folder, where it runs\n\
             from. Left out: an ordinary mod. An update keeps it.",
        ),
        (
            "ignored-requirements",
            "The Nexus Mods pages among its requirements that you said not to warn about (their numbers); an update keeps\n\
             them.",
        ),
        (
            "parts",
            "\"modules\": each part below is switched on and off by itself (in the mod list, per profile; a required one stays\n\
             on). \"variants\": the parts replace each other, and each profile uses one.",
        ),
        (
            "merged",
            "Another file that was merged into this mod in Mod Organizer 2: its page and number on Nexus Mods (0: not from\n\
             there). Stroma asks before one file takes the whole mod's place.",
        ),
        ("part", "A part: its folder next to this file, what it does, whether it is required, the set it is in,\n\
             when only one of several can be on (one-of), and whether it needs the game's DLC (needs-dlc)."),
        (
            "ignored-relations",
            "The mods named below that you chose not to be told about (Ignore Requirements in its menu).",
        ),
        (
            "relations",
            "What its author says about other mods, by their titles: what it is called itself (titles), the mods it is an\n\
             add-on of (needs: without them, Stroma leaves it out), those it goes below (after) or above (before), and\n\
             those it doesn't work with (conflicts).",
        ),
        (
            "update-answers",
            "What you said about newer files of its page, where Nexus Mods doesn't link them: the one that is its update\n\
             (update), and those that are a different file (different). Ask Again in its menu takes it back.",
        ),
        (
            "made-with",
            "The tool that made it, and a checksum of what it used of each mod: once one is different, Stroma says that this\n\
             may be outdated.",
        ),
        (
            "layout",
            "How you sorted the files of its archive, for the next version: the folder whose contents go into the game's\n\
             (\"*\": the one folder around everything), what is left out, and what is put elsewhere.",
        ),
        (
            "edited",
            "A file you edited in Stroma, with the checksum of the mod's own version: an update keeps your file, or asks\n\
             when its author changed it too.",
        ),
        (
            "fomod",
            "What you chose in the mod's installer: in each step's group, the options picked. Its next version installs\n\
             with them when it asks the same; Change Options... in its menu asks again.",
        ),
        (
            "requirement",
            "What its Nexus Mods page lists as required, as Nexus last said (read again with its page): a page of the\n\
             game's (its number), a page elsewhere (its address) or a DLC. The mod list warns when one of the game's pages\n\
             isn't installed or is switched off.",
        ),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_needs_all_of_a_long_list_or_what_patches_are_for() {
        let list = |count: usize| -> Vec<Requirement> {
            let one = |i| Requirement { name: format!("Mod {i}"), nexus_id: Some(i), ..Requirement::default() };
            (1..=count as u64).map(one).collect()
        };
        let optional = |page: &str, mut listed: Vec<Requirement>| {
            one_of_many(page, &mut listed);
            listed.iter().filter(|r| r.optional()).count()
        };
        assert_eq!(optional("A Mod", list(14)), 0);
        assert_eq!(optional("A Shop", list(15)), 15);
        assert_eq!(optional("Mod 1 - Patch Collection", list(5)), 4, "but for the mod it is a collection for");
        assert_eq!(optional("Mod 1 - Mod 2 Patches", list(2)), 0);
        let mut noted = list(20);
        noted[0].notes = Some("Hard requirement".into());
        assert_eq!(optional("Patches", noted), 19);
    }

    #[test]
    fn of_a_set_of_modules_one_is_on() {
        let part = |folder: &str, set: Option<&str>| Part {
            folder: folder.into(),
            description: None,
            required: false,
            one_of: set.map(str::to_owned),
            needs_dlc: false,
        };
        let list =
            vec![part("c25", Some("cost")), part("c50", Some("cost")), part("x2", Some("regen")), part("ui", None)];
        let parts = Parts { kind: PartsKind::Modules, list };
        let on = |names: &[&str]| Choice::Modules(names.iter().map(|name| (*name).to_owned()).collect());
        assert_eq!(parts.default_choice(), on(&["c25", "x2", "ui"]));
        assert_eq!(parts.check(on(&["c50"])).unwrap(), on(&["c50"]), "none of a set may be on");
        assert_eq!(parts.check(on(&["ui", "c50", "c25"])).unwrap(), on(&["c25", "ui"]));
    }

    #[test]
    fn a_requirement_is_optional_when_its_note_says_so() {
        let noted = |note: &str| Requirement { notes: Some(note.into()), ..Requirement::default() };
        for note in [
            "Optional - for better logging.",
            "RECOMMENDED - this mod has saved me hours",
            "Recommended not required :)",
            "required only if you want to use the poses in AMM",
            "Mandatory, if you want to get my clothes mods with cet codes",
            "Pick one",
            "or Nemesis or Pandora. This is required for animations added by other mods.",
            "MANDATORY (For VR)",
            "SOFT REQ - only for JUDY body rig (Dont need this it if u use BODY MOD 2.0)",
            "This or one of the other body mods.",
            "Required for the UV version.",
            "Required for one of the patches",
            "Patch for Ryn's Azura's Shrine",
            "Patch available.",
            "Needed if you don't have CBBE",
            "Needed if the patch is choosen during installation",
        ] {
            assert!(noted(note).optional(), "{note}");
        }
        for note in [
            "Version 1.5.0+ REQUIRED.",
            "Required for UV4",
            "Required for the MCM to work",
            "You don't need the scripts. Only skeletons are required.",
            "Required for all patches",
            "Use a version compatible with patch 2.5.",
            "Get the one for the latest version",
            "for your game version",
            "MANDATORY, the game will crash if you don't have this",
            "Numerals Get Commas won\u{2019}t have an effect if you don\u{2019}t have Redscript installed.",
            "Mandatory. Load it before the patches",
            "For Skyrim Special Edition",
            "",
        ] {
            assert!(!noted(note).optional(), "{note}");
        }
        assert!(!Requirement::default().optional());
    }

    #[test]
    fn a_requirement_named_by_an_address_is_recognised() {
        let skyrim = crate::plugins::for_steam(489_830);
        let at = |url: &str| {
            let r = Requirement { name: "X".into(), url: Some(url.into()), ..Requirement::default() };
            r.recognised("skyrimspecialedition", skyrim)
        };
        assert_eq!(at("https://www.nexusmods.com/skyrimspecialedition/mods/33746?tab=files").nexus_id, Some(33746));
        assert_eq!(at("http://skse64.silverlock.org/").nexus_id, Some(30379));
        for other in ["https://www.nexusmods.com/skyrim/mods/1", "https://enbdev.com", "https://www.nexusmods.com/"] {
            assert_eq!(at(other).nexus_id, None, "{other}");
        }
        let asi = "https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases";
        assert!(!at(asi).by_stroma, "Skyrim has no folder DLL");
        let crimson: Option<&dyn stroma_game_api::GamePlugin> = Some(&stroma_crimson_desert::PLUGIN);
        let of = |r: Requirement| r.recognised("crimsondesert", crimson).by_stroma;
        assert!(of(Requirement { url: Some(asi.into()), ..Requirement::default() }));
        assert!(of(Requirement { nexus_id: Some(633), ..Requirement::default() }), "DMM");
        assert!(!of(Requirement { nexus_id: Some(5), ..Requirement::default() }));
    }

    #[test]
    fn round_trip_with_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        assert_eq!(ModInfo::read_or_default(&path), ModInfo::default());
        let info = ModInfo {
            version: Some("0.7.1".into()),
            author: Some("Strahlimeier".into()),
            description: None,
            nexus_id: Some(4029),
            nexus_file_id: Some(21000),
            picture: None,
            source: Some("OutfitManager-0.7.1.zip".into()),
            imported_from: None,
            to_restore: None,
            page: None,
            reshade: Some(crate::reshade::InMod { file: r"bin\dxgi.dll".into(), build: crate::reshade::Build::Addon }),
            from_game: Vec::new(),
            installed: Some("2026-11-14T12:00:00Z".parse().unwrap()),
            needs_dlc: true,
            ignored_relations: vec!["Old Bags".into()],
            relations: Relations {
                titles: vec!["Bags".into()],
                needs: vec!["Old Bags".into()],
                ..Relations::default()
            },
            update_answers: UpdateAnswers {
                update: Some(9),
                different: vec![DifferentFile {
                    file: 8,
                    group: Some(3),
                    date: 1_700_000_000,
                    installed_offered: true,
                }],
            },
            parts: Some(PartsKind::Modules),
            updates: Some(Updates::Auto),
            notes: Some("F10 opens it\nhttps://example.com".into()),
            tool: Some(ToolFiles::Own),
            ignored_requirements: vec![7],
            merged: vec![MergedFile { nexus_id: 4029, nexus_file_id: 20999 }],
            part: vec![
                Part {
                    folder: "Main (required)".into(),
                    description: Some("Shared".into()),
                    required: true,
                    one_of: None,
                    needs_dlc: false,
                },
                Part { folder: "Kliff".into(), description: None, required: false, one_of: None, needs_dlc: false },
            ],
            layout: Some(Layout { without: vec!["*\\docs".into()], ..Layout::of("*\\Black".into()) }),
            edited: vec![Edited { file: "bin64\\a.ini".into(), original: "00ff".into() }],
            moved: vec![
                Moved { from: "b.ini".into(), to: Some("c.ini".into()) },
                Moved { from: "d.ini".into(), to: None },
            ],
            fomod: vec![fomod::Answer { step: "Look".into(), group: "Colour".into(), chosen: vec!["Gold".into()] }],
            made_with: Some(MadeWith {
                tool: "BodySlide".into(),
                mods: [("A Body".to_owned(), "1f".to_owned())].into(),
            }),
            requirement: vec![
                Requirement { name: "Shared Lib".into(), nexus_id: Some(7), ..Requirement::default() },
                Requirement { name: "Expansion".into(), dlc: true, ..Requirement::default() },
            ],
        };
        info.write(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# The mod's version") && text.contains("nexus-id = 4029"), "{text}");
        assert!(text.contains("updates = \"auto\"") && text.contains("tool = \"own\""), "{text}");
        assert!(text.contains("[reshade]\nfile = 'bin\\dxgi.dll'\nbuild = \"addon\""), "{text}");
        assert!(text.contains("[made-with]\nmade-by = \"BodySlide\""), "{text}");
        assert!(
            text.contains("# Another file that was merged") && text.contains("[[merged]]\nnexus-id = 4029"),
            "{text}"
        );
        assert!(text.contains("# A part: its folder") && text.contains("[[part]]\nfolder = \"Kliff\""), "{text}");
        assert!(text.contains("ignored-requirements = [7]") && text.contains("[[requirement]]"), "{text}");
        assert_eq!(ModInfo::read(&path).unwrap(), Some(info));
    }
}
