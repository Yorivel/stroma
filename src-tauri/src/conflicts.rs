//! Conflicts (M4, #9): the files more than one enabled mod provides, and which mod the game gets each one from.
//!
//! The same index a launch builds (`stroma_vfs::Index`, over `session::layers`) answers it, so what this shows is
//! what the game gets. A mod's parts count as the mod: a part winning over its own mod's files is the mod's choice,
//! not a conflict. `Game Output` (what the game wrote) is a layer above every mod and is named as such.
//!
//! The files inside packed files (a game's archives) are the plugin's to read
//! ([`packed`](stroma_game_api::GamePlugin::packed)), in the game's own order for them, or by its plugins.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use stroma_game_api::packed::By;
use stroma_game_api::{Clash, ClashSide, Clashes, GamePlugin, ModCopy, ModFile, Settled, Together};

use crate::error::Result;
use crate::files::FolderName;
use crate::library::from_game::{self, GameMod};
use crate::library::load_order::LoadOrder;
use crate::library::rules::Rule;
use crate::library::GameSetup;
use crate::plugin_files::{self, Plugin};
use crate::session::{self, owner};

/// One file two or more mods provide, from one mod's side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contest {
    /// The path in the game's folder (of the mod's archive, when the files are inside one).
    pub path: String,
    /// The files inside the archive `path` this is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inside: Option<Inside>,
    /// Winning: the mods it wins over (lowest priority first). Losing: the mod that wins it.
    pub mods: Vec<String>,
    /// Where the game finds files by name: the others' copies that lie at other paths, each with its mod. The conflict is
    /// over the name then, not over the path.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elsewhere: Vec<(String, String)>,
    /// The game's file this one becomes, where that has another path (Crimson Desert's packed files).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_file: Option<String>,
    /// The mods' files are merged into one, or would be if each could be read: no rule decides there.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub merged: bool,
    /// The places in a merged file that only one of the mods can have (#103). Empty: it is about the whole file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<Clashing>,
    /// How many other changes to that file of the mod that loses there the game gets, where that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<usize>,
    /// Losing where neither the mod list's order nor the archives' says who wins: what does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decided: Option<Decided>,
    /// Those of `mods` with which this conflict is ignored (#84): hidden, and won or lost as before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<String>,
}

/// A place in a merged file that two mods change, each in its way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Clashing {
    /// Where, in words for the user.
    pub at: String,
    /// What the game gets there: the winner's.
    pub gets: String,
    /// What the loser's file says.
    pub instead: String,
}

impl Contest {
    fn new(path: &str, inside: Option<Inside>, mods: Vec<String>) -> Self {
        Self {
            path: path.to_owned(),
            inside,
            mods,
            elsewhere: Vec::new(),
            game_file: None,
            merged: false,
            values: Vec::new(),
            used: None,
            decided: None,
            ignored: Vec::new(),
        }
    }

    /// What names the file: its path, the one inside its archive, or its name where only that counts. None: the archive
    /// has none for it.
    fn file(&self) -> Option<&str> {
        if let Some(file) = &self.game_file {
            return Some(file);
        }
        if !self.elsewhere.is_empty() {
            return self.path.rsplit('\\').next();
        }
        self.inside.as_ref().map_or(Some(&self.path), |inside| inside.name.as_deref())
    }
}

/// What makes the other mod's copy win over the one in an archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "by", rename_all = "camelCase")]
pub enum Decided {
    /// The other's archive loads with a later plugin: `own` would have to load after `winner`.
    #[serde(rename_all = "camelCase")]
    Plugins {
        own: String,
        winner: String,
        /// Why it can't.
        #[serde(skip_serializing_if = "Option::is_none")]
        cannot: Option<String>,
    },
    /// The other's lies loose in the folder.
    Loose,
    /// Files in archives whose order is the mod list's.
    List,
    /// It lies in the game's own folder, where every mod of the list wins over it.
    There,
    /// How the mods' changes are merged. `first`: the one further up the list wins there (of two that add the same, the
    /// first); else the other one does wherever they are.
    Merging { first: bool },
    /// One of the user's rules says so (#89).
    Rule { rule: Rule },
}

impl Decided {
    fn of(own: &By, winner: &By, plugins: &[Plugin]) -> Option<Self> {
        match (own, winner) {
            (_, By::Loose) => Some(Self::Loose),
            (By::There, _) => Some(Self::There),
            (By::Plugin(own), By::Plugin(winner)) => {
                let cannot = plugin_files::cannot_follow(plugins, own, winner);
                Some(Self::Plugins { own: own.clone(), winner: winner.clone(), cannot })
            }
            _ => None,
        }
    }
}

/// Files packed inside an archive: one by its path, or how many the archive has no paths of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inside {
    pub name: Option<String>,
    pub files: usize,
}

/// A mod's conflicts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModConflicts {
    /// The mod (or `Game Output`).
    pub name: String,
    /// The files it provides that other mods also provide, and it wins (the game gets its copy).
    pub wins: Vec<Contest>,
    /// The files it provides that a later mod wins.
    pub loses: Vec<Contest>,
    /// Every file it provides is won by others (its archives' every packed file): the game gets nothing from it.
    /// Files the game merges or doesn't read don't count.
    pub overridden: bool,
}

/// What [`find`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub mods: Vec<ModConflicts>,
    /// What couldn't be compared, and why, in words for the user: there may be more conflicts in it.
    pub unread: Vec<String>,
    /// What of the mods doesn't work with the installed version of the game: told with the conflicts, as the same look at
    /// all the mods' files finds it.
    pub unfit: Option<crate::games::fits::Misfits>,
    /// The mods that a tool made with other mods than there are now, found by the same look.
    pub outdated: Vec<crate::library::made_with::Outdated>,
    /// A script that several mods change and the game gets as one (the first such): an example for the player, who is told
    /// once that these mods go together.
    pub scripts: Option<ScriptOfSeveral>,
}

/// A script of the game that is put together from several mods' ([`stroma_game_api::Together`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScriptOfSeveral {
    /// Its name, with its folders among the game's scripts.
    pub file: String,
    /// The mods, in load order.
    pub mods: Vec<String>,
}

impl ScriptOfSeveral {
    /// The first one of `all` that has more than one mod in it (a mod's parts count as the mod); `owner`: whose a layer is.
    fn first(all: Vec<Together>, owner: impl Fn(usize) -> String) -> Option<Self> {
        all.into_iter().find_map(|Together { file, mut orders }| {
            orders.sort_unstable();
            let mut mods: Vec<String> = Vec::new();
            for name in orders.into_iter().map(&owner) {
                if !mods.contains(&name) {
                    mods.push(name);
                }
            }
            (mods.len() > 1).then_some(Self { file, mods })
        })
    }
}

/// Where the mods' `files` still contradict each other once the game's `plugin` has put them together
/// ([`clashes`](GamePlugin::clashes)).
pub fn clashes(plugin: Option<&dyn GamePlugin>, setup: &GameSetup, folder: &Path, files: &[ModFile]) -> Clashes {
    let all = plugin.map_or_default(|p| p.clashes(folder, files, &setup.generated_dir()));
    all.unread.iter().for_each(|why| log::warn!("conflicts: not compared: {why}"));
    all
}

/// The paths told in `clashes` as whole files, in lower case: with those at other paths that are the same one to the game.
pub fn told_whole(clashes: &[Clash]) -> HashSet<String> {
    let whole = clashes.iter().filter(|c| c.at.is_none());
    whole.flat_map(|c| [&c.lost, &c.won].map(|side| side.path.to_lowercase())).collect()
}

/// The conflicts among the enabled mods of `order` over the game in `folder`: every mod in one, in load order, with
/// its files in the game's folder's order. Files the game's `plugin` merges ([`shares`](GamePlugin::shares)) are none, but
/// for what merging leaves to one mod ([`clashes`](GamePlugin::clashes)). `names`: the game's list of its own paths (its file, and the list in it) for the
/// packed files no archive names ([`packed_names`](GamePlugin::packed_names)).
pub fn find(
    setup: &GameSetup,
    order: &LoadOrder,
    folder: &Path,
    plugin: Option<&dyn GamePlugin>,
    names: Option<(&Path, &str)>,
) -> Result<Found> {
    let (index, layers) = session::compile(setup, order, folder, plugin)?;
    let there = there(order, folder, plugin);
    // (the mods in the game's folder come after the layers)
    let owner = |layer: usize| match layer.checked_sub(layers.len()) {
        None => owner(&layers[layer]).to_owned(),
        Some(at) => there[at].name.clone(),
    };
    // (keyed by the first layer of each mod: load order, with those in the game's folder first)
    let mut found: BTreeMap<(bool, usize), ModConflicts> = BTreeMap::new();
    let mut first_layer: BTreeMap<String, (bool, usize)> = BTreeMap::new();
    for at in 0..layers.len() + there.len() {
        first_layer.entry(owner(at)).or_insert((at < layers.len(), at));
    }
    let mut entry = |name: &str, side: fn(&mut ModConflicts) -> &mut Vec<Contest>, contest: Contest| {
        let mods = found.entry(first_layer[name]);
        put(side(mods.or_insert_with(|| ModConflicts { name: name.to_owned(), ..ModConflicts::default() })), contest);
    };
    let mods = session::mods_of(&layers);
    let rules = session::rules_over(&order.rules, &layers, &mods);
    let by_rule = |winner: usize, loser: usize, copies: Option<&[(usize, &str)]>| {
        let at = rules.deciding(mods[winner], mods[loser], copies)?;
        Some(Decided::Rule { rule: order.rules[at].clone() })
    };
    let over = session::wins_over(order, &layers);
    let files = session::mod_files(&index, &layers, &over);
    let Clashes { found: clashes, together, unread } = clashes(plugin, setup, folder, &files);
    let shared = |path: &str| plugin.is_some_and(|p| p.shares(path));
    // (those told as whole files aren't told once more by their path)
    let whole = told_whole(&clashes);
    let contested = |path: &str| !shared(path) && !whole.contains(&path.to_lowercase());
    for provided in index.conflicts().filter(|f| contested(&f.path)) {
        let own = provided.losers.iter().chain([&provided.winner]).map(|&at| (mods[at], provided.path.as_str()));
        let copies: Vec<(usize, &str)> =
            own.chain(provided.named.iter().map(|(at, path)| (mods[*at], path.as_str()))).collect();
        for (name, won, mut contest) in loose_contests(provided, &owner) {
            if !won {
                contest.decided = by_rule(provided.winner, first_layer[&name].1, Some(&copies));
            }
            entry(&name, if won { |m| &mut m.wins } else { |m| &mut m.loses }, contest);
        }
    }
    let lost: HashSet<(usize, String)> =
        clashes.iter().filter(|c| c.at.is_none()).map(|c| (c.lost.order, c.lost.path.to_lowercase())).collect();
    // (all copies of the files told whole, by the game's file: a rule about one can decide between two others)
    // (and of those that are merged, where the last one's counts)
    let by_order = |path: &str| plugin.is_some_and(|p| p.ordered(path));
    let ordered = |clash: &Clash| {
        let sides = [&clash.lost, &clash.won];
        // (one that wins from higher up in the list does by a rule, whatever it brings)
        clash.settled == Settled::Later
            && (sides.iter().any(|side| by_order(&side.path)) || clash.won.order < clash.lost.order)
    };
    let copies = sides(clashes.iter().filter(|c| c.at.is_none() || ordered(c)));
    for clash in clashes.iter().filter(|c| mods[c.lost.order] != mods[c.won.order]) {
        let (lost, won) = (&clash.lost, &clash.won);
        let merged = clash.at.is_some() || shared(&lost.path);
        let decided = match clash.settled {
            _ if !merged || ordered(clash) => {
                let by_path = !merged || by_order(&lost.path);
                rule_over(clash, by_path, &copies[&*clash.file], &mods, by_rule)
            }
            Settled::Later => None,
            settled => Some(Decided::Merging { first: settled == Settled::First }),
        };
        let mut loses = clash_contest(clash, lost, won, &owner);
        loses.decided = decided;
        loses.merged = merged;
        let mut wins = clash_contest(clash, won, lost, &owner);
        wins.merged = merged;
        entry(&owner(lost.order), |m| &mut m.loses, loses);
        entry(&owner(won.order), |m| &mut m.wins, wins);
    }
    let (packed, plugins) = packed_contests((&index, &layers, &there), order, folder, plugin, names)?;
    for contest in packed.clone() {
        let inside = Some(Inside { name: contest.name, files: 1 });
        let Some((first, others)) = contest.archives.split_first() else { continue };
        let winner = owner(first.order);
        let mut losers: Vec<String> = Vec::new();
        for holder in others {
            let name = owner(holder.order);
            if name != winner && !losers.contains(&name) {
                let mut contest = Contest::new(&holder.path, inside.clone(), vec![winner.clone()]);
                let by_list = || (first.by == By::List).then_some(Decided::List);
                let is_ruled = holder.by != By::There && first.by != By::There;
                let ruling = || is_ruled.then(|| by_rule(first.order, holder.order, None)).flatten();
                contest.decided = Decided::of(&holder.by, &first.by, &plugins).or_else(ruling).or_else(by_list);
                entry(&name, |m| &mut m.loses, contest);
                losers.push(name);
            }
        }
        if !losers.is_empty() {
            let inside = inside.filter(|_| first.by != By::Loose);
            entry(&winner, |m| &mut m.wins, Contest::new(&first.path, inside, losers));
        }
    }
    let mut kept =
        kept_files(&files, &packed, owner, shared, |layer, path| lost.contains(&(layer, path.to_lowercase())));
    // (a mod whose every file lost by its name is in none of the index's paths)
    for (layer, _) in index.files().flat_map(|f| &f.named) {
        kept.entry(owner(*layer)).or_default();
    }
    say_ignored(&mut found, order, &kept);
    let unfit = crate::games::fits::among(plugin, folder, &files, &layers);
    let known = plugin.map_or(&[][..], GamePlugin::known_tools);
    let outdated = crate::library::made_with::outdated(setup, known, order, (&index, &layers));
    let scripts = ScriptOfSeveral::first(together, owner);
    Ok(Found { mods: found.into_values().collect(), unread, unfit, outdated, scripts })
}

/// Says which conflicts are ignored, and which mods the game gets nothing from (`kept`: whether it gets a file from a mod).
fn say_ignored(found: &mut BTreeMap<(bool, usize), ModConflicts>, order: &LoadOrder, kept: &BTreeMap<String, bool>) {
    let ignored = order.ignored_conflicts();
    for mods in found.values_mut() {
        for contest in mods.wins.iter_mut().chain(&mut mods.loses) {
            let Some(file) = contest.file() else { continue };
            contest.ignored =
                contest.mods.iter().filter(|other| ignored.has(file, &mods.name, other)).cloned().collect();
        }
        mods.overridden = !mods.loses.is_empty() && kept.get(&mods.name).is_some_and(|&kept| !kept);
    }
}

/// The mods in the game's `folder` that it uses, without Stroma's.
fn there(order: &LoadOrder, folder: &Path, plugin: Option<&dyn GamePlugin>) -> Vec<GameMod> {
    let taken: Vec<&str> = order.entries.iter().filter_map(|e| e.mod_name()).map(FolderName::as_str).collect();
    let mut all = from_game::list(plugin, Some(folder), &taken);
    all.retain(|one| one.enabled);
    all
}

/// The sides of `clashes` by the game's file, each once: two copies can differ in thousands of values.
fn sides<'c>(clashes: impl Iterator<Item = &'c Clash>) -> HashMap<&'c str, Vec<&'c ClashSide>> {
    let mut all: HashMap<&str, Vec<&ClashSide>> = HashMap::new();
    for clash in clashes {
        let sides = all.entry(&clash.file).or_default();
        for side in [&clash.lost, &clash.won] {
            if !sides.contains(&side) {
                sides.push(side);
            }
        }
    }
    all
}

/// Puts `contest` with those of a mod's side. An archive's files without names are counted together, when they are between the
/// same mods.
fn put(side: &mut Vec<Contest>, contest: Contest) {
    let unnamed = |c: &Contest| c.inside.as_ref().is_some_and(|i| i.name.is_none());
    // (a loose file that wins over other loose ones and over archives is one file)
    let by_name = |c: &Contest| !c.elsewhere.is_empty();
    let loose = side.iter_mut().find(|c| {
        let whole = [c, &contest].iter().all(|c| c.inside.is_none() && c.values.is_empty());
        whole && c.path == contest.path && by_name(c) == by_name(&contest)
    });
    if let Some(known) = loose {
        let before = known.mods.clone();
        known.mods.extend(contest.mods.into_iter().filter(|m| !before.contains(m)));
        known.elsewhere.extend(contest.elsewhere);
        return;
    }
    let same_file = |c: &Contest| {
        let of = |c: &Contest| (c.path.clone(), c.mods.clone(), c.elsewhere.clone(), c.game_file.clone());
        !c.values.is_empty() && !contest.values.is_empty() && of(c) == of(&contest) && c.decided == contest.decided
    };
    if let Some(known) = side.iter_mut().rev().find(|c| same_file(c)) {
        known.values.extend(contest.values);
        return;
    }
    match side.iter_mut().find(|c| unnamed(c) && unnamed(&contest) && c.path == contest.path && c.mods == contest.mods)
    {
        Some(Contest { inside: Some(inside), .. }) => inside.files += 1,
        _ => side.push(contest),
    }
}

/// The rule that decides `clash`, one over whole files, among all their `copies`. `by_rule`: the rule by which a layer's mod wins
/// over another's, for these copies or (None) with all its files. `mods`: each layer's; `by_path`: rules for files count between
/// two at one path.
fn rule_over(
    clash: &Clash,
    by_path: bool,
    copies: &[&ClashSide],
    mods: &[usize],
    by_rule: impl Fn(usize, usize, Option<&[(usize, &str)]>) -> Option<Decided>,
) -> Option<Decided> {
    let (lost, won) = (&clash.lost, &clash.won);
    // (a rule can lift a mod over another it isn't about: those between them come along)
    let through = || copies.iter().find_map(|side| by_rule(won.order, side.order, None));
    let through = || (won.order < lost.order).then(through).flatten();
    if by_path && lost.path.eq_ignore_ascii_case(&won.path) {
        let at_path = copies.iter().filter(|side| side.path.eq_ignore_ascii_case(&won.path));
        let at_path: Vec<_> = at_path.map(|side| (mods[side.order], side.path.as_str())).collect();
        return by_rule(won.order, lost.order, Some(&at_path)).or_else(through);
    }
    // (between files at other paths only rules for whole mods count)
    by_rule(won.order, lost.order, None).or_else(through)
}

/// What `clash` is to the mod of `own`, one of its sides.
fn clash_contest(clash: &Clash, own: &ClashSide, other: &ClashSide, owner: &impl Fn(usize) -> String) -> Contest {
    let mut contest = Contest::new(&own.path, None, vec![owner(other.order)]);
    // (whole files at one path are known by that, wherever the game has them: compared and ignored by it)
    let one = clash.at.is_none() && own.path.eq_ignore_ascii_case(&other.path);
    let apart = [own, other].iter().any(|side| !clash.file.eq_ignore_ascii_case(&side.path));
    contest.game_file = (apart && !one).then(|| clash.file.clone());
    if !other.path.eq_ignore_ascii_case(&own.path) {
        contest.elsewhere = vec![(owner(other.order), other.path.clone())];
    }
    let (gets, instead) = (clash.gets.clone(), clash.instead.clone());
    contest.values.extend(clash.at.clone().map(|at| Clashing { at, gets, instead }));
    contest.used = clash.used;
    contest
}

/// The files inside the mods' packed files that several have, in the order the game takes them, and the game's plugins that
/// say so for some. `there`: the mods in the game's folder, whose place is after the layers'. `names` as for [`find`].
pub fn packed_contests(
    (index, layers, there): (&stroma_vfs::Index, &[stroma_vfs::Layer], &[GameMod]),
    order: &LoadOrder,
    folder: &Path,
    plugin: Option<&dyn GamePlugin>,
    names: Option<(&Path, &str)>,
) -> Result<(Vec<stroma_game_api::packed::Contest>, Vec<Plugin>)> {
    let over = session::wins_over(order, layers);
    let mut files = session::mod_files(index, layers, &over);
    let paths: Vec<(usize, String)> = there
        .iter()
        .enumerate()
        .flat_map(|(at, one)| {
            let files = one.files(folder).unwrap_or_else(|e| {
                log::warn!("{}, in the game's folder, is left out of the conflicts: {e}", one.name);
                Vec::new()
            });
            files.into_iter().map(move |path| (at, path))
        })
        .collect();
    let of_mods: HashSet<String> = files.iter().map(|file| file.path.to_lowercase()).collect();
    for (at, path) in paths.iter().filter(|(_, path)| !of_mods.contains(&path.to_lowercase())) {
        let copy = ModCopy { order: layers.len() + at, from: &there[*at].name, source: folder.join(path), over: &[] };
        files.push(ModFile { path, copies: vec![copy] });
    }
    let plugins = match plugin.and_then(GamePlugin::plugin_files) {
        Some(its) => {
            let found = plugin_files::found(its, folder, index, layers)?;
            plugin_files::arrange(its, folder, &order.plugins, found)
        }
        None => Vec::new(),
    };
    let on: Vec<String> = plugins.iter().filter(|p| p.enabled).map(|p| p.found.name.clone()).collect();
    let mut packed = plugin.map_or_default(|p| p.packed(folder, &files, &on));
    let unnamed: Vec<u64> = packed.iter().filter(|c| c.name.is_none()).map(|c| c.hash).collect();
    if let Some((file, list)) = names.filter(|_| !unnamed.is_empty()) {
        let found = crate::tools::names(file, list, &unnamed);
        for contest in packed.iter_mut().filter(|c| c.name.is_none()) {
            contest.name = found.get(&contest.hash).cloned();
        }
        packed.sort_by(|a, b| (a.name.is_none(), &a.name).cmp(&(b.name.is_none(), &b.name)));
    }
    Ok((packed, plugins))
}

/// The conflicts over a loose file, each with its mod and whether that wins it: over its path, and where only its name
/// counts, over that.
fn loose_contests(file: &stroma_vfs::Provided, owner: &impl Fn(usize) -> String) -> Vec<(String, bool, Contest)> {
    let winner = owner(file.winner);
    let (mut over, mut named) =
        (Contest::new(&file.path, None, Vec::new()), Contest::new(&file.path, None, Vec::new()));
    let mut all = Vec::new();
    for &layer in &file.losers {
        let loser = owner(layer);
        if loser != winner && !over.mods.contains(&loser) {
            all.push((loser.clone(), false, Contest::new(&file.path, None, vec![winner.clone()])));
            over.mods.push(loser);
        }
    }
    for (layer, path) in &file.named {
        let copy = (owner(*layer), path.clone());
        // (a mod's part and its own files can both have it)
        if named.elsewhere.contains(&copy) {
            continue;
        }
        let mut contest = Contest::new(path, None, vec![winner.clone()]);
        contest.elsewhere = vec![(winner.clone(), file.path.clone())];
        all.push((copy.0.clone(), false, contest));
        if !named.mods.contains(&copy.0) {
            named.mods.push(copy.0.clone());
        }
        named.elsewhere.push(copy);
    }
    all.extend([over, named].into_iter().filter(|c| !c.mods.is_empty()).map(|c| (winner.clone(), true, c)));
    all
}

/// Whether each mod (`owner` of a copy's layer) keeps any file the game gets: a loose file it wins, or an archive
/// that isn't every packed file a loser (`packed`). Files `shared` (merged, or not read) are left out: a mod with
/// none else isn't named. `lost_whole`: a layer's file that another one at another path wins.
fn kept_files(
    files: &[stroma_game_api::ModFile],
    packed: &[stroma_game_api::packed::Contest],
    owner: impl Fn(usize) -> String,
    shared: impl Fn(&str) -> bool,
    lost_whole: impl Fn(usize, &str) -> bool,
) -> BTreeMap<String, bool> {
    // (each archive's packed files that lose, and how many it holds)
    let mut lost: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for holder in packed.iter().flat_map(|c| c.archives.iter().skip(1)) {
        lost.entry(holder.path.as_str()).or_insert((0, holder.files)).0 += 1;
    }
    // (an Unreal archive is three files of one name, and is told by its list, the `.utoc`)
    let parts_of = |path: &str| {
        let path = path.to_lowercase();
        match path.strip_suffix(".utoc") {
            Some(stem) => [".pak", ".ucas", ".utoc"].map(|end| format!("{stem}{end}")).to_vec(),
            None => vec![path],
        }
    };
    let empty: HashSet<String> =
        lost.iter().filter(|(_, (lost, of))| lost >= of && *of > 0).flat_map(|(path, _)| parts_of(path)).collect();
    let mut kept: BTreeMap<String, bool> = BTreeMap::new();
    for file in files.iter().filter(|f| !shared(f.path)) {
        let winner = file.copies.len() - 1;
        for (at, copy) in file.copies.iter().enumerate() {
            let all_lost = empty.contains(&file.path.to_lowercase());
            let keeps = at == winner && !all_lost && !lost_whole(copy.order, file.path);
            *kept.entry(owner(copy.order)).or_default() |= keeps;
        }
    }
    kept
}

/// Where mod `name`'s copy of the game's file `path` is (its own files or a part it uses; the part last in its order
/// first, as the game gets that one): the Conflicts view's Reveal in File Explorer.
pub fn source(setup: &GameSetup, order: &LoadOrder, name: &str, path: &str) -> Option<PathBuf> {
    let layers = session::layers(setup, order);
    layers.iter().rev().filter(|l| owner(l) == name).find_map(|l| {
        let inside = path.strip_prefix(&l.target).unwrap_or(path).trim_start_matches(['\\', '/']);
        let file = l.dir.join(inside);
        file.is_file().then_some(file)
    })
}

/// The game's file `path` in the folder of mod `name`, when that is a file of the mod's own (the mod's text files
/// open by it): Compare with another mod's.
pub fn path_in_mod(setup: &GameSetup, order: &LoadOrder, name: &str, path: &str) -> Option<String> {
    let file = source(setup, order, name, path)?;
    let inside = file.strip_prefix(setup.mods_dir().join(name)).ok()?;
    Some(inside.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use stroma_game_api::packed::{Contest as Packed, Holder};

    fn find(
        setup: &GameSetup,
        order: &LoadOrder,
        folder: &Path,
        plugin: Option<&dyn GamePlugin>,
        names: Option<(&Path, &str)>,
    ) -> Result<Vec<ModConflicts>> {
        let found = super::find(setup, order, folder, plugin, names)?;
        assert_eq!(found.unread, [""; 0]);
        Ok(found.mods)
    }

    #[test]
    fn the_script_told_is_the_first_of_more_than_one_mod() {
        let script = |file: &str, orders: &[usize]| Together { file: file.into(), orders: orders.into() };
        let owner = |at: usize| ["A", "A", "B"][at].to_owned();
        let found =
            ScriptOfSeveral::first(vec![script("own.ws", &[1, 0]), script("both.ws", &[2, 1, 0])], owner).unwrap();
        assert_eq!((found.file.as_str(), found.mods), ("both.ws", vec!["A".to_owned(), "B".to_owned()]));
        assert_eq!(ScriptOfSeveral::first(vec![script("own.ws", &[1, 0])], owner), None);
    }

    #[test]
    fn each_mod_names_what_it_wins_and_loses_and_against_whom() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::touch(&mods.join("A"), &["data\\shared.xml", "data\\a.xml", "bin64\\x.ini"]);
        crate::testing::touch(&mods.join("B"), &["Data\\Shared.xml", "bin64\\x.ini"]);
        crate::testing::touch(&mods.join("C"), &["data\\shared.xml"]);
        crate::testing::touch(&mods.join("Off"), &["data\\a.xml"]);
        crate::testing::touch(&setup.output_dir(), &["bin64\\x.ini"]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["A", "B", "C"] {
            order.set_enabled(name, true).unwrap();
        }

        let found = find(&setup, &order, &tmp.path().join("Game"), None, None).unwrap();
        let names: Vec<_> = found.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["A", "B", "C", "Game Output"], "load order, an unused mod left out");
        let contest =
            |path: &str, mods: &[&str]| Contest::new(path, None, mods.iter().map(|&m| m.to_owned()).collect());
        let [a, b, c, output] = found.as_slice() else { panic!() };
        assert_eq!(a.wins, []);
        assert_eq!(a.loses, [contest("bin64\\x.ini", &["Game Output"]), contest("data\\shared.xml", &["C"])]);
        assert_eq!(b.loses, a.loses, "spelt as the first mod spells it");
        assert_eq!(c.wins, [contest("data\\shared.xml", &["A", "B"])]);
        assert_eq!(output.wins, [contest("bin64\\x.ini", &["A", "B"])]);
        let inside = |name: &str, path: &str| path_in_mod(&setup, &order, name, path).map(|p| p.to_lowercase());
        assert_eq!(inside("B", "data\\shared.xml").as_deref(), Some("data\\shared.xml"));
        assert_eq!((inside("B", "data\\a.xml"), inside("Game Output", "bin64\\x.ini")), (None, None));
        assert_eq!(
            found.iter().map(|m| m.overridden).collect::<Vec<_>>(),
            [false, true, false, false],
            "B loses all it has, A keeps a.xml"
        );

        order.ignore_conflict("Data\\SHARED.xml", "A", &["C".into()], true);
        let found = find(&setup, &order, &tmp.path().join("Game"), None, None).unwrap();
        let [a, b, c, _] = found.as_slice() else { panic!() };
        assert_eq!((&a.loses[0].ignored, &a.loses[1].ignored), (&vec![], &vec!["C".to_owned()]), "that file only");
        assert_eq!(b.loses[1].ignored, [""; 0], "still a conflict with B");
        assert_eq!((&c.wins[0].mods, &c.wins[0].ignored), (&vec!["A".into(), "B".into()], &vec!["A".to_owned()]));
    }

    #[test]
    fn a_merged_file_shows_only_what_one_mod_takes_from_another() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let put = |name: &str, path: &str, text: &str| {
            let file = setup.mods_dir().join(name).join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        let item = |v: u8| format!("<L><i Name='a' v='{v}'/><i Name='b' w='{v}'/></L>");
        put("A", "gamedata\\items.xml", &item(1));
        put("B", "gamedata\\items.xml", &item(2));
        put("C", "gamedata\\items.xml", &item(2));
        let set = |v: u8| {
            format!(
                r#"{{"format":3,"targets":[{{"file":"iteminfo.pabgb","intents":[{{"entry":"Helm","field":"n","new":{v}}}]}}]}}"#
            )
        };
        put("A", "a.json", &set(1));
        put("B", "b.json", &set(5));
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["A", "B", "C"] {
            order.set_enabled(name, true).unwrap();
        }
        let conflicts = |order: &LoadOrder| {
            find(&setup, order, &tmp.path().join("Game"), Some(&stroma_crimson_desert::PLUGIN), None).unwrap()
        };
        let found = conflicts(&order);
        let [a, b, c] = found.as_slice() else { panic!("{found:?}") };
        let at =
            |c: &Contest| c.values.iter().map(|v| format!("{} {}/{}", v.at, v.gets, v.instead)).collect::<Vec<_>>();
        assert_eq!((a.loses.len(), b.loses.len(), c.loses.len()), (2, 0, 0), "B and C say the same: {found:?}");
        assert_eq!(at(&a.loses[0]), [r#"i a: v "2"/"1""#, r#"i b: w "2"/"1""#]);
        assert_eq!((a.loses[0].mods.as_slice(), a.loses[0].game_file.as_deref()), (&["C".to_owned()][..], None));
        assert_eq!(at(&c.wins[0]), at(&a.loses[0]));
        assert_eq!(at(&a.loses[1]), ["Helm: n 5/1"]);
        assert_eq!(a.loses[1].game_file.as_deref(), Some("iteminfo.pabgb"));
        assert_eq!(a.loses[1].elsewhere, [("B".to_owned(), "b.json".to_owned())]);
        assert!(!a.overridden);

        // (ignored by the game's file, on both sides)
        order.ignore_conflict("iteminfo.pabgb", "B", &["A".into()], true);
        let found = conflicts(&order);
        assert_eq!(found[0].loses[1].ignored, ["B"]);
        assert_eq!(found[1].wins[0].ignored, ["A"]);
    }

    #[test]
    fn whole_files_the_game_puts_elsewhere_are_known_by_their_own_path_and_rules_reach_them() {
        use crate::library::rules::{Rule, Scope};
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        for (name, text) in [("A", "a"), ("B", "b"), ("C", "c")] {
            crate::testing::touch(&setup.mods_dir().join(name), &["ui\\x.dds"]);
            std::fs::write(setup.mods_dir().join(name).join("ui\\x.dds"), text).unwrap();
        }
        crate::testing::touch(&setup.mods_dir().join("A"), &["gamedata\\bad.xml"]);
        crate::testing::touch(&setup.mods_dir().join("B"), &["gamedata\\bad.xml"]);
        std::fs::write(setup.mods_dir().join("A\\gamedata\\bad.xml"), "<L><i>").unwrap();
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["A", "B", "C"] {
            order.set_enabled(name, true).unwrap();
        }
        order.rules = vec![Rule { winner: "A".into(), loser: "C".into(), scope: Scope::Mod }];
        let conflicts = |order: &LoadOrder| {
            find(&setup, order, &tmp.path().join("Game"), Some(&stroma_crimson_desert::PLUGIN), None).unwrap()
        };
        let found = conflicts(&order);
        let of = |name: &str| found.iter().find(|m| m.name == name).unwrap();
        let by_rule = Some(Decided::Rule { rule: order.rules[0].clone() });
        // (C by the rule, and B between them by it too)
        for name in ["B", "C"] {
            let lost = &of(name).loses[0];
            assert_eq!(
                (lost.path.as_str(), &lost.mods[..], &lost.decided),
                ("ui\\x.dds", &["A".to_owned()][..], &by_rule)
            );
            assert!(!lost.merged && lost.game_file.is_none(), "{lost:?}");
        }
        // (a copy that isn't XML: no rule reaches it, the list says who wins)
        let bad = &of("A").loses[0];
        assert_eq!(
            (bad.merged, bad.values.len(), &bad.decided, &bad.mods[..]),
            (true, 0, &None, &["B".to_owned()][..])
        );
    }

    #[test]
    fn a_rule_about_a_copy_elsewhere_decides_between_two_at_one_path_too() {
        let side = |order: usize, path: &str| ClashSide { order, path: path.into() };
        let (a, b, c) = (side(0, "ui\\x.dds"), side(1, "ui\\x.dds"), side(2, "ui\\cd_x.dds"));
        let rule = Rule { winner: "A".into(), loser: "C".into(), scope: crate::library::rules::Scope::Mod };
        // (A over C, for all their files)
        let by_rule = |winner, loser, copies: Option<&[(usize, &str)]>| {
            let there = copies.is_none_or(|copies| copies.iter().any(|(m, _)| *m == 2));
            ((winner, loser) == (0, 2) && there).then(|| Decided::Rule { rule: rule.clone() })
        };
        let clash = |lost: &ClashSide, won: &ClashSide| Clash {
            file: "ui\\x.dds".into(),
            at: None,
            gets: String::new(),
            instead: String::new(),
            lost: lost.clone(),
            won: won.clone(),
            settled: Settled::Later,
            used: None,
        };
        let of = |by_path, lost, won| rule_over(&clash(lost, won), by_path, &[&a, &b, &c], &[0, 1, 2], by_rule);
        let decided = |lost, won| of(true, lost, won);
        assert_eq!(decided(&b, &a), Some(Decided::Rule { rule: rule.clone() }), "A is over B because of it");
        assert_eq!(decided(&a, &b), None, "that way round it is the list");
        // (changes for a table beside whole copies of it: only a rule for the mods counts, also at one path)
        let json = side(2, "x.json");
        assert!(of(false, &json, &a).is_some());
        let for_files = |_, _, copies: Option<&[(usize, &str)]>| copies.and_then(|_| by_rule(0, 2, None));
        let same = |by_path| rule_over(&clash(&b, &a), by_path, &[&a, &b], &[0, 1], for_files);
        assert_eq!([same(true).is_some(), same(false).is_some()], [true, false]);
    }

    #[test]
    fn where_only_the_name_counts_both_mods_say_where_the_other_has_it() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::touch(&mods.join("Model"), &["Data\\Override\\cm_triss1.mdb"]);
        crate::testing::touch(
            &mods.join("Pack"),
            &["Data\\Override\\Models\\cm_triss1.mdb", "Data\\a.dds", "readme.txt"],
        );
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["Model", "Pack"] {
            order.set_enabled(name, true).unwrap();
        }
        let witcher = crate::plugins::for_steam(20_900);
        let conflicts = |order: &LoadOrder| find(&setup, order, &tmp.path().join("Game"), witcher, None).unwrap();
        let found = conflicts(&order);
        let [model, pack] = found.as_slice() else { panic!("{found:?}") };
        assert!(model.overridden && !pack.overridden);
        let (lost, won) = (&model.loses[0], &pack.wins[0]);
        assert_eq!((lost.path.as_str(), &lost.mods), ("Data\\Override\\cm_triss1.mdb", &vec!["Pack".to_owned()]));
        assert_eq!(lost.elsewhere, [("Pack".to_owned(), "Data\\Override\\Models\\cm_triss1.mdb".to_owned())]);
        assert_eq!(won.elsewhere, [("Model".to_owned(), "Data\\Override\\cm_triss1.mdb".to_owned())]);

        // (ignored by its name, on both sides)
        order.ignore_conflict("cm_triss1.mdb", "Pack", &["Model".into()], true);
        let found = conflicts(&order);
        assert_eq!(
            (&found[0].loses[0].ignored[..], &found[1].wins[0].ignored[..]),
            (&["Pack".to_owned()][..], &["Model".to_owned()][..])
        );

        // (the other way round once the model is below the pack)
        order.entries.reverse();
        let found = conflicts(&order);
        assert_eq!((found[0].name.as_str(), found[0].loses.len(), found[0].overridden), ("Pack", 1, false));
    }

    #[test]
    fn archives_that_load_with_plugins_say_which_has_to_load_later() {
        /// `<plugin>.bsa` of each plugin that is on, all with one file, the last one's first, after the loose one.
        struct Packs(stroma_game_api::PluginFiles);
        impl GamePlugin for Packs {
            fn game(&self) -> &stroma_game_api::Game {
                &stroma_crimson_desert::GAME
            }
            fn plugin_files(&self) -> Option<&stroma_game_api::PluginFiles> {
                Some(&self.0)
            }
            fn packed(&self, _: &Path, files: &[stroma_game_api::ModFile], plugins: &[String]) -> Vec<Packed> {
                let holder = |path: &str, by: By| {
                    let file = files.iter().find(|f| f.path.eq_ignore_ascii_case(path))?;
                    Some(Holder { path: file.path.into(), order: file.copies.last()?.order, files: 1, by })
                };
                let loose = holder("Data\\cat.nif", By::Loose);
                let archives = plugins
                    .iter()
                    .rev()
                    .filter_map(|p| holder(&format!("Data\\{}", p.replace(".esp", ".bsa")), By::Plugin(p.clone())));
                vec![Packed {
                    hash: 1,
                    name: Some("Data\\cat.nif".into()),
                    archives: loose.into_iter().chain(archives).collect(),
                }]
            }
        }
        use crate::plugin_files::tests as of_plugins;
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let game = tmp.path().join("Game");
        std::fs::create_dir_all(game.join("Data")).unwrap();
        for (name, masters) in [("A", &[][..]), ("B", &[]), ("C", &["A.esp"])] {
            let data = setup.mods_dir().join(name).join("Data");
            std::fs::create_dir_all(&data).unwrap();
            std::fs::write(data.join(format!("{name}.esp")), of_plugins::plugin(0, masters)).unwrap();
            std::fs::write(data.join(format!("{name}.bsa")), "").unwrap();
        }
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["A", "B", "C"] {
            order.set_enabled(name, true).unwrap();
        }
        let packs = Packs(of_plugins::files());
        let read = |order: &LoadOrder| find(&setup, order, &game, Some(&packs), None).unwrap();
        let found = read(&order);
        let decided = |own: &str, cannot: Option<&str>| {
            Some(Decided::Plugins { own: own.into(), winner: "C.esp".into(), cannot: cannot.map(Into::into) })
        };
        assert_eq!(found[0].loses[0].decided, decided("A.esp", Some("C.esp needs A.esp")));
        assert_eq!(found[1].loses[0].decided, decided("B.esp", None));
        assert_eq!((&found[2].wins[0].mods, &found[2].wins[0].decided), (&vec!["B".to_owned(), "A".into()], &None));

        // (a loose copy in A wins over them all; ignored, it is on both sides)
        crate::testing::touch(&setup.mods_dir(), &["A\\Data\\Cat.nif", "B\\Data\\cat.nif"]);
        let found = read(&order);
        assert_eq!(found[1].wins[0].mods, ["A", "C"], "loose ones and archives together: {found:?}");
        assert_eq!((found[1].wins.len(), &found[1].wins[0].inside), (1, &None));
        assert_eq!(found[2].loses[0].decided, Some(Decided::Loose));
        order.ignore_conflict("Data\\cat.nif", "B", &["C".into()], true);
        let found = read(&order);
        assert_eq!(
            (&found[1].wins[0].ignored[..], &found[2].loses[0].ignored[..]),
            (&["C".into()][..], &["B".into()][..])
        );
    }

    #[test]
    fn a_mod_is_overridden_only_when_nothing_of_it_is_left() {
        use stroma_game_api::{ModCopy, ModFile};
        let kept = |list: &str, others: &[&str]| {
            let paths = others.iter().chain([&list]);
            let copy = || vec![ModCopy { order: 0, from: "Mod", source: PathBuf::new(), over: &[] }];
            let files: Vec<ModFile> = paths.map(|path| ModFile { path, copies: copy() }).collect();
            let holder = |path: &str| Holder { path: path.into(), order: 0, files: 1, by: By::Order };
            let packed = [Packed { hash: 1, name: None, archives: vec![holder("other"), holder(list)] }];
            kept_files(&files, &packed, |_| "Mod".to_owned(), |_| false, |_, _| false)["Mod"]
        };
        assert!(kept("Mod.bsa", &["Mod.esp"]), "a plugin beside its archive is a file of its own");
        assert!(!kept("a_P.utoc", &["a_P.pak", "a_P.ucas"]), "three files that are one archive");
        assert!(kept("a_P.utoc", &["a_P.pak", "b_P.pak"]));
    }

    #[test]
    fn files_inside_archives_are_the_plugins_to_tell() {
        /// Each archive with three packed files, all of them in both; or with one more of its own.
        struct Packs(usize);
        impl GamePlugin for Packs {
            fn game(&self) -> &stroma_game_api::Game {
                &stroma_crimson_desert::GAME
            }
            fn packed(&self, _: &Path, files: &[stroma_game_api::ModFile], _: &[String]) -> Vec<Packed> {
                let holder = |f: &stroma_game_api::ModFile| Holder {
                    path: f.path.into(),
                    order: f.copies[0].order,
                    files: self.0,
                    by: By::Order,
                };
                let mut archives: Vec<Holder> = files.iter().map(holder).collect();
                // (the second wins when it is let win)
                if files[1].copies[0].over == [0] {
                    archives.reverse();
                }
                [(1, Some("cat.mesh")), (2, None), (3, None)]
                    .map(|(hash, name)| Packed { hash, name: name.map(Into::into), archives: archives.clone() })
                    .into()
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        crate::testing::touch(&setup.mods_dir(), &["A\\a.pak", "B\\b.pak"]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["A", "B"] {
            order.set_enabled(name, true).unwrap();
        }
        let game = tmp.path().join("Game");
        let found = find(&setup, &order, &game, Some(&Packs(3)), None).unwrap();
        let contest = |path: &str, name: Option<&str>, files, other: &str| {
            Contest::new(path, Some(Inside { name: name.map(Into::into), files }), vec![other.into()])
        };
        assert_eq!(found[0].wins, [contest("a.pak", Some("cat.mesh"), 1, "B"), contest("a.pak", None, 2, "B")]);
        assert_eq!(found[1].loses, [contest("b.pak", Some("cat.mesh"), 1, "A"), contest("b.pak", None, 2, "A")]);
        assert_eq!((found[0].overridden, found[1].overridden), (false, true), "every file of B's archive loses");
        let more = find(&setup, &order, &game, Some(&Packs(4)), None).unwrap();
        assert!(!more[1].overridden, "B's archive keeps a file of its own");
        order.set_wins_over("B", &["A".into()], true).unwrap();
        let turned = find(&setup, &order, &game, Some(&Packs(3)), None).unwrap();
        assert_eq!(turned[1].wins.len(), 2, "B was let win");
        assert_eq!((turned[0].overridden, turned[1].overridden), (true, false));
        order.ignore_conflict("Cat.mesh", "A", &["B".into()], true);
        let ignored = find(&setup, &order, &game, Some(&Packs(3)), None).unwrap();
        for contests in [&ignored[0].loses, &ignored[1].wins] {
            assert_eq!(contests.iter().map(|c| c.ignored.len()).collect::<Vec<_>>(), [1, 0], "by its path inside");
        }
        order.ignore_conflict("cat.mesh", "A", &["B".into()], false);
        // (the game's list of its paths names one of the two the archives don't)
        let list = tmp.path().join("names.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&list).unwrap());
        zip.start_file("paths.csv", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut zip, b"base\\dog.mesh,3\r\n").unwrap();
        zip.finish().unwrap();
        order.set_wins_over("B", &["A".into()], false).unwrap();
        let named = find(&setup, &order, &game, Some(&Packs(3)), Some((&list, "paths.csv"))).unwrap();
        assert_eq!(
            named[0].wins,
            [
                contest("a.pak", Some("base\\dog.mesh"), 1, "B"),
                contest("a.pak", Some("cat.mesh"), 1, "B"),
                contest("a.pak", None, 1, "B")
            ]
        );
    }

    #[test]
    fn mods_in_the_games_folder_lose_to_the_lists() {
        /// Three archives with one file, the first in the game's folder.
        struct Packs;
        impl GamePlugin for Packs {
            fn game(&self) -> &stroma_game_api::Game {
                &stroma_crimson_desert::GAME
            }
            fn mods_there(&self, _: &Path) -> Vec<stroma_game_api::ModThere> {
                let one = |name: &str, enabled| stroma_game_api::ModThere {
                    name: name.into(),
                    enabled,
                    paths: vec![name.to_owned()],
                    ..stroma_game_api::ModThere::default()
                };
                vec![one("Its", true), one("Off", false)]
            }
            fn packed(&self, game: &Path, files: &[ModFile], _: &[String]) -> Vec<Packed> {
                let mut archives: Vec<Holder> = files
                    .iter()
                    .filter(|f| f.path.to_lowercase().ends_with(".utoc"))
                    .map(|f| {
                        let is_there = f.source().starts_with(game);
                        let by = if is_there { By::There } else { By::List };
                        Holder { path: f.path.into(), order: f.copies[0].order, files: 1, by }
                    })
                    .collect();
                archives.sort_by_key(|a| (a.by == By::There, std::cmp::Reverse(a.order)));
                vec![Packed { hash: 1, name: Some("cat".into()), archives }]
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        crate::testing::touch(&setup.mods_dir(), &["A\\a.utoc", "A\\a.ucas", "B\\b.utoc"]);
        let game = tmp.path().join("Game");
        crate::testing::touch(&game, &["Its\\its.utoc", "Off\\off.utoc"]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["A", "B"] {
            order.set_enabled(name, true).unwrap();
        }
        let found = find(&setup, &order, &game, Some(&Packs), None).unwrap();
        let [its, a, b] = &found[..] else { panic!("{found:?}") };
        assert_eq!((its.name.as_str(), &its.loses[0].decided), ("Its", &Some(Decided::There)));
        assert_eq!((a.name.as_str(), &a.loses[0].decided), ("A", &Some(Decided::List)));
        assert!(a.overridden, "what belongs to its archive is lost with it");
        assert_eq!(b.wins[0].mods, ["A", "Its"]);
    }

    #[test]
    fn a_rule_says_who_wins_the_files_it_is_about() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::touch(&mods.join("Alpha"), &["sky\\a.dds", "b.dds"]);
        std::fs::write(mods.join("Alpha\\Mod.toml"), "parts = \"variants\"\n\n[[part]]\nfolder = \"Blue\"\n").unwrap();
        crate::testing::touch(&mods.join("Alpha\\Blue"), &["sky\\a.dds"]);
        crate::testing::touch(&mods.join("Beta"), &["sky\\a.dds", "b.dds"]);
        crate::testing::touch(&mods.join("Gamma"), &["Sky\\A.dds", "b.dds"]);
        crate::testing::touch(&setup.output_dir(), &["b.dds"]);
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        for name in ["Alpha", "Beta", "Gamma"] {
            order.set_enabled(name, true).unwrap();
        }
        let game = tmp.path().join("Game");
        let winners = |order: &LoadOrder| {
            let (index, layers) = session::compile(&setup, order, &game, None).unwrap();
            ["sky\\a.dds", "b.dds"].map(|path| {
                let file = index.file(path).unwrap();
                assert!(file.source.is_file(), "{}", file.source.display());
                layers[file.winner].name.clone()
            })
        };
        let before = find(&setup, &order, &game, None, None).unwrap();
        assert_eq!(winners(&order), ["Gamma", "Game Output"]);
        let rule = |scope| crate::library::rules::Rule { winner: "Alpha".into(), loser: "Gamma".into(), scope };
        order.rules = vec![rule(crate::library::rules::Scope::Folder("sky".into()))];
        assert_eq!(winners(&order), ["Alpha > Blue", "Game Output"], "with its part over its own");
        let found = find(&setup, &order, &game, None, None).unwrap();
        let of = |name: &str| found.iter().find(|m| m.name == name).unwrap();
        let sky = |mods: &[&str]| Contest::new("sky\\a.dds", None, mods.iter().map(|&m| m.to_owned()).collect());
        assert_eq!(of("Alpha").wins, [sky(&["Beta", "Gamma"])], "over the one in between too");
        let mut lost = sky(&["Alpha"]);
        lost.decided = Some(Decided::Rule { rule: order.rules[0].clone() });
        assert_eq!(of("Beta").loses[1], lost, "by the rule too");
        assert_eq!(of("Gamma").loses, [Contest::new("b.dds", None, vec!["Game Output".into()]), lost]);
        order.rules = vec![rule(crate::library::rules::Scope::Mod)];
        assert_eq!(winners(&order), ["Alpha > Blue", "Game Output"], "nothing wins over what the game wrote");
        order.rules[0].loser = session::OUTPUT.into();
        assert_eq!(winners(&order)[1], "Game Output", "not by a rule that names it either");
        order.set_enabled("Gamma", false).unwrap();
        assert_eq!(winners(&order), ["Beta", "Game Output"], "a rule over a mod that is off says nothing");
        order.set_enabled("Gamma", true).unwrap();
        order.rules.clear();
        assert_eq!(find(&setup, &order, &game, None, None).unwrap(), before);
    }

    #[test]
    fn a_mods_part_over_its_own_files_is_no_conflict() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::touch(&mods.join("Parts"), &["x.txt", "Blue\\x.txt"]);
        std::fs::write(mods.join("Parts\\Mod.toml"), "parts = \"variants\"\n\n[[part]]\nfolder = \"Blue\"\n").unwrap();
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("Parts", true).unwrap();
        assert_eq!(find(&setup, &order, &tmp.path().join("Game"), None, None).unwrap(), []);
    }

    #[test]
    fn a_conflicts_file_is_found_in_the_part_the_game_gets_it_from() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Library\\Game"));
        setup.create_folders().unwrap();
        let mods = setup.mods_dir();
        crate::testing::touch(&mods.join("Parts"), &["x.txt", "only.txt", "Blue\\x.txt"]);
        crate::testing::touch(&mods.join("Other"), &["Data\\Shared.xml"]);
        std::fs::write(mods.join("Parts\\Mod.toml"), "parts = \"variants\"\n\n[[part]]\nfolder = \"Blue\"\n").unwrap();
        let mut order = setup.load_order(&FolderName::new(crate::library::FIRST_PROFILE).unwrap()).unwrap().0;
        order.set_enabled("Parts", true).unwrap();
        order.set_enabled("Other", true).unwrap();

        assert_eq!(source(&setup, &order, "Parts", "x.txt"), Some(mods.join("Parts\\Blue\\x.txt")), "the part's copy");
        assert_eq!(source(&setup, &order, "Parts", "only.txt"), Some(mods.join("Parts\\only.txt")));
        assert!(source(&setup, &order, "Other", "data\\shared.xml").is_some(), "spelt as another mod spells it");
        assert_eq!(source(&setup, &order, "Other", "x.txt"), None, "another mod's file");
        assert_eq!(source(&setup, &order, "Gone", "x.txt"), None);
    }

    /// The conflicts of a real library's first profile: `STROMA_LIBRARY` names the game's folder in it, `STROMA_GAME` the
    /// game's, `STROMA_PLUGIN` its Steam number. Only reads.
    #[test]
    #[ignore = "reads a real library"]
    fn real_mods() {
        let var = |name: &str| std::env::var(name).unwrap();
        let (setup, game) = (GameSetup::at(var("STROMA_LIBRARY")), PathBuf::from(var("STROMA_GAME")));
        let plugin = crate::plugins::for_steam(var("STROMA_PLUGIN").parse().unwrap());
        let order = LoadOrder::load(&setup.dir.join("Profiles").join(crate::library::FIRST_PROFILE)).unwrap();
        let start = std::time::Instant::now();
        let (index, layers) = session::compile(&setup, &order, &game, plugin).unwrap();
        println!("{} files compiled in {:?}", index.files().count(), start.elapsed());
        let start = std::time::Instant::now();
        let found = find(&setup, &order, &game, plugin, None).unwrap();
        println!("conflicts in {:?}", start.elapsed());
        let mut names: BTreeMap<String, Vec<(&str, &str)>> = BTreeMap::new();
        for file in index.files().filter(|f| plugin.is_some_and(|p| p.by_name(&f.path))) {
            let name = files_name(&file.path);
            names.entry(name).or_default().push((owner(&layers[file.winner]), &file.path));
        }
        let shared = names.values().filter(|all| all.iter().any(|(of, _)| *of != all[0].0)).count();
        println!("names two mods still bring: {shared}");
        for m in &found {
            let gone = if m.overridden { " (nothing left)" } else { "" };
            println!("{}: wins {}, loses {}{gone}", m.name, m.wins.len(), m.loses.len());
            for c in m.loses.iter().filter(|c| !c.values.is_empty() || c.game_file.is_some()) {
                println!("    {} ({:?}) to {:?}: {} values", c.path, c.game_file, c.mods, c.values.len());
                for v in c.values.iter().take(6) {
                    println!("        {} = {}, not {}", v.at, v.gets, v.instead);
                }
            }
        }
    }

    fn files_name(path: &str) -> String {
        path.rsplit('\\').next().unwrap_or(path).to_lowercase()
    }
}
