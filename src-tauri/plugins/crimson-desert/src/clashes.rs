//! Where the mods' changes to the packed files still contradict each other once they are merged ([`make`](mod@crate::make)):
//! what one of them says and the game doesn't get, as another says otherwise.
//!
//! - **XML and style sheets**: every change a mod's file makes to the game's own is looked for in what the mods' files
//!   become together. One that isn't in it is lost, to the mod whose change of the same place is.
//! - **Whole copies of tables and of files of texts** come together by the fields each changes ([`tables::copies`]): one that
//!   another mod sets otherwise too is the last mod's; a new record under a key another mod has too is the first's.
//! - **Other files**, and copies that aren't XML: the last mod's is the game's, the others' are lost as a whole. (Alike or
//!   not, as everywhere: nothing of them is read.)
//! - **A partial file** that can't be made after another mod's, and could alone, is lost as a whole too.
//! - **Byte patches**: one that would fit the game's file and doesn't fit it any more after another mod's.
//! - **Changes to the game's tables** are compared as the mods write them, without the tables: a value a later mod sets, a
//!   record an earlier one added. (Whether one can be made at all is told when the game starts, and which records a
//!   `match` finds isn't known here.)
//!
//! Whether the mod list decides ([`Settled`]) is tried out: the files are made once more with the loser's past the winner's.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde_json::Value;
use stroma_game_api::{Clash, ClashSide, Clashes, Content, Making, ModCopy, ModFile, Result, Settled};

use crate::make::{self, Does, Places, Target};
use crate::merge::{all_keys, keys, shared, Key};
use crate::packs::Packed;
use crate::partial;
use crate::tables::{self, info, record, Change};
use crate::xml::{plain, Doc, Id, COUNT, TOP};

/// The longest value that is shown whole.
const LONGEST: usize = 60;

/// What the clashes of a packed file were found from: they stay as long as it does. Each file with which of the mods it is
/// of, counted among those that have one (their places in the list change with every mod above them).
type Stamp = Vec<(PathBuf, usize, Option<(SystemTime, u64)>)>;

/// What was found the last time, by packed file; the sides' `order` counted as in the [`Stamp`].
type Known = HashMap<String, (Stamp, Vec<Clash>)>;

/// The clashes among `files` over the game in `game`.
pub fn find(game: &Path, files: &[ModFile]) -> Clashes {
    // (kept from one asking to the next: every change in the mod list asks, and most files stay as they are)
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let mut all = Clashes::default();
    let (given, mut changes) = match make::given(files, game, &mut Making::default()) {
        Ok(given) => given,
        Err(why) => return Clashes { unread: vec![why.to_string()], ..all },
    };
    let packs = game.join(crate::packs::GROUPS);
    let places =
        if packs.is_file() { Places::find(game, &given, &changes, &|_, _| Ok(())) } else { Ok(Places::default()) };
    let places = match places {
        Ok(found) => found,
        Err(why) => {
            return Clashes { found: of_tables(&changes), unread: vec![why.to_string()], ..all };
        }
    };
    let mut targets = make::targets(given, &places, &mut Making::default());
    all.unread.extend(make::place_patches(&mut targets, &places, &packs).iter().map(ToString::to_string));
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut before = known.take().unwrap_or_default();
    let mut now = HashMap::new();
    for (key, target) in &mut targets {
        target.arrange(key);
    }
    let ranks = make::Ranks::of(&targets, &mut changes);
    let tables = of_tables(&changes);
    let together = Together { game, places: &places, targets: &targets, changes: &changes, ranks: &ranks };
    let mut done = HashSet::new();
    for (table, keys) in together.tables() {
        let stamp = together.stamp(&keys, &packs);
        let mods = together.mods(&keys);
        let kept = before.remove(&table).filter(|(same, _)| *same == stamp).map(|(_, found)| Ok(Some(found)));
        match kept.unwrap_or_else(|| together.clashes(&keys, &mods)) {
            Ok(Some(found)) => {
                all.found.extend(found.iter().cloned().map(|mut clash| {
                    for side in [&mut clash.lost, &mut clash.won] {
                        side.order = mods[side.order];
                    }
                    clash
                }));
                now.insert(table, (stamp, found));
                done.extend(keys);
            }
            Ok(None) => {}
            Err(why) => {
                all.unread.push(why.to_string());
                done.extend(keys);
            }
        }
    }
    for (key, target) in &targets {
        if done.contains(key) {
            continue;
        }
        let mods: Vec<usize> = target.files.iter().map(|f| f.0.order).collect::<BTreeSet<_>>().into_iter().collect();
        if mods.len() < 2 {
            continue;
        }
        let which = |order: usize| mods.binary_search(&order).unwrap_or_default();
        let of = |path: &Path, which| (path.to_owned(), which, written(path));
        let files = target.files.iter().map(|f| of(&f.0.source, which(f.0.order)));
        let stamp: Stamp = files.chain([of(&packs, 0)]).collect();
        let found = match before.remove(key) {
            Some((same, found)) if same == stamp => found,
            _ => match of_target(key, target, &places) {
                Ok(mut found) => {
                    found.iter_mut().flat_map(|c| [&mut c.lost, &mut c.won]).for_each(|s| s.order = which(s.order));
                    found
                }
                Err(why) => {
                    all.unread.push(why.to_string());
                    continue;
                }
            },
        };
        all.found.extend(found.iter().cloned().map(|mut clash| {
            clash.file.clone_from(&target.path);
            for side in [&mut clash.lost, &mut clash.won] {
                side.order = mods[side.order];
            }
            clash
        }));
        now.insert(key.clone(), (stamp, found));
    }
    *known = Some(now);
    all.found.extend(tables);
    all
}

fn written(path: &Path) -> Option<(SystemTime, u64)> {
    let of = std::fs::metadata(path).ok()?;
    Some((of.modified().ok()?, of.len()))
}

/// The tables and files of texts that mods have whole copies of.
struct Together<'t, 'a> {
    game: &'t Path,
    places: &'t Places,
    targets: &'t BTreeMap<String, Target<'a>>,
    changes: &'t [Change<'a>],
    ranks: &'t make::Ranks,
}

impl<'a> Together<'_, 'a> {
    /// By [`tables::together`]: the packed files of it that mods have copies of or patch.
    fn tables(&self) -> BTreeMap<String, Vec<String>> {
        let mut tables: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for key in self.targets.keys() {
            if self.ranks.come_together(key) && self.places.own(key).is_some() {
                tables.entry(tables::together(key)).or_default().push(key.clone());
            }
        }
        tables
    }

    /// The changes to the table `keys` are of.
    fn its_changes(&self, keys: &[String]) -> Vec<&Change<'a>> {
        let table = keys.first().map(|key| tables::whole(key));
        self.changes.iter().filter(|change| Some(tables::whole(&change.target)) == table).collect()
    }

    /// The mods, by their places in the list.
    fn mods(&self, keys: &[String]) -> Vec<usize> {
        let of_files = keys.iter().flat_map(|key| &self.targets[key].files).map(|f| f.0.order);
        let all: BTreeSet<usize> = of_files.chain(self.its_changes(keys).iter().map(|c| c.order)).collect();
        all.into_iter().collect()
    }

    fn stamp(&self, keys: &[String], packs: &Path) -> Stamp {
        let mods = self.mods(keys);
        let of = |path: &Path, order: usize| {
            (path.to_owned(), mods.binary_search(&order).unwrap_or_default(), written(path))
        };
        let files = keys.iter().flat_map(|key| &self.targets[key].files).map(|f| (&*f.0.source, f.0.order));
        let changes = self.its_changes(keys).into_iter().map(|change| (change.source, change.order));
        // (in their order: with another rule it is another)
        let mut all: Vec<(&Path, usize)> = files.chain(changes).collect();
        all.sort_by_key(|(_, order)| keys.first().map(|key| self.ranks.rank(key, *order)));
        all.into_iter().map(|(path, order)| of(path, order)).chain([(packs.to_owned(), 0, written(packs))]).collect()
    }

    /// Where the mods contradict each other in the table, the sides' `order` counted in `mods`. None: it can't be told.
    fn clashes(&self, keys: &[String], mods: &[usize]) -> Result<Option<Vec<Clash>>> {
        if mods.len() < 2 {
            return Ok(Some(Vec::new()));
        }
        let mut copies = Vec::new();
        for key in keys {
            if let Some(own) = self.places.own(key) {
                copies.extend(make::copies_of(&self.targets[key], own, self.ranks, &mut Vec::new())?);
            }
        }
        tables::sort(&mut copies);
        let changes = self.its_changes(keys);
        let named = |name: &str| self.places.named_so(name);
        let exe = self.game.join(crate::EXE);
        let game = tables::Game { exe: &exe, named: &named, now: &|file| file.read() };
        let Some(found) = tables::contrary(&copies, &changes, &game)? else { return Ok(None) };
        let of = |at: usize| {
            let (order, path) = match copies.get(at) {
                Some(copy) => (copy.order, copy.file),
                None => (changes[at - copies.len()].order, changes[at - copies.len()].file),
            };
            ClashSide { order: mods.binary_search(&order).unwrap_or_default(), path: path.to_owned() }
        };
        let file = |at: usize| copies.get(at).map(|copy| &*copy.path);
        let each = found.into_iter().map(|c| {
            let file = file(c.winner).or(file(c.loser)).unwrap_or(&copies[0].path);
            let settled = if c.first { Settled::First } else { Settled::Later };
            clash(file, (Some(c.at), c.gets, c.instead), (of(c.loser), of(c.winner)), settled)
        });
        Ok(Some(each.collect()))
    }
}

/// A mod's file for the packed one.
type File<'a> = (&'a ModCopy<'a>, &'a str, Does);

fn side((copy, path, _): &File) -> ClashSide {
    ClashSide { order: copy.order, path: (*path).to_owned() }
}

/// What the files of `target` make of the packed file `key`, and which of them can't be used; None: there is none.
fn made(key: &str, target: &Target, places: &Places) -> Result<Option<(Vec<u8>, Vec<usize>)>> {
    let mut refused = Vec::new();
    let winner = || target.files.iter().rev().find(|f| matches!(f.2, Does::Replace));
    let bytes = match make::content(key, target, places, (&mut Vec::new(), &mut Vec::new()), &mut refused)? {
        Some((Content::Bytes(bytes), _)) => bytes,
        Some((Content::Same(source) | Content::Copy(source), _)) => make::read(&source)?,
        // (`make::content` makes none of these)
        Some((Content::Made(_), _)) | None => match (winner(), places.own(key)) {
            (Some(winner), _) => make::read(&winner.0.source)?,
            (None, Some(own)) => own.read()?,
            (None, None) => return Ok(None),
        },
    };
    Ok(Some((bytes, refused)))
}

/// The clashes over the packed file `key`.
fn of_target(key: &str, target: &Target, places: &Places) -> Result<Vec<Clash>> {
    let whole: Vec<&File> = target.files.iter().filter(|f| matches!(f.2, Does::Replace)).collect();
    let mut found = Vec::new();
    let as_a_whole = |loser: &File, winner: &File| {
        let says = (None, String::new(), String::new());
        clash(&target.path, says, (side(loser), side(winner)), Settled::Later)
    };
    let others = || whole.split_last().into_iter().flat_map(|(winner, all)| all.iter().map(move |f| (*f, *winner)));
    let others = || others().filter(|(loser, winner)| loser.0.order != winner.0.order);
    if !make::merges(key) {
        found.extend(others().map(|(loser, winner)| as_a_whole(loser, winner)));
        if whole.len() == target.files.len() {
            return Ok(found);
        }
    }
    let Some((last, refused)) = made(key, target, places)? else { return Ok(found) };
    let game = places.own(key).map(Packed::read).transpose()?;
    // (of whole style sheets only the last is in the game)
    let used = if make::merges(key) { &whole[..] } else { &whole[whole.len().saturating_sub(1)..] };
    let copies = used.iter().map(|f| places.whole(key, f.0, &mut Vec::new())).collect::<Result<Vec<_>>>()?;
    found.extend(of_patches(target, game.as_deref().or(copies.last().map(Vec::as_slice)), whole.last().copied()));
    let game_doc = game.as_deref().and_then(|bytes| doc(key, bytes));
    // (where the game has none, all that a copy lacks is missing)
    let read = |copy: &Vec<u8>| if game.is_some() { make::copy_merging(key, copy).ok() } else { doc(key, copy) };
    let mut docs: Vec<Option<Doc>> = copies.iter().map(read).collect();
    if make::merges(key) && (docs.iter().any(Option::is_none) || game.is_some() && game_doc.is_none()) {
        // (one that can't be read can't be merged: the last one's copy is used whole)
        let unlike = whole.iter().zip(&copies).filter(|(_, copy)| Some(*copy) != copies.last());
        let unlike = unlike.filter_map(|(loser, _)| Some((loser, whole.last()?)));
        let unlike = unlike.filter(|(loser, winner)| loser.0.order != winner.0.order);
        found.extend(unlike.map(|(loser, winner)| as_a_whole(loser, winner)));
        docs.iter_mut().rev().skip(1).for_each(|doc| *doc = None);
    }
    let Some(last) = doc(key, &last) else { return Ok(found) };
    let empty = Doc::default();
    let mut steps = Vec::new();
    for (file, copy) in used.iter().zip(docs) {
        if let Some(copy) = copy.filter(|_| make::merges(key) || game_doc.is_some()) {
            steps.push(Step::new(file, game_doc.as_ref().unwrap_or(&empty), copy));
        }
    }
    let base = game.as_ref().or(copies.last()).and_then(|base| Some((base, doc(key, base)?)));
    let mut tried = Tried { key, target, places, made: HashMap::new() };
    for (at, file) in target.files.iter().enumerate() {
        let (Some((bytes, base)), Does::Merge | Does::Patch | Does::Fields(..)) = (&base, &file.2) else { continue };
        // (one that fits nothing is told when the game starts)
        let alone = make::changed_text(key, bytes, file.0, &file.2, &mut Vec::new())?;
        let Some(alone) = alone.ok().and_then(|text| doc(key, &text)) else { continue };
        if refused.contains(&at) {
            let earlier = target.files[..at].iter().rev().filter(|f| !matches!(f.2, Does::Replace));
            let Some(winner) = earlier.chain(whole.iter().rev().copied()).find(|f| f.0.order != file.0.order) else {
                continue;
            };
            let settled = tried.settled(file, winner, |_, refused| !refused.contains(&file.0.order))?;
            let says = (Some("everything it changes".into()), "left out".into(), "made".into());
            found.push(clash(&target.path, says, (side(file), side(winner)), settled));
        } else {
            steps.push(Step::new(file, base, alone));
        }
    }
    for lost in lost(&steps, &mut Last::new(last), game_doc.is_none()) {
        let (step, winner) = (&steps[lost.loser], steps[lost.winner].file);
        let settled = tried.settled(step.file, winner, |last, _| last.has(lost.edit, step).is_ok())?;
        let says = (Some(lost.at), lost.gets, lost.instead);
        found.push(clash(&target.path, says, (side(step.file), side(winner)), settled));
    }
    Ok(found)
}

/// A packed file, and the mods with a file that can't be used for it.
type Moved = (Last, Vec<usize>);

/// What a packed file would be with a mod moved past another in the list.
struct Tried<'t> {
    key: &'t str,
    target: &'t Target<'t>,
    places: &'t Places,
    /// By the mod moved and the one it is moved past: the file, and the mods with one that can't be used then.
    made: HashMap<(usize, usize), Option<Moved>>,
}

impl Tried<'_> {
    /// Why `loser`'s change isn't in the game and `winner`'s is, where `is` says whether it is there.
    fn settled(
        &mut self,
        loser: &File,
        winner: &File,
        is: impl FnOnce(&mut Last, &[usize]) -> bool,
    ) -> Result<Settled> {
        let (own, other) = (loser.0.order, winner.0.order);
        if !self.made.contains_key(&(own, other)) {
            let (moved, mut files): (Vec<_>, Vec<_>) =
                self.target.files.iter().cloned().partition(|f| f.0.order == own);
            let of_other = |f: &File| f.0.order == other;
            let at = if own < other {
                files.iter().rposition(of_other).map_or(files.len(), |at| at + 1)
            } else {
                files.iter().position(of_other).unwrap_or_default()
            };
            files.splice(at..at, moved);
            let target = Target { path: self.target.path.clone(), files };
            let made = made(self.key, &target, self.places)?.and_then(|(bytes, refused)| {
                Some((Last::new(doc(self.key, &bytes)?), refused.iter().map(|&at| target.files[at].0.order).collect()))
            });
            self.made.insert((own, other), made);
        }
        let wins = match self.made.get_mut(&(own, other)) {
            Some(Some((last, refused))) => is(last, refused),
            _ => false,
        };
        Ok(match (wins, own < other) {
            (false, _) => Settled::Always,
            (true, true) => Settled::Later,
            (true, false) => Settled::First,
        })
    }
}

fn clash(
    file: &str,
    (at, gets, instead): (Option<String>, String, String),
    (lost, won): (ClashSide, ClashSide),
    settled: Settled,
) -> Clash {
    Clash { file: file.to_owned(), at, gets, instead, lost, won, settled, used: None }
}

/// The packed file `key` as a document: XML, the action packages, a style sheet's rules or a page's elements. None for others.
fn doc(key: &str, bytes: &[u8]) -> Option<Doc> {
    if make::merges(key) {
        make::merging(key, bytes).ok()
    } else if make::extension(key) == "css" {
        let text = bytes.strip_prefix(make::BOM).unwrap_or(bytes);
        Some(partial::css_doc(&String::from_utf8_lossy(text)))
    } else if make::is_page(key) {
        let text = bytes.strip_prefix(make::BOM).unwrap_or(bytes);
        Some(crate::pages::page_doc(&String::from_utf8_lossy(text)))
    } else {
        None
    }
}

/// What a mod's file changes at one place.
#[derive(Debug, Clone, PartialEq)]
enum What {
    /// The attribute, to that value (None: taken away).
    Attribute(String, Option<String>),
    Text(String),
    /// The element is taken out.
    Gone,
    /// The element is added.
    New,
    /// Its elements without names are other ones (they can't be told apart): those of the mod's element, not of the game's.
    List(Id, Id),
    /// Its elements are in this order.
    Order(Vec<Key>),
}

/// A change, and the element it is made to.
#[derive(Debug)]
struct Edit {
    at: Vec<Key>,
    what: What,
}

/// One mod's file and what it alone changes in the game's.
struct Step<'a> {
    file: &'a File<'a>,
    /// The game's.
    base: &'a Doc,
    doc: Doc,
    edits: Vec<Edit>,
}

impl<'a> Step<'a> {
    fn new(file: &'a File<'a>, base: &'a Doc, doc: Doc) -> Self {
        let mut edits = Vec::new();
        changes((base, Some(TOP)), (&doc, TOP), &mut Vec::new(), &mut edits);
        Self { file, base, doc, edits }
    }
}

/// The changes from the game's element `g` (None: it has none there) to the mod's `m`, as [`merge`](crate::merge) tells
/// them apart.
fn changes((game, g): (&Doc, Option<Id>), (copy, m): (&Doc, Id), at: &mut Vec<Key>, out: &mut Vec<Edit>) {
    let mut edit = |at: &[Key], what| out.push(Edit { at: at.to_vec(), what });
    let was = |name: &str| g.and_then(|g| game.attribute(g, name));
    // (how many a list has is counted after all mods)
    let is_counted = g.is_some_and(|g| game.is_counted(g));
    for (name, value) in copy.attributes(m) {
        if was(name) != Some(value) && !(is_counted && name == COUNT) {
            edit(at, What::Attribute(name.clone(), Some(value.clone())));
        }
    }
    for (name, _) in g.map_or(&[][..], |g| game.attributes(g)) {
        if copy.attribute(m, name).is_none() {
            edit(at, What::Attribute(name.clone(), None));
        }
    }
    if g.map_or("", |g| game.text(g)) != copy.text(m) {
        edit(at, What::Text(copy.text(m).to_owned()));
    }
    let (game_list, mod_list) = (g.map_or(&[][..], |g| game.children(g)), copy.children(m));
    let shared = shared((game, game_list), (copy, mod_list));
    let (game_keys, mod_keys) = (keys(game, game_list, &shared), keys(copy, mod_list, &shared));
    // (where the game has none, each can be told)
    let other_list = !game_keys.is_empty() && crate::merge::is_other_list(&game_keys, &mod_keys);
    if let Some(g) = g.filter(|_| other_list) {
        edit(at, What::List(m, g));
    }
    // (those with names can be told in such a list too)
    let told = |key: &&Key| !other_list || key.1.is_some();
    let in_mod: HashSet<&Key> = mod_keys.iter().collect();
    let in_game: HashMap<&Key, Id> = game_keys.iter().zip(game_list.iter().copied()).collect();
    let kept =
        |keys: &[Key], other: &dyn Fn(&Key) -> bool| keys.iter().filter(|k| other(k)).cloned().collect::<Vec<_>>();
    let order = kept(&mod_keys, &|k| in_game.contains_key(k));
    if !other_list && order != kept(&game_keys, &|k| in_mod.contains(k)) {
        edit(at, What::Order(order));
    }
    let taken_out = |key: &&Key| !in_mod.contains(key) && crate::merge::takes_out(copy, key, &game_keys);
    for key in game_keys.iter().filter(told).filter(taken_out) {
        at.push(key.clone());
        edit(at, What::Gone);
        at.pop();
    }
    for (key, &is) in mod_keys.iter().zip(mod_list).filter(|(key, _)| told(key)) {
        let was = in_game.get(key).copied();
        if was.is_some_and(|was| game.same(was, copy, is)) {
            continue;
        }
        at.push(key.clone());
        if was.is_none() {
            out.push(Edit { at: at.clone(), what: What::New });
        }
        changes((game, was), (copy, is), at, out);
        at.pop();
    }
}

/// What all files became, with its elements by their keys (looked up once: there can be thousands of changes).
struct Last {
    doc: Doc,
    lists: HashMap<Id, HashMap<Key, Id>>,
}

/// The elements in `id` without a name (`shared`: the tags that have none here, [`shared`]).
fn nameless(doc: &Doc, id: Id, shared: &HashSet<&str>) -> Vec<Id> {
    let all = doc.children(id);
    keys(doc, all, shared).iter().zip(all).filter(|(key, _)| key.1.is_none()).map(|(_, &id)| id).collect()
}

impl Last {
    fn new(doc: Doc) -> Self {
        Self { doc, lists: HashMap::new() }
    }

    /// The element at `at`, or how many of its keys lead somewhere.
    fn spot(&mut self, at: &[Key]) -> std::result::Result<Id, usize> {
        let mut id = TOP;
        for (depth, key) in at.iter().enumerate() {
            let list = self.lists.entry(id).or_insert_with(|| {
                let children = self.doc.children(id);
                let all = all_keys(&self.doc, children).into_iter().zip(children);
                all.flat_map(|(keys, &child)| keys.map(|key| (key, child))).collect()
            });
            id = *list.get(key).ok_or(depth)?;
        }
        Ok(id)
    }

    /// Whether the change `edit` of `step` is in it; if not, how much of its place is there.
    fn has(&mut self, edit: &Edit, step: &Step) -> std::result::Result<(), Option<usize>> {
        let id = match (self.spot(&edit.at), &edit.what) {
            (Err(_), What::Gone) => return Ok(()),
            (Err(depth), _) => return Err(Some(depth)),
            (Ok(id), _) => id,
        };
        let doc = &self.doc;
        let is = match &edit.what {
            What::Attribute(name, value) => {
                let now = doc.attribute(id, name);
                // (`False` is `false` to the game)
                let truth = |v: Option<&str>| v.map(str::to_ascii_lowercase).filter(|v| v == "true" || v == "false");
                now == value.as_deref() || truth(now).is_some() && truth(now) == truth(value.as_deref())
            }
            What::Text(text) => doc.text(id) == text,
            What::New => true,
            What::Gone => false,
            What::List(m, g) => {
                // (what the mod adds is there, and what it takes out isn't, whatever else another mod adds)
                let shared = shared((step.base, step.base.children(*g)), (&step.doc, step.doc.children(*m)));
                let (now, its, was) =
                    (nameless(doc, id, &shared), nameless(&step.doc, *m, &shared), nameless(step.base, *g, &shared));
                let many =
                    |all: &[Id], of: &Doc, like: &Doc, one: Id| all.iter().filter(|&&a| of.same(a, like, one)).count();
                its.iter().all(|&one| {
                    let asked = many(&its, &step.doc, &step.doc, one);
                    asked <= many(&was, step.base, &step.doc, one) || asked <= many(&now, doc, &step.doc, one)
                }) && was.iter().all(|&one| {
                    let there = many(&was, step.base, step.base, one);
                    there <= many(&its, &step.doc, step.base, one) || there > many(&now, doc, step.base, one)
                })
            }
            What::Order(order) => {
                let now = all_keys(doc, doc.children(id));
                let there: HashSet<&Key> = now.iter().flatten().collect();
                let asked: HashSet<&Key> = order.iter().collect();
                let now = now.iter().filter_map(|keys| keys.iter().find(|key| asked.contains(key)));
                now.eq(order.iter().filter(|k| there.contains(k)))
            }
        };
        if is {
            Ok(())
        } else {
            Err(None)
        }
    }
}

/// A change that isn't in what the files became: whose, whose is in its place, where, what the game gets and what the
/// loser says.
#[derive(Debug)]
struct Lost<'e> {
    edit: &'e Edit,
    loser: usize,
    winner: usize,
    at: String,
    gets: String,
    instead: String,
}

/// The changes of `steps` (in the order they are made in) that aren't in `last`. `alone`: the game has no such file.
fn lost<'e>(steps: &'e [Step], last: &mut Last, alone: bool) -> Vec<Lost<'e>> {
    // (by place: the changes there, each with whether it is in the game)
    let mut there: HashMap<&[Key], Vec<(usize, &What, bool)>> = HashMap::new();
    let mut missing = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        for edit in &step.edits {
            let is = last.has(edit, step);
            there.entry(&edit.at).or_default().push((at, &edit.what, is.is_ok()));
            if let Err(depth) = is {
                missing.push((at, edit, depth));
            }
        }
    }
    let order = |step: usize| steps[step].file.0.order;
    let (mut found, mut places, mut told) = (Vec::new(), Vec::new(), HashSet::new());
    for (loser, edit, depth) in missing {
        // (with an element that isn't there, all in it is lost: told once)
        let place = &edit.at[..depth.map_or(edit.at.len(), |depth| depth + 1)];
        let what = if depth.is_some() { &What::New } else { &edit.what };
        let others = |place: &[Key], fits: &dyn Fn(&What) -> bool| {
            let all = there.get(place).into_iter().flatten();
            all.filter(|(step, what, _)| order(*step) != order(loser) && fits(what))
                .map(|(step, _, is)| (*is, *step))
                .max()
        };
        let own = others(place, &|other| match (what, other) {
            (What::Attribute(name, _), What::Attribute(other, _)) => name == other,
            (What::Text(_), What::Text(_))
            | (What::Order(_), What::Order(_) | What::List(..))
            | (What::New | What::Gone | What::List(..), _)
            | (_, What::Gone | What::New) => true,
            _ => false,
        });
        let above = || {
            let whole = |other: &What| matches!(other, What::Gone | What::List(..) | What::New);
            (0..place.len()).rev().find_map(|len| others(&place[..len], &whole))
        };
        let below = || {
            let all = there.iter().filter(|(other, _)| other.len() > place.len() && other.starts_with(place));
            let inside = matches!(what, What::Gone | What::List(..));
            all.filter(|_| inside).filter_map(|(other, _)| others(other, &|_| true)).max()
        };
        let any = || (0..steps.len()).rev().find(|&at| alone && order(at) != order(loser)).map(|at| (true, at));
        let Some((_, winner)) = own.or_else(above).or_else(below).or_else(any) else { continue };
        let name = if let What::Attribute(name, _) = what { name } else { "" };
        if !told.insert((loser, place, std::mem::discriminant(what), name)) {
            continue;
        }
        let id = last.spot(place);
        let is = |value: Option<&str>| value.map_or_else(|| "nothing".to_owned(), quoted);
        let (gets, instead) = match (what, id) {
            (What::Attribute(name, value), Ok(id)) => (is(last.doc.attribute(id, name)), is(value.as_deref())),
            (What::Text(text), Ok(id)) => (is(Some(last.doc.text(id))), is(Some(text))),
            (What::Gone, _) => ("kept".into(), "removed".into()),
            (What::List(..), _) => ("the winner's list".into(), "the loser's".into()),
            (What::Order(_), _) => ("the winner's order".into(), "the loser's".into()),
            _ => ("removed".into(), "kept".into()),
        };
        places.push((place, what));
        found.push(Lost { edit, loser, winner, at: shown(place, what, false), gets, instead });
    }
    // (two places that read the same: with all they are in)
    let mut alike: HashMap<(usize, String), usize> = HashMap::new();
    for l in &found {
        *alike.entry((l.loser, l.at.clone())).or_default() += 1;
    }
    for (lost, (place, what)) in found.iter_mut().zip(places) {
        if alike[&(lost.loser, lost.at.clone())] > 1 {
            lost.at = shown(place, what, true);
        }
    }
    found
}

fn cut(text: &str) -> String {
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_owned(),
    }
}

pub(crate) fn quoted(value: &str) -> String {
    format!("\"{}\"", cut(&plain(value)))
}

/// A place in a file, as the user reads it: its elements from the first with a name on (`all`: every one), and the attribute.
fn shown(at: &[Key], what: &What, all: bool) -> String {
    let named = at.iter().position(|key| key.1.is_some()).unwrap_or_else(|| at.len().saturating_sub(1));
    let named = if all { 0 } else { named };
    let each = at[named..].iter().map(|(tag, name, number)| {
        let number = if *number > 1 { format!(" {number}") } else { String::new() };
        match name {
            // (a style sheet's rule is its selector)
            Some((_, name)) if tag == partial::RULE => format!("{}{number}", plain(name)),
            Some((_, name)) => format!("{tag} {}{number}", plain(name)),
            None => format!("{tag}{number}"),
        }
    });
    let place = each.collect::<Vec<_>>().join(" > ");
    match what {
        What::Attribute(name, _) if place.is_empty() => name.clone(),
        What::Attribute(name, _) => format!("{place}: {name}"),
        _ => place,
    }
}

/// The byte patches that don't fit any more after another mod's. `start`: what they are made in.
fn of_patches(target: &Target, start: Option<&[u8]>, whole: Option<&File>) -> Vec<Clash> {
    let patches = target.files.iter().filter_map(|f| match &f.2 {
        Does::Bytes(patches) => Some((f, &**patches)),
        _ => None,
    });
    let patches: Vec<(&File, &partial::Patches)> = patches.collect();
    let Some(start) = start else { return Vec::new() };
    let copy = whole.and_then(|w| make::read(&w.0.source).ok());
    let mut now = copy.unwrap_or_else(|| start.to_vec());
    let mut found = Vec::new();
    for (at, (file, own)) in patches.iter().enumerate() {
        let alone = partial::patch(&mut start.to_vec(), own);
        for lost in partial::patch(&mut now, own).into_iter().filter(|lost| !alone.contains(lost)) {
            let hunk = &own.hunks[lost];
            let before = patches[..at].iter().rev().filter(|(other, ..)| other.0.order != file.0.order);
            let over = before.clone().find(|(_, others)| others.hunks.iter().any(|other| other.meets(hunk)));
            let of_whole = whole.filter(|w| w.0.order != file.0.order);
            let Some(winner) = over.map(|o| o.0).or(of_whole).or_else(|| before.clone().next().map(|b| b.0)) else {
                continue;
            };
            let what = hunk.label.clone().unwrap_or_else(|| format!("the bytes at {:#x}", hunk.offset));
            let says = (Some(what), "the winner's change".into(), "the loser's".into());
            // (patches are made after whole copies, and each where the ones before it left the bytes as they were)
            let settled = if matches!(winner.2, Does::Replace) { Settled::Always } else { Settled::First };
            found.push(clash(&target.path, says, (side(file), side(winner)), settled));
        }
    }
    found
}

/// One change to a table, as far as it can be compared.
struct Told<'a> {
    by: &'a Change<'a>,
    op: &'a str,
    /// The record's name, where the change gives it.
    entry: &'a str,
    /// What the user knows it by.
    record: String,
    /// As the mod names it.
    field: &'a str,
    /// Under the game's names.
    path: String,
    value: &'a Value,
    /// Which items of the lists it goes through it is for (its `where`).
    asked: &'a Value,
}

/// The record a change of a table is for: its name (none: ""), and its key.
fn record_of(change: &Value) -> (&str, Option<u64>) {
    let (entry, key) = info::record_of(change);
    // (a name that is a number is the key)
    (if change["key"].is_null() && key.is_some() { "" } else { entry }, key)
}

/// The name of the record `change` adds.
fn new_name(change: &Value) -> Option<&str> {
    let patches = change["patches"].as_array().into_iter().flatten();
    let named = |p: &&Value| p["path"].as_str().or_else(|| p["field"].as_str()) == Some("string_key");
    let set = patches.rev().find(named).and_then(|p| p["new"].as_str().or_else(|| p["value"].as_str()));
    set.or_else(|| change["template"]["string_key"].as_str())
}

/// A `match`, in words.
fn asked(of: &Value) -> String {
    let each = of.as_object().into_iter().flatten();
    let each =
        each.map(|(name, value)| format!("{name} {}", if value.is_object() { "" } else { "= " }) + &value.to_string());
    cut(&format!("records with {}", each.collect::<Vec<_>>().join(", ")))
}

/// The clashes among the changes to the game's tables.
fn of_tables(changes: &[Change]) -> Vec<Clash> {
    let mut tables: BTreeMap<String, Vec<&Change>> = BTreeMap::new();
    for by in changes {
        tables.entry(tables::whole(&by.target)).or_default().push(by);
    }
    let mut found = Vec::new();
    for (table, changes) in &tables {
        of_table(table, changes, &mut found);
    }
    found
}

/// Those among the changes to one `table` (its name; a file of texts with its ending).
fn of_table(table: &str, changes: &[&Change], found: &mut Vec<Clash>) {
    let texts = make::extension(table) == "paloc";
    let of = |by: &Change| ClashSide { order: by.order, path: by.file.to_owned() };
    // (a record is named by its name, its key or both: what one mod gives both of, another may give either of)
    let (mut keys, mut names): (HashMap<&str, u64>, HashMap<u64, &str>) = Default::default();
    for change in changes.iter().flat_map(|by| by.each()).filter(|_| !texts) {
        let new = change["new_key"].as_u64().and_then(|key| Some((new_name(change)?, key)));
        let (entry, key) = record_of(change);
        for (name, key) in new.into_iter().chain(key.filter(|_| !entry.is_empty()).map(|key| (entry, key))) {
            keys.entry(name).or_insert(key);
            names.entry(key).or_insert(name);
        }
    }
    let mut records: BTreeMap<String, Vec<Told>> = BTreeMap::new();
    let mut added: HashMap<u64, (&Change, [&Value; 5])> = HashMap::new();
    for by in changes {
        for change in by.each() {
            let op = change["op"].as_str().unwrap_or("set");
            if matches!(op, "clone_record" | "new_record") && !texts {
                let Some(key) = change["new_key"].as_u64() else { continue };
                let says = ["source_key", "template_key", "patches", "template", "string_key"].map(|n| &change[n]);
                let (first, its) = added.entry(key).or_insert((by, says));
                if first.order != by.order && *its != says {
                    let what = (Some(format!("new record {key}")), "the winner's record".into(), "the loser's".into());
                    found.push(clash(&by.target, what, (of(by), of(first)), Settled::First));
                }
                continue;
            }
            let (entry, key) = record_of(change);
            let (id, record) = if texts {
                let (entry, key) = (change["entry"].as_str().unwrap_or_default(), change["key"].as_u64());
                (format!("{} {entry}", key.unwrap_or_default()), entry.to_owned())
            } else if change["match"].is_object() {
                (format!("match {}", change["match"]), asked(&change["match"]))
            } else {
                match (entry, keys.get(entry).copied().or(key)) {
                    ("", None) => continue,
                    (entry, None) => (format!("entry {entry}"), entry.to_owned()),
                    (entry, Some(key)) => {
                        let name = names.get(&key).filter(|_| entry.is_empty()).copied().unwrap_or(entry);
                        let shown = if name.is_empty() { key.to_string() } else { name.to_owned() };
                        (format!("key {key}"), shown)
                    }
                }
            };
            let field = change["field"].as_str().filter(|_| !texts).unwrap_or_default();
            let value = ["new", "value", "factor"].iter().find_map(|name| change.get(*name)).unwrap_or(&Value::Null);
            let path = record::path_in(table, field);
            records.entry(id).or_default().push(Told {
                by,
                op,
                entry,
                record,
                field,
                path,
                value,
                asked: &change["where"],
            });
        }
    }
    let mut told = HashSet::new();
    for (id, changes) in &records {
        of_deleted(changes, found);
        for (at, one) in changes.iter().enumerate() {
            let same_record = |other: &Told| one.entry.is_empty() || other.entry.is_empty() || one.entry == other.entry;
            if one.op == info::DELETE {
                continue;
            }
            let mut later = changes[at + 1..].iter().rev().filter(|l| matches!(l.op, "set" | "new_record"));
            let Some(last) = later.find(|l| same_record(l) && meet(&l.path, &one.path) && !apart(l.asked, one.asked))
            else {
                continue;
            };
            let same = last.op == one.op && last.path == one.path && last.value == one.value;
            if last.by.order == one.by.order || same || !told.insert((one.by.order, one.by.file, id, &one.path)) {
                continue;
            }
            let place = [&*one.record, one.field].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>();
            let says = |of: &Told| {
                let value = cut(&of.value.to_string());
                if matches!(of.op, "set" | "new_record") {
                    value
                } else {
                    let items = if of.asked.is_null() { String::new() } else { cut(&of.asked.to_string()) + " " };
                    let value = if of.value.is_null() { "" } else { &*value };
                    format!("{} {items}{value}", of.op).trim_end().to_owned()
                }
            };
            let what = (Some(place.join(": ")), says(last), says(one));
            found.push(clash(&one.by.target, what, (of(one.by), of(last.by)), Settled::Later));
        }
    }
}

/// What the other mods do to a record that one of them takes out: nothing is left of it, or there is none any more.
fn of_deleted(changes: &[Told], found: &mut Vec<Clash>) {
    let Some(gone) = changes.iter().position(|change| change.op == info::DELETE) else { return };
    let (mut told, by) = (HashSet::from([changes[gone].by.order]), &changes[gone]);
    for (at, one) in changes.iter().enumerate().filter(|(_, one)| one.op != info::DELETE) {
        if !told.insert(one.by.order) {
            continue;
        }
        let settled = if at < gone { Settled::Later } else { Settled::First };
        let what = (Some(one.record.clone()), "removed".into(), "changed".into());
        let side = |of: &Told| ClashSide { order: of.by.order, path: of.by.file.to_owned() };
        found.push(clash(&one.by.target, what, (side(one), side(by)), settled));
    }
}

/// Whether one of the fields is the other, or is in it. (`list[*]` is every item of the list.)
fn meet(one: &str, other: &str) -> bool {
    let steps = |path: &'_ str| path.replace('[', ".[");
    let (one, other) = (steps(one), steps(other));
    let each = |step: &str| step == "[*]";
    let same = |(a, b): (&str, &str)| a == b || each(a) && b.starts_with('[') || each(b) && a.starts_with('[');
    one.split('.').zip(other.split('.')).all(same)
}

/// Whether two changes ask for one field to be something else (`where`): then they are for other items of the list.
fn apart(one: &Value, other: &Value) -> bool {
    let (Value::Object(one), Value::Object(other)) = (one, other) else { return false };
    let is_plain = |value: &Value| !value.is_object() && !value.is_array();
    one.iter().any(|(name, value)| other.get(name).is_some_and(|o| o != value && is_plain(o) && is_plain(value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is left of `mods`' whole copies of `game`: `loser<winner at gets/instead`.
    fn left(game: Option<&str>, mods: &[&str]) -> Vec<String> {
        let doc = |text: &str| Doc::parse(text.as_bytes()).unwrap();
        let copies: Vec<ModCopy> =
            (0..mods.len()).map(|order| ModCopy { order, from: "", source: PathBuf::new(), over: &[] }).collect();
        let files: Vec<File> = copies.iter().map(|copy| (copy, "x.xml", Does::Replace)).collect();
        let docs: Vec<Doc> = mods.iter().map(|m| doc(m)).collect();
        let own = game.map(doc);
        let last = crate::merge::merge(own.as_ref().unwrap_or(&docs[0]), &docs);
        let empty = Doc::default();
        let steps: Vec<Step> =
            files.iter().zip(docs).map(|(f, d)| Step::new(f, own.as_ref().unwrap_or(&empty), d)).collect();
        let mut last = Last::new(last);
        let told = lost(&steps, &mut last, own.is_none());
        told.into_iter().map(|l| format!("{}<{} {} {}/{}", l.loser, l.winner, l.at, l.gets, l.instead)).collect()
    }

    #[test]
    fn only_what_merging_leaves_out_is_a_clash() {
        let game = Some("<L><i Name='a' v='1' w='1'/><i Name='b'/><i Name='c'/></L>");
        let of = |mods: &[&str]| left(game, mods);
        let (v2, w3) = (
            "<L><i Name='a' v='2' w='1'/><i Name='b'/><i Name='c'/></L>",
            "<L><i Name='a' v='1' w='3'/><i Name='b'/><i Name='c'/><i Name='d'/></L>",
        );
        assert!(of(&[v2, w3]).is_empty(), "each changes something else");
        assert!(of(&[v2, v2]).is_empty(), "both say the same");
        let list = |count: u8, more: &str| format!("<SList Count='{count}'><s Name='a'/>{more}</SList>");
        let (one, two) = (list(2, "<s Name='b'/>"), list(3, "<s Name='c'/><s Name='d'/>"));
        assert_eq!(left(Some(&list(1, "")), &[&one, &two]), [""; 0], "how many a list has is counted again");
        let v5 = "<L><i Name='a' v='5' w='1'/><i Name='b'/><i Name='c'/></L>";
        assert_eq!(of(&[v2, w3, v5]), [r#"0<2 i a: v "5"/"2""#]);
        let on = |v| format!("<L><i Name='a' v='{v}' w='1'/><i Name='b'/><i Name='c'/></L>");
        assert_eq!(of(&[&on("False"), &on("false")]), [""; 0], "one value in two spellings");
        let without = "<L><i Name='b'/><i Name='c'/></L>";
        assert_eq!(of(&[v2, without]), ["0<1 i a removed/kept"]);
        assert_eq!(of(&[without, v2]), ["1<0 i a removed/kept"], "merging doesn't bring it back");
        let (turned, other) = (
            "<L><i Name='c'/><i Name='b'/><i Name='a' v='1' w='1'/></L>",
            "<L><i Name='b'/><i Name='a' v='1' w='1'/><i Name='c'/></L>",
        );
        assert_eq!(of(&[turned, other]), ["0<1 L the winner's order/the loser's"]);
        // (both add one of that name)
        let new = |v| format!("<L><i Name='a' v='1' w='1'/><i Name='b'/><i Name='c'/><i Name='n' v='{v}'/></L>");
        assert_eq!(of(&[&new(1), &new(2)]), [r#"0<1 i n: v "2"/"1""#]);
    }

    #[test]
    fn lists_without_names_and_files_the_game_doesnt_have() {
        let game = Some("<L><p v='1'/><p v='2'/></L>");
        let lists = ["<L><p v='9'/></L>", "<L><p v='7'/><p v='8'/><p/></L>"];
        assert_eq!(left(game, &lists), ["0<1 L the winner's list/the loser's"]);
        let fit = ["<L><p v='3'/><p v='2'/></L>", "<L><p v='1'/><p v='4'/></L>"];
        assert_eq!(left(game, &fit), [""; 0]);
        // (one adds a second of a name, the other changes the first)
        let places = Some("<L><p PartName='a' v='1'/></L>");
        let both = ["<L><p PartName='a' v='1'/><p PartName='a' v='2'/></L>", "<L><p PartName='a' v='3'/></L>"];
        assert_eq!(left(places, &both), [""; 0]);
        // (one adds to the list, the other changes one with a name in it)
        let mixed = Some("<L><p v='1'/><i Name='a' v='1'/></L>");
        let both = ["<L><p v='1'/><i Name='a' v='1'/><p v='3'/></L>", "<L><p v='1'/><i Name='a' v='2'/></L>"];
        assert_eq!(left(mixed, &both), [""; 0]);
        // (alike in two sections: each is told, with where it is)
        let two = |v| format!("<A><P><i Key='1' v='{v}'/></P><Q><i Key='1' v='{v}'/></Q></A>");
        let expected = [r#"0<1 A > P > i 1: v "3"/"2""#, r#"0<1 A > Q > i 1: v "3"/"2""#];
        assert_eq!(left(Some(&two(1)), &[&two(2), &two(3)]), expected);
        let own = |v| format!("<L><i Name='a' v='{v}'/></L>");
        assert_eq!(left(None, &[&own(1), &own(2)]), [r#"0<1 i a: v "2"/"1""#]);
    }

    fn table(changes: &[(usize, &str)]) -> Vec<String> {
        table_of("iteminfo.pabgb", changes)
    }

    fn table_of(target: &str, changes: &[(usize, &str)]) -> Vec<String> {
        let read = |(order, intents): &(usize, &str)| {
            let json = format!(r#"{{"targets":[{{"file":"{target}","intents":[{intents}]}}]}}"#);
            let json = std::rc::Rc::new(serde_json::from_str(&json).unwrap());
            Change {
                order: *order,
                over: &[],
                from: "",
                file: "a.json",
                source: Path::new(""),
                target: target.into(),
                json,
            }
        };
        let changes: Vec<Change> = changes.iter().map(read).collect();
        let told = |c: Clash| {
            format!("{}<{} {} {}/{}", c.lost.order, c.won.order, c.at.unwrap_or_default(), c.gets, c.instead)
        };
        of_tables(&changes).into_iter().map(told).collect()
    }

    #[test]
    fn a_tables_value_goes_to_the_last_that_sets_it() {
        let set = r#"{"op":"set","entry":"Helm","key":5,"field":"max_count","new":5}"#;
        assert!(table(&[(0, set), (1, set)]).is_empty(), "the same");
        let by_key = r#"{"key":5,"field":"maxCount","new":9}"#;
        assert_eq!(table(&[(0, set), (1, by_key)]), ["0<1 Helm: max_count 9/5"], "by its key, a set");
        let other = r#"{"op":"set","entry":"Boots","key":6,"field":"max_count","new":9}"#;
        assert!(table(&[(0, set), (1, other)]).is_empty(), "another record");
        let add = r#"{"op":"add","entry":"Helm","field":"max_count","new":1}"#;
        assert!(table(&[(0, set), (1, add)]).is_empty(), "both count");
        assert_eq!(table(&[(0, add), (1, set)]), ["0<1 Helm: max_count 5/add 1"]);
        let new = |to| format!(r#"{{"op":"clone_record","source_key":{to},"new_key":7000}}"#);
        assert_eq!(table(&[(0, &new(1)), (1, &new(2))]), ["1<0 new record 7000 the winner's record/the loser's"]);
        assert_eq!(table(&[(0, &new(1)), (1, &new(1))]), [""; 0]);
    }

    #[test]
    fn a_record_one_mod_takes_out_and_another_changes_is_told() {
        let set = r#"{"entry":"Helm","key":5,"field":"max_count","new":5}"#;
        let delete = r#"{"op":"delete_record","key":5}"#;
        assert_eq!(table(&[(0, set), (1, delete)]), ["0<1 Helm removed/changed"]);
        assert_eq!(table(&[(0, delete), (1, set)]), ["1<0 Helm removed/changed"], "there is none left to change");
        assert_eq!(table(&[(0, delete), (1, delete)]), [""; 0], "both want the same");
        assert_eq!(table(&[(0, &format!("{set},{delete}"))]), [""; 0], "one mod's own");
        let other = r#"{"entry":"Boots","key":6,"field":"max_count","new":5}"#;
        assert_eq!(table(&[(0, other), (1, delete)]), [""; 0], "another record");
    }

    #[test]
    fn changes_of_a_lists_items_meet_where_they_are_for_the_same() {
        let of = |rows: &str, asked: &str, new: u8| {
            format!(r#"{{"key":1,"field":"stock_data_list[{rows}].max_refill_count","where":{asked},"new":{new}}}"#)
        };
        let clashes = |one: &str, other: &str| table(&[(0, one), (1, other)]).len();
        let (one, two) = (r#"{"stock_index":1}"#, r#"{"stock_index":2}"#);
        assert_eq!(clashes(&of("*", one, 1), &of("*", two, 2)), 0, "other rows");
        assert_eq!(clashes(&of("*", one, 1), &of("*", one, 2)), 1);
        assert_eq!(clashes(&of("*", one, 1), &of("*", r#"{"stock_index":{"$in":[1]}}"#, 2)), 1, "they may be the same");
        assert_eq!(clashes(&of("3", "null", 1), &of("*", "null", 2)), 1);
        assert_eq!(clashes(&of("3", "null", 1), &of("4", "null", 2)), 0);
        assert!(!meet("list_a", "list") && meet("list[2].a.b", "list[2].a") && !meet("list[2].a", "list[2].b"));
    }

    #[test]
    fn a_tables_record_is_one_however_mods_name_it() {
        let set = |record: &str, new: u8| format!(r#"{{{record},"field":"max_count","new":{new}}}"#);
        let both = set(r#""entry":"Helm","key":5"#, 5);
        let (by_name, by_key) = (set(r#""entry":"Helm""#, 7), set(r#""key":5"#, 9));
        let last = ["0<2 Helm: max_count 9/5", "1<2 Helm: max_count 9/7"];
        assert_eq!(table(&[(0, &both), (1, &by_name), (2, &by_key)]), last);
        assert_eq!(
            table(&[(0, &set(r#""entry":"5""#, 5)), (1, &by_key)]),
            ["0<1 5: max_count 9/5"],
            "a number is the key"
        );
        let of = |category: u8, new| set(&format!(r#""match":{{"category":{category}}}"#), new);
        let (one, other) = ([of(1, 5), of(2, 5)].join(","), [of(1, 6), of(2, 6)].join(","));
        let expected = [1, 2].map(|c| format!("0<1 records with category = {c}: max_count 6/5"));
        assert_eq!(table(&[(0, &one), (1, &other)]), expected);

        let in_dlc = |order, target: &str, new| {
            let json =
                serde_json::json!({"targets": [{"file": target, "intents": [{"key": 5, "field": "a", "new": new}]}]});
            Change {
                order,
                over: &[],
                from: "",
                file: "a.json",
                source: Path::new(""),
                target: target.into(),
                json: std::rc::Rc::new(json),
            }
        };
        let both = [in_dlc(0, "iteminfo.pabgb", 1), in_dlc(1, "iteminfo.dlc_01.pabgb", 2)];
        assert_eq!(of_tables(&both).len(), 1, "the DLC's copy of a record is the one the game takes");

        // (fields under DMM's own names)
        let set = |field: &str, new: u8| format!(r#"{{"key":1,"field":"{field}","new":{new}}}"#);
        let characters = |one: &str, other: &str| table_of("characterinfo.pabgb", &[(0, one), (1, other)]);
        assert_eq!(characters(&set("f36", 1), &set("gender", 2)), ["0<1 1: f36 2/1"]);
        assert_eq!(characters(&set("appearance_name", 1), &set("lookup_22", 2)), [""; 0], "it means another field");
        let own = set("upper_action_chart_package_group_name", 2);
        assert_eq!(characters(&set("appearance_name", 1), &own), ["0<1 1: appearance_name 2/1"]);
        let shop = |field: &str, new| {
            table_of("storeinfo.pabgb", &[(0, &set(field, new)), (1, &set("stock_data_list[0].min_price_percent", 9))])
        };
        assert_eq!(shop("stock_data_list[0].raw_a", 1), ["0<1 1: stock_data_list[0].raw_a 9/1"]);
        assert_eq!(shop("stock_data_list[1].raw_a", 1), [""; 0]);
    }

    /// Mods' files over no game: `file loser<winner at gets/instead why`.
    fn told(files: &[(&str, &[&str])]) -> Vec<String> {
        let tmp = tempfile::tempdir().unwrap();
        let copies = files.iter().enumerate().map(|(n, (path, texts))| {
            let each = texts.iter().enumerate().filter(|(_, text)| !text.is_empty()).map(|(order, text)| {
                let source = tmp.path().join(format!("{n}-{order}"));
                std::fs::write(&source, text).unwrap();
                ModCopy { order, from: "", source, over: &[] }
            });
            ModFile { path, copies: each.collect() }
        });
        let found = find(tmp.path(), &copies.collect::<Vec<_>>());
        assert_eq!(found.unread, [""; 0]);
        let say = |c: Clash| {
            let at = c.at.unwrap_or_else(|| "whole".into());
            format!("{} {}<{} {at} {}/{} {:?}", c.file, c.lost.order, c.won.order, c.gets, c.instead, c.settled)
        };
        found.found.into_iter().map(say).collect()
    }

    #[test]
    fn whether_the_lists_order_decides_is_told() {
        let v = |v: &str| format!("<L><i Name='a' v='{v}'/><i Name='b'/></L>");
        let (one, two) = (v("1"), v("2"));
        assert_eq!(told(&[("a\\1.xml", &[&one, &two])]), [r#"a\1.xml 0<1 i a: v "2"/"1" Later"#]);
        // (a partial file goes over whole ones)
        let merge = "<i Name='a' v='9'/>";
        assert_eq!(
            told(&[("a\\2.xml", &[&one]), ("a\\2.xml.merge", &["", merge])]),
            [r#"a\2.xml 0<1 i a: v "9"/"1" Always"#]
        );
        assert_eq!(
            told(&[("a\\3.xml", &["", &one]), ("a\\3.xml.merge", &[merge])]),
            [r#"a\3.xml 1<0 i a: v "9"/"1" Always"#]
        );
        // (a look's patch is made whole or not at all)
        let set = "<xml-patch><set find='i' key='a' attr='v' value='3'/><delete find='i' key='b'/></xml-patch>";
        let patches = [("a\\4.app_xml", &["", "", &one[..]][..]), ("a\\4.app_xml.patch", &[set, set])];
        let expected = [
            r"a\4.app_xml 1<0 everything it changes left out/made First",
            r#"a\4.app_xml 2<0 i a: v "3"/"1" Always"#,
            r"a\4.app_xml 2<0 i b removed/kept Always",
        ];
        assert_eq!(told(&patches), expected);
        // (whole files: every mod's copy, also one like the winner's; and one that isn't XML can't be merged)
        let expected = [r"a\5.dds 0<2 whole / Later", r"a\5.dds 1<2 whole / Later"];
        assert_eq!(told(&[("a\\5.dds", &["x", "y", "y"])]), expected);
        assert_eq!(told(&[("a\\6.xml", &["<L><i>", &two])]), [r"a\6.xml 0<1 whole / Later"]);
    }

    #[test]
    fn what_was_found_stays_when_another_mod_moves_and_one_bad_file_hides_no_other() {
        let tmp = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = tmp.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let sources = ["1", "2"].map(|v| write(v, &format!("<L><i Name='a' v='{v}'/></L>")));
        let gone = tmp.path().join("gone");
        let at = |first: usize| {
            let copy = |order, source: &PathBuf| ModCopy { order, from: "", source: source.clone(), over: &[] };
            let files = [
                ModFile { path: r"b\x.xml", copies: vec![copy(first, &sources[0]), copy(first + 2, &sources[1])] },
                ModFile { path: r"b\y.xml", copies: vec![copy(first, &sources[0]), copy(first + 1, &gone)] },
            ];
            find(tmp.path(), &files)
        };
        for first in [3, 0] {
            let found = at(first);
            let sides: Vec<_> = found.found.iter().map(|c| (c.lost.order, c.won.order)).collect();
            assert_eq!(sides, [(first, first + 2)]);
            assert!(found.unread.len() == 1 && found.unread[0].contains("gone"), "{:?}", found.unread);
        }
    }

    #[test]
    fn a_text_two_mods_word_differently_is_told_under_the_file_it_is_in() {
        use crate::tables::texts::tests::file;
        let tmp = tempfile::tempdir().unwrap();
        let game: &[(&str, &[u8], u16)] = &[
            ("text/eng/item.paloc", &file(7, &[("5", "Sword")]), 2),
            ("text/eng/quest.paloc", &file(8, &[("5", "Go")]), 2),
        ];
        crate::packs::tests::group(&tmp.path().join("0000"), game);
        std::fs::create_dir(tmp.path().join("meta")).unwrap();
        std::fs::write(tmp.path().join(crate::packs::GROUPS), "").unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let item = |name: &str, words: &str| write(name, &file(7, &[("5", words)]));
        let quest = |name: &str, words: &str| write(name, &file(8, &[("5", words)]));
        let json = r#"{"format":3,"targets":[{"file":"localizationstring_eng.paloc","intents":[{"entry":"5","key":8,"new":"Run"}]}]}"#;
        let copy = |order: usize, source: PathBuf, over: &'static [usize]| ModCopy {
            order,
            from: ["One", "Two", "Three"][order],
            source,
            over,
        };
        // (a rule lets the first win over the third in the quests alone, and over the second with all its files)
        let files = [
            ModFile {
                path: r"text\eng\item.paloc",
                copies: vec![copy(0, item("a", "Blade"), &[1]), copy(2, item("b", "Knife"), &[])],
            },
            ModFile {
                path: r"text\eng\quest.paloc",
                copies: vec![copy(2, quest("c", "Walk"), &[]), copy(0, quest("d", "Leave"), &[1])],
            },
            ModFile { path: "x.json", copies: vec![copy(1, write("x.json", json.as_bytes()), &[])] },
        ];
        let found = find(tmp.path(), &files);
        assert_eq!(found.unread, [""; 0]);
        let told = |c: Clash| {
            let at = c.at.unwrap_or_default();
            format!(
                "{}: {} {}<{} {} {at} {}/{}",
                c.file, c.lost.order, c.lost.path, c.won.order, c.won.path, c.gets, c.instead
            )
        };
        let mut found: Vec<String> = found.found.into_iter().map(told).collect();
        found.sort();
        let expected = [
            r#"text\eng\item.paloc: 0 text\eng\item.paloc<2 text\eng\item.paloc 5 "Knife"/"Blade""#,
            r#"text\eng\quest.paloc: 1 x.json<0 text\eng\quest.paloc 5 "Leave"/"Run""#,
            r#"text\eng\quest.paloc: 2 text\eng\quest.paloc<0 text\eng\quest.paloc 5 "Leave"/"Walk""#,
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn partial_files_and_byte_patches_are_compared_as_the_game_gets_them() {
        let tmp = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let copy = |order, source| ModCopy { order, from: "", source, over: &[] };
        let whole = write("a.css", b".x { color: red; width: 1px; }\n.y { top: 0; }");
        let blue = write("b.merge", b".x { color: blue; }");
        let green = write("c.merge", b".x { color: green; }\n.z { top: 1; }");
        let patch = |name: &str, patched: &str| {
            let change = format!(r#"{{"offset":2,"original":"0202","patched":"{patched}","label":"Speed"}}"#);
            write(name, format!(r#"{{"patches":[{{"game_file":"x/y.bin","changes":[{change}]}}]}}"#).as_bytes())
        };
        let page = |name: &str, css: u8| {
            write(name, format!(r#"<insert into="A"><i id="I{css}"/></insert><set at="A" css="{css}"/>"#).as_bytes())
        };
        let files = [
            ModFile { path: r"ui\h.css", copies: vec![copy(0, whole)] },
            ModFile { path: r"ui\h.css.merge", copies: vec![copy(1, blue), copy(2, green)] },
            ModFile { path: r"ui\p.html", copies: vec![copy(0, write("p", b"<div id=\"A\" css=\"x\"/>"))] },
            ModFile { path: r"ui\p.html.patch", copies: vec![copy(1, page("q", 1)), copy(2, page("r", 2))] },
            ModFile { path: r"x\y.bin", copies: vec![copy(0, write("y.bin", &[1, 1, 2, 2, 3]))] },
            ModFile { path: "one.json", copies: vec![copy(1, patch("one.json", "0909"))] },
            ModFile { path: "two.json", copies: vec![copy(2, patch("two.json", "0808"))] },
        ];
        let told = |c: Clash| {
            let at = c.at.unwrap_or_default();
            format!("{} {}<{} {at} {}/{}", c.file, c.lost.path, c.won.path, c.gets, c.instead)
        };
        let expected = [
            r#"ui\h.css ui\h.css.merge<ui\h.css.merge .x: color "green"/"blue""#,
            r#"ui\p.html ui\p.html.patch<ui\p.html.patch #a: css "2"/"1""#,
            r"x\y.bin two.json<one.json Speed the winner's change/the loser's",
        ];
        for _ in 0..2 {
            // (the second time from what is known)
            let found: Vec<String> = find(tmp.path(), &files).found.into_iter().map(told).collect();
            assert_eq!(found, expected);
        }
    }
}
