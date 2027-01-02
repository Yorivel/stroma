//! Finding the mod that causes a problem (#116, #126): the game is started with some of a profile's mods left out, the user
//! says whether the problem is still there, and each answer halves the mods it can be, as VS Code's Extension Bisect does
//! with extensions.
//!
//! Nothing of the profile changes meanwhile: the mods are left out of the launch only, so its list is as it was at any
//! moment, also when the search is broken off or Stroma ends. What is kept ([`FaultSearch`]) is the mods that were on, what
//! each needs, and the answers; everything else follows from these ([`FaultSearch::now`]), so an answer can be taken back.
//!
//! - The first start is without any mod: when the problem is there too, it isn't one of the mods.
//! - A mod is never left in without the ones it needs: leaving one out also leaves out all that need it. So those that need
//!   others are tried first, and mods that need each other count as one.
//! - What nobody says is guessed from files: the mods with loaders and libraries ([`needs`]) stay in longest. Otherwise a problem
//!   that goes away because a mod didn't load would be blamed on the library.
//! - Mods that are no longer suspected stay in, as the problem may need them too.
//! - Each start plays copies of the saves and settings, made new each time ([`for_launch`]): a save loaded without its mods and
//!   saved again would be damaged, and what one start changes must not count in the next.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stroma_game_api::GamePlugin;

use super::load_order::{Entry, LoadOrder};
use super::mod_info::ModInfo;
use super::relations::Listed;
use super::GameSetup;
use crate::error::{io, Error, Result};
use crate::files::{same_name, Document, FolderName};
use crate::{plugin_files, profile_folders, session};

/// Its file in the profile's folder, there as long as the search goes on.
const FILE: &str = "Fault Search.toml";
/// The folder in `Generated\` that its starts play as their profile's: copies of the saves and settings.
const STAND_IN: &str = "Fault Search";

/// A search as it is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct FaultSearch {
    /// The mods that were on when it began, in the load order's order.
    mods: Vec<String>,
    /// Whether the problem was still there, for each start so far.
    answers: Vec<bool>,
    /// The game was started for the next answer.
    played: bool,
    /// The mods of `mods` that each needs.
    needs: BTreeMap<String, Vec<String>>,
}

impl Document for FaultSearch {
    const HEADER: &'static str = "The search for the mod that causes a problem (Find the Faulty Mod in Stroma): this profile's mods that were on, and
the answers so far. The profile itself doesn't change meanwhile. Delete this file to end the search.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("mods", "The mods that were on when it began."),
        ("answers", "Whether the problem was still there, for each start so far; the first was without any mod."),
        ("played", "Whether the game was started for the next answer."),
        ("needs", "What each mod needs: it is left out together with that."),
    ];
}

/// Where a search is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    /// How many answers there are.
    pub answered: usize,
    /// How many more it takes at most.
    pub left: usize,
    /// The game was started for the next answer.
    pub played: bool,
    /// The mods it can still be.
    pub suspects: Vec<String>,
    /// The mods the next start leaves out; none once it is over.
    pub out: Vec<String>,
    /// What it came to.
    pub outcome: Option<Outcome>,
}

/// What a search came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// The problem is there without any mod.
    NoMod,
    /// It is the mod, or the mods that need each other, that is still suspected.
    Found,
}

impl FaultSearch {
    /// A search among the `mods` that are on; `needs` names what each needs, which may name others too.
    pub fn begin(mods: Vec<String>, mut needs: BTreeMap<String, Vec<String>>) -> Self {
        needs.retain(|name, others| {
            others.retain(|other| other != name && mods.contains(other));
            !others.is_empty() && mods.contains(name)
        });
        Self { mods, needs, ..Self::default() }
    }

    /// The search in the profile at `profile` (its folder), if there is one.
    pub fn load(profile: &Path) -> Result<Option<Self>> {
        Self::read(&profile.join(FILE))
    }

    pub fn save(&self, profile: &Path) -> Result<()> {
        self.write(&profile.join(FILE))
    }

    /// Ends the search of the profile at `profile`, and removes the copies its starts played.
    pub fn end(setup: &GameSetup, profile: &Path) -> Result<()> {
        let stand_in = stand_in_of(setup);
        crate::files::missing_ok(std::fs::remove_dir_all(&stand_in)).map_err(io("remove", &stand_in))?;
        let file = profile.join(FILE);
        crate::files::missing_ok(std::fs::remove_file(&file)).map(drop).map_err(io("delete", &file))
    }

    /// The mod `old` is called `new` now: the search in the profile at `profile` goes on with it.
    pub fn rename_mod(profile: &Path, old: &str, new: &FolderName) -> Result<()> {
        let Some(mut search) = Self::load(profile)? else { return Ok(()) };
        let rename = |name: &mut String| {
            if same_name(name, old) {
                new.as_str().clone_into(name);
            }
        };
        search.mods.iter_mut().for_each(rename);
        search.needs = std::mem::take(&mut search.needs)
            .into_iter()
            .map(|(mut name, mut others)| {
                rename(&mut name);
                others.iter_mut().for_each(rename);
                (name, others)
            })
            .collect();
        search.save(profile)
    }

    /// Whether the mods that are on in `order` are still those it began with. Their order doesn't matter.
    pub fn is_of(&self, order: &LoadOrder) -> bool {
        let on: BTreeSet<&str> = on(order).collect();
        on == self.mods.iter().map(String::as_str).collect()
    }

    /// Takes in whether the problem `is_there` with the mods of the last start; nothing once it is over.
    pub fn answer(&mut self, is_there: bool) {
        if self.now().outcome.is_none() {
            self.answers.push(is_there);
            self.played = false;
        }
    }

    /// Takes the last answer back; its start counts as played, so it can be answered again.
    pub fn take_back(&mut self) {
        self.played = self.answers.pop().is_some();
    }

    /// Where it is, from the answers so far.
    pub fn now(&self) -> Now {
        let mut suspects = self.groups();
        for (at, &is_there) in self.answers.iter().enumerate() {
            if at == 0 {
                if is_there {
                    return self.over(Outcome::NoMod, &[]);
                }
                continue;
            }
            let rest = suspects.split_off(half(&suspects));
            if is_there {
                suspects = rest;
            }
        }
        if !self.answers.is_empty() && suspects.len() <= 1 {
            return self.over(Outcome::Found, &suspects.concat());
        }
        let (out, left) = if self.answers.is_empty() {
            (self.mods.clone(), 1 + halvings(suspects.len()))
        } else {
            (self.with_all_that_need(&suspects[..half(&suspects)].concat()), halvings(suspects.len()))
        };
        let suspects = self.in_order(&suspects.concat());
        Now { answered: self.answers.len(), left, played: self.played, suspects, out, outcome: None }
    }

    fn over(&self, outcome: Outcome, suspects: &[&str]) -> Now {
        Now {
            answered: self.answers.len(),
            left: 0,
            played: false,
            suspects: self.in_order(suspects),
            out: Vec::new(),
            outcome: Some(outcome),
        }
    }

    /// `names` in the load order's order.
    fn in_order(&self, names: &[&str]) -> Vec<String> {
        let names: BTreeSet<&str> = names.iter().copied().collect();
        self.mods.iter().filter(|name| names.contains(name.as_str())).cloned().collect()
    }

    /// All that `name` needs, and what these need; itself only when one of them needs it.
    fn all_needed(&self, name: &str) -> BTreeSet<&str> {
        let mut found = BTreeSet::new();
        let mut next: Vec<&str> = vec![name];
        while let Some(one) = next.pop() {
            for other in self.needs.get(one).into_iter().flatten() {
                if found.insert(other.as_str()) {
                    next.push(other);
                }
            }
        }
        found
    }

    /// `names` and every mod that needs one of them.
    fn with_all_that_need(&self, names: &[&str]) -> Vec<String> {
        let is_out =
            |name: &str| names.contains(&name) || self.all_needed(name).iter().any(|needed| names.contains(needed));
        self.mods.iter().filter(|name| is_out(name)).cloned().collect()
    }

    /// The mods, those that need each other as one, and each before all it needs.
    fn groups(&self) -> Vec<Vec<&str>> {
        let needed: BTreeMap<&str, BTreeSet<&str>> =
            self.mods.iter().map(|name| (name.as_str(), self.all_needed(name))).collect();
        let mut groups: Vec<Vec<&str>> = Vec::new();
        for name in self.mods.iter().map(String::as_str) {
            let own = &needed[name];
            // (each needs the other: a circle)
            match groups.iter_mut().find(|group| own.contains(group[0]) && needed[group[0]].contains(name)) {
                Some(group) => group.push(name),
                None => groups.push(vec![name]),
            }
        }
        // (what a mod needs always needs fewer than the mod itself, unless they are one group)
        groups.sort_by_key(|group| std::cmp::Reverse(needed[group[0]].len()));
        groups
    }
}

/// The folder that stands in for the profile's in the starts of a search.
pub fn stand_in_of(setup: &GameSetup) -> PathBuf {
    setup.generated_dir().join(STAND_IN)
}

/// What the next start of the search in the profile at `profile` plays: `order` without the mods it leaves out, and the folder
/// that stands in for the profile's.
pub fn for_launch(
    setup: &GameSetup,
    plugin: &dyn GamePlugin,
    profile: &Path,
    mut order: LoadOrder,
) -> Result<(LoadOrder, PathBuf)> {
    let refused = |why: &str| Error::refused("Search", "for the faulty mod", why);
    let search = FaultSearch::load(profile)?.ok_or_else(|| refused("it has ended"))?;
    if !search.is_of(&order) {
        return Err(refused("the mods that are on aren't those it began with: begin it again"));
    }
    for name in search.now().out {
        order.set_enabled(&name, false)?;
    }
    let stand_in = stand_in_of(setup);
    profile_folders::stand_in(plugin, profile, &stand_in)?;
    copy_reshade(profile, &stand_in)?;
    Ok((order, stand_in))
}

/// Gives the stand-in the profile's `ReShade` settings and presets, if it has some: the game looks as it does when played, and
/// a fault that comes with a preset is there to be found.
fn copy_reshade(profile: &Path, stand_in: &Path) -> Result<()> {
    let of = |profile: &Path| profile.join(crate::reshade::presets::FOLDER);
    if of(profile).is_dir() {
        crate::files::copy_dir(&of(profile), &of(stand_in))
    } else {
        Ok(())
    }
}

/// The start of the search in the profile at `profile` was played: it can be answered now.
pub fn played(profile: &Path) -> Result<()> {
    let Some(mut search) = FaultSearch::load(profile)? else { return Ok(()) };
    search.played = true;
    search.save(profile)
}

/// What each mod that is on in `order` needs of the others that are: the mods its author names, those its Nexus page lists
/// as required (`page_of`: a mod's own page), those with the masters of its plugins, and those that others build on
/// ([`GamePlugin::is_foundation`]), which all but these need.
pub fn needs(
    setup: &GameSetup,
    order: &LoadOrder,
    game: &Path,
    plugin: &dyn GamePlugin,
    page_of: impl Fn(&str, &ModInfo) -> Option<u64>,
) -> Result<BTreeMap<String, Vec<String>>> {
    let mut needs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut add = |name: &str, other: &str| {
        needs.entry(name.to_owned()).or_default().insert(other.to_owned());
    };
    let infos: Vec<(&FolderName, ModInfo)> = (order.entries.iter())
        .filter_map(|entry| match entry {
            Entry::Mod { name, enabled: true, .. } => Some((name, setup.mod_info(name))),
            _ => None,
        })
        .collect();
    let pages: Vec<(Option<u64>, &str)> =
        infos.iter().map(|(name, info)| (page_of(name, info), name.as_str())).collect();
    let mods: Vec<Listed> =
        infos.iter().map(|(name, info)| Listed { name: name.as_str(), enabled: true, on: true, info }).collect();
    for one in &mods {
        for title in &one.info.relations.needs {
            mods.iter().filter(|other| other.is_called(title)).for_each(|other| add(one.name, other.name));
        }
        for page in one.info.requirement.iter().filter(|r| !r.optional()).filter_map(|r| r.nexus_id) {
            pages.iter().filter(|(of, _)| *of == Some(page)).for_each(|(_, other)| add(one.name, other));
        }
    }

    let (index, layers) = session::compile(setup, order, game, Some(plugin))?;
    if let Some(files) = plugin.plugin_files() {
        let found = plugin_files::found(files, game, &index, &layers)?;
        for one in &found {
            let (Some(owner), Ok(header)) = (&one.owner, plugin_files::Header::read(&one.file)) else { continue };
            for master in found.iter().filter(|other| header.masters.iter().any(|m| same_name(m, &other.name))) {
                master.owner.iter().for_each(|other| add(owner, other));
            }
        }
    }
    let foundations: BTreeSet<&str> = (index.files())
        .filter(|file| plugin.is_foundation(&file.path))
        .map(|file| session::owner(&layers[file.winner]))
        .collect();
    for one in mods.iter().filter(|one| !foundations.contains(one.name)) {
        for other in &foundations {
            add(one.name, other);
        }
    }
    Ok(needs.into_iter().map(|(name, others)| (name, others.into_iter().collect())).collect())
}

/// The mods of `order` that are on.
pub fn on(order: &LoadOrder) -> impl Iterator<Item = &str> {
    order.entries.iter().filter_map(|entry| match entry {
        Entry::Mod { name, enabled: true, .. } => Some(name.as_str()),
        _ => None,
    })
}

/// How many of the `groups` (more than one) come first when they are halved by their mods: at least one, never all.
fn half(groups: &[Vec<&str>]) -> usize {
    let all: usize = groups.iter().map(Vec::len).sum();
    let mut before = 0;
    let first = groups.iter().take_while(|group| {
        before += group.len();
        before * 2 <= all
    });
    first.count().clamp(1, groups.len().saturating_sub(1).max(1))
}

/// How often `count` things are halved until one is left.
fn halvings(count: usize) -> usize {
    count.max(1).next_power_of_two().trailing_zeros() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(count: usize) -> Vec<String> {
        (0..count).map(|i| format!("Mod {i}")).collect()
    }

    fn needs(pairs: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
        pairs.iter().map(|(name, all)| ((*name).to_owned(), all.iter().map(|&n| n.to_owned()).collect())).collect()
    }

    /// Goes through the search of the mod `fault`, whose problem is there whenever it is in; checks each start on the way.
    fn goes_to(mut search: FaultSearch, fault: &str) -> Now {
        let most = search.now().left;
        loop {
            let now = search.now();
            assert!(now.answered + now.left <= most, "it takes no longer than it said");
            if now.outcome.is_some() {
                return now;
            }
            assert!(now.suspects.iter().any(|name| name == fault), "never let off");
            assert!(now.answered == 0 || now.suspects.iter().any(|name| !now.out.contains(name)), "one stays in");
            for name in search.mods.iter().filter(|name| !now.out.contains(name)) {
                let missing = search.needs.get(name).into_iter().flatten().find(|needed| now.out.contains(needed));
                assert_eq!(missing, None, "{name} is in without it");
            }
            search.answer(!now.out.iter().any(|name| name == fault));
        }
    }

    #[test]
    fn a_start_has_the_profiles_reshade() {
        let dir = tempfile::tempdir().unwrap();
        let (profile, stand_in) = (dir.path().join("Default"), dir.path().join("Stand-in"));
        std::fs::create_dir_all(&stand_in).unwrap();
        copy_reshade(&profile, &stand_in).unwrap();
        assert!(!stand_in.join("ReShade").exists(), "none where the profile has none");
        std::fs::create_dir_all(profile.join(r"ReShade\Presets")).unwrap();
        std::fs::write(profile.join(r"ReShade\Presets\Warm.ini"), "Techniques=\n").unwrap();
        copy_reshade(&profile, &stand_in).unwrap();
        assert!(stand_in.join(r"ReShade\Presets\Warm.ini").is_file());
    }

    #[test]
    fn it_finds_each_of_many_mods_in_few_starts() {
        for count in [1, 2, 3, 7, 100] {
            for fault in mods(count) {
                let found = goes_to(FaultSearch::begin(mods(count), BTreeMap::new()), &fault);
                assert_eq!((found.outcome, found.suspects), (Some(Outcome::Found), vec![fault]));
            }
        }
        assert_eq!(FaultSearch::begin(mods(1000), BTreeMap::new()).now().left, 11);
    }

    #[test]
    fn mods_stay_with_what_they_need() {
        let all = ["SKSE", "Library", "SkyUI", "Menu", "Texture", "Patch"];
        let of = needs(&[
            ("Library", &["SKSE"]),
            ("SkyUI", &["SKSE"]),
            ("Menu", &["SkyUI", "Gone"]),
            ("Patch", &["Texture", "Menu"]),
        ]);
        for fault in all {
            let search = FaultSearch::begin(all.map(str::to_owned).into(), of.clone());
            assert!(!search.needs["Menu"].contains(&"Gone".to_owned()), "(not among the mods)");
            assert_eq!(goes_to(search, fault).suspects, [fault]);
        }
    }

    #[test]
    fn mods_that_need_each_other_are_one() {
        let of = needs(&[("Mod 1", &["Mod 3"]), ("Mod 3", &["Mod 1"]), ("Mod 2", &["Mod 1"])]);
        let found = goes_to(FaultSearch::begin(mods(5), of), "Mod 3");
        assert_eq!(found.suspects, ["Mod 1", "Mod 3"]);
    }

    #[test]
    fn a_problem_without_mods_isnt_one_of_theirs() {
        let mut search = FaultSearch::begin(mods(4), BTreeMap::new());
        assert_eq!(search.now().out.len(), 4, "the first start has none");
        search.answer(true);
        let over = search.now();
        assert_eq!((over.outcome, over.suspects.len(), over.left), (Some(Outcome::NoMod), 0, 0));
        search.answer(true);
        assert_eq!(search.now().answered, 1, "nothing more to answer");
        search.take_back();
        let before = Now { played: true, ..FaultSearch::begin(mods(4), BTreeMap::new()).now() };
        assert_eq!(search.now(), before, "that start can be answered again");
    }

    /// A plugin file that needs `masters`.
    fn plugin_file(masters: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        for master in masters {
            data.extend(*b"MAST");
            data.extend(u16::try_from(master.len() + 1).unwrap().to_le_bytes());
            data.extend(master.as_bytes());
            data.push(0);
        }
        let mut file = b"TES4".to_vec();
        file.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        file.extend([0; 16]);
        [file, data].concat()
    }

    #[test]
    fn what_a_mod_needs_is_read_from_its_page_its_plugins_and_the_files_others_build_on() {
        use crate::library::mod_info::Requirement;
        let tmp = tempfile::tempdir().unwrap();
        let (setup, game) = (GameSetup::at(tmp.path().join("Lib")), tmp.path().join("Skyrim"));
        std::fs::create_dir_all(game.join("Data")).unwrap();
        let put = |name: &str, path: &str, bytes: &[u8]| {
            let file = setup.mods_dir().join(name).join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        };
        put("SKSE", "skse64_1_7_104.dll", b"");
        put("Address Library", r"Data\SKSE\Plugins\versionlib-1-7-104-0.bin", b"");
        put("Town", r"Data\Town.esp", &plugin_file(&["Skyrim.esm"]));
        put("Patch", r"Data\Patch.esp", &plugin_file(&["Skyrim.esm", "Town.esp"]));
        put("Menu", r"Data\menu.swf", b"");
        put("Off", r"Data\Off.esp", &plugin_file(&["Town.esp"]));
        let requirement =
            |id, notes: &str| Requirement { nexus_id: Some(id), notes: Some(notes.into()), ..Requirement::default() };
        let info = ModInfo { requirement: vec![requirement(7, ""), requirement(8, "Optional")], ..ModInfo::default() };
        setup.edit_mod_info("Menu", |now| *now = info).unwrap();
        let mut order = LoadOrder::default();
        for name in ["SKSE", "Address Library", "Town", "Patch", "Menu", "Off"] {
            let name = FolderName::new(name).unwrap();
            order.entries.push(Entry::Mod { enabled: name.as_str() != "Off", name, choice: None });
        }
        let page_of =
            |name: &str, _: &ModInfo| [("Town", 7), ("Patch", 8)].iter().find(|(n, _)| *n == name).map(|p| p.1);
        let skyrim = crate::plugins::for_steam(489_830).unwrap();
        let found = super::needs(&setup, &order, &game, skyrim, page_of).unwrap();
        let of = |name: &str| found.get(name).map_or_default(|all| all.join(", "));
        assert_eq!(of("Patch"), "Address Library, SKSE, Town");
        assert_eq!(of("Menu"), "Address Library, SKSE, Town", "(not what is optional)");
        assert_eq!(of("Town"), "Address Library, SKSE");
        assert_eq!(of("SKSE") + &of("Off"), "", "others build on it, and one that is off needs nothing");
    }

    #[test]
    fn it_is_kept_and_belongs_to_the_mods_it_began_with() {
        let profile = tempfile::tempdir().unwrap();
        assert_eq!(FaultSearch::load(profile.path()).unwrap(), None);
        let mut search = FaultSearch::begin(mods(3), needs(&[("Mod 2", &["Mod 0"])]));
        search.answer(false);
        search.save(profile.path()).unwrap();
        assert_eq!(FaultSearch::load(profile.path()).unwrap(), Some(search.clone()));
        let mut order = LoadOrder::default();
        for (name, enabled) in [("Mod 2", true), ("Off", false), ("Mod 0", true), ("Mod 1", true)] {
            order.entries.push(Entry::Mod { name: FolderName::new(name).unwrap(), enabled, choice: None });
        }
        assert!(search.is_of(&order), "in another order, with one that is off");
        order.set_enabled("Mod 1", false).unwrap();
        assert!(!search.is_of(&order));

        FaultSearch::rename_mod(profile.path(), "Mod 0", &FolderName::new("New").unwrap()).unwrap();
        let renamed = FaultSearch::load(profile.path()).unwrap().unwrap();
        assert_eq!((&renamed.mods[0][..], &renamed.needs["Mod 2"][..]), ("New", &["New".to_owned()][..]));
        let setup = GameSetup::at(profile.path().join("Game"));
        FaultSearch::end(&setup, profile.path()).unwrap();
        FaultSearch::end(&setup, profile.path()).unwrap();
        assert_eq!(FaultSearch::load(profile.path()).unwrap(), None);
    }
}
