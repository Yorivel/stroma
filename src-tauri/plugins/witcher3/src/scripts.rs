//! The game's scripts that mods bring changed copies of (`Mods\<mod>\content\scripts\game\r4Player.ws`): the game takes the
//! first mod's alone. What several mods change goes into one copy ([`merge`]), in a folder of Stroma's that comes first. So does
//! a copy made for an earlier version of the game, with what the update changed ([`versions`](crate::versions)).
//! Scripts of a mod's own, also those that add to the game's by annotations, need nothing.
//!
//! What Script Merger made (`mod0000_MergedFiles`) stays in use where a mod in the list has it: most lists on Nexus Mods bring
//! one. A mod that isn't in it, as it came to the list later, is merged with it ([`taken`]).
//!
//! What came of a script is kept while the game's and the mods' files, and the mods' order, stay as they are ([`From`]): the
//! conflicts ask after each change to the list, and the launch then takes what they found.

use std::cell::{Cell, OnceCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use stroma_game_api::{
    at_once, io, mod_of, stamp, Clash, ClashSide, Clashes, Content, Made, Making, ModFile, Result, Stamp, Together,
    Unfit,
};

use stroma_game_api::text::text_of;

use crate::facts::{is_script, Of};
use crate::order::{self, split, Folder, MERGED};
use crate::versions::{self, Versions};
use stroma_red_scripts::functions;
use stroma_red_scripts::merge::{merge, plain, Merged};
use stroma_red_scripts::whole::lacks_some;

/// Where the game has its own.
const OWN: &str = r"content\content0\scripts";

/// A mod's copy of a script.
struct Copy<'a> {
    order: usize,
    path: &'a str,
    from: &'a str,
    source: PathBuf,
}

/// A script mods bring, the first one's winning.
struct Script<'a> {
    /// Its path among the game's scripts, as the first mod writes it.
    name: &'a str,
    copies: Vec<Copy<'a>>,
    /// Whether the first copy is one that a merging program made.
    is_merged: bool,
}

impl Script<'_> {
    /// Whose copy it is, for a clash.
    fn side(&self, at: usize) -> ClashSide {
        ClashSide { order: self.copies[at].order, path: self.copies[at].path.to_owned() }
    }

    /// Where the `merged` copies contradict each other; `taken`: which of its copies they are.
    fn clashes(&self, merged: &Merged, taken: &[usize]) -> Vec<Clash> {
        merged.for_user(&format!(r"scripts\{}", self.name), |at| self.side(taken[at]))
    }
}

/// The scripts that `folders` have.
fn scripts<'a>(files: &'a [ModFile<'a>], folders: &[Folder]) -> Vec<Script<'a>> {
    const SCRIPTS: &str = r"content\scripts\";
    let mut found: BTreeMap<String, Vec<(usize, &str, Copy)>> = BTreeMap::new();
    for file in files.iter().filter(|file| is_script(file.path)) {
        let Some((folder, inside)) = split(file.path) else { continue };
        let name = inside
            .get(SCRIPTS.len()..)
            .filter(|_| inside.get(..SCRIPTS.len()).is_some_and(|start| start.eq_ignore_ascii_case(SCRIPTS)));
        let place = folders.iter().position(|one| one.name.eq_ignore_ascii_case(folder));
        let (Some(name), Some(place), Some(copy)) = (name, place, file.copies.last()) else { continue };
        let copy = Copy { order: copy.order, path: file.path, from: copy.from, source: copy.source.clone() };
        found.entry(name.to_lowercase()).or_default().push((place, name, copy));
    }
    let each = found.into_values().map(|mut copies| {
        copies.sort_by_key(|(place, ..)| *place);
        let is_merged = order::is_merged(&folders[copies[0].0].name);
        Script { name: copies[0].1, copies: copies.into_iter().map(|(.., copy)| copy).collect(), is_merged }
    });
    each.collect()
}

fn read(path: &Path) -> Result<String> {
    std::fs::read(path).map(|bytes| text_of(&bytes)).map_err(io("read", path))
}

/// A script made into one.
struct Ready {
    /// Which of the copies are in it, the one that wins first; what else is said of copies counts by the places in here.
    taken: Vec<usize>,
    /// None: the first one does as it is, or the game has no such script.
    merged: Option<Merged>,
    old: Vec<Old>,
}

/// A mod's copy that was made for an earlier version of the game.
struct Old {
    /// Its place among those taken.
    at: usize,
    /// The functions with the mod's lines where the update changed the same ones, and with the update's.
    both: Vec<String>,
    without: Vec<String>,
}

/// What the mods' scripts are looked at with.
struct Known<'a> {
    versions: Arc<Versions>,
    game: &'a Path,
    files: &'a [ModFile<'a>],
    /// The game's scripts, and what they are known by.
    own: OnceCell<(Vec<(String, PathBuf)>, u64)>,
    names: OnceCell<Option<Arc<Names>>>,
    theirs: OnceCell<HashSet<String>>,
    /// What all scripts there are are known by.
    all: OnceCell<u64>,
}

impl<'a> Known<'a> {
    /// `kept` as [`make`] gets it.
    fn of(game: &'a Path, files: &'a [ModFile<'a>], kept: &Path) -> Self {
        Self::with(Versions::known(kept), game, files)
    }

    fn with(versions: Arc<Versions>, game: &'a Path, files: &'a [ModFile<'a>]) -> Self {
        Self {
            versions,
            game,
            files,
            own: OnceCell::new(),
            names: OnceCell::new(),
            theirs: OnceCell::new(),
            all: OnceCell::new(),
        }
    }

    fn own(&self) -> &(Vec<(String, PathBuf)>, u64) {
        self.own.get_or_init(|| versions::scripts(&self.game.join(OWN)).unwrap_or_default())
    }

    /// Whether `name` is in one of the game's scripts or of the mods' own, or a function that a mod adds in its copy of one of the
    /// game's (another name in those may be one the game had). All are read once it is asked.
    fn is_there(&self, name: &str) -> bool {
        let own = self.names.get_or_init(|| names_of(self.own()));
        // (what can't be read may have it)
        own.as_ref().is_none_or(|own| own.all.contains(name) || self.theirs().contains(name))
    }

    fn theirs(&self) -> &HashSet<String> {
        self.theirs.get_or_init(|| {
            let mut all = HashSet::new();
            for file in self.files.iter().filter(|file| is_script(file.path)) {
                let path = file.path.to_ascii_lowercase();
                let Some((_, name)) = path.split_once(r"\content\scripts\") else { continue };
                let is_copy = self.game.join(OWN).join(name).is_file();
                for text in file.copies.iter().filter_map(|copy| read(&copy.source).ok()) {
                    if is_copy {
                        let lines: Vec<&str> = text.lines().collect();
                        let added = functions::functions(&text).into_iter();
                        let added = added.filter(|one| !self.versions.had(name, lines[one.lines.start]));
                        all.extend(added.map(|one| one.key.1));
                    } else {
                        all.extend(functions::names(&text));
                    }
                }
            }
            all
        })
    }

    /// What all scripts there are are known by: another one once a name may be there or gone.
    fn all(&self) -> u64 {
        *self.all.get_or_init(|| {
            let mut all = Vec::new();
            for file in self.files.iter().filter(|file| is_script(file.path)) {
                all.extend(file.copies.iter().map(|copy| (file.path.to_owned(), copy.source.clone())));
            }
            stroma_game_api::packed::hash(&format!("{} {}", self.own().1, versions::stamp(&all)))
        })
    }
}

/// What a script was made from: the same comes of it as long as this is the same.
#[derive(PartialEq, Eq)]
struct From {
    /// The game's own script.
    own: Stamp,
    /// The mods' copies, the one that wins first.
    copies: Vec<Stamp>,
    is_merged: bool,
    versions: u64,
}

/// What came of a script.
struct Kept {
    from: From,
    /// [`Known::all`], where a name was asked for.
    all: Option<u64>,
    ready: Arc<Ready>,
}

/// How often each script is kept: a mod that is switched off for a moment and on again changes nothing in the end.
const KEPT: usize = 2;

/// [`put_together`], unless it was and nothing has changed since.
fn ready(game: &Path, script: &Script, known: &Known) -> Result<Arc<Ready>> {
    static MADE: LazyLock<Mutex<HashMap<PathBuf, Vec<Kept>>>> = LazyLock::new(Mutex::default);
    let made = || MADE.lock().unwrap_or_else(PoisonError::into_inner);
    let own = game.join(OWN).join(script.name.to_lowercase());
    // (looked at before they are read: what changes meanwhile counts as another the next time)
    let from = From {
        own: stamp(&own),
        copies: script.copies.iter().map(|copy| stamp(&copy.source)).collect(),
        is_merged: script.is_merged,
        versions: known.versions.stamp(),
    };
    let is_same = |one: &Kept| one.from == from && one.all.is_none_or(|all| all == known.all());
    if let Some(ready) = made().get(&own).and_then(|all| all.iter().find(|one| is_same(one))).map(|one| &one.ready) {
        return Ok(ready.clone());
    }
    let asked = Cell::new(false);
    let is_there = |name: &str| {
        asked.set(true);
        known.is_there(name)
    };
    let ready = Arc::new(put_together(&own, script, &known.versions, &is_there)?);
    let all = asked.get().then(|| known.all());
    let mut made = made();
    let its = made.entry(own).or_default();
    its.retain(|one| one.from != from);
    its.insert(0, Kept { from, all, ready: ready.clone() });
    its.truncate(KEPT);
    Ok(ready)
}

/// `script` made into one; `own`: the game's.
fn put_together(own: &Path, script: &Script, known: &Versions, is_there: &dyn Fn(&str) -> bool) -> Result<Ready> {
    let first = |taken| Ready { taken, merged: None, old: Vec::new() };
    if !own.is_file() {
        let used = if script.is_merged { 1 } else { script.copies.len() };
        return Ok(first((0..used).collect()));
    }
    let own = read(own)?;
    let mut copies = script.copies.iter().map(|copy| read(&copy.source)).collect::<Result<Vec<_>>>()?;
    let taken = if script.is_merged {
        taken(&own, &copies, &|line| known.had(script.name, line))
    } else {
        (0..copies.len()).collect()
    };
    let mut at = 0..;
    copies.retain(|_| at.next().is_some_and(|at| taken.contains(&at)));
    let mut old = Vec::new();
    for (at, copy) in copies.iter_mut().enumerate() {
        if let Some(carried) = known.carried(script.name, &own, copy, is_there) {
            *copy = carried.text;
            old.push(Old { at, both: carried.both, without: carried.without });
        }
    }
    // (a copy that is older than some of the game's script goes to the game with that too, also when no other mod has one)
    if copies.len() < 2 && old.is_empty() && !copies.iter().any(|copy| lacks_some(copy, &own)) {
        return Ok(first(taken));
    }
    let merged = merge(&own, &copies.iter().map(String::as_str).collect::<Vec<_>>());
    Ok(Ready { taken, merged: Some(merged), old })
}

/// Which of the `copies` of the game's script `own` are used, the first being one that a merging program made: that one, and those
/// of the mods it was made without. A mod with a line of its own in it was there, and what is missing of it was left out by whoever
/// made it. `had`: whether an earlier version of the game had a line, which says nothing about the mod then.
fn taken(own: &str, copies: &[String], had: &dyn Fn(&str) -> bool) -> Vec<usize> {
    // (braces and the like are everywhere)
    let lines = |text: &str| -> HashSet<String> {
        text.lines().map(plain).filter(|line| line.chars().any(char::is_alphanumeric)).collect()
    };
    let (own, merged) = (lines(own), lines(&copies[0]));
    let is_missing = |at: &usize| {
        let mut its = lines(&copies[*at]).into_iter().filter(|line| !own.contains(line) && !had(line)).peekable();
        its.peek().is_some() && !its.any(|line| merged.contains(&line))
    };
    std::iter::once(0).chain((1..copies.len()).filter(is_missing)).collect()
}

/// Puts the merged scripts into `making`; whether there are any. `kept`: where what is known of the game's versions is kept.
///
/// # Errors
/// A script that can't be read.
pub fn make(game: &Path, files: &[ModFile], folders: &[Folder], kept: &Path, making: &mut Making) -> Result<bool> {
    let scripts = scripts(files, folders);
    if scripts.is_empty() {
        return Ok(false);
    }
    versions::remember(&game.join(OWN), kept)?;
    let known = Known::of(game, files, kept);
    let mut any = false;
    // (the mods that a merge was made without, by who brings it)
    let mut added: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut contested: BTreeMap<(String, Contested), Vec<String>> = BTreeMap::new();
    for script in scripts {
        let ready = ready(game, &script, &known)?;
        let Ready { taken, merged: Some(merged), old } = &*ready else { continue };
        any = true;
        let its_mod = |at: usize| mod_of(script.copies[taken[at]].from);
        if script.is_merged && taken.len() > 1 {
            added.entry(its_mod(0).to_owned()).or_default().extend((1..taken.len()).map(|at| its_mod(at).to_owned()));
        }
        for old in old {
            let copy = &script.copies[taken[old.at]];
            let merged = split(copy.path).is_some_and(|(folder, _)| order::is_merged(folder));
            let both = if merged { Contested::Merged } else { Contested::Mods };
            for (whose, functions) in [(both, &old.both), (Contested::Games, &old.without)] {
                if !functions.is_empty() {
                    let place =
                        format!("{}: {}", script.name.rsplit('\\').next().unwrap_or_default(), functions.join(", "));
                    contested.entry((mod_of(copy.from).to_owned(), whose)).or_default().push(place);
                }
            }
        }
        making.told.extend(merged.remarks.iter().map(|remark| remark.told(script.name, its_mod)));
        making.clashes.extend(script.clashes(merged, taken));
        making.made.push(Made {
            path: format!(r"Mods\{MERGED}\content\scripts\{}", script.name),
            content: Content::Bytes(merged.text.clone().into_bytes()),
            from: vec![format!(r"{OWN}\{}", script.name)],
        });
    }
    for (merge, mods) in added {
        let names: Vec<String> = mods.into_iter().collect();
        making.told.push(format!(
            "The merged scripts in {merge} were made without {}. Stroma merges what is missing into them, and your files stay as \
             they are.",
            names.join(", ")
        ));
    }
    for ((name, whose), places) in contested {
        let to = if whose == Contested::Games { &mut making.notes } else { &mut making.told };
        to.push(whose.told(&name, &places));
    }
    Ok(any)
}

/// Whose lines are used where a mod made for an earlier version of the game and an update changed the same ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Contested {
    Mods,
    /// Those a merging program made.
    Merged,
    Games,
}

impl Contested {
    /// What the user is told of the mod `name`; `places`: its scripts with their functions.
    fn told(self, name: &str, places: &[String]) -> String {
        const SHOWN: usize = 4;
        let more = places.len().saturating_sub(SHOWN);
        let more = if more > 0 { format!("; and in {more} more scripts") } else { String::new() };
        let places = places.iter().take(SHOWN).cloned().collect::<Vec<_>>().join("; ");
        let what = match self {
            Self::Mods => "The mod's are used there. An update of the mod would have both.",
            Self::Merged => "Its own are used there. Switched off, Stroma merges the mods' scripts anew.",
            Self::Games => "The game's are used there, as the mod's no longer work.",
        };
        format!(
            "{name} was made for an earlier version of the game, and the game's updates changed the same lines ({places}{more}). \
             {what}"
        )
    }
}

/// The names a script can be known to miss: classes, and functions outside of them (in lower case).
#[derive(Debug, Default)]
pub(crate) struct Names {
    pub classes: HashSet<String>,
    pub functions: HashSet<String>,
    /// Every name there is, also inside of classes and functions; only of the game's scripts.
    all: HashSet<String>,
}

impl Names {
    pub fn add(&mut self, text: &str) {
        self.classes.extend(functions::classes(text));
        // (one that only changes another's looks like it, but doesn't have it)
        let wrapped = functions::wrapped(text);
        let outside = functions::functions(text).into_iter().filter(|function| function.key.0.is_empty());
        self.functions.extend(outside.map(|its| its.key.1.to_lowercase()).filter(|name| !wrapped.contains(name)));
    }
}

/// The names in the game's `scripts`; None: one can't be read. Kept, as the mod list asks after each change.
fn names_of((scripts, stamp): &(Vec<(String, PathBuf)>, u64)) -> Option<Arc<Names>> {
    static KEPT: Mutex<Option<(u64, Arc<Names>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, names)) = kept.as_ref().filter(|(of, _)| of == stamp) {
        return Some(names.clone());
    }
    let each = at_once(scripts, |(_, path)| {
        let text = read(path).ok()?;
        let mut names = Names { all: functions::names(&text), ..Names::default() };
        names.add(&text);
        Some(names)
    });
    let mut names = Names::default();
    for its in each {
        let its = its?;
        names.classes.extend(its.classes);
        names.functions.extend(its.functions);
        names.all.extend(its.all);
    }
    let names = Arc::new(names);
    *kept = Some((*stamp, names.clone()));
    Some(names)
}

/// The mods' scripts that change by annotations what is nowhere, neither in the game nor in a mod ([`GamePlugin::unfit`]):
/// a class, or a function outside of classes. The game switches such a mod's scripts off at its start, and says no more than its
/// name.
///
/// [`GamePlugin::unfit`]: stroma_game_api::GamePlugin::unfit
pub(crate) fn unfit(game: &Path, scripts: &[Of]) -> Vec<Unfit> {
    let wanted: Vec<_> =
        scripts.iter().filter(|(.., its)| !its.annotated.is_empty() || !its.wrapped.is_empty()).collect();
    let Some(own) = versions::scripts(&game.join(OWN)).ok().filter(|(own, _)| !wanted.is_empty() && !own.is_empty())
    else {
        return Vec::new();
    };
    let Some(own) = names_of(&own) else { return Vec::new() }; // (what can't be read may have it)
    let of_mods = |has: &dyn Fn(&Names) -> bool| scripts.iter().any(|(.., its)| has(&its.names));
    let lost = |(path, order, its): &Of| {
        let has_class = |name: &String| own.classes.contains(name) || of_mods(&|its| its.classes.contains(name));
        let has_function = |name: &String| own.functions.contains(name) || of_mods(&|its| its.functions.contains(name));
        let classes = its.annotated.iter().filter(|class| !has_class(class));
        let lost: Vec<&str> =
            classes.chain(its.wrapped.iter().filter(|name| !has_function(name))).map(String::as_str).collect();
        let (shown, more) = lost.split_at(lost.len().min(3));
        let more = if more.is_empty() { String::new() } else { format!(" and {} more", more.len()) };
        let why = format!(
            "changes {}{more}, which neither the game nor another mod has, so the game won't use the mod's scripts",
            shown.join(", ")
        );
        let file = path.rsplit('\\').next().unwrap_or(path).to_owned();
        (!lost.is_empty()).then_some(Unfit { order: Some(*order), file, why, ..Unfit::default() })
    };
    wanted.into_iter().filter_map(lost).collect()
}

/// The mods' copies of scripts with a function in a class that another mod adds to it by an annotation: it is there twice then,
/// and the game stops at its start. Mostly what a merging program made of an earlier version of that mod, which had the function
/// in its copy of the script.
pub(crate) fn twice(game: &Path, files: &[ModFile], scripts: &[Of]) -> Vec<Unfit> {
    let mut added: HashMap<&functions::Key, usize> = HashMap::new();
    for (_, order, its) in scripts {
        added.extend(its.added.iter().map(|key| (key, *order)));
    }
    if added.is_empty() {
        return Vec::new();
    }
    let place = |path: &str| {
        let (folder, _) = split(path)?;
        let lower = path.to_lowercase();
        let (_, name) = lower.split_once(r"\content\scripts\")?;
        Some((order::is_merged(folder), name.to_owned()))
    };
    let places: Vec<_> = scripts.iter().map(|(path, ..)| place(path)).collect();
    // (of a script that a merging program made, the mods' own copies aren't used, but for those it was made without)
    let merged: HashSet<&String> =
        places.iter().flatten().filter(|(merged, _)| *merged).map(|(_, name)| name).collect();
    let missing = OnceCell::new();
    let is_missing = |path: &str| missing.get_or_init(|| missing_in_merges(game, files)).contains(path);
    let its_mod = |order: usize| {
        let copies = files.iter().filter_map(|file| file.copies.last());
        copies.into_iter().find(|copy| copy.order == order).map_or("another mod", |copy| mod_of(copy.from))
    };
    let mut all = Vec::new();
    for ((path, order, its), place) in scripts.iter().zip(&places) {
        let Some((is_merged, name)) = place else { continue };
        let there: Vec<_> = its.methods.iter().filter_map(|key| Some((key.1.as_str(), *added.get(key)?))).collect();
        let Some((_, other)) = there.first() else { continue };
        if !is_merged && merged.contains(name) && !is_missing(path) {
            continue;
        }
        let more = there.len() - 1;
        let more = if more == 0 { String::new() } else { format!(" and {more} more") };
        let what = if *is_merged {
            "It was merged from an earlier version of a mod. Switched off, Stroma merges the scripts anew."
        } else {
            "Switch one of the two off, unless an update is without it."
        };
        all.push(Unfit {
            order: Some(*order),
            file: path.rsplit('\\').next().unwrap_or(path).to_owned(),
            why: format!(
                "has {}{more}, which another mod adds as well, so the game stops at its start with a script error. {what}",
                there[0].0
            ),
            needed: format!(" The other mod: {}.", its_mod(*other)),
            ..Unfit::default()
        });
    }
    all
}

/// The mods' copies of scripts that Stroma merges into one that a merging program made without them ([`taken`]), by their paths.
fn missing_in_merges(game: &Path, files: &[ModFile]) -> HashSet<String> {
    let known = Known::with(Versions::at_hand(), game, files);
    let all = scripts(files, &order::folders(files));
    let merges = all.iter().filter(|script| script.is_merged && script.copies.len() > 1);
    let used = merges.filter_map(|script| Some((script, ready(game, script, &known).ok()?)));
    used.flat_map(|(script, ready)| {
        ready.taken[1..].iter().map(|&at| script.copies[at].path.to_owned()).collect::<Vec<_>>()
    })
    .collect()
}

/// Where the mods' scripts contradict each other. `kept` as [`make`] gets it.
pub fn clashes(game: &Path, files: &[ModFile], kept: &Path) -> Clashes {
    let mut all = Clashes::default();
    let known = Known::of(game, files, kept);
    for script in scripts(files, &order::folders(files)).into_iter().filter(|script| script.copies.len() > 1) {
        match ready(game, &script, &known).as_deref() {
            Ok(Ready { taken, merged: Some(merged), .. }) => {
                // (what a merging program made stays in use: its player knows of merges)
                if !script.is_merged {
                    let orders = taken.iter().map(|&at| script.copies[at].order).collect();
                    all.together.push(Together { file: script.name.to_owned(), orders });
                }
                all.found.extend(script.clashes(merged, taken));
            }
            Ok(Ready { taken, .. }) => {
                let same = |at: usize| {
                    let bytes = |copy: &Copy| std::fs::read(&copy.source).ok();
                    bytes(&script.copies[0]) == bytes(&script.copies[at])
                };
                let mods = taken.iter().copied().filter(|&at| at == 0 || !same(at));
                let whole = Merged::whole(mods.map(|at| (at, String::new())).collect());
                all.found.extend(script.clashes(&whole, taken));
            }
            Err(e) => all.unread.push(e.to_string()),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use stroma_game_api::ModCopy;

    use super::*;
    use crate::facts::of_mods;

    #[test]
    fn a_mod_that_a_merge_was_made_without_is_told_from_one_in_it() {
        let own = "function A()\n{\n\tx = 1;\n\ty = 2;\n\tz = 3;\n}\n";
        let merge = own.replace("x = 1", "x = 10").replace("y = 2", "y = 20");
        let copies = [
            merge.clone(),
            own.replace("x = 1", "x = 10"),
            // (whoever made the merge left the other line out)
            own.replace("y = 2", "\ty  =  20").replace("z = 3", "z = 30"),
            own.replace("z = 3", "z = 33"),
            own.to_owned(),
            // (made for an earlier version of the game)
            own.replace("z = 3", "z = 0"),
            own.replace("z = 3", "}\n{"),
        ];
        assert_eq!(taken(own, &copies, &|line| line.trim() == "z = 0;"), [0, 3]);
        assert_eq!(taken(own, &copies[..1], &|_| false), [0]);
    }

    #[test]
    fn a_script_is_put_together_again_once_something_is_another() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("game");
        let write = |path: PathBuf, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        };
        let own = "function A()\n{\n\tx = 1;\n\n\ty = 2;\n}\n";
        let games = game.join(OWN).join("a.ws");
        write(games.clone(), own);
        let one = write(dir.path().join("1.ws"), &own.replace("x = 1", "x = 10"));
        let two = write(dir.path().join("2.ws"), &own.replace("x = 1", "x = 11").replace("y = 2", "y = 20"));
        let made = |sources: [&PathBuf; 2]| {
            let copies = sources.map(|source| Copy { order: 0, path: "", from: "", source: source.clone() });
            let script = Script { name: "a.ws", copies: copies.into(), is_merged: false };
            ready(&game, &script, &Known::of(&game, &[], &dir.path().join("kept"))).unwrap()
        };
        let text = |ready: &Ready| ready.merged.as_ref().unwrap().text.replace("\r\n", "\n");
        let first = made([&one, &two]);
        assert!(Arc::ptr_eq(&first, &made([&one, &two])), "nothing is another");
        let turned = made([&two, &one]);
        assert!(text(&first).contains("x = 10;") && text(&turned).contains("x = 11;"), "the order counts");
        assert!(Arc::ptr_eq(&first, &made([&one, &two])), "as it was before");
        write(two.clone(), &own.replace("y = 2", "y = 200"));
        assert!(text(&made([&one, &two])).contains("y = 200;"));
        write(games, &format!("{own}function B()\n{{\n}}\n"));
        assert!(text(&made([&one, &two])).contains("function B()"), "the game's own is another");
        std::fs::remove_file(&two).unwrap();
        let script = [&one, &two].map(|source| Copy { order: 0, path: "", from: "", source: source.clone() });
        let script = Script { name: "a.ws", copies: script.into(), is_merged: false };
        assert!(ready(&game, &script, &Known::of(&game, &[], &dir.path().join("kept"))).is_err(), "it can't be read");
    }

    #[test]
    fn a_copy_older_than_a_function_of_the_game_gets_it_also_alone() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        };
        let class = |inside: &str| format!("class A\n{{\n\tfunction One()\n\t{{\n{inside}\t}}\n}}\n");
        let own = class("").replace("\t}\n}\n", "\t}\n\n\tfunction New()\n\t{\n\t}\n}\n");
        write(&format!(r"{OWN}\game\a.ws"), &own);
        write(&format!(r"{OWN}\game\b.ws"), &class(""));
        let (old, fits) = (write("a.ws", &class("\t\tMine();\n")), write("b.ws", &class("\t\tMine();\n")));
        let file = |path, source| ModFile { path, copies: vec![ModCopy { order: 0, from: "", source, over: &[] }] };
        let files =
            [file(r"Mods\modA\content\scripts\game\a.ws", old), file(r"Mods\modA\content\scripts\game\b.ws", fits)];
        let mut making = Making::default();
        assert!(make(dir.path(), &files, &order::folders(&files), &dir.path().join("kept"), &mut making).unwrap());
        let [made] = &making.made[..] else { panic!("the one that fits stays as it is: {:?}", making.made) };
        let Content::Bytes(text) = &made.content else { panic!("it is made anew") };
        let text = text_of(text);
        assert!(made.path.ends_with("a.ws") && text.contains("Mine();") && text.contains("function New()"), "{text}");
    }

    #[test]
    fn a_script_for_a_class_that_is_nowhere_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        };
        write(&format!(r"{OWN}\game\a.ws"), "class CThere\n{\n}\n");
        let own = write("own.ws", "class COfAMod\n{\n}\n@addField( CThere )\nvar a : int;\n");
        let lost = write("lost.ws", "@addField( COfAMod ) var a : int;\n@wrapMethod( CGone ) function B() { }\n");
        let file = |path, source, order| ModFile { path, copies: vec![ModCopy { order, from: "", source, over: &[] }] };
        let paths = [r"Mods\modA\content\scripts\local\own.ws", r"Mods\modB\content\scripts\local\lost.ws"];
        let files = [file(paths[0], own, 0), file(paths[1], lost, 1)];
        let found = unfit(dir.path(), &of_mods(&files));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].order, found[0].file.as_str()), (Some(1), "lost.ws"));
        assert!(found[0].why.starts_with("changes CGone, which"));
        // (a patch for a mod that isn't there)
        let patch = write("patch.ws", "@wrapMethod\nfunction swx1()\n{\n}\n");
        let its_mod = write("its.ws", "function SWX1()\n{\n}\n");
        let patched = [file(paths[0], patch, 0), file(paths[1], its_mod, 1)];
        let alone = unfit(dir.path(), &of_mods(&patched[..1]));
        assert!(alone[0].why.starts_with("changes swx1, which neither the game nor"), "{alone:?}");
        assert_eq!(unfit(dir.path(), &of_mods(&patched)), []);
        // (a game whose scripts aren't there tells nothing)
        assert_eq!(unfit(&dir.path().join("none"), &of_mods(&files)), []);
    }

    #[test]
    fn a_function_that_an_old_merge_has_and_a_mod_adds_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let menu = write("menu.ws", "class CMenu extends CBase\n{\n\tfunction Hide() : bool\n\t{\n\t}\n}\n");
        let state = write("state.ws", "state Swim in CMenu\n{\n\tevent OnHide()\n\t{\n\t}\n}\n");
        let adds = "// @addMethod( CMenu ) function Not()\n@addMethod( CMenu ) function Hide() : bool\n{\n}\n\
                    @addMethod(CMenuStateSwim)\nfunction OnHide()\n{\n}\n@wrapMethod( CMenu )\nfunction Show()\n{\n}\n";
        let adds = write("adds.ws", adds);
        let file = |path, source: &PathBuf, order, from| ModFile {
            path,
            copies: vec![ModCopy { order, from, source: source.clone(), over: &[] }],
        };
        let merged = file(r"Mods\mod0000_MergedFiles\content\scripts\game\menu.ws", &menu, 0, "Merge");
        let old = file(r"Mods\modOld\content\scripts\game\Menu.ws", &menu, 1, "Old");
        let hud = file(r"Mods\modHud\content\scripts\local\adds.ws", &adds, 2, "Hud");
        let swim = file(r"Mods\modOld\content\scripts\game\swim.ws", &state, 1, "Old");
        let game = dir.path().join("game");
        let told = |files: &[ModFile]| twice(&game, files, &of_mods(files));
        let all = [merged, old, hud, swim];
        let found = told(&all);
        let of: Vec<_> = found.iter().map(|its| (its.order, its.file.as_str())).collect();
        assert_eq!(of, [(Some(0), "menu.ws"), (Some(1), "swim.ws")], "the copy that isn't used says nothing");
        assert!(found[0].why.starts_with("has Hide, which another mod adds") && found[0].why.contains("merges"));
        assert!(found[0].needed.contains("Hud"), "{found:?}");
        assert_eq!(told(&all[1..3]).len(), 1, "without a merge the mod's own is used");
        assert_eq!(told(&all[..2]), [], "no mod adds it");

        // (a mod the merge was made without: Stroma puts its copy in too)
        let own = game.join(OWN).join("game");
        std::fs::create_dir_all(&own).unwrap();
        let plain = "class CMenu extends CBase\n{\n\tfunction Open()\n\t{\n\t}\n}\n";
        std::fs::write(own.join("menu.ws"), plain).unwrap();
        let without = write("without.ws", &plain.replace("Open()\n\t{\n", "Open()\n\t{\n\t\tone = 1;\n"));
        let later = "\tfunction Hide() : bool\n\t{\n\t\treturn laterOnly;\n\t}\n}\n";
        let later = write("later.ws", &format!("{}{later}", plain.strip_suffix("}\n").unwrap()));
        let files = [
            file(r"Mods\mod0000_MergedFiles\content\scripts\game\menu.ws", &without, 0, "Merge"),
            file(r"Mods\modLater\content\scripts\game\menu.ws", &later, 1, "Later"),
            file(r"Mods\modHud\content\scripts\local\adds.ws", &adds, 2, "Hud"),
        ];
        let found = told(&files);
        assert!(found.len() == 1 && found[0].order == Some(1), "{found:?}");
    }

    /// What [`unfit`] says of the same mods.
    #[test]
    #[ignore = "needs the game and a folder of mods"]
    fn real_unfit() {
        let folder = |name: &str| PathBuf::from(std::env::var_os(name).unwrap());
        let (game, mods) = (folder("STROMA_W3_GAME"), folder("STROMA_W3_MODS"));
        let (mut folders, mut found) = (vec![mods.clone()], Vec::new());
        while let Some(dir) = folders.pop() {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let within = path.strip_prefix(&mods).unwrap().to_string_lossy().into_owned();
                    found.push((within, path));
                }
            }
        }
        let copy = |from, source: &PathBuf| vec![ModCopy { source: source.clone(), from, order: 0, over: &[] }];
        let files: Vec<_> = found.iter().map(|(path, source)| ModFile { path, copies: copy(path, source) }).collect();
        let start = std::time::Instant::now();
        println!("{:#?} in {:?}", unfit(&game, &of_mods(&files)), start.elapsed());
        println!("twice: {:#?}", twice(&game, &files, &of_mods(&files)));
        for _ in 0..2 {
            let start = std::time::Instant::now();
            println!("{:#?} in {:?}", crate::natives::unfit(&game, &files, &of_mods(&files)), start.elapsed());
        }
    }

    /// Each mod in the folder `STROMA_W3_MODS` alone, as the game would get its scripts, in a folder of its own in
    /// `STROMA_W3_OUT` as the game's.
    #[test]
    #[ignore = "needs the game and a folder of mods"]
    fn real_old() {
        let folder = |name: &str| PathBuf::from(std::env::var_os(name).unwrap());
        let (game, mods, out) = (folder("STROMA_W3_GAME"), folder("STROMA_W3_MODS"), folder("STROMA_W3_OUT"));
        for of_mod in std::fs::read_dir(mods).unwrap().flatten() {
            let (mut folders, mut found) = (vec![of_mod.path()], BTreeMap::new());
            while let Some(dir) = folders.pop() {
                for entry in std::fs::read_dir(dir).unwrap().flatten() {
                    let (path, lower) = (entry.path(), entry.path().to_string_lossy().to_lowercase());
                    if path.is_dir() {
                        folders.push(path);
                    } else if let Some((_, name)) = lower.split_once(r"\content\scripts\") {
                        found.insert(format!(r"Mods\modA\content\scripts\{name}"), path);
                    }
                }
            }
            let copy = |from, source: &PathBuf| vec![ModCopy { source: source.clone(), from, order: 0, over: &[] }];
            let files: Vec<_> =
                found.iter().map(|(path, source)| ModFile { path, copies: copy(path, source) }).collect();
            let mut making = Making::default();
            make(&game, &files, &crate::order::folders(&files), &out, &mut making).unwrap();
            let id = of_mod.file_name().to_string_lossy().into_owned();
            let to = |path: &str| out.join(&id).join(OWN).join(path.split_once(r"\scripts\").unwrap().1);
            let place = |path: &str| {
                std::fs::create_dir_all(to(path).parent().unwrap()).unwrap();
                to(path)
            };
            for (path, source) in &found {
                std::fs::copy(source, place(path)).unwrap();
            }
            for made in &making.made {
                let Content::Bytes(bytes) = &made.content else { panic!() };
                std::fs::write(place(&made.path), bytes).unwrap();
            }
            println!(
                "{id}: {} scripts, {} brought here\n  {}",
                found.len(),
                making.made.len(),
                making.told.join("\n  ")
            );
            println!("  !! {}", making.notes.join("\n  !! "));
        }
    }

    /// Every pair of the mods in the folder `STROMA_W3_MODS` (each mod a folder) against the game in `STROMA_W3_GAME`.
    #[test]
    #[ignore = "needs the game and a folder of mods"]
    fn real_mods() {
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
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
        let (pairs, clean) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let (all, next) = (found.iter().collect::<Vec<_>>(), AtomicUsize::new(0));
        let one_script = |(name, copies): &(&String, &Vec<(String, String)>)| {
            let own = read(&game.join(name)).unwrap();
            for (at, (one, first)) in copies.iter().enumerate() {
                for (other, second) in &copies[at + 1..] {
                    for (a, b) in [(first, second), (second, first)] {
                        let made = merge(&own, &[a, b]);
                        let even = [a, b].iter().all(|text| functions::depth(text) == 0);
                        assert!(!even || functions::depth(&made.text) == 0, "{name}: {one} and {other}");
                        pairs.fetch_add(1, Relaxed);
                        clean.fetch_add(usize::from(made.clashes.is_empty()), Relaxed);
                        let shown = made.clashes.iter().map(|c| (c.line, c.function.as_deref()));
                        if !made.clashes.is_empty() {
                            println!("{name}: {one} / {other}: {:?}", shown.collect::<Vec<_>>());
                        }
                        for remark in &made.remarks {
                            println!("{name}: {}", remark.told(name, |at| if at == 0 { "A" } else { "B" }));
                        }
                        // (what none of the scripts has: put together word by word)
                        let known: HashSet<String> =
                            [own.as_str(), a, b].iter().flat_map(|text| text.lines()).map(plain).collect();
                        for line in made.text.lines().map(plain).filter(|line| !known.contains(line)) {
                            println!("{name}: {one} / {other}: NEW {line}");
                        }
                    }
                }
            }
        };
        std::thread::scope(|threads| {
            for _ in 0..4 {
                threads.spawn(|| {
                    while let Some(script) = all.get(next.fetch_add(1, Relaxed)) {
                        one_script(script);
                    }
                });
            }
        });
        let (pairs, clean) = (pairs.into_inner(), clean.into_inner());
        println!("{pairs} merges of {} scripts, {clean} without a contradiction", found.len());
    }

    /// What `tools/live/merges.py` compares with another program's merges: for each pair of the mods in the folders
    /// `STROMA_W3_MODS` (split by `;`, each mod a folder) that change one script of the game in `STROMA_W3_GAME`, the game's, the two
    /// and what is made of them, in a folder of its own in `STROMA_W3_OUT`.
    #[test]
    #[ignore = "needs the game and a folder of mods"]
    fn real_pairs() {
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        let folder = |name: &str| PathBuf::from(std::env::var_os(name).unwrap());
        let (game, out) = (folder("STROMA_W3_GAME").join(OWN), folder("STROMA_W3_OUT"));
        let mut found: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut all = Vec::new();
        for mods in std::env::split_paths(&std::env::var_os("STROMA_W3_MODS").unwrap()) {
            let mut folders = vec![mods.clone()];
            while let Some(dir) = folders.pop() {
                for entry in std::fs::read_dir(dir).unwrap().flatten() {
                    let (path, lower) = (entry.path(), entry.path().to_string_lossy().to_lowercase());
                    if path.is_dir() {
                        folders.push(path);
                    } else if let Some((_, name)) = lower.split_once(r"\content\scripts\") {
                        all.push((format!(r"Mods\modA\content\scripts\{name}"), path.clone()));
                        if is_script(name) && game.join(name).is_file() && !lower.contains(r"\mod0000_") {
                            let of = path.strip_prefix(&mods).unwrap().iter().next().unwrap();
                            let copies = found.entry(name.to_owned()).or_default();
                            // (one text of several mods is compared once)
                            copies.entry(read(&path).unwrap()).or_insert(of.to_string_lossy().into_owned());
                        }
                    }
                }
            }
        }
        let mut pairs = Vec::new();
        for (name, copies) in &found {
            let mut copies: Vec<_> = copies.iter().map(|(text, of)| (of, text)).collect();
            copies.sort();
            for (place, one) in copies.iter().enumerate() {
                pairs.extend(copies[place + 1..].iter().map(|other| (name, *one, *other)));
            }
        }
        // (as a launch does it: copies for an earlier version of the game are brought to this one first)
        let (root, kept) = (folder("STROMA_W3_GAME"), folder("STROMA_W3_KEPT"));
        let next = AtomicUsize::new(0);
        let work = || {
            // (what the mods' own scripts have is there)
            let copies = |source: &PathBuf| vec![ModCopy { order: 0, from: "", source: source.clone(), over: &[] }];
            let files: Vec<_> = all.iter().map(|(path, source)| ModFile { path, copies: copies(source) }).collect();
            let known = Known::of(&root, &files, &kept);
            while let Some((at, (name, (one, first), (other, second)))) =
                Some(next.fetch_add(1, Relaxed)).and_then(|at| Some((at, pairs.get(at)?)))
            {
                let own = read(&game.join(name)).unwrap();
                let dir = out.join(format!("{at:04}"));
                std::fs::create_dir_all(&dir).unwrap();
                for (file, text) in [("game.ws", &own), ("1.ws", first), ("2.ws", second)] {
                    std::fs::write(dir.join(file), text).unwrap();
                }
                let copies = [("1.ws", one), ("2.ws", other)].into_iter().enumerate();
                let copies =
                    copies.map(|(order, (file, of))| Copy { order, path: file, from: of, source: dir.join(file) });
                let script = Script { name, copies: copies.collect(), is_merged: false };
                let ready = ready(&root, &script, &known).unwrap();
                let Ready { merged: Some(merged), old, .. } = &*ready else { panic!("{name}") };
                std::fs::write(dir.join("ours.ws"), &merged.text).unwrap();
                let clashes = merged.clashes.iter().map(|c| format!("{} {:?} {:?}", c.line, c.function, c.mods));
                let old = old.iter().map(|old| format!("old {}: {:?} {:?}", old.at + 1, old.both, old.without));
                let facts: Vec<String> = [name, *one, *other].into_iter().cloned().chain(clashes).chain(old).collect();
                std::fs::write(dir.join("facts.txt"), facts.join("\n")).unwrap();
            }
        };
        std::thread::scope(|threads| {
            for _ in 0..12 {
                threads.spawn(work);
            }
        });
        println!("{} pairs of {} scripts", pairs.len(), found.len());
    }
}
