//! The game's scripts, which mods bring changed: the game has them all in one package ([`PACKAGE`]), so a mod that changes one
//! script brings the 460 others as well, and of two such mods the game gets the last one's alone. What each of them changed goes
//! into one package here ([`stroma_red_scripts`]), which the game then gets in place of its own. The game compiles it at its start.
//!
//! A mod may also have single scripts beside each other, unpacked ([`LOOSE`]): the game itself reads none of these. A user
//! package has those it changes in a package of their own ([`packages`](crate::packages)): the game would take each of them
//! whole in place of the merged one, so they are merged as well, and it doesn't get that package.
//!
//! What a mod changed, and what came of a script, is kept while the files it is from stay as they are: the conflicts ask after each
//! change to the list, and the launch then takes what they found.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use stroma_game_api::order::arrange;
use stroma_game_api::{
    at_once, io, is_under, mod_of, stamp, text::text_of, ClashSide, Clashes, Content, Error, Made, Making, ModFile,
    Progress, Result, Stamp, Together, Unfit,
};
use stroma_red_scripts::functions::{classes, functions, head_of, text_of_function, used, Key};
use stroma_red_scripts::merge::{merge, plain, Merged};
use stroma_red_scripts::whole::{lacks_some, named, only_once, types, without};

use crate::dzip::{self, Broken, Entry};
use crate::packages;

/// The game's package of its scripts.
pub const PACKAGE: &str = r"CookedPC\base_scripts.dzip";
/// Where a mod's unpacked scripts are, each by its path in the package, or by its name alone.
pub const LOOSE: &str = r"CookedPC\scripts";
/// What the original package says of its table: one that says something else was put there by a mod.
const ORIGINAL: u64 = 0xddef_f36a_cfd6_3833;

/// Whether `name` is a script's.
pub fn is_script(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, end)| end.eq_ignore_ascii_case("ws"))
}

/// Whether several mods' files at `path` are put together.
pub fn is_merged(path: &str) -> bool {
    path.eq_ignore_ascii_case(PACKAGE) || is_script(path) && is_under(path, LOOSE) || packages::is_scripts(path)
}

/// The scripts of a package by their names in small letters.
type Scripts = BTreeMap<String, Entry>;

/// The game's own scripts.
struct Own {
    stamp: Stamp,
    /// Whether they are as the game's maker packed them.
    is_original: bool,
    scripts: Scripts,
    /// The classes in them.
    classes: HashSet<String>,
}

/// What a mod's package has.
struct Package {
    /// The scripts that are other ones than the game's, or that the game hasn't.
    changed: Scripts,
    form: Form,
}

/// How a mod's package is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// It has every script of the game's.
    Whole,
    /// It has some of them.
    Part,
    /// It has the game's scripts, but all in files of its own: there is nothing to compare, and it only works alone.
    Alone,
}

/// Why the scripts in a file can't be had.
#[derive(Debug, Clone)]
enum Unread {
    File(String),
    Package(Broken),
}

impl Unread {
    /// For the user, going on from the file's name.
    fn why(&self) -> String {
        match self {
            Self::File(why) => format!("can't be read: {why}"),
            Self::Package(why) => format!("can't be used: {why}"),
        }
    }
}

/// The scripts in the package at `path`.
fn read(path: &Path) -> std::result::Result<(Vec<u8>, Scripts), Unread> {
    let package = std::fs::read(path).map_err(|e| Unread::File(e.to_string()))?;
    let entries = dzip::read(&package, is_script).map_err(Unread::Package)?;
    Ok((package, entries.into_iter().map(|entry| (entry.name.to_lowercase(), entry)).collect()))
}

/// What was made of something, and what that was.
type Kept<K, T> = LazyLock<Mutex<HashMap<K, Arc<T>>>>;

fn own(game: &Path) -> Result<Arc<Own>> {
    static READ: Mutex<Option<Arc<Own>>> = Mutex::new(None);
    let path = game.join(PACKAGE);
    let stamp = stamp(&path);
    let mut kept = READ.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(own) = kept.as_ref().filter(|own| own.stamp == stamp) {
        return Ok(own.clone());
    }
    let (package, scripts) = read(&path).map_err(|why| refused(why.why()))?;
    let classes = scripts.values().flat_map(|one| classes(&dzip::text(&one.content))).collect();
    let own = Arc::new(Own { stamp, is_original: dzip::checksum(&package) == Some(ORIGINAL), scripts, classes });
    *kept = Some(own.clone());
    Ok(own)
}

/// Whether two scripts say the same, however their lines are moved in and ended.
fn is_same(one: &[u8], other: &[u8]) -> bool {
    let lines = |bytes: &[u8]| -> Vec<String> {
        dzip::text(bytes).lines().map(plain).filter(|line| !line.is_empty()).collect()
    };
    one == other || lines(one) == lines(other)
}

impl Package {
    fn of(own: &Own, mut scripts: Scripts) -> Self {
        let has = own.scripts.keys().filter(|name| scripts.contains_key(*name)).count();
        let is_new = |name: &String| !own.scripts.contains_key(name);
        let has_the_games = |(name, one): (&String, &Entry)| {
            is_new(name) && !classes(&dzip::text(&one.content)).is_disjoint(&own.classes)
        };
        let form = if has == own.scripts.len() {
            Form::Whole
        } else if has < own.scripts.len() / 2 && scripts.iter().any(has_the_games) {
            Form::Alone
        } else {
            Form::Part
        };
        scripts.retain(|name, one| own.scripts.get(name).is_none_or(|own| !is_same(&own.content, &one.content)));
        Self { changed: scripts, form }
    }
}

/// The mod's package at `source`.
fn package(own: &Own, source: &Path) -> std::result::Result<Arc<Package>, Unread> {
    static READ: Kept<(Stamp, Stamp), Package> = LazyLock::new(Mutex::default);
    let from = (own.stamp.clone(), stamp(source));
    let there = READ.lock().unwrap_or_else(PoisonError::into_inner).get(&from).cloned();
    if let Some(package) = there {
        return Ok(package);
    }
    let package = Arc::new(Package::of(own, read(source)?.1));
    let mut kept = READ.lock().unwrap_or_else(PoisonError::into_inner);
    // (an earlier state of the same file, or of the game's)
    kept.retain(|(own, its), _| *own == from.0 && its.0 != from.1 .0);
    kept.insert(from, package.clone());
    Ok(package)
}

/// A mod's copy of a script.
struct Script<'a> {
    /// The mod's file it is in.
    path: &'a str,
    stamp: Stamp,
    entry: Entry,
    /// The mods whose copies of an unpacked script it wins over by the user's rules, though they are further down the list.
    over: Vec<usize>,
}

impl<'a> Script<'a> {
    /// One in the package at `path`.
    fn packed(path: &'a str, stamp: &Stamp, entry: &Entry) -> Self {
        Self { path, stamp: stamp.clone(), entry: entry.clone(), over: Vec::new() }
    }
}

/// What a mod has of the game's scripts.
struct Mod<'a> {
    order: usize,
    from: &'a str,
    form: Form,
    /// The package it brings.
    package: Option<PathBuf>,
    scripts: BTreeMap<String, Script<'a>>,
}

/// A mod's file that can't be used.
struct Lost<'a> {
    order: usize,
    from: &'a str,
    path: &'a str,
    why: Unread,
}

/// The text a script's editor wrote, each byte a character as in the packages.
fn as_packed(bytes: Vec<u8>) -> Vec<u8> {
    let has_mark = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
    if has_mark {
        text_of(&bytes).into_bytes()
    } else {
        bytes
    }
}

/// The name in the package that the unpacked script at `path` stands for: its path there, or that of the game's only script of
/// its name; else it is a new one.
fn name_of(own: &Own, path: &str) -> String {
    let inside = path.get(LOOSE.len() + 1..).unwrap_or(path);
    let lower = inside.to_lowercase();
    if let Some(one) = own.scripts.get(&lower) {
        return one.name.clone();
    }
    let file = lower.rsplit('\\').next().unwrap_or(&lower);
    let mut of_its_name = own.scripts.iter().filter(|(name, _)| name.rsplit('\\').next() == Some(file));
    match (of_its_name.next(), of_its_name.next()) {
        (Some((_, one)), None) => one.name.clone(),
        _ => inside.to_owned(),
    }
}

/// The mods with scripts, the one whose lines count least first, and the files that can't be used.
fn mods<'a>(own: &Own, files: &'a [ModFile<'a>]) -> (Vec<Mod<'a>>, Vec<Lost<'a>>) {
    let (mut all, mut lost): (Vec<Mod>, Vec<Lost>) = (Vec::new(), Vec::new());
    // (the rules for one path are in its copies' order, those for a whole mod have to count between different paths too)
    let mut over: HashMap<usize, &[usize]> = HashMap::new();
    for file in files.iter().filter(|file| file.path.eq_ignore_ascii_case(PACKAGE)) {
        for (copy, read) in file.copies.iter().zip(at_once(&file.copies, |copy| package(own, &copy.source))) {
            match read {
                Ok(package) => {
                    over.insert(copy.order, copy.over);
                    let stamp = stamp(&copy.source);
                    let script = |entry: &Entry| Script::packed(file.path, &stamp, entry);
                    all.push(Mod {
                        order: copy.order,
                        from: copy.from,
                        form: package.form,
                        package: Some(copy.source.clone()),
                        scripts: package.changed.iter().map(|(name, one)| (name.clone(), script(one))).collect(),
                    });
                }
                Err(why) => lost.push(Lost { order: copy.order, from: copy.from, path: file.path, why }),
            }
        }
    }
    for file in files.iter().filter(|file| packages::is_scripts(file.path)) {
        for copy in &file.copies {
            let package = match package(own, &copy.source) {
                Ok(package) => package,
                Err(why) => {
                    lost.push(Lost { order: copy.order, from: copy.from, path: file.path, why });
                    continue;
                }
            };
            if package.changed.is_empty() {
                continue;
            }
            over.insert(copy.order, copy.over);
            let (stamp, at) = (stamp(&copy.source), of_mod(&mut all, copy.order, copy.from));
            let script = |entry: &Entry| Script::packed(file.path, &stamp, entry);
            all[at].scripts.extend(package.changed.iter().map(|(name, one)| (name.clone(), script(one))));
        }
    }
    for file in files.iter().filter(|file| is_script(file.path) && is_under(file.path, LOOSE)) {
        let name = name_of(own, file.path);
        for (at, copy) in file.copies.iter().enumerate() {
            let stamp = stamp(&copy.source);
            let content = match std::fs::read(&copy.source) {
                Ok(content) => as_packed(content),
                Err(e) => {
                    let why = Unread::File(e.to_string());
                    lost.push(Lost { order: copy.order, from: copy.from, path: file.path, why });
                    continue;
                }
            };
            if own.scripts.get(&name.to_lowercase()).is_some_and(|own| is_same(&own.content, &content)) {
                continue;
            }
            over.insert(copy.order, copy.over);
            let beaten =
                file.copies[..at].iter().map(|other| other.order).filter(|&order| order > copy.order).collect();
            let at = of_mod(&mut all, copy.order, copy.from);
            let entry = Entry { name: name.clone(), time: dzip::time(stamp.1), content };
            all[at].scripts.insert(name.to_lowercase(), Script { path: file.path, stamp, entry, over: beaten });
        }
    }
    let wins = |a: &Mod, b: &Mod| over.get(&a.order).is_some_and(|over| over.contains(&b.order));
    let order = arrange(all.len(), |a, b| wins(&all[a], &all[b]));
    let mut all: Vec<Option<Mod>> = all.into_iter().map(Some).collect();
    (order.into_iter().filter_map(|at| all[at].take()).collect(), lost)
}

/// The place among `all` of the mod at `order`, which is put in by the mod list's order where it isn't there.
fn of_mod<'a>(all: &mut Vec<Mod<'a>>, order: usize, from: &'a str) -> usize {
    all.iter().position(|one| one.order == order).unwrap_or_else(|| {
        let at = all.iter().position(|one| one.order > order).unwrap_or(all.len());
        all.insert(at, Mod { order, from, form: Form::Part, package: None, scripts: BTreeMap::new() });
        at
    })
}

/// A script that mods change, made into one.
struct Ready<'a> {
    /// Its name in the package.
    name: &'a str,
    /// The mods that have it, the one that wins first.
    of: Vec<&'a Mod<'a>>,
    /// None: the first one's does as it is.
    merged: Option<Arc<Merged>>,
}

impl<'a> Ready<'a> {
    fn script(&self, at: usize) -> Option<&'a Script<'a>> {
        self.of[at].scripts.get(&self.name.to_lowercase())
    }

    fn clashes(&self, merged: &Merged) -> Vec<stroma_game_api::Clash> {
        let path = |at| self.script(at).map_or(PACKAGE, |script| script.path).to_owned();
        merged.for_user(&format!(r"scripts\{}", self.name), |at| ClashSide { order: self.of[at].order, path: path(at) })
    }
}

/// What the scripts of `mods`, which win from the last one to the first, are together.
fn put_together<'a>(own: &Own, mods: &'a [Mod<'a>]) -> Vec<Ready<'a>> {
    let mut by_name: BTreeMap<&str, Vec<(&Mod, &Script)>> = BTreeMap::new();
    for one in mods {
        for (name, script) in &one.scripts {
            by_name.entry(name).or_default().push((one, script));
        }
    }
    for copies in by_name.values_mut() {
        let order = arrange(copies.len(), |a, b| copies[a].1.over.contains(&copies[b].0.order));
        *copies = order.into_iter().rev().map(|at| copies[at]).collect();
    }
    let each: Vec<_> = by_name.into_iter().collect();
    let mut ready = at_once(&each, |(name, copies)| {
        let scripts: Vec<&Script> = copies.iter().map(|(_, script)| *script).collect();
        Ready {
            name: &scripts[0].entry.name,
            of: copies.iter().map(|(one, _)| *one).collect(),
            merged: merged(own, name, &scripts),
        }
    });
    take_out(own, &mut ready);
    ready
}

/// What one mod's copy of a script left out.
struct Left {
    /// The place of the script among the ready ones, and its copy.
    script: usize,
    copy: String,
    /// What is now in another script of the mod's, and can't be there twice ([`only_once`]), and the events that no longer go
    /// with its functions: they use one that has other parameters now ([`reshaped`]).
    moved: BTreeSet<Key>,
    /// What else of the game's it lacks.
    lacks: BTreeSet<Key>,
}

/// What the mods' copies of the `ready` scripts lack of the game's, but for what another mod changed.
fn left_out(own: &Own, ready: &[Ready]) -> Vec<Left> {
    struct Copy {
        order: usize,
        text: String,
        lacks: BTreeSet<Key>,
        /// What the events among these use.
        events: BTreeMap<Key, HashSet<String>>,
        adds: BTreeSet<String>,
        /// The functions that have other parameters than the game's.
        reshaped: BTreeSet<String>,
    }
    let copies = at_once(ready, |one| {
        let game = own.scripts.get(&one.name.to_lowercase()).map_or_else(String::new, |own| dzip::text(&own.content));
        let has = named(&game);
        let texts =
            (0..one.of.len()).filter_map(|at| Some((one.of[at].order, dzip::text(&one.script(at)?.entry.content))));
        let texts: Vec<(usize, String)> = texts.collect();
        let code = |text: &str, key: &Key| text_of_function(text, key).map(|text| plain(&text));
        let is_changed = |key: &Key| {
            let games = code(&game, key);
            texts.iter().filter_map(|(_, text)| code(text, key)).any(|its| games.as_ref() != Some(&its))
        };
        let copy = |(order, text): &(usize, String)| {
            let its = named(text);
            let blocks: HashSet<String> = its.iter().map(|(of, _)| of.clone()).collect();
            // (a class it hasn't at all stays whole)
            let lacks = has.difference(&its).filter(|key| blocks.contains(&key.0) || key.0.is_empty());
            let lacks: BTreeSet<Key> = lacks.filter(|key| !is_changed(key)).cloned().collect();
            let event = |key: &Key| text_of_function(&game, key).filter(|text| is_event(text)).map(|text| used(&text));
            let events = lacks.iter().filter_map(|key| Some((key.clone(), event(key)?))).collect();
            let adds = only_once(text).difference(&has).map(|(_, name)| name.clone()).collect();
            Copy { order: *order, lacks, events, adds, reshaped: reshaped(&game, text), text: text.clone() }
        };
        texts.iter().map(copy).collect::<Vec<_>>()
    });
    let (mut adds, mut shapes) = (HashMap::<usize, BTreeSet<String>>::new(), HashMap::<usize, BTreeSet<String>>::new());
    for copy in copies.iter().flatten() {
        adds.entry(copy.order).or_default().extend(copy.adds.iter().cloned());
        shapes.entry(copy.order).or_default().extend(copy.reshaped.iter().cloned());
    }
    let mut all = Vec::new();
    for (script, copies) in copies.into_iter().enumerate() {
        for Copy { order, text, lacks, events, .. } in copies.into_iter().filter(|copy| !copy.lacks.is_empty()) {
            let (moved, lacks) = lacks.into_iter().partition(|key| {
                let is_unfit =
                    events.get(key).is_some_and(|uses| uses.iter().any(|name| shapes[&order].contains(name)));
                is_unfit || adds[&order].contains(&key.1)
            });
            all.push(Left { script, copy: text, moved, lacks });
        }
    }
    all
}

fn is_event(function: &str) -> bool {
    head_of(function).split_whitespace().any(|word| word == "event")
}

/// The functions of a mod's `copy` of a script that take other parameters than in the `game`'s.
fn reshaped(game: &str, copy: &str) -> BTreeSet<String> {
    let heads = |text: &str| -> HashMap<Key, Vec<String>> {
        let lines: Vec<&str> = text.lines().collect();
        functions(text).into_iter().map(|one| (one.key, types(&lines[one.lines].join("\n")))).collect()
    };
    let games = heads(game);
    let is_other = |(key, types): &(Key, Vec<String>)| games.get(key).is_some_and(|its| its != types);
    heads(copy).into_iter().filter(is_other).map(|(key, _)| key.1).collect()
}

/// Takes out of the `ready` scripts what a mod left out of its copies. It was put back ([`merge`]), as a copy may be from before it
/// was there, and then other scripts need it. What no script uses any more was left out on purpose, and may not even go with the
/// mod's other changes.
fn take_out(own: &Own, ready: &mut [Ready]) {
    let left = left_out(own, ready);
    if left.is_empty() {
        return;
    }
    let text_of = |ready: &[Ready], at: usize| match &ready[at].merged {
        Some(merged) => merged.text.clone(),
        None => ready[at].script(0).map_or_else(String::new, |script| dzip::text(&script.entry.content)),
    };
    let whole: Vec<String> = (0..ready.len()).map(|at| text_of(ready, at)).collect();
    let mut bare = whole.clone();
    for one in &left {
        let all = one.moved.union(&one.lacks).cloned().collect();
        bare[one.script] = without(&bare[one.script], &all, &one.copy);
    }
    let of_mods: HashSet<String> = ready.iter().map(|one| one.name.to_lowercase()).collect();
    let others: Vec<_> = own.scripts.iter().filter(|(name, _)| !of_mods.contains(*name)).collect();
    let games = at_once(&others, |(_, script)| used(&dzip::text(&script.content)));
    let mut in_use: HashSet<String> = games.into_iter().chain(at_once(&bare, |text| used(text))).flatten().collect();
    // (what is used uses more; events are the game's own to call)
    let mut stays: BTreeSet<(usize, Key)> = BTreeSet::new();
    loop {
        let before = stays.len();
        for (at, key) in left.iter().flat_map(|one| one.lacks.iter().map(|key| (one.script, key))) {
            if stays.contains(&(at, key.clone())) {
                continue;
            }
            let text = text_of_function(&whole[at], key);
            if in_use.contains(&key.1) || text.as_ref().is_some_and(|text| is_event(text)) {
                in_use.extend(text.iter().flat_map(|text| used(text)));
                stays.insert((at, key.clone()));
            }
        }
        if stays.len() == before {
            break;
        }
    }
    for one in &left {
        let Some(merged) = ready[one.script].merged.clone() else { continue };
        let goes = one.lacks.iter().filter(|key| !stays.contains(&(one.script, (*key).clone())));
        let goes: BTreeSet<Key> = goes.chain(&one.moved).cloned().collect();
        if !goes.is_empty() {
            let text = without(&merged.text, &goes, &one.copy);
            ready[one.script].merged = Some(Arc::new(Merged { text, ..(*merged).clone() }));
        }
    }
}

/// The `copies` of the script `name`, the one that wins first, made into one. None: the first one does as it is.
fn merged(own: &Own, name: &str, copies: &[&Script]) -> Option<Arc<Merged>> {
    /// How often each script is kept: a mod that is switched off for a moment and on again changes nothing in the end.
    const KEPT: usize = 2;
    type Made = (Vec<Stamp>, Option<Arc<Merged>>);
    static MADE: LazyLock<Mutex<HashMap<String, Vec<Made>>>> = LazyLock::new(Mutex::default);
    let made = || MADE.lock().unwrap_or_else(PoisonError::into_inner);
    let from: Vec<Stamp> = std::iter::once(&own.stamp).chain(copies.iter().map(|one| &one.stamp)).cloned().collect();
    if let Some((_, merged)) = made().get(name).and_then(|all| all.iter().find(|(of, _)| *of == from)) {
        return merged.clone();
    }
    let texts: Vec<String> = copies.iter().map(|one| dzip::text(&one.entry.content)).collect();
    let merged = own.scripts.get(name).map(|one| dzip::text(&one.content)).map_or_else(
        // (a script the game hasn't: there is nothing that says what each of them changed)
        || {
            let other = |at: &usize| !is_same(&copies[0].entry.content, &copies[*at].entry.content);
            let others: Vec<_> = (1..copies.len()).filter(other).collect();
            let of = || std::iter::once(0).chain(others.iter().copied()).map(|at| (at, String::new())).collect();
            (!others.is_empty()).then(|| Merged { text: texts[0].clone(), ..Merged::whole(of()) })
        },
        |own| {
            let as_it_is = texts.len() == 1 && !lacks_some(&texts[0], &own);
            (!as_it_is).then(|| merge(&own, &texts.iter().map(String::as_str).collect::<Vec<_>>()))
        },
    );
    let merged = merged.map(Arc::new);
    let mut made = made();
    let its = made.entry(name.to_owned()).or_default();
    its.retain(|(of, _)| *of != from);
    its.insert(0, (from, merged.clone()));
    its.truncate(KEPT);
    merged
}

/// The mods that are put together, when a package that only works alone is among them: that one if it wins over all others, and
/// else all but such.
fn together(mut mods: Vec<Mod<'_>>) -> (Vec<Mod<'_>>, Vec<Mod<'_>>) {
    if mods.last().is_some_and(|last| last.form == Form::Alone) {
        let last = mods.split_off(mods.len() - 1);
        return (last, mods);
    }
    mods.into_iter().partition(|one| one.form != Form::Alone)
}

/// Puts the one package into `making`, if the mods' scripts need one.
///
/// # Errors
/// The game's own package can't be read.
pub fn make(game: &Path, files: &[ModFile], progress: Progress, making: &mut Making) -> Result<()> {
    if !files.iter().any(|file| is_merged(file.path)) {
        return Ok(());
    }
    progress(0.1, "Reading the mods' scripts")?;
    let own = own(game)?;
    let (mods, lost) = mods(&own, files);
    for one in &lost {
        making.notes.push(format!("{}: {}: {}", mod_of(one.from), file_name(one.path), one.why.why()));
    }
    let (mods, left) = together(mods);
    if let Some(winner) = mods.last().filter(|one| one.form == Form::Alone && !left.is_empty()) {
        making.told.push(only_alone(winner.from, &left));
    }
    for one in left.iter().filter(|one| one.form == Form::Alone) {
        making.notes.push(format!("{}: {}: {ALONE}", mod_of(one.from), file_name(PACKAGE)));
    }
    progress(0.4, "Merging scripts")?;
    let ready = put_together(&own, &mods);
    for one in &ready {
        let Some(merged) = &one.merged else { continue };
        making.told.extend(merged.remarks.iter().map(|remark| remark.told(one.name, |at| mod_of(one.of[at].from))));
        making.clashes.extend(one.clashes(merged));
    }
    // (the game gets the only mod's package as it is)
    let does = match &mods[..] {
        [] => true,
        [only] => {
            only.form != Form::Part && only.scripts.values().all(|script| script.path.eq_ignore_ascii_case(PACKAGE))
        }
        _ => false,
    };
    if does && lost.is_empty() && left.is_empty() && ready.iter().all(|one| one.merged.is_none()) {
        return Ok(());
    }
    progress(0.8, "Packing the scripts")?;
    let package = if let [Mod { form: Form::Alone, package: Some(source), .. }] = &mods[..] {
        std::fs::read(source).map_err(io("read", source))?
    } else {
        packed(&own, &ready)?
    };
    making.made.push(Made {
        path: PACKAGE.to_owned(),
        content: Content::Bytes(package),
        from: vec![PACKAGE.to_owned()],
    });
    Ok(())
}

/// The game's package with what the mods made of it.
fn packed(own: &Own, ready: &[Ready]) -> Result<Vec<u8>> {
    let mut scripts = own.scripts.clone();
    for one in ready {
        let Some(first) = one.script(0) else { continue };
        let copies = (0..one.of.len()).filter_map(|at| one.script(at));
        let time = copies.map(|script| script.entry.time).max().unwrap_or_default();
        let name = own.scripts.get(&one.name.to_lowercase()).map_or(&first.entry.name, |own| &own.name);
        let content = match &one.merged {
            // (all it is made of are bytes)
            Some(merged) => dzip::bytes(&merged.text).unwrap_or_else(|| merged.text.clone().into_bytes()),
            None => first.entry.content.clone(),
        };
        scripts.insert(one.name.to_lowercase(), Entry { name: name.clone(), time, content });
    }
    dzip::write(&scripts.into_values().collect::<Vec<_>>())
        .ok_or_else(|| refused("can't be made: the mods' scripts are too large for it".to_owned()))
}

/// What is wrong with a package that only works alone, going on from its name.
const ALONE: &str =
    "has all of the game's scripts in one, so they can't be merged with other mods' scripts. Nothing of it is used \
                     while another mod further down the list changes scripts";

/// What the user is told when such a package wins.
fn only_alone(winner: &str, left: &[Mod]) -> String {
    let names: BTreeSet<&str> = left.iter().map(|one| mod_of(one.from)).collect();
    format!(
        "{} has all of the game's scripts in one, so other mods' scripts can't be merged with it. Not used beside it: the scripts \
         of {}.",
        mod_of(winner),
        names.into_iter().collect::<Vec<_>>().join(", ")
    )
}

/// Why the launch stops.
fn refused(reason: String) -> Error {
    Error::Refused { what: "The game's scripts", name: PACKAGE.to_owned(), reason }
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// Where the mods' scripts contradict each other.
pub fn clashes(game: &Path, files: &[ModFile]) -> Clashes {
    let mut all = Clashes::default();
    if !files.iter().any(|file| is_merged(file.path)) {
        return all;
    }
    let own = match own(game) {
        Ok(own) => own,
        Err(e) => {
            all.unread.push(e.to_string());
            return all;
        }
    };
    let (mods, lost) = mods(&own, files);
    all.unread
        .extend(lost.iter().map(|one| format!("{}: {} {}", mod_of(one.from), file_name(one.path), one.why.why())));
    let (mods, left) = together(mods);
    for one in put_together(&own, &mods).iter().filter(|one| one.of.len() > 1) {
        let Some(merged) = &one.merged else { continue };
        let found = one.clashes(merged);
        // (a whole file that wins is nothing put together)
        if found.iter().all(|clash| clash.at.is_some()) {
            let orders = one.of.iter().map(|its| its.order).collect();
            all.together.push(Together { file: one.name.to_owned(), orders });
        }
        all.found.extend(found);
    }
    if let Some(winner) = mods.last() {
        for one in &left {
            let side = |at: usize| ClashSide { order: [winner, one][at].order, path: PACKAGE.to_owned() };
            all.found
                .extend(Merged::whole(vec![(0, String::new()), (1, String::new())]).for_user(file_name(PACKAGE), side));
        }
    }
    all
}

/// The packages that can't be used, and the game's own if a mod was copied over it.
pub fn unfit(game: &Path, files: &[ModFile]) -> Vec<Unfit> {
    if !files.iter().any(|file| is_merged(file.path)) {
        return Vec::new();
    }
    // (that the game's own can't be read, the launch says)
    let Ok(own) = own(game) else { return Vec::new() };
    let (_, lost) = mods(&own, files);
    let mut all: Vec<Unfit> = lost
        .into_iter()
        .map(|one| Unfit {
            order: Some(one.order),
            file: file_name(one.path).to_owned(),
            why: one.why.why(),
            ..Unfit::default()
        })
        .collect();
    if !own.is_original {
        all.push(Unfit {
            file: file_name(PACKAGE).to_owned(),
            why: "in the game's folder isn't the original, so a mod was copied over it. Other mods' scripts may undo that mod's \
                  changes. Better: verify the game's files in Steam, then add that mod to Stroma"
                .to_owned(),
            ..Unfit::default()
        });
    }
    all
}

#[cfg(test)]
mod tests {
    use stroma_game_api::{ModCopy, Settled};

    use super::*;

    const PLAYER: &str = "class CPlayer\r\n{\r\n\tfunction A()\r\n\t{\r\n\t\tx = 1; // \u{bf}\u{f3}\r\n\t\ty = 2;\r\n\t\tz = 3;\r\n\t}\r\n}\r\n";
    const GAME: [(&str, &str); 3] = [
        (r"core\math.ws", "class CMath\r\n{\r\n}\r\n"),
        (r"game\player\Player.ws", PLAYER),
        (r"game\a.ws", "class CA\r\n{\r\n}\r\n"),
    ];

    /// A game and mods in a folder of their own.
    struct Setup {
        dir: tempfile::TempDir,
        files: Vec<(String, Vec<(usize, PathBuf)>)>,
    }

    fn packed(scripts: &[(&str, &str)]) -> Vec<u8> {
        let entry = |(name, text): &(&str, &str)| Entry {
            name: (*name).to_owned(),
            time: 5,
            content: dzip::bytes(text).unwrap(),
        };
        dzip::write(&scripts.iter().map(entry).collect::<Vec<_>>()).unwrap()
    }

    impl Setup {
        fn new() -> Self {
            let setup = Self { dir: tempfile::tempdir().unwrap(), files: Vec::new() };
            std::fs::create_dir_all(setup.game().join("CookedPC")).unwrap();
            std::fs::write(setup.game().join(PACKAGE), packed(&GAME)).unwrap();
            setup
        }

        fn game(&self) -> PathBuf {
            self.dir.path().join("game")
        }

        /// The mod at `order` has this at `path`.
        fn file(mut self, order: usize, path: &str, content: &[u8]) -> Self {
            let source = self.dir.path().join(format!("{order}-{}", path.replace('\\', "-")));
            std::fs::write(&source, content).unwrap();
            match self.files.iter_mut().find(|(there, _)| there == path) {
                Some((_, copies)) => copies.push((order, source)),
                None => self.files.push((path.to_owned(), vec![(order, source)])),
            }
            self
        }

        /// It brings the whole package, its player script with `from` made `to`.
        fn package(self, order: usize, from: &str, to: &str) -> Self {
            assert!(PLAYER.contains(from));
            let player = PLAYER.replace(from, to);
            let mut scripts = GAME;
            scripts[1].1 = &player;
            self.file(order, PACKAGE, &packed(&scripts))
        }

        fn files(&self) -> Vec<ModFile<'_>> {
            const NAMES: [&str; 4] = ["Zero", "One", "Two", "Three"];
            let copy = |(order, source): &(usize, PathBuf)| ModCopy {
                order: *order,
                from: NAMES[*order],
                source: source.clone(),
                over: &[],
            };
            self.files
                .iter()
                .map(|(path, copies)| ModFile { path, copies: copies.iter().map(copy).collect() })
                .collect()
        }

        fn made(&self) -> Making {
            let mut making = Making::default();
            make(&self.game(), &self.files(), &|_, _| Ok(()), &mut making).unwrap();
            making
        }

        fn clashes(&self) -> Clashes {
            clashes(&self.game(), &self.files())
        }
    }

    /// The scripts in the package that was made.
    fn scripts(making: &Making) -> Vec<(String, String)> {
        let [Made { path, content: Content::Bytes(package), .. }] = &making.made[..] else { panic!("{making:?}") };
        assert_eq!(path, PACKAGE);
        let all = dzip::read(package, |_| true).unwrap();
        all.into_iter().map(|one| (one.name, dzip::text(&one.content))).collect()
    }

    #[test]
    fn what_two_mods_changed_is_in_one_package_with_the_rest_as_it_was() {
        let setup = Setup::new().package(0, "x = 1", "x = 10").package(1, "z = 3", "z = 30");
        let making = setup.made();
        let mut expected = GAME.map(|(name, text)| (name.to_owned(), text.to_owned()));
        expected[1].1 = PLAYER.replace("x = 1", "x = 10").replace("z = 3", "z = 30");
        let mut made = scripts(&making);
        made.sort();
        expected.sort();
        assert_eq!(made, expected, "letters outside of ASCII and the line ends too");
        assert_eq!((making.told, making.notes, making.clashes), (vec![], vec![], vec![]));
        let together = vec![Together { file: r"game\player\Player.ws".to_owned(), orders: vec![1, 0] }];
        assert_eq!(setup.clashes(), Clashes { together, ..Clashes::default() });
    }

    #[test]
    fn where_two_change_one_line_the_later_mod_counts() {
        let setup = Setup::new().package(0, "x = 1", "x = 10").package(1, "x = 1", "x = 11");
        let making = setup.made();
        assert!(scripts(&making).iter().any(|(_, text)| text.contains("x = 11;")));
        let found = setup.clashes().found;
        assert_eq!(found, making.clashes);
        let [clash] = &found[..] else { panic!("{found:?}") };
        assert_eq!((clash.won.order, clash.lost.order, clash.settled), (1, 0, Settled::Later));
        assert_eq!((clash.file.as_str(), clash.lost.path.as_str()), (r"scripts\game\player\Player.ws", PACKAGE));
    }

    #[test]
    fn one_mods_package_goes_to_the_game_as_it_is() {
        assert_eq!(Setup::new().package(0, "x = 1", "x = 10").made(), Making::default());
        assert_eq!(Setup::new().made(), Making::default());
        assert_eq!(Setup::new().file(0, r"CookedPC\a.dzip", b"DZIP").made(), Making::default());
    }

    #[test]
    fn a_part_of_the_scripts_and_unpacked_ones_go_in_too() {
        let setup = Setup::new()
            .file(
                0,
                PACKAGE,
                &packed(&[
                    (r"GAME\a.ws", "class CA\r\n{\r\n\tvar a : int;\r\n}\r\n"),
                    (r"game\new.ws", "class CNew\r\n{\r\n}\r\n"),
                ]),
            )
            // (known by its name alone; an editor wrote it with a mark and other line ends)
            .file(
                1,
                r"CookedPC\scripts\player.ws",
                ["\u{feff}", &PLAYER.replace("y = 2", "y = 20").replace("\r\n", "\n")].concat().as_bytes(),
            )
            .file(2, r"CookedPC\scripts\own\mine.ws", b"class CMine {}");
        let made = scripts(&setup.made());
        let text = |name: &str| made.iter().find(|(its, _)| its == name).map_or("", |(_, text)| text);
        assert_eq!(made.len(), 5, "{made:?}");
        assert!(text(r"game\a.ws").contains("var a"), "its name as the game writes it");
        assert!(text(r"game\player\Player.ws").contains("y = 20;"));
        assert_eq!((text(r"game\new.ws").len(), text(r"own\mine.ws")), (18, "class CMine {}"));
    }

    #[test]
    fn a_user_packages_scripts_are_merged_with_the_others() {
        let player = |from: &str, to: &str| packed(&[(r"game\player\player.ws", &PLAYER.replace(from, to))]);
        let setup = Setup::new()
            .package(0, "x = 1", "x = 10")
            .file(1, r"UserContent\one\scripts.dzip", &player("z = 3", "z = 30"))
            .file(1, r"UserContent\two\scripts.dzip", &packed(&[(r"game\new.ws", "class CA {}")]));
        let made = scripts(&setup.made());
        let text = |name: &str| made.iter().find(|(its, _)| its == name).map_or("", |(_, text)| text);
        let merged = text(r"game\player\Player.ws");
        assert!(merged.contains("x = 10;") && merged.contains("z = 30;"), "{merged}");
        assert_eq!((made.len(), text(r"game\new.ws")), (4, "class CA {}"), "one of the game's classes, in a new file");
        // (it has nothing of its own: the game keeps its scripts)
        let same = Setup::new().file(0, r"UserContent\one\scripts.dzip", &player("x = 1", "x = 1"));
        assert_eq!(same.made(), Making::default());
    }

    #[test]
    fn a_function_a_mod_moved_into_a_script_of_its_own_is_there_once() {
        let (a, f) = (GAME[2].1, "exec function F()\r\n{\r\n}\r\n");
        let mut setup = Setup::new();
        let own = [GAME[0], GAME[1], (GAME[2].0, &[a, f].concat())];
        std::fs::write(setup.game().join(PACKAGE), packed(&own)).unwrap();
        let moved = packed(&[(r"game\a.ws", &[a, "class CMore {}\r\n"].concat()), (r"game\f.ws", f)]);
        setup = setup.file(0, r"UserContent\one\scripts.dzip", &moved);
        let made = scripts(&setup.made());
        let text = |name: &str| made.iter().find(|(its, _)| its == name).map_or("", |(_, text)| text);
        assert!(!text(r"game\a.ws").contains("function F") && text(r"game\a.ws").contains("CMore"), "{made:?}");
        assert_eq!(text(r"game\f.ws"), f);
        // (a copy from before it was there: it stays where it is called, and isn't missed otherwise)
        let calls = "class CMore { function G() { F(); } }\r\n";
        let old = packed(&[(r"game\a.ws", &[a, calls].concat())]);
        let setup = Setup { files: Vec::new(), ..setup }.file(0, r"UserContent\one\scripts.dzip", &old);
        assert!(scripts(&setup.made()).iter().any(|(_, text)| text.contains("function F")));
        let none = packed(&[(r"game\a.ws", &[a, "class CMore {}\r\n"].concat())]);
        let setup = Setup { files: Vec::new(), ..setup }.file(0, r"UserContent\one\scripts.dzip", &none);
        assert!(!scripts(&setup.made()).iter().any(|(_, text)| text.contains("function F")));
    }

    #[test]
    fn what_a_mod_moved_into_the_class_above_stays_there() {
        let final_ = "\tfinal function F() {}\r\n";
        let above = "class CUp\r\n{\r\n\tfunction U() {}\r\n}\r\n";
        let below = "class CDown extends CUp\r\n{\r\n\tvar a, b : int;\r\n\tvar c : int;\r\n\tdefault a = 1;\r\n\tdefault c = 1;\r\n\tprivate function F() {}\r\n\tfunction D() {}\r\n}\r\n";
        let setup = Setup::new();
        std::fs::write(setup.game().join(PACKAGE), packed(&[("a.ws", above), ("b.ws", below), GAME[0]])).unwrap();
        // (the value it starts with in the class below may stay)
        let moved = [
            (
                "a.ws",
                above.replace("\tfunction", &["\tvar a : int;\r\n\tvar c : int;\r\n", final_, "\tfunction"].concat()),
            ),
            (
                "b.ws",
                below
                    .replace("\tprivate function F() {}\r\n", "")
                    .replace("var a, b", "var b")
                    .replace("\tvar c : int;\r\n\tdefault a = 1;\r\n", ""),
            ),
        ];
        let moved = packed(&moved.each_ref().map(|(name, text)| (*name, text.as_str())));
        let old = packed(&[("b.ws", &below.replace("function D() {}", "function D() { x(); }"))]);
        let setup = setup.file(0, PACKAGE, &old).file(1, r"UserContent\one\scripts.dzip", &moved);
        let made = scripts(&setup.made());
        let text = &made.iter().find(|(its, _)| its == "b.ws").unwrap().1;
        assert!(text.contains("var b") && text.contains("default c = 1;") && text.contains("x();"), "{text}");
        assert!(
            !text.contains("a, b")
                && !text.contains("var c")
                && !text.contains("default a")
                && !text.contains("function F"),
            "{text}"
        );
    }

    #[test]
    fn an_event_a_mod_left_out_stays_only_where_it_still_goes_with_the_rest() {
        let game = "state S in C\r\n{\r\n\tevent OnHit()\r\n\t{\r\n\t\tParry();\r\n\t}\r\n\tevent OnHurt()\r\n\t{\r\n\t\tHurt();\r\n\t}\r\n\tevent OnEnd()\r\n\t{\r\n\t\tStop();\r\n\t}\r\n\tfunction Parry()\r\n\t{\r\n\t}\r\n\tfunction Stop()\r\n\t{\r\n\t}\r\n}\r\n";
        let left = "state S in C\r\n{\r\n\tfunction Parry( at : Vector )\r\n\t{\r\n\t}\r\n\tfunction Stop()\r\n\t{\r\n\t}\r\n}\r\n";
        let setup = Setup::new();
        std::fs::write(
            setup.game().join(PACKAGE),
            packed(&[("s.ws", game), ("t.ws", "function Hurt() {}\r\n"), GAME[0]]),
        )
        .unwrap();
        let setup = setup.file(
            0,
            r"UserContent\one\scripts.dzip",
            &packed(&[("s.ws", left), ("t.ws", "function Hurt( by : int ) {}\r\n")]),
        );
        let made = scripts(&setup.made());
        let text = &made.iter().find(|(its, _)| its == "s.ws").unwrap().1;
        assert!(
            text.contains("OnEnd") && text.contains("Parry( at") && !text.contains("OnHit") && !text.contains("OnHurt"),
            "{text}"
        );
    }

    #[test]
    fn a_rule_says_which_user_packages_lines_count() {
        let player = |to: &str| packed(&[(r"game\player\player.ws", &PLAYER.replace("x = 1", to))]);
        let setup = Setup::new().file(0, r"UserContent\one\scripts.dzip", &player("x = 10")).file(
            1,
            r"UserContent\two\scripts.dzip",
            &player("x = 11"),
        );
        let mut files = setup.files();
        let won = |files: &[ModFile]| clashes(&setup.game(), files).found[0].won.order;
        assert_eq!(won(&files), 1);
        files[0].copies[0].over = &[1];
        assert_eq!(won(&files), 0);
    }

    #[test]
    fn a_rule_counts_for_unpacked_scripts_too() {
        const ONE: &str = r"CookedPC\scripts\game\player\player.ws";
        let line = |to: &str| dzip::bytes(&PLAYER.replace("y = 2;", to)).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("game");
        std::fs::create_dir_all(game.join("CookedPC")).unwrap();
        std::fs::write(game.join(PACKAGE), packed(&GAME)).unwrap();
        let put = |name: &str, bytes: Vec<u8>| {
            std::fs::write(dir.path().join(name), bytes).unwrap();
            dir.path().join(name)
        };
        let (a, b) = (put("a", line("y = 7;")), put("b", line("y = 8;")));
        let package = put("p", packed(&[(GAME[1].0, &PLAYER.replace("y = 2;", "y = 9;"))]));
        let copy = |order, source: &PathBuf, over| ModCopy { order, from: "Mod", source: source.clone(), over };
        let first = |files: &[ModFile]| clashes(&game, files).found[0].won.order;
        // (the rule for all files of the mod at 0, and one for this file alone: only the copies' order has it)
        for over in [&[1][..], &[]] {
            let files = [ModFile { path: ONE, copies: vec![copy(1, &b, &[]), copy(0, &a, over)] }];
            assert_eq!(first(&files), 0, "{over:?}");
        }
        let packages = [
            ModFile { path: ONE, copies: vec![copy(0, &a, &[1])] },
            ModFile { path: r"UserContent\own\scripts.dzip", copies: vec![copy(1, &package, &[])] },
        ];
        assert_eq!(first(&packages), 0, "over a mod's package");
    }

    #[test]
    fn a_mod_with_all_scripts_in_one_is_used_alone_or_not_at_all() {
        let all: String = GAME.iter().map(|(_, text)| *text).collect();
        let one = packed(&[("a.ws", &all)]);
        assert_eq!(Setup::new().file(0, PACKAGE, &one).made(), Making::default());

        let wins = Setup::new().package(0, "x = 1", "x = 10").file(1, PACKAGE, &one);
        let making = wins.made();
        assert_eq!(making.made[0].content, Content::Bytes(one.clone()));
        assert!(
            making.told[0].starts_with("One has all of the game's scripts in one")
                && making.told[0].ends_with("of Zero.")
        );
        assert_eq!((wins.clashes().found.len(), wins.clashes().together), (1, vec![]));

        let loses = Setup::new().file(0, PACKAGE, &one).package(1, "x = 1", "x = 10");
        let making = loses.made();
        assert_eq!(scripts(&making).len(), 3);
        assert!(making.notes[0].starts_with("Zero: base_scripts.dzip: has all"), "{:?}", making.notes);
        let orders: Vec<_> = loses.clashes().found.iter().map(|one| (one.won.order, one.lost.order)).collect();
        assert_eq!(orders, [(1, 0)]);
    }

    #[test]
    fn a_broken_package_is_told_and_the_others_are_used() {
        let setup = Setup::new().package(0, "x = 1", "x = 10").file(1, PACKAGE, b"DZIP\x02\0");
        let making = setup.made();
        assert!(scripts(&making).iter().any(|(_, text)| text.contains("x = 10;")));
        assert_eq!(making.notes, ["One: base_scripts.dzip: can't be used: it is damaged"]);
        assert_eq!(setup.clashes().unread, ["One: base_scripts.dzip can't be used: it is damaged"]);
        let unfit = unfit(&setup.game(), &setup.files());
        assert_eq!((unfit[0].order, unfit[0].why.as_str()), (Some(1), "can't be used: it is damaged"));
        // (and what lies in the game's folder isn't its own)
        assert_eq!((unfit[1].order, unfit.len()), (None, 2));
        // alone: the game keeps its own scripts
        let alone = Setup::new().file(0, PACKAGE, b"PK").made();
        assert_eq!(scripts(&alone).len(), 3);
    }

    /// Real mods put together: `STROMA_W2_GAME`, the original game's folder; `STROMA_W2_MODS`, their packages with `;` between, the
    /// one that wins last; `STROMA_W2_OUT`: where the package goes that comes of it.
    #[test]
    #[ignore = "needs the game's files and mods"]
    fn real_mods() {
        let var = |name: &str| std::env::var(name).unwrap();
        let (game, sources) = (PathBuf::from(var("STROMA_W2_GAME")), var("STROMA_W2_MODS"));
        let names: Vec<&str> = sources.split(';').collect();
        let copy =
            |(order, source): (usize, &&'static str)| ModCopy { order, from: source, source: source.into(), over: &[] };
        let names: Vec<&'static str> = names.into_iter().map(|name| &*name.to_owned().leak()).collect();
        let files = [ModFile { path: PACKAGE, copies: names.iter().enumerate().map(copy).collect() }];
        let out = PathBuf::from(var("STROMA_W2_OUT"));
        for round in 1..=2 {
            let since = std::time::Instant::now();
            let found = clashes(&game, &files);
            println!("{round}: {} clashes {:?}", found.found.len(), since.elapsed());
            let since = std::time::Instant::now();
            let mut making = Making::default();
            make(&game, &files, &|_, _| Ok(()), &mut making).unwrap();
            println!("{round}: made {:?}; told {:?}; notes {:?}", since.elapsed(), making.told, making.notes);
            assert_eq!(unfit(&game, &files), []);
            let Content::Bytes(package) = &making.made[0].content else { panic!() };
            std::fs::write(&out, package).unwrap();
        }
    }
}
