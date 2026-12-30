//! What Stroma makes from the mods' files before the game starts, so that each reaches the game the way its own
//! files do:
//!
//! - **Their places**, as DMM finds them: a file the packs have under a name with or without `cd_` in front, also of its
//!   folders (game 2.04 renamed many; a mod's file goes under both names), or whose short path names only one of the game's files, goes there ([`Places`]).
//! - **Several mods' copies of one XML file** become one ([`merge`]); **partial files** and **byte patches** are made
//!   in it, or in the game's own file ([`partial`]), in the order of the mod list.
//! - **Copies made for an older version of the game**, of characters' looks and of render passes, are brought up to this one
//!   first ([`older`]).
//! - **Texts** in the packs' form: a byte order mark, CRLF line ends, no `<?xml ...?>` declaration (the game reads its
//!   own XML, CSS and HTML so, and other forms wrongly or not at all).
//! - **The texture tables** (`meta\0.pathc`, and each DLC's): they give every packed texture's header and first sizes,
//!   which the game then believes over the file itself, so a mod's texture of another size or format turns to noise.
//!   Without its row in the table, the game reads a texture's own header. The row of each texture a mod replaces is
//!   left out.
//! - **Textures with lengths that aren't theirs** in the header, from an image tool or an extractor: cleared ([`textures`]).
//! - **The sound banks** that name a sound a mod replaces, with its length and what they have of it ([`sounds`]).
//! - **Changes to the game's tables** (DMM's JSON of format 3) are made in them, after everything else ([`tables`]), and so is
//!   what mods' whole copies of tables and texts have otherwise than the game's.
//! - **DMM's list of the files it serves** (`bin64\dmm\manifest.tsv`), which some ASI mods look their files up in. A mod
//!   that looks for its folder there gets one (`by_group.rs`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use serde_json::Value;
use stroma_game_api::order::arrange;
use stroma_game_api::{io, mod_of, step, Content, Error, Made, Making, ModCopy, ModFile, Progress, Result};

use crate::by_group;
use crate::older;
use crate::packages;
use crate::packs::{self, hash, Packed, SEED};
use crate::partial::{self, Changed, Patches};
use crate::place::{self, Place};
use crate::sounds;
use crate::tables::{self, copies::Copy, Change};
use crate::textures;
use crate::xml::{Doc, TOP};

/// The base game's texture table.
const TABLE: &str = r"meta\0.pathc";
/// Where DMM lists what it serves.
const DMM_LIST: &str = r"bin64\dmm\manifest.tsv";
/// How much of the work is done once the files are looked up in the packs, and once each is made, for the progress.
const LOOKED: f32 = 0.4;
const PLACED: f32 = 0.7;
pub(crate) const BOM: &[u8] = b"\xEF\xBB\xBF";

/// What a mod's file does to a packed file.
#[derive(Debug, Clone)]
pub(crate) enum Does {
    /// It is a whole copy of it.
    Replace,
    /// DMM's `.merge`.
    Merge,
    /// DMM's `.patch`.
    Patch,
    /// The changes a JSON file has for it.
    Bytes(std::rc::Rc<Patches>),
    /// The changes a JSON file has for the fields of it, an XML file that it names so.
    Fields(std::rc::Rc<Value>, String),
}

/// What the mods do to one packed file.
#[derive(Debug, Default)]
pub(crate) struct Target<'a> {
    /// Its path in the packs, as first spelt.
    pub path: String,
    /// The mods' files for it and what each does, in the order of the mod list.
    pub files: Vec<(&'a ModCopy<'a>, &'a str, Does)>,
}

impl Target<'_> {
    /// What is done for it, in words for the user: what takes a moment by its name.
    fn doing(&self) -> String {
        let whole = self.files.iter().filter(|f| matches!(f.2, Does::Replace)).count();
        if merges(&self.path) && whole > 1 || self.files.iter().any(|f| matches!(f.2, Does::Merge)) {
            format!("Merging {}", self.path)
        } else if whole < self.files.len() {
            format!("Patching {}", self.path)
        } else {
            "Placing the mods' files".into()
        }
    }

    /// Puts the mods' files in the order of the mod list, and whole ones, where the last is the game's, in that of the
    /// user's rules: as they stand among one path's, or as their mods do among those of different paths. (`key`: its path; one
    /// that [`merges`] is made from all of them.)
    pub fn arrange(&mut self, key: &str) {
        let mut files: Vec<_> = self.files.drain(..).enumerate().collect();
        files.sort_by_key(|(_, f)| f.0.order);
        let order = arrange(files.len(), |a, b| {
            let ((a_at, a), (b_at, b)) = (&files[a], &files[b]);
            let whole = matches!((&a.2, &b.2), (Does::Replace, Does::Replace)) && !merges(key);
            let turned = a.0.order < b.0.order && a_at > b_at;
            whole && if a.1 == b.1 { turned } else { a.0.over.contains(&b.0.order) }
        });
        let mut files: Vec<_> = files.into_iter().map(|(_, f)| Some(f)).collect();
        self.files = order.into_iter().filter_map(|at| files[at].take()).collect();
    }
}

/// Makes them for `files` over the game in `game`; they go into the folder `into`. `progress` is told how far it is.
///
/// # Errors
/// A file that can't be read, or packs or a texture table laid out in a way this version doesn't know.
pub fn make(game: &Path, files: &[ModFile], into: &Path, progress: Progress) -> Result<Making> {
    let mut making = Making::default();
    let (given, mut changes) = given(files, game, &mut making)?;
    let places =
        Places::find(game, &given, &changes, &|done, _| progress(done * LOOKED, "Looking through the game's packs"))?;
    let mut targets = targets(given, &places, &mut making);
    if let Some(why) = place_patches(&mut targets, &places, &game.join(packs::GROUPS)).into_iter().next() {
        return Err(why);
    }
    for (key, target) in &mut targets {
        target.arrange(key);
    }
    let ranks = Ranks::of(&targets, &mut changes);
    let mut textures = HashSet::new();
    let mut copies = Vec::new();
    let all = targets.len();
    for (done, (key, target)) in targets.iter().enumerate() {
        step(progress, [LOOKED, PLACED], done, all, &target.doing())?;
        if extension(key) == "dds" {
            textures.insert(texture_key(key));
        }
        let own = places.own(key);
        if let Some(own) = own.filter(|_| ranks.come_together(key)) {
            copies.extend(copies_of(target, own, &ranks, &mut making.notes)?);
            continue;
        }
        let made = content(key, target, &places, (&mut making.notes, &mut making.told), &mut Vec::new())?;
        making.made.extend(made.map(|(content, from_game)| Made {
            path: target.path.clone(),
            content,
            from: if from_game { vec![packs::GROUPS.to_owned()] } else { Vec::new() },
        }));
    }
    sounds::fit(&targets, &places, &mut making)?;
    under_old_names(&targets, &places, &mut making);
    tables::sort(&mut copies);
    change_tables(game, &places, &targets, (&changes, &copies), &mut making, &|done, doing| {
        progress(PLACED + done * (1.0 - PLACED), doing)
    })?;
    progress(1.0, "Fitting the game's texture tables")?;
    texture_tables(game, files, &textures, &mut making.made)?;
    if !targets.is_empty() && files.iter().any(|f| f.path.to_ascii_lowercase().ends_with(".asi")) {
        let listed = by_group::folders(files, &targets, &mut making.made)?;
        making.made.push(dmm_list(&targets, &making.made, &listed, into));
    }
    Ok(making)
}

/// The packed files that `given` are for, by path, lower case; the files the game has no place for go into `making`.
pub(crate) fn targets<'a>(given: Vec<Given<'a>>, places: &Places, making: &mut Making) -> BTreeMap<String, Target<'a>> {
    let mut targets: BTreeMap<String, Target> = BTreeMap::new();
    for (copy, path, target, does) in given {
        let (target, does) = places.of(&target, does);
        if !target.contains('\\') && place::of(&target) != Place::Packed {
            making.unready.push(path.to_owned()); // (a file at the mod's top the game has none or several of)
            continue;
        }
        let stale =
            matches!(does, Does::Replace).then(|| target.to_ascii_lowercase()).filter(|t| t.ends_with(".prefab"));
        let stale = stale.and_then(|key| older::stale(&key, &read(&copy.source).ok()?, places));
        if let Some(name) = stale {
            let what = format!("it is made for a version of the game before 2.04, which called other files so ({name}), so it isn't used");
            making.notes.push(format!("{}: {path}: {what}", copy.from));
            making.unused.push(copy.source.clone());
            continue;
        }
        let entry =
            targets.entry(target.to_ascii_lowercase()).or_insert_with(|| Target { path: target, files: vec![] });
        entry.files.push((copy, path, does));
    }
    making.unready.dedup();
    targets
}

/// The mods' files that went to the name game 2.04 gave the game's ([`is_same_place`]) go into `making` under their own as
/// well: the mod's other files (a model, a look) may name them so.
fn under_old_names(targets: &BTreeMap<String, Target>, places: &Places, making: &mut Making) {
    for (key, target) in targets {
        let whole = || target.files.iter().rev().filter(|f| matches!(f.2, Does::Replace));
        let mut done = HashSet::new();
        for (_, path, _) in whole() {
            let old = path.to_ascii_lowercase();
            let renamed = old != *key && old.contains("cd_") && is_same_place(key, &old);
            if !renamed || targets.contains_key(&old) || places.own(&old).is_some() || !done.insert(old) {
                continue;
            }
            let made = making.made.iter().find(|m| m.path.eq_ignore_ascii_case(&target.path));
            let content =
                made.map(|m| m.content.clone()).or_else(|| Some(Content::Same(whole().next()?.0.source.clone())));
            let from = made.map_or_else(Vec::new, |m| m.from.clone());
            making.made.extend(content.map(|content| Made { path: (*path).to_owned(), content, from }));
        }
    }
}

/// Puts the byte patches of the game's tables where they belong ([`tables::placed`]). (Those of a mod's own copy of one
/// are for that.) `packs`: the file that says what the game's packs are.
///
/// # Errors
/// The tables that couldn't be read: their patches stay as they are.
pub(crate) fn place_patches(targets: &mut BTreeMap<String, Target>, places: &Places, packs: &Path) -> Vec<Error> {
    /// The patches of a mod's file for a table, by both: where they belong, as long as neither changes.
    type Placed = HashMap<(String, PathBuf), ([Option<(SystemTime, u64)>; 2], Vec<(String, Patches)>)>;
    // (every change in the mod list asks, and a table takes a moment to read)
    static PLACED: Mutex<Option<Placed>> = Mutex::new(None);
    let mut kept = PLACED.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut before, mut now) = (kept.take().unwrap_or_default(), Placed::new());
    let (mut seen, mut unread) = (tables::Seen::default(), Vec::new());
    let written = |path: &Path| {
        let of = std::fs::metadata(path).ok()?;
        Some((of.modified().ok()?, of.len()))
    };
    let game_is = written(packs);
    let wholes = |target: &Target| -> Vec<usize> {
        target.files.iter().filter(|f| matches!(f.2, Does::Replace)).map(|f| f.0.order).collect()
    };
    let named = |name: &str| places.named_so(name);
    let game = tables::Game { exe: Path::new(""), named: &named, now: &|file| file.read() };
    let mut copies = Vec::new();
    for (key, target) in targets.iter_mut() {
        let its_own = wholes(target);
        for (copy, path, does) in &mut target.files {
            let Does::Bytes(patches) = does else { continue };
            if its_own.contains(&copy.order) {
                continue;
            }
            let (id, stamp) = ((key.clone(), copy.source.clone()), [written(&copy.source), game_is]);
            let known = before.remove(&id).filter(|(was, _)| *was == stamp && !stamp.contains(&None));
            let found = match known.map_or_else(|| tables::placed(key, patches, &game, &mut seen), |(_, of)| Ok(of)) {
                Ok(found) => found,
                Err(why) => {
                    unread.push(why);
                    continue;
                }
            };
            now.insert(id, (stamp, found.clone()));
            let mut here = None;
            for (body, of_it) in found {
                if body.eq_ignore_ascii_case(key) {
                    here = Some(of_it);
                } else {
                    copies.push((body, (*copy, *path, Does::Bytes(of_it.into()))));
                }
            }
            if let Some(of_it) = here {
                *patches = of_it.into();
            }
        }
    }
    for (body, file) in copies {
        let target = targets.entry(body.to_ascii_lowercase()).or_insert_with(|| Target { path: body, files: vec![] });
        if !wholes(target).contains(&file.0.order) {
            target.files.push(file);
        }
    }
    *kept = Some(now);
    unread
}

/// The tables the mods change, with their changes, go into `making`.
fn change_tables(
    game: &Path,
    places: &Places,
    targets: &BTreeMap<String, Target>,
    (changes, copies): (&[Change], &[Copy]),
    making: &mut Making,
    progress: Progress,
) -> Result<()> {
    let is_copied = |path: &str| copies.iter().any(|copy| copy.path.eq_ignore_ascii_case(path));
    let made = {
        // (a mod's own copy of a table, or what is made of one, is what is changed)
        let now = |file: &Packed| {
            let content = making.made.iter().find(|m| m.path.eq_ignore_ascii_case(&file.path)).map(|m| &m.content);
            let winner = || targets.get(&file.path)?.files.iter().rev().find(|f| matches!(f.2, Does::Replace));
            match content {
                Some(Content::Bytes(bytes)) => Ok(bytes.clone()),
                Some(Content::Same(source) | Content::Copy(source)) => read(source),
                // (`by_group.rs` comes after the tables)
                Some(Content::Made(_)) => file.read(),
                None if is_copied(&file.path) => file.read(),
                None => winner().map_or_else(|| file.read(), |f| read(&f.0.source)),
            }
        };
        let named = |name: &str| places.named_so(name);
        let game = tables::Game { exe: &game.join(crate::EXE), named: &named, now: &now };
        tables::make(changes, copies, &game, &mut making.notes, progress)?
    };
    for (path, bytes) in made {
        making.made.retain(|m| !m.path.eq_ignore_ascii_case(&path));
        making.made.push(Made { path, content: Content::Bytes(bytes), from: vec![packs::GROUPS.to_owned()] });
    }
    // (what can't be told apart, after a game update for one: the last mod's copy is used whole)
    for (key, target) in targets.iter().filter(|(key, _)| is_copied(key)) {
        if making.made.iter().any(|m| m.path.eq_ignore_ascii_case(key)) {
            continue;
        }
        let whole = || target.files.iter().rev().filter(|f| matches!(f.2, Does::Replace));
        // (none: they only patch it)
        if let Some((winner, ..)) = whole().next() {
            let left = whole().filter(|f| f.0.order != winner.order);
            making.notes.extend(left.map(|(copy, file, _)| {
                let why = "as this version of Stroma can't read the game's to put them together";
                format!("{}: {file}: it isn't used, but {}'s copy is, {why}", copy.from, winner.from)
            }));
        }
        // (what of the patches doesn't fit the game's own is told already)
        let mut notes = Vec::new();
        let made = content(key, target, places, (&mut notes, &mut making.told), &mut Vec::new())?;
        notes.retain(|note| !making.notes.contains(note));
        making.notes.extend(notes);
        making.made.extend(made.map(|(content, from_game)| Made {
            path: target.path.clone(),
            content,
            from: if from_game { vec![packs::GROUPS.to_owned()] } else { Vec::new() },
        }));
    }
    Ok(())
}

/// The order of the mods for each table, and for each file of texts, that one of them has a whole copy of: these come
/// together as [`tables::copies`] has it, with what the others patch in any of its files. By [`tables::together`], the place
/// of each mod (its `order`). As everywhere the mod list's order, with the user's rules for any of the files, or for the mods.
pub(crate) struct Ranks(HashMap<String, HashMap<usize, usize>>);

impl Ranks {
    /// For `targets`, each arranged; `changes` are put in that order too, table by table.
    pub fn of(targets: &BTreeMap<String, Target>, changes: &mut [Change]) -> Self {
        let mut of_table: BTreeMap<String, Vec<(&String, &Target)>> = BTreeMap::new();
        for (key, target) in targets.iter().filter(|(key, _)| tables::merges(key)) {
            of_table.entry(tables::together(key)).or_default().push((key, target));
        }
        of_table.retain(|_, all| all.iter().any(|(_, t)| t.files.iter().any(|f| matches!(f.2, Does::Replace))));
        let (mut ranks, mut sorted) = (HashMap::new(), HashSet::new());
        for (table, all) in of_table {
            let whole = tables::whole(all[0].0);
            let its: Vec<usize> =
                (0..changes.len()).filter(|&at| tables::whole(&changes[at].target) == whole).collect();
            let of_it = || its.iter().map(|&at| &changes[at]);
            let targets: Vec<&Target> = all.iter().map(|(_, target)| *target).collect();
            let place = Self::places(&targets, of_it());
            if sorted.insert(whole.clone()) {
                // (a change for a language can be for several of its files: only the rules for whole mods put those in order)
                let places = if table == whole { place.clone() } else { Self::places(&[], of_it()) };
                // (the others of the list stay where they are)
                for end in (1..its.len()).rev() {
                    for at in 0..end {
                        if places[&changes[its[at]].order] > places[&changes[its[at + 1]].order] {
                            changes.swap(its[at], its[at + 1]);
                        }
                    }
                }
            }
            ranks.insert(table, place);
        }
        Self(ranks)
    }

    /// The place of each mod that has something in `targets` or among `changes`. A mod's own files and its parts stay
    /// together, in their own order.
    fn places<'c>(targets: &[&Target], changes: impl Iterator<Item = &'c Change<'c>>) -> HashMap<usize, usize> {
        let of_files = targets.iter().flat_map(|target| &target.files).map(|f| (f.0.order, f.0.from, f.0.over));
        let all: BTreeMap<usize, (&str, &[usize])> = of_files
            .chain(changes.map(|c| (c.order, c.from, c.over)))
            .map(|(at, from, over)| (at, (from, over)))
            .collect();
        let mut mods: Vec<(&str, Vec<usize>)> = Vec::new();
        for (order, (from, _)) in &all {
            let from = mod_of(from);
            match mods.iter_mut().find(|(name, _)| *name == from) {
                Some((_, its)) => its.push(*order),
                None => mods.push((from, vec![*order])),
            }
        }
        let by_mod = |a: usize, b: usize| mods[a].1.iter().any(|at| all[at].1.iter().any(|o| mods[b].1.contains(o)));
        // (which of two wins by a rule, the earlier one of the list first)
        let ruled = |earlier: usize, later: usize| {
            let expected = by_mod(earlier, later);
            // (a file both have is in its order already: where that is another, a rule for the file says so)
            let last = |target: &Target, of: usize| {
                target.files.iter().rposition(|f| matches!(f.2, Does::Replace) && mods[of].1.contains(&f.0.order))
            };
            let shared = targets.iter().filter_map(|t| Some(last(t, earlier)? > last(t, later)?));
            if shared.into_iter().any(|wins| wins != expected) {
                return Some(!expected);
            }
            if expected {
                Some(true)
            } else {
                by_mod(later, earlier).then_some(false)
            }
        };
        let order =
            arrange(mods.len(), |a, b| if a < b { ruled(a, b) == Some(true) } else { ruled(b, a) == Some(false) });
        order.into_iter().flat_map(|at| &mods[at].1).enumerate().map(|(rank, order)| (*order, rank)).collect()
    }

    /// Whether the mods' files for the packed file `key` come together.
    pub fn come_together(&self, key: &str) -> bool {
        tables::merges(key) && self.0.contains_key(&tables::together(key))
    }

    /// The place of the mod `order` among those for the packed file `key`.
    pub fn rank(&self, key: &str, order: usize) -> usize {
        self.0.get(&tables::together(key)).and_then(|of_it| of_it.get(&order)).copied().unwrap_or(order)
    }

    /// The mods whose changes come after what the mod `order` has for the packed file `key`, its own too.
    fn after(&self, key: &str, order: usize) -> Vec<usize> {
        let rank = self.rank(key, order);
        let all = self.0.get(&tables::together(key)).into_iter().flatten();
        all.filter(|(_, its)| **its >= rank).map(|(order, _)| *order).collect()
    }
}

/// The mods' copies of the game's file `own` ([`tables::sort`] puts them in order); what one's byte patches make of it is one too.
///
/// # Errors
/// A file can't be read.
pub(crate) fn copies_of<'a>(
    target: &Target<'a>,
    own: &Packed,
    ranks: &Ranks,
    notes: &mut Vec<String>,
) -> Result<Vec<Copy<'a>>> {
    let mut copies: Vec<Copy> = Vec::new();
    let new = |copy: &ModCopy<'a>, file: &'a str, bytes| Copy {
        order: copy.order,
        rank: ranks.rank(&target.path, copy.order),
        after: ranks.after(&target.path, copy.order),
        from: copy.from,
        file,
        path: target.path.clone(),
        bytes,
    };
    // (of a mod with several files for it, the last is used, as anywhere)
    for (copy, file, _) in target.files.iter().filter(|f| matches!(f.2, Does::Replace)) {
        copies.retain(|other| other.order != copy.order);
        copies.push(new(copy, file, read(&copy.source)?));
    }
    for (copy, file, does) in &target.files {
        let Does::Bytes(patches) = does else { continue };
        let at = copies.iter().position(|other| other.order == copy.order);
        let mut bytes = at.map_or_else(|| own.read(), |at| Ok(copies[at].bytes.clone()))?;
        let mut said = Vec::new();
        partial::patch_bytes(&mut bytes, patches, &mut said);
        notes.extend(said.iter().map(|what| format!("{}: {file}: {what}", copy.from)));
        if let Some(at) = at {
            copies[at].bytes = bytes;
        } else {
            copies.push(new(copy, file, bytes));
        }
    }
    Ok(copies)
}

/// Whether several mods' files at `path` all reach the game, or none of them.
pub(crate) fn shares(path: &str) -> bool {
    match place::of(path) {
        Place::GameFolder => false,
        Place::Document => true,
        Place::Packed => merges(path) || tables::merges(path),
        Place::Unready => ["merge", "patch", "json"].contains(&extension(path).as_str()),
    }
}

/// A mod's file, its path, the packed file it is for (as the mod names it) and what it does to that.
pub(crate) type Given<'a> = (&'a ModCopy<'a>, &'a str, String, Does);

/// The mods' files that are or change packed data, and the changes they have for the game's tables, in the order of
/// the mod list; the ones Stroma can't use yet go into `making`.
pub(crate) fn given<'a>(
    files: &'a [ModFile<'a>],
    game: &Path,
    making: &mut Making,
) -> Result<(Vec<Given<'a>>, Vec<Change<'a>>)> {
    let (mut given, mut changes) = (Vec::new(), Vec::new());
    let has_dlc = std::cell::LazyCell::new(|| packs::has_dlc(game));
    for file in files {
        let mut each = |does: Does, target: &str| {
            given.extend(file.copies.iter().map(|copy| (copy, file.path, target.to_owned(), does.clone())));
        };
        match (place::of(file.path), file.path.rsplit_once('.')) {
            (Place::GameFolder | Place::Document, _) => {}
            (Place::Packed, _) => each(Does::Replace, file.path),
            (Place::Unready, Some((target, end))) => {
                let end = end.to_ascii_lowercase();
                let merges = is_xml(target) || target.to_ascii_lowercase().ends_with(".css");
                let top = !file.path.contains('\\');
                if end == "merge" && merges {
                    each(Does::Merge, target);
                } else if end == "patch" && (merges || is_page(target)) {
                    each(Does::Patch, target);
                } else if top && end == "json" {
                    for copy in &file.copies {
                        let bytes = read(&copy.source)?;
                        let Some(json) = partial::read_json(&bytes) else {
                            making.notes.push(format!("{}: {}: it isn't written as JSON", copy.from, file.path));
                            continue;
                        };
                        if partial::needs_dlc(&json) && !*has_dlc {
                            let what = "it needs the DLC, which isn't installed, so it isn't used";
                            making.notes.push(format!("{}: {}: {what}", copy.from, file.path));
                            continue;
                        }
                        let json = std::rc::Rc::new(json);
                        let found = partial::changed(&json);
                        if json["format"] == 3
                            && found.as_ref().is_none_or(|c| c.bytes.is_empty() && c.tables.is_empty())
                        {
                            let what = "it names nothing to change that this version of Stroma knows";
                            making.notes.push(format!("{}: {}: {what}", copy.from, file.path));
                        }
                        let Changed { bytes, tables } = found.unwrap_or_default();
                        given.extend(bytes.into_iter().map(|target| {
                            let does = Does::Bytes(partial::patches(&json, &target).into());
                            (copy, file.path, target.trim_start_matches('/').replace('/', "\\"), does)
                        }));
                        let (documents, tables): (Vec<String>, Vec<String>) =
                            tables.into_iter().partition(|t| is_xml(t));
                        given.extend(documents.into_iter().map(|target| {
                            let path = target.trim_start_matches('/').replace('/', "\\");
                            (copy, file.path, path, Does::Fields(json.clone(), target))
                        }));
                        changes.extend(tables.into_iter().map(|target| Change {
                            order: copy.order,
                            over: copy.over,
                            from: copy.from,
                            file: file.path,
                            source: &copy.source,
                            target,
                            json: json.clone(),
                        }));
                    }
                } else if top && end != "merge" && end != "patch" {
                    each(Does::Replace, file.path);
                } else {
                    making.unready.push(file.path.to_owned());
                }
            }
            (Place::Unready, None) => making.unready.push(file.path.to_owned()),
        }
    }
    changes.sort_by_key(|c| c.order);
    Ok((given, changes))
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(io("read", path))
}

pub(crate) fn extension(path: &str) -> String {
    path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase()
}

/// Whether it is XML by its name (`.xml`, `.pac_xml`, `.app_xml` ...).
pub(crate) fn is_xml(path: &str) -> bool {
    extension(path).ends_with("xml")
}

/// Whether mods' whole copies of it are merged as documents ([`merging`]).
pub(crate) fn merges(path: &str) -> bool {
    is_xml(path) || packages::is_list(path)
}

/// A copy of a file that [`merges`], as a document; what is wrong with it when it can't be read.
pub(crate) fn merging(path: &str, bytes: &[u8]) -> std::result::Result<Doc, String> {
    if is_xml(path) {
        return Doc::parse(bytes).map_err(|why| format!("one isn't XML: {why}"));
    }
    packages::read(bytes).ok_or_else(|| "one isn't laid out as this version of Stroma knows".into())
}

/// Whether it is one of the lists the game adds to with its updates, by its name.
fn is_added_to(path: &str) -> bool {
    extension(path) == "xml"
}

/// [`merging`] for a mod's whole copy. A look (`.app_xml`) or a model's cover (`.pac_xml`) says all
/// there is to its character or model; of the game's other XML files a copy may only be older than some entries it lacks. (Lists
/// of packages have no comments that could tell.)
pub(crate) fn copy_merging(path: &str, bytes: &[u8]) -> std::result::Result<Doc, String> {
    let mut doc = merging(path, bytes)?;
    if is_added_to(path) {
        doc.lacks_by_comment(bytes);
    }
    Ok(doc)
}

/// The documents to merge: the game's, if it has the file, and the mods' `copies`.
fn documents(key: &str, game: Option<&[u8]>, copies: &[Vec<u8>]) -> std::result::Result<Vec<Doc>, String> {
    let Some(game) = game else { return copies.iter().map(|copy| merging(key, copy)).collect() };
    std::iter::once(merging(key, game)).chain(copies.iter().map(|copy| copy_merging(key, copy))).collect()
}

/// Whether it is one of the interface's pages by its name.
pub(crate) fn is_page(path: &str) -> bool {
    ["html", "thtml"].contains(&extension(path).as_str())
}

fn is_text(path: &str) -> bool {
    is_xml(path) || is_page(path) || extension(path) == "css"
}

/// A path's name without its folder.
fn name_of(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// The packed files by name ([`packs::find`]).
type Named = HashMap<String, Vec<Packed>>;

/// The packed files the mods' files could be for: their places in the game.
#[derive(Default)]
pub(crate) struct Places {
    named: Named,
    /// The names of the mods' files, lower case.
    brought: HashSet<String>,
}

impl Places {
    /// Looks them up in the packs of `game`.
    pub fn find(game: &Path, given: &[Given], changes: &[Change], progress: Progress) -> Result<Self> {
        let names = given.iter().flat_map(|(_, _, target, _)| spellings(target));
        let copied = given.iter().filter(|g| matches!(g.3, Does::Replace) && tables::merges(&g.2));
        let names = names.chain(copied.flat_map(|(_, _, target, _)| tables::names(target)));
        let patched = given.iter().filter(|g| matches!(g.3, Does::Bytes(_)));
        let names = names.chain(patched.flat_map(|(_, _, target, _)| tables::parts(target)));
        let banks = given.iter().any(|(_, _, target, _)| sounds::is_sound(target)).then(|| sounds::BANKS.to_owned());
        let mut inside = Vec::new();
        for (copy, _, target, _) in given {
            let target = target.to_ascii_lowercase();
            if older::is_naming(&target) {
                inside.extend(older::names(&target, &String::from_utf8_lossy(&read(&copy.source)?)));
            }
        }
        let names = names.chain(banks).chain(inside);
        let names = names.chain(changes.iter().flat_map(|c| tables::names(&c.target))).collect();
        let mut places = Self { named: Self::named(game, names, progress)?, brought: HashSet::new() };
        // (a prefab that isn't used is no reason to go on calling a part by its name)
        let used = |(copy, _, target, does): &&Given| {
            let key = matches!(does, Does::Replace).then(|| target.to_ascii_lowercase());
            let key = key.filter(|key| extension(key) == "prefab");
            key.is_none_or(|key| read(&copy.source).map_or(true, |bytes| older::stale(&key, &bytes, &places).is_none()))
        };
        let brought = given.iter().filter(used).map(|(_, _, target, _)| name_of(target).to_ascii_lowercase()).collect();
        places.brought = brought;
        Ok(places)
    }

    /// The packed files with these names. Reading every index takes a moment, so what was looked up stays for this run,
    /// until the game changes.
    fn named(game: &Path, names: HashSet<String>, progress: Progress) -> Result<Named> {
        static KNOWN: Mutex<Option<(PathBuf, Option<SystemTime>, Named)>> = Mutex::new(None);
        let written = std::fs::metadata(game.join(packs::GROUPS)).and_then(|m| m.modified()).ok();
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if !known.as_ref().is_some_and(|(of, at, _)| of == game && *at == written && at.is_some()) {
            *known = None;
        }
        let (_, _, all) = known.get_or_insert_with(|| (game.to_owned(), written, HashMap::new()));
        let new: HashSet<String> = names.iter().filter(|n| !all.contains_key(*n)).cloned().collect();
        let mut found = packs::find(game, &new, progress)?;
        all.extend(new.into_iter().map(|name| (found.remove(&name).unwrap_or_default(), name)).map(|(f, n)| (n, f)));
        Ok(names.into_iter().filter_map(|n| all.get(&n).map(|f| (n.clone(), f.clone()))).collect())
    }

    /// Its packed files called `name`.
    pub fn named_so(&self, name: &str) -> &[Packed] {
        self.named.get(name).map_or(&[], Vec::as_slice)
    }

    /// Whether the game or a mod has a file called `name`, which was looked up.
    pub fn has(&self, name: &str) -> bool {
        !self.named_so(name).is_empty() || self.brought.contains(name)
    }

    /// Whether neither has a file called `name`. (Not of one that wasn't looked up.)
    pub fn is_gone(&self, name: &str) -> bool {
        self.named.contains_key(name) && !self.has(name)
    }

    /// The mod's whole copy of the packed file `key`, brought up to this version of the game where it has to be
    /// ([`older`]); `notes` get what the user should know about it.
    pub fn whole(&self, key: &str, copy: &ModCopy, notes: &mut Vec<String>) -> Result<Vec<u8>> {
        let bytes = read(&copy.source)?;
        let Some((new, note)) = older::renewed(key, &bytes, self)? else { return Ok(bytes) };
        notes.extend(note.map(|what| format!("{}: {}: {what}", copy.from, name_of(key))));
        Ok(new)
    }

    /// The game's own file at `path`.
    pub fn own(&self, path: &str) -> Option<&Packed> {
        let path = path.to_ascii_lowercase();
        // (a table's files were looked up together, by another name)
        let named = self.named.get(name_of(&path)).into_iter().flatten();
        named.chain(self.named.values().flatten()).find(|p| p.path == path)
    }

    /// Where the packs have the file a mod puts at `path` (there, when they don't), and what it does to it.
    fn of(&self, path: &str, does: Does) -> (String, Does) {
        let low = path.to_ascii_lowercase();
        let (folder, name) = low.rsplit_once('\\').unwrap_or(("", &low));
        if self.own(&low).is_some() {
            return (path.to_owned(), does);
        }
        let beside = |name: &str| format!("{folder}\\{name}");
        if extension(&low) == "dds" || is_text(&low) {
            let other = beside(&other_spelling(name));
            if self.own(&other).is_some() {
                return (other, does);
            }
        }
        let all = [name, &other_spelling(name)].map(|name| self.named_so(name)).into_iter().flatten();
        let mut all = all.filter(|p| name_of(&p.path) == name || name.strip_prefix("cd_") == Some(name_of(&p.path)));
        if let Some(now) = all.find(|p| is_same_place(&p.path, &low)) {
            return (now.path.clone(), does);
        }
        // (DMM's `name__tag.xml`: a merge into the game's `name.xml`)
        if let (Does::Replace, Some(other)) = (&does, untagged(name).map(|n| beside(&n))) {
            if self.own(&other).is_some() {
                return (other, Does::Merge);
            }
        }
        let top = low.split_once('\\').map(|(top, _)| top);
        let all = self.named.get(name).map_or(&[][..], Vec::as_slice);
        let mut fit = all.iter().filter(|p| top.is_none() || p.path.split('\\').next() == top);
        match (fit.next(), fit.next()) {
            (Some(only), None) => (only.path.clone(), does),
            _ => (path.to_owned(), does),
        }
    }
}

/// The names the packs may have the file at `path` under.
fn spellings(path: &str) -> [String; 3] {
    let name = name_of(path).to_ascii_lowercase();
    [other_spelling(&name), untagged(&name).unwrap_or_default(), name]
}

/// Whether the packs have one place for a file at a mod's top, `name`; `beside`: the files next to it, looked up in the
/// same go.
pub(crate) fn has_place(game: &Path, name: &str, beside: &[String]) -> Result<bool> {
    let names = beside.iter().map(String::as_str).chain([name]).flat_map(spellings).collect();
    let target = name.strip_suffix(".merge").or_else(|| name.strip_suffix(".patch")).unwrap_or(name);
    Ok(Places { named: Places::named(game, names, &|_, _| Ok(()))?, ..Places::default() }
        .of(target, Does::Replace)
        .0
        .contains('\\'))
}

/// `name` without its `cd_`, or with one.
fn other_spelling(name: &str) -> String {
    name.strip_prefix("cd_").map_or_else(|| format!("cd_{name}"), str::to_owned)
}

/// Whether game 2.04 only named `now` and `before` otherwise: it dropped the `cd_` in front of the names of many folders and
/// files, and put the sounds all languages share into `soundcommon`.
pub(crate) fn is_same_place(now: &str, before: &str) -> bool {
    let plain = |path: &str| -> Vec<String> {
        let parts = path.split('\\').map(|part| part.strip_prefix("cd_").unwrap_or(part).to_owned());
        parts.enumerate().map(|(n, part)| if n == 0 && part == "soundcommon" { "sound".into() } else { part }).collect()
    };
    plain(now) == plain(before)
}

/// `name.xml` for a `name__tag.xml`.
fn untagged(name: &str) -> Option<String> {
    let (name, tag) = name.strip_suffix(".xml")?.split_once("__")?;
    (!name.is_empty() && !tag.is_empty() && !tag.contains('.')).then(|| format!("{name}.xml"))
}

/// What the packed file `key` is when only one mod's copy of it counts; None when that is right as it is.
fn one_copy(key: &str, copy: &ModCopy, places: &Places, notes: &mut Vec<String>) -> Result<Option<Content>> {
    let made = if extension(key) == "dds" && textures::is_mistaken(&copy.source)? {
        Some(textures::without_lengths(read(&copy.source)?))
    } else if older::is_known(key) {
        let (own, now) = (read(&copy.source)?, places.whole(key, copy, notes)?);
        packs_form(&now, true).or_else(|| (now != own).then_some(now))
    } else if is_text(key) {
        packs_form(&read(&copy.source)?, is_xml(key))
    } else {
        None
    };
    Ok(made.map(Content::Bytes))
}

/// The only mod's `copy` of an XML file of the game (`bytes`, where they are read already) with what it may only be too old to
/// have, as if it were merged with another's; None when it lacks nothing like that.
fn completed(
    key: &str,
    copy: &ModCopy,
    bytes: Option<&[u8]>,
    own: Option<&Packed>,
    kept: &mut Vec<String>,
) -> Result<Option<Vec<u8>>> {
    let Some(own) = own.filter(|_| is_added_to(key)) else { return Ok(None) };
    let bytes = bytes.map_or_else(|| read(&copy.source), |bytes| Ok(bytes.to_vec()))?;
    // (one that isn't XML goes to the game as it is)
    let Ok(docs) = documents(key, Some(&own.read()?), &[bytes]) else { return Ok(None) };
    let all = crate::merge::merge(&docs[0], &docs[1..]);
    let note = kept_note(copy.from, key, &crate::merge::kept(&docs[0], &docs[1], &all));
    let made = note.is_some().then(|| all.write().into_bytes());
    kept.extend(note);
    Ok(made)
}

/// What the user is told about the entries `names` that `from`'s copy lacks and the game keeps.
fn kept_note(from: &str, key: &str, names: &[String]) -> Option<String> {
    /// How many are named.
    const NAMED: usize = 3;
    // (of a file of the game its name, without the folders)
    let last = names.iter().take(NAMED).filter_map(|name| name.rsplit(['/', '\\']).next());
    let all: Vec<String> = last.map(crate::clashes::quoted).collect();
    let more = names.len().saturating_sub(NAMED);
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    let what = if names.len() == 1 { "an entry" } else { "entries" };
    let file = name_of(key);
    (!all.is_empty())
        .then(|| format!("{from}: {file}: {what} missing in it stayed as in the game: {}{more}", all.join(", ")))
}

/// What `whole`, several mods' copies of the packed file `key`, become (`copies`: what is in them), and whether the game's own
/// is in it.
fn together(
    key: &str,
    whole: &[&ModCopy],
    copies: &[Vec<u8>],
    own: Option<&Packed>,
    (notes, kept): (&mut Vec<String>, &mut Vec<String>),
) -> Result<(Vec<u8>, bool)> {
    let (Some(last), Some(winner)) = (whole.last(), copies.last().cloned()) else { return Ok((Vec::new(), false)) };
    if copies.iter().all(|c| *c == winner) {
        let all = completed(key, last, Some(&winner), own, kept)?;
        let from_game = all.is_some();
        return Ok((all.unwrap_or(winner), from_game));
    }
    let game = own.map(Packed::read).transpose()?;
    let all = documents(key, game.as_deref(), copies).and_then(|docs| {
        let all = crate::merge::merge(&docs[0], &docs[1..]);
        for (copy, doc) in whole.iter().zip(&docs[1..]).filter(|_| game.is_some()) {
            kept.extend(kept_note(copy.from, key, &crate::merge::kept(&docs[0], doc, &all)));
        }
        if is_xml(key) {
            return Ok(all.write().into_bytes());
        }
        packages::write(&all).ok_or_else(|| "together they are more than it can hold".into())
    });
    let all = all.unwrap_or_else(|why| {
        let what = format!("other mods' changes to it are left out, as the copies can't be merged ({why})");
        notes.push(format!("{}: {}: {what}", last.from, name_of(key)));
        winner
    });
    Ok((all, game.is_some()))
}

/// The packed file at `key` as the mods have it, and whether the game's own is in it; None when the winning mod's file
/// is right as it is. `kept` is told what a copy lacks and the game keeps, `refused` which of the target's files can't be used
/// at all.
pub(crate) fn content(
    key: &str,
    target: &Target,
    places: &Places,
    (notes, kept): (&mut Vec<String>, &mut Vec<String>),
    refused: &mut Vec<usize>,
) -> Result<Option<(Content, bool)>> {
    let own = places.own(key);
    let changes = || target.files.iter().enumerate().filter(|(_, f)| !matches!(f.2, Does::Replace));
    let mut whole: Vec<&ModCopy> = Vec::new();
    for (copy, _, _) in target.files.iter().filter(|f| matches!(f.2, Does::Replace)) {
        whole.push(copy);
    }
    let moved = target
        .files
        .iter()
        .rev()
        .find(|f| matches!(f.2, Does::Replace))
        .is_some_and(|f| !f.1.eq_ignore_ascii_case(key));
    let merged = merges(key) && whole.len() > 1;
    if !merged && changes().next().is_none() {
        let Some(winner) = whole.last() else { return Ok(None) };
        if let Some(all) = completed(key, winner, None, own, kept)? {
            return Ok(Some((Content::Bytes(packs_form(&all, true).unwrap_or(all)), true)));
        }
        let made =
            one_copy(key, winner, places, notes)?.or_else(|| moved.then(|| Content::Same(winner.source.clone())));
        return Ok(made.map(|content| (content, moved)));
    }
    let mut from_game = moved;
    let mut told = Vec::new();
    let note = |from: &str, file: &str, what: &str| format!("{from}: {}: {what}", name_of(file));
    let mut bytes = if merged {
        let copies = whole.iter().map(|c| places.whole(key, c, &mut told)).collect::<Result<Vec<_>>>()?;
        let (all, with_game) = together(key, &whole, &copies, own, (notes, kept))?;
        from_game |= with_game;
        all
    } else if let Some(winner) = whole.last() {
        let copy = places.whole(key, winner, &mut told)?;
        let all = completed(key, winner, Some(&copy), own, kept)?;
        from_game |= all.is_some();
        all.unwrap_or(copy)
    } else if let Some(own) = own {
        from_game = true;
        own.read()?
    } else {
        for (_, (copy, file, does)) in changes() {
            // (the tables' files had these names once)
            let old = matches!(does, Does::Bytes(p) if [".pabgb", ".pabgh"].iter().any(|e| p.file.ends_with(e)));
            let why = if old {
                "it is made for an older version of the game, whose files were others"
            } else {
                "the game has no such file, and no mod brings it"
            };
            notes.push(note(copy.from, file, why));
        }
        return Ok(None);
    };
    let start = bytes.clone();
    for (at, (copy, file, does)) in changes() {
        let mut said = Vec::new();
        if let Does::Bytes(patches) = does {
            partial::patch_bytes(&mut bytes, patches, &mut said);
        } else {
            match changed_text(key, &bytes, copy, does, &mut said)? {
                Ok(text) => bytes = text,
                Err(why) => {
                    said.push(format!("{why}, so it isn't used"));
                    refused.push(at);
                }
            }
        }
        for what in said {
            notes.push(note(copy.from, file, &what));
        }
    }
    if whole.is_empty() && bytes == start {
        return Ok(None); // (nothing in it changed: the game's own)
    }
    // (what the partial files made of it)
    if let Some((new, what)) = if bytes == start { None } else { older::renewed(key, &bytes, places)? } {
        let from = target.files.iter().rev().find(|f| !matches!(f.2, Does::Replace)).map_or("", |f| f.0.from);
        told.extend(what.map(|what| format!("{from}: {}: {what}", name_of(key))));
        bytes = new;
    }
    notes.append(&mut told);
    if is_text(key) {
        bytes = packs_form(&bytes, is_xml(key)).unwrap_or(bytes);
    }
    Ok(Some((Content::Bytes(bytes), from_game)))
}

/// `text` (the packed file `key`) with a partial file's changes; why it can't have any.
pub(crate) fn changed_text(
    key: &str,
    text: &[u8],
    copy: &ModCopy,
    does: &Does,
    notes: &mut Vec<String>,
) -> Result<std::result::Result<Vec<u8>, String>> {
    let change = if matches!(does, Does::Fields(..)) { Vec::new() } else { read(&copy.source)? };
    Ok(with_change(key, text, &change, does, notes))
}

fn with_change(
    key: &str,
    text: &[u8],
    change: &[u8],
    does: &Does,
    notes: &mut Vec<String>,
) -> std::result::Result<Vec<u8>, String> {
    let patch = matches!(does, Does::Patch);
    if !is_xml(key) {
        let of = |bytes: &[u8]| String::from_utf8_lossy(bytes.strip_prefix(BOM).unwrap_or(bytes)).into_owned();
        let (text, change) = (of(text), of(change));
        return Ok(if is_page(key) {
            crate::pages::patch(&text, &change, notes)
        } else {
            partial::change_css(&text, &change, patch)
        }
        .into_bytes());
    }
    let mut doc = Doc::parse(text).map_err(|why| format!("the file it changes isn't XML ({why})"))?;
    let before = doc.clone();
    let overfull = key.ends_with("palette.xml") && partial::overfull_palettes(&doc).is_empty();
    let changes = || Doc::parse(change).map_err(|why| format!("it isn't XML ({why})"));
    if let Does::Fields(json, file) = does {
        partial::set_fields(&mut doc, &json["targets"], file, key.ends_with(".app_xml"), notes)?;
    } else if patch {
        partial::patch_xml(&mut doc, &changes()?, key.ends_with(".app_xml"), notes)?;
    } else {
        partial::merge_xml(&mut doc, &changes()?, notes);
    }
    doc.recount(&before);
    let over = if overfull { partial::overfull_palettes(&doc) } else { Vec::new() };
    if doc.same(TOP, &before, TOP) {
        Ok(text.to_vec())
    } else if over.is_empty() {
        Ok(doc.write().into_bytes())
    } else {
        Err(format!("palette {} would get more than the 255 colours the game takes", over.join(", ")))
    }
}

/// The texture tables without the rows of `textures` (their [`texture_key`]s) go into `made`.
fn texture_tables(game: &Path, files: &[ModFile], textures: &HashSet<u32>, made: &mut Vec<Made>) -> Result<()> {
    if textures.is_empty() {
        return Ok(());
    }
    for table in tables(game)? {
        // (a mod may bring a table of its own)
        let own = files.iter().find(|f| f.path.eq_ignore_ascii_case(&table));
        let bytes = read(&own.map_or_else(|| game.join(&table), |f| f.source().to_owned()))?;
        let Some(content) = without_rows(&bytes, textures) else {
            let reason =
                "its layout isn't the one this version of Stroma knows (a game update?), so the mods' textures can't \
                 be prepared";
            return Err(Error::Refused { what: "Game file", name: table, reason: reason.into() });
        };
        if content != bytes {
            let from = if own.is_some() { Vec::new() } else { vec![table.clone()] };
            made.push(Made { path: table, content: Content::Bytes(content), from });
        }
    }
    Ok(())
}

/// DMM's list of the packed files it serves, in its own form: `file`, the path in the packs, the real file. Heroine of
/// Pywel's ASI, for one, finds its eyes and heads in it.
/// (`listed`: those in a folder of their mod's, `by_group.rs`.)
fn dmm_list(targets: &BTreeMap<String, Target>, made: &[Made], listed: &BTreeMap<String, String>, into: &Path) -> Made {
    let made: HashSet<String> = made.iter().map(|m| m.path.to_ascii_lowercase()).collect();
    let mut text =
        "# Written by Stroma in the form DMM has, for the ASI mods that read it.\ndmm-runtime\t1\n".to_owned();
    for (key, target) in targets {
        let winner = target.files.iter().rev().find(|f| matches!(f.2, Does::Replace)).map(|f| f.0.source.clone());
        let own = listed.get(key).or_else(|| made.contains(key).then_some(&target.path));
        if let Some(file) = own.map(|path| into.join(path)).or(winner) {
            let _ = writeln!(text, "file\t{}\t{}", key.replace('\\', "/"), file.display());
            // (it can't fail)
        }
    }
    Made { path: DMM_LIST.into(), content: Content::Bytes(text.into_bytes()), from: Vec::new() }
}

/// `text` in the packs' form; None when it is already.
fn packs_form(text: &[u8], xml: bool) -> Option<Vec<u8>> {
    if text.starts_with(b"\xFF\xFE") || text.starts_with(b"\xFE\xFF") {
        return None; // (UTF-16: not a text of the game's kind, left as it is)
    }
    let mut body = text.strip_prefix(BOM).unwrap_or(text);
    if xml && body.trim_ascii_start().starts_with(b"<?xml") {
        if let Some(end) = memchr::memmem::find(body, b"?>") {
            body = body[end + 2..].trim_ascii_start();
        }
    }
    let mut out = Vec::with_capacity(body.len() + body.len() / 32 + BOM.len());
    out.extend_from_slice(BOM);
    let mut before = 0;
    for &byte in body {
        if byte == b'\n' && before != b'\r' {
            out.push(b'\r');
        }
        out.push(byte);
        before = byte;
    }
    (out != text).then_some(out)
}

/// The texture tables the game has: its own and each DLC's.
fn tables(game: &Path) -> Result<Vec<String>> {
    let dlcs = stroma_game_api::subfolders(&game.join("dlc"))?;
    let dlcs = dlcs.into_iter().map(|dlc| format!(r"dlc\{dlc}\{TABLE}"));
    Ok(std::iter::once(TABLE.to_owned()).chain(dlcs).filter(|t| game.join(t).is_file()).collect())
}

/// The table without the rows of `textures` (their [`texture_key`]s); None when it isn't laid out as known:
///
/// ```text
/// u32 x 7   0, 0, a header's size, headers, rows, shared keys, bytes of their names
/// headers   the textures' DDS headers, each kind once
/// keys      u32 per row, sorted
/// rows      20 bytes each: header number, 0xFFFF or a range of the shared keys, four sizes
/// shared    24 bytes each, then their names: textures whose keys are equal (16 in the whole game)
/// ```
///
/// Nothing in it names a row by its number, so leaving one out moves nothing else. A shared key's row stays: another
/// texture needs it.
fn without_rows(table: &[u8], textures: &HashSet<u32>) -> Option<Vec<u8>> {
    let u32_at = |at: usize| Some(u32::from_le_bytes(table.get(at..at + 4)?.try_into().ok()?));
    let field = |i: usize| u32_at(i * 4).map(|v| v as usize);
    let (header, headers, rows, shared, names) = (field(2)?, field(3)?, field(4)?, field(5)?, field(6)?);
    let keys_at = header.checked_mul(headers)?.checked_add(28)?;
    let rows_at = keys_at.checked_add(rows.checked_mul(4)?)?;
    let rest_at = rows_at.checked_add(rows.checked_mul(20)?)?;
    let end = rest_at.checked_add(shared.checked_mul(24)?)?.checked_add(names)?;
    if header != 148 || end != table.len() || !table[28..keys_at].chunks(header).all(|h| h.starts_with(b"DDS ")) {
        return None;
    }
    let stays: Vec<bool> = (0..rows)
        .map(|i| {
            let row = rows_at + i * 20;
            let shared = table[row + 2..row + 4] != [0xFF, 0xFF];
            Some(shared || !textures.contains(&u32_at(keys_at + i * 4)?))
        })
        .collect::<Option<_>>()?;
    let mut out = table[..keys_at].to_vec();
    let left = u32::try_from(stays.iter().filter(|&&s| s).count()).ok()?;
    out[16..20].copy_from_slice(&left.to_le_bytes());
    for (part, size) in [(&table[keys_at..rows_at], 4), (&table[rows_at..rest_at], 20)] {
        for (row, _) in part.chunks(size).zip(&stays).filter(|(_, stays)| **stays) {
            out.extend_from_slice(row);
        }
    }
    out.extend_from_slice(&table[rest_at..]);
    Some(out)
}

/// A texture's key in the tables: the hash of its game path, lower case, `/` in front and between its parts (checked
/// against every texture in the packs 0000, 0009 and 0012).
fn texture_key(path: &str) -> u32 {
    let path = format!("/{}", path.replace('\\', "/").to_ascii_lowercase());
    hash(path.as_bytes(), SEED)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table with a row per path, the rows in `shared` marked as sharing their key.
    fn table(paths: &[&str], shared: &[&str]) -> Vec<u8> {
        let mut rows: Vec<(u32, [u8; 20])> = paths
            .iter()
            .map(|p| {
                let mut row = [7; 20];
                row[2..4].copy_from_slice(if shared.contains(p) { &[0, 2] } else { &[0xFF, 0xFF] });
                (texture_key(p), row)
            })
            .collect();
        rows.sort_unstable();
        let mut out = Vec::new();
        for value in [0, 0, 148, 1, u32::try_from(rows.len()).unwrap(), 1, 6] {
            out.extend(value.to_le_bytes());
        }
        out.extend(b"DDS ");
        out.extend([1; 144]);
        out.extend(rows.iter().flat_map(|(key, _)| key.to_le_bytes()));
        out.extend(rows.iter().flat_map(|(_, row)| row));
        out.extend([2; 24]);
        out.extend(b"/a.dds");
        out
    }

    #[test]
    fn a_replaced_textures_row_is_left_out() {
        let textures: HashSet<u32> = ["ui\\A.dds", "ui\\shared.dds", "ui\\new.dds"].map(texture_key).into();
        let before = table(&["ui/a.dds", "ui/b.dds", "ui/shared.dds"], &["ui/shared.dds"]);
        let after = without_rows(&before, &textures).expect("(laid out as known)");
        assert_eq!(after, table(&["ui/b.dds", "ui/shared.dds"], &["ui/shared.dds"]));
        assert_eq!(without_rows(&after, &textures), Some(after.clone()), "nothing left to do");
        assert_eq!(without_rows(&before[1..], &textures), None);
        assert_eq!(without_rows(b"", &textures), None);
    }

    #[test]
    fn a_text_gets_the_packs_form() {
        let form = |text: &str, xml| packs_form(text.as_bytes(), xml).map(|t| String::from_utf8(t).unwrap());
        assert_eq!(
            form("<?xml version=\"1.0\"?>\n<a>\r\n</a>\n", true).as_deref(),
            Some("\u{feff}<a>\r\n</a>\r\n"),
            "its declaration dropped"
        );
        assert_eq!(form("\u{feff}a {}\r\n", false), None, "already so");
        assert_eq!(form("a {}", false).as_deref(), Some("\u{feff}a {}"));
        assert_eq!(packs_form(b"\xFF\xFEa\0", true), None);
    }

    /// A game and mods in a temporary folder.
    struct Mods {
        tmp: tempfile::TempDir,
        files: Vec<(String, Vec<(usize, PathBuf)>)>,
    }

    impl Mods {
        fn new() -> Self {
            Self { tmp: tempfile::tempdir().unwrap(), files: Vec::new() }
        }

        fn game(&self) -> PathBuf {
            self.tmp.path().join("game")
        }

        fn put(path: &Path, content: &[u8]) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }

        /// A file of the mod at place `order`.
        fn file(&mut self, order: usize, path: &str, content: impl AsRef<[u8]>) -> PathBuf {
            let source = self.tmp.path().join(format!("mod{order}")).join(path);
            Self::put(&source, content.as_ref());
            match self.files.iter_mut().find(|(p, _)| p == path) {
                Some((_, copies)) => copies.push((order, source.clone())),
                None => self.files.push((path.into(), vec![(order, source.clone())])),
            }
            source
        }

        fn make(&self) -> Result<Making> {
            let names = ["One", "Two", "Three"];
            let files = self.files.iter().map(|(path, copies)| ModFile {
                path,
                copies: copies
                    .iter()
                    .map(|(order, source)| ModCopy {
                        order: *order,
                        from: names[*order],
                        source: source.clone(),
                        over: &[],
                    })
                    .collect(),
            });
            let files = files.collect::<Vec<_>>();
            make(&self.game(), &files, Path::new(r"C:\Made"), &|_, _| Ok(()))
        }
    }

    fn bytes(made: &Made) -> &[u8] {
        match &made.content {
            Content::Bytes(bytes) => bytes,
            _ => panic!("{} is another file", made.path),
        }
    }

    /// A made text, on one line.
    fn text(making: &Making, path: &str) -> String {
        let made =
            making.made.iter().find(|m| m.path.eq_ignore_ascii_case(path)).unwrap_or_else(|| panic!("no {path}"));
        assert!(bytes(made).starts_with(BOM), "in the packs' form");
        String::from_utf8(bytes(made)[3..].to_vec()).unwrap().replace(['\r', '\n', '\t'], "").replace('"', "'")
    }

    #[test]
    fn what_a_mod_list_needs_is_made() {
        let mut mods = Mods::new();
        let game = mods.game();
        Mods::put(&game.join(TABLE), &table(&["ui/a.dds", "ui/b.dds"], &[]));
        Mods::put(&game.join(r"dlc\dlc_01\meta\0.pathc"), &table(&["ui/c.dds"], &[]));
        mods.file(0, r"ui\x.css", b"a {}\n");
        mods.file(0, r"ui\x.bin", b"a\n");
        mods.file(0, "readme.txt", b"a\n");
        let paths = |making: &Making| making.made.iter().map(|m| m.path.clone()).collect::<Vec<_>>();
        assert_eq!(paths(&mods.make().unwrap()), [r"ui\x.css"], "no textures, no table");
        mods.file(0, r"ui\A.dds", [b"DDS ".as_slice(), &[1; 28], b"GIMP-DDS", &[1; 100]].concat());
        let made = mods.make().unwrap();
        assert_eq!(paths(&made), [r"ui\A.dds", r"ui\x.css", TABLE], "the DLC's table needs no change");
        assert_eq!(bytes(&made.made[0]), [b"DDS ".as_slice(), &[1; 28], &[0; 16], &[1; 92]].concat());
        assert_eq!(bytes(&made.made[2]), table(&["ui/b.dds"], &[]));
        assert_eq!(made.made[2].from, [TABLE]);

        Mods::put(&game.join(TABLE), b"another layout");
        assert!(mods.make().unwrap_err().to_string().contains("layout"));
    }

    #[test]
    fn the_sound_banks_fit_the_mods_sounds() {
        use crate::sounds::tests::bank;
        let mut mods = Mods::new();
        let korean = |length| bank(&[], &[(1, 0, length, true), (2, 0, 20, false)]);
        let shared = |length| bank(&[(3, b"inside")], &[(3, 0, 6, false), (2, 0, length, false)]);
        let english = bank(&[], &[(1, 0, 30, true)]);
        let group: &[(&str, &[u8], u16)] = &[
            ("sound/windows/korean/7.bnk", &korean(10), 0),
            ("sound/windows/english(us)/7.bnk", &english, 2),
            ("sound/windows/8.bnk", &shared(20), 0),
            ("sound/windows/media/korean/1.wem", &[0; 10], 0),
            ("sound/windows/media/2.wem", &[0; 20], 0),
        ];
        crate::packs::tests::group(&mods.game().join("0000"), group);
        let made = |mods: &Mods| -> Vec<(String, Vec<u8>)> {
            let making = mods.make().unwrap();
            assert_eq!(making.notes, [""; 0]);
            making.made.iter().map(|m| (m.path.clone(), bytes(m).to_vec())).collect()
        };
        mods.file(0, r"sound\windows\korean\line.wem", [0; 5]);
        assert_eq!(made(&mods), [], "no bank names a line");
        mods.file(0, r"sound\windows\media\korean\1.wem", [0; 11]);
        assert_eq!(made(&mods), [(r"sound\windows\korean\7.bnk".into(), korean(11))], "only that language's");
        mods.file(1, r"sound\windows\media\korean\1.wem", [0; 12]);
        assert_eq!(made(&mods)[0].1, korean(12), "the last mod's is the one played");

        // (a mod's own bank, for a sound of its own: another's fits into it)
        mods.file(0, r"sound\windows\korean\7.bnk", bank(&[], &[(1, 0, 11, true), (2, 0, 77, false)]));
        assert_eq!(made(&mods)[0].1, bank(&[], &[(1, 0, 12, true), (2, 0, 77, false)]));

        // (and one that byte patches change: both are in the one file made)
        let mut mods = Mods { tmp: mods.tmp, files: Vec::new() };
        let plain = korean(10);
        let at = plain.windows(4).rposition(|four| four == 20_u32.to_le_bytes()).unwrap();
        let patch = serde_json::json!({ "patches": [{ "game_file": "sound/windows/korean/7.bnk", "changes": [
            { "offset": at, "original": "14000000", "patched": "15000000" },
        ]}]});
        mods.file(0, "louder.json", patch.to_string());
        mods.file(1, r"sound\windows\media\korean\1.wem", [0; 12]);
        let both = bank(&[], &[(1, 0, 12, true), (2, 0, 21, false)]);
        assert_eq!(made(&mods), [(r"sound\windows\korean\7.bnk".into(), both)]);

        let mut mods = Mods { tmp: mods.tmp, files: Vec::new() };
        mods.file(0, r"sound\windows\media\2.wem", [0; 21]);
        let of_all = bank(&[], &[(1, 0, 10, true), (2, 0, 21, false)]);
        let (first, second) = (r"sound\windows\8.bnk".to_owned(), r"sound\windows\korean\7.bnk".to_owned());
        let mut both = made(&mods);
        both.sort();
        assert_eq!(both, [(first, shared(21)), (second, of_all)], "one that all languages have");
    }

    #[test]
    fn the_users_rules_say_whose_whole_file_is_used() {
        let mut mods = Mods::new();
        let icon = |mark: u8| [b"DDS ".as_slice(), &[1; 28], b"GIMP-DDS", &[mark; 100]].concat();
        Mods::put(&mods.game().join(TABLE), &table(&["ui/a.dds"], &[]));
        let sources = [0, 1, 2].map(|at| mods.file(at, r"ui\a.dds", icon(u8::try_from(at).unwrap())));
        let made = |order: [usize; 3]| {
            let copy = |at: usize| ModCopy { order: at, from: "", source: sources[at].clone(), over: &[] };
            let files = [ModFile { path: r"ui\a.dds", copies: order.map(copy).to_vec() }];
            let making = make(&mods.game(), &files, Path::new(r"C:\Made"), &|_, _| Ok(())).unwrap();
            let icon = making.made.iter().find(|m| m.path == r"ui\a.dds").unwrap();
            *bytes(icon).last().unwrap()
        };
        assert_eq!(made([0, 1, 2]), 2, "the mod list's order");
        assert_eq!(made([1, 2, 0]), 0, "a rule's");
        assert_eq!(made([0, 2, 1]), 1);
    }

    #[test]
    fn mods_changes_to_the_packed_files_come_together() {
        let mut mods = Mods::new();
        let menu = b"<M><i Name='a' v='1'/><i Name='b'/></M>";
        let group = [
            ("ui/menu.xml", menu.as_slice(), 2),
            ("ui/hud.css", b".a { x: 1; }", 0),
            ("ui/image/horse.dds", b"DDS ", 0),
            ("ui/image/cd_icon.dds", b"DDS ", 0),
            ("gamedata/look.xml", b"<L/>", 0x30),
            ("character/kliff.app_xml", b"<A><i Key='1'/></A>", 0),
            ("action/jump.paac", &[0, 1, 2, 3], 0),
        ];
        crate::packs::tests::group(&mods.game().join("0000"), &group);
        // (two whole copies, a merge between them in the mod list, a tagged merge)
        mods.file(0, r"ui\menu.xml", "<M><i Name='a' v='2'/><i Name='b'/></M>");
        mods.file(1, r"UI\Menu.xml.merge", "<i Name='b' v='merged'/>");
        mods.file(2, r"ui\menu.xml", "<M><i Name='a' v='1'/><i Name='b'/><i Name='c'/></M>");
        mods.file(2, r"ui\menu__extra.xml", "<__dmm_root__><i Name='a' w='1'/></__dmm_root__>");
        mods.file(0, r"ui\hud.css.patch", "/* @replace */ .a { y: 2 }");
        mods.file(1, r"ui\hud.css.merge", ".a { z: 3 }");
        // (short, renamed and folderless paths)
        let horse = mods.file(0, r"ui\horse.dds", b"DDS 1");
        let icon = mods.file(0, r"ui\image\icon.dds", b"DDS 2");
        mods.file(1, "look.xml", "<L v='1'/>");
        mods.file(
            1,
            "Jump.json",
            r#"{"patches":[{"game_file":"action/jump.paac","changes":[
            {"offset":1,"original":"01","patched":"09"}]}]}"#,
        );
        // (what can't be used)
        mods.file(
            1,
            r"character\kliff.app_xml.patch",
            "<xml-patch><set find='i' attr='v' value='1'/><delete find='x'/></xml-patch>",
        );
        mods.file(1, r"ui\gone.css.merge", ".a {}");
        mods.file(2, r"0036\0.paz", "");
        mods.file(2, "nowhere.xml", "<a/>");
        mods.file(2, "settings.json", "{}");
        mods.file(2, r"bin64\x.asi", "");

        let making = mods.make().unwrap();
        assert_eq!(
            text(&making, r"ui\menu.xml"),
            "<M><i Name='a' v='2' w='1'/><i Name='b' v='merged'/><i Name='c'/></M>"
        );
        assert_eq!(text(&making, r"ui\hud.css"), ".a { y: 2; z: 3; }");
        assert_eq!(text(&making, r"gamedata\look.xml"), "<L v='1'/>");
        let of = |path: &str| making.made.iter().find(|m| m.path == path).unwrap();
        assert_eq!(of(r"ui\image\horse.dds").content, Content::Same(horse.clone()));
        assert_eq!(of(r"ui\image\cd_icon.dds").content, Content::Same(icon));
        assert_eq!(bytes(of(r"action\jump.paac")), [0, 9, 2, 3]);
        assert!(making.made.iter().all(|m| m.path == DMM_LIST || m.from == [packs::GROUPS]), "{:?}", making.made);
        let list = String::from_utf8(bytes(of(DMM_LIST)).to_vec()).unwrap();
        assert!(list.contains("file\tui/image/horse.dds\tC:\\Made\\ui\\image\\horse.dds\n"), "{list}");
        assert_eq!(making.made.len(), 7, "the look file nothing changed stays the game's");
        let mut unready = making.unready.clone();
        unready.sort();
        assert_eq!(unready, [r"0036\0.paz", "nowhere.xml"]);
        assert_eq!(making.notes.len(), 2, "{:?}", making.notes);
        assert!(making.notes[0].starts_with("Two: kliff.app_xml.patch: 1 of its 2 changes"), "{:?}", making.notes);
        assert_eq!(making.notes[1], "Two: gone.css.merge: the game has no such file, and no mod brings it");
    }

    #[test]
    fn files_the_game_renamed_get_the_new_names_and_keep_the_old() {
        let mut mods = Mods::new();
        let group = [
            ("character/model/m2_feet/m2_dog.pac", &b"dog"[..], 0),
            ("character/model/m2_feet/m2_cat.pac", b"cat", 0),
            ("soundcommon/windows/media/5.wem", b"wem", 0),
        ];
        crate::packs::tests::group(&mods.game().join("0000"), &group);
        let dog = mods.file(0, r"character\model\cd_m2_feet\cd_m2_dog.pac", b"new dog");
        let cat = mods.file(1, r"character\model\m2_feet\cd_m2_cat.pac", b"new cat");
        let sound = mods.file(0, r"sound\windows\media\5.wem", b"new wem");
        // (another animal's of that name)
        let other = mods.file(0, r"character\model\cd_m3_feet\cd_m2_dog.pac", b"other");
        let mut made: Vec<_> = mods.make().unwrap().made.into_iter().map(|m| (m.path, m.content)).collect();
        made.sort_by(|a, b| a.0.cmp(&b.0));
        let expected = [
            (r"character\model\cd_m2_feet\cd_m2_dog.pac", &dog),
            (r"character\model\m2_feet\cd_m2_cat.pac", &cat),
            (r"character\model\m2_feet\m2_cat.pac", &cat),
            (r"character\model\m2_feet\m2_dog.pac", &dog),
            (r"soundcommon\windows\media\5.wem", &sound),
        ];
        assert!(!made.iter().any(|(_, content)| *content == Content::Same(other.clone())));
        assert_eq!(made, expected.map(|(path, of)| (path.to_owned(), Content::Same(of.clone()))));
    }

    #[test]
    fn a_prefab_with_old_names_isnt_used_and_changes_nothing() {
        let mut mods = Mods::new();
        let group = [("character/model/head.pac", &b"head"[..], 0), ("character/model/foot.pac", b"foot", 0)];
        crate::packs::tests::group(&mods.game().join("0000"), &group);
        // (its name is that of a part, which must stay "gone" for the other prefab)
        let named = |file: &str| [b"\x19\0\0\0character/model/", file.as_bytes(), b"D\0"].concat();
        let old = mods.file(0, r"character\prefab\cd_her.prefab", named("cd_head.pac"));
        let good = mods.file(1, r"character\prefab\cd_him.prefab", named("foot.pac"));
        let made = mods.make().unwrap();
        assert_eq!(made.unused, [old]);
        assert_eq!(made.notes.len(), 1, "{:?}", made.notes);
        assert!(!made.unused.contains(&good));
    }

    #[test]
    fn a_script_mod_finds_its_own_folder_in_dmms_list() {
        let mut mods = Mods::new();
        let scene = mods.file(0, r"sequencer\fx\Loading.paseq", b"one");
        mods.file(0, r"action\jump.paac", b"jump");
        let pool = mods.file(0, r"bin64\LR_pool\00_loading.paseq", b"two");
        mods.file(0, r"bin64\Idle.ini", b"");
        let lines = |making: &Making| {
            let list = making.made.iter().find(|m| m.path == DMM_LIST).unwrap();
            String::from_utf8(bytes(list).to_vec()).unwrap()
        };
        // (a plugin that doesn't look for it: the mod's own file)
        mods.file(0, r"bin64\Idle.asi", br"dmm\manifest.tsv");
        let plain = mods.make().unwrap();
        assert_eq!(plain.made.len(), 1);
        assert!(lines(&plain).contains(&format!("file\tsequencer/fx/loading.paseq\t{}\n", scene.display())));

        std::fs::write(mods.tmp.path().join(r"mod0\bin64\Idle.asi"), br"\0014\sequencer\fx\").unwrap();
        let making = mods.make().unwrap();
        let paths: Vec<&str> = making.made.iter().map(|m| m.path.as_str()).collect();
        let own = r"bin64\dmm\mods\One\0014\sequencer\fx\Loading.paseq";
        let pooled = r"bin64\dmm\mods\One\LR_pool\00_loading.paseq";
        assert_eq!(paths, [own, r"sequencer\fx\Loading.paseq", pooled, DMM_LIST]);
        assert_eq!(making.made[0].content, Content::Copy(scene), "the script writes into it");
        assert_eq!(making.made[1].content, Content::Made(own.into()), "what the game gets");
        assert_eq!(making.made[2].content, Content::Copy(pool));
        let list = lines(&making);
        assert!(list.contains(&format!("file\tsequencer/fx/loading.paseq\tC:\\Made\\{own}\n")), "{list}");
        // (one Stroma makes for the game goes in as made, under the number of the closest folder the plugin names)
        mods.file(0, r"ui\scenes\x.css", b"a {}\n");
        std::fs::write(mods.tmp.path().join(r"mod0\bin64\Idle.asi"), b"\\0012\\ui\\\0\\0014\\ui\\scenes\\\0").unwrap();
        let making = mods.make().unwrap();
        let own = r"bin64\dmm\mods\One\0014\ui\scenes\x.css";
        assert_eq!(making.made.iter().filter(|m| m.path.ends_with("x.css")).count(), 2);
        assert_eq!(bytes(making.made.iter().find(|m| m.path == own).unwrap()), b"\xEF\xBB\xBFa {}\r\n");
        std::fs::write(mods.tmp.path().join(r"mod0\bin64\Idle.asi"), br"\0014\sequencer\fx\").unwrap();
        // (another mod's scene wins: it stays that one's)
        let other = mods.file(1, r"sequencer\fx\loading.paseq", b"three");
        let list = lines(&mods.make().unwrap());
        assert!(list.contains(&other.display().to_string()) && !list.contains("0014"), "{list}");
    }

    #[test]
    fn changes_to_the_games_tables_are_made() {
        use crate::tables::{info::tests::table, texts::tests as texts};
        let mut mods = Mods::new();
        let folder = "gamedata/stringtable/binary__";
        let (items, quests) = (texts::file(7, &[("5", "Sword")]), texts::file(16, &[("6", "Find")]));
        let [header, body] = table();
        let group: &[(&str, &[u8], u16)] = &[
            (&format!("{folder}/eng/item.paloc"), &items, 2),
            (&format!("{folder}/eng/quest.paloc"), &quests, 2),
            (&format!("{folder}/ger/item.paloc"), &texts::file(7, &[("5", "Schwert")]), 2),
            ("character/bin__/parts.pappt", &[0; 16], 2),
            ("gamedata/bin/iteminfo.staticinfoheader", &header, 2),
            ("gamedata/bin/iteminfo.staticinfobody", &body, 2),
        ];
        crate::packs::tests::group(&mods.game().join("0000"), group);
        // (some have an empty list of byte patches too)
        let targets = |targets: &str| format!(r#"{{"format":3,"patches":[],"targets":[{targets}]}}"#);
        mods.file(
            1,
            "One.json",
            targets(
                r#"{"file":"localizationstring_eng.paloc","intents":[
                    {"op":"set","entry":"5","key":7,"field":"value","new":"Blade"},
                    {"op":"new_record","entry":"7","key":7,"field":"value","new":"Shield"},
                    {"op":"set","entry":"7","key":99,"field":"value","new":"?"}]},
                {"file":"localizationstring_ger.paloc","intents":[{"entry":"5","key":7,"new":"Klinge"}]},
                {"file":"character/bin__/parts.pappt","intents":[
                    {"op":"list_append","field":"primary","new":{"key_a":"head"}}]},
                {"file":"iteminfo.pabgb","intents":[{"entry":"Full","field":"is_on","new":1}]}"#,
            ),
        );
        // (a lower mod that changes one of the same texts: it wins that one, the others stay)
        mods.file(
            2,
            "Two.json",
            targets(
                r#"{"file":"localizationstring_eng.paloc","intents":[{"op":"set","entry":"5","key":7,"field":"value","new":"Sabre"}]}"#,
            ),
        );
        // (a mod's own copy of a text file: what the changes are made in)
        mods.file(0, r"gamedata\stringtable\binary__\eng\item.paloc", texts::file(7, &[("5", "Sword"), ("6", "Own")]));
        let making = mods.make().unwrap();
        let of = |name: &str| bytes(making.made.iter().find(|m| m.path.ends_with(name)).unwrap());
        let pair = |n: &str, t: &str| (n.to_owned(), t.to_owned());
        assert_eq!(texts::list(of(r"eng\item.paloc")), [pair("5", "Sabre"), pair("6", "Own"), pair("7", "Shield")]);
        assert_eq!(texts::list(of(r"ger\item.paloc")), [pair("5", "Klinge")]);
        assert!(of("parts.pappt").starts_with(&[0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 5, b'h']));
        assert_eq!(making.made.len(), 3, "{:?}", making.made);
        assert_eq!(making.unready, [""; 0]);
        assert_eq!(making.notes.len(), 3, "{:?}", making.notes);
        assert!(making.notes[0].contains("read"), "no exe: {}", making.notes[0]);
        assert!(making.notes[1].contains("its change to iteminfo can't be made (how the game reads the table"));
        assert!(making.notes[2].contains("1 of its 3 changes to localizationstring_eng"), "{}", making.notes[2]);
    }

    #[test]
    fn a_mod_that_needs_the_dlc_is_left_out_without_it() {
        use crate::tables::texts::tests as texts;
        let mut mods = Mods::new();
        let path = "gamedata/stringtable/binary__/eng/item.paloc";
        crate::packs::tests::group(&mods.game().join("0000"), &[(path, &texts::file(7, &[("5", "Sword")]), 2)]);
        let change = r#""format":3,"targets":[{"file":"localizationstring_eng.paloc",
            "intents":[{"entry":"5","key":7,"new":"Blade"}]}]"#;
        mods.file(0, "One.json", format!(r#"{{"modinfo":{{"requires_dlc":["dlc_01"]}},{change}}}"#));
        let making = mods.make().unwrap();
        assert!(making.made.is_empty(), "{:?}", making.made);
        assert_eq!(making.notes, ["One: One.json: it needs the DLC, which isn't installed, so it isn't used"]);
        std::fs::create_dir_all(mods.game().join(r"dlc\dlc_01")).unwrap();
        let making = mods.make().unwrap();
        assert_eq!((making.made.len(), making.notes.len()), (1, 0), "{:?}", making.notes);
        // (one that says it needs none is used either way)
        std::fs::remove_dir_all(mods.game().join("dlc")).unwrap();
        mods.file(0, "One.json", format!(r#"{{"requires_dlc":false,{change}}}"#));
        assert_eq!(mods.make().unwrap().made.len(), 1);
    }

    #[test]
    fn lists_of_action_packages_come_together() {
        use crate::packages::tests::list;
        let path = r"actionchart\bin__\description\characteractionpackagedescription.paacdesc";
        let mut mods = Mods::new();
        let game = list(&[("Kliff", "kliff", &["sword", "bow"]), ("Oongka", "oongka", &[])]);
        crate::packs::tests::group(&mods.game().join("0000"), &[(&path.replace('\\', "/"), &game, 2)]);
        let one =
            [("Kliff", "kliff", &["sword", "bow", "axe"][..]), ("Mine", "mine", &["fist"]), ("Oongka", "one", &[])];
        mods.file(0, path, list(&one));
        mods.file(
            1,
            path,
            list(&[("Kliff", "kliff", &["bow", "pistol"]), ("Oongka", "two", &[]), ("Yours", "yours", &[])]),
        );
        let making = mods.make().unwrap();
        let expected = [
            ("Kliff", "kliff", &["bow", "pistol", "axe"][..]),
            ("Mine", "mine", &["fist"]),
            ("Oongka", "two", &[]),
            ("Yours", "yours", &[]),
        ];
        let shown = |bytes: &[u8]| packages::read(bytes).unwrap().write();
        assert_eq!(shown(bytes(&making.made[0])), shown(&list(&expected)), "{:?}", making.notes);

        mods.file(0, path, "another game's");
        let making = mods.make().unwrap();
        assert!(making.notes[0].contains("can't be merged (one isn't laid out"), "{:?}", making.notes);
    }

    #[test]
    fn a_single_copy_gets_what_it_is_too_old_for() {
        let mut mods = Mods::new();
        let game: &[u8] = b"<K><k Name='Jump' v='1'/><k Name='Old'/><k Name='Fly'/></K>";
        let all = ["ui/keys.xml", "ui/said.xml", "ui/whole.xml", "ui/look.app_xml"].map(|path| (path, game, 2));
        crate::packs::tests::group(&mods.game().join("0000"), &all);
        mods.file(0, r"ui\keys.xml", "<K><!-- <k Name='Old'/> --><k Name='Jump' v='2'/></K>");
        // (in the packs' form, so that nothing has to be made of them)
        let as_is = |text: &str| [BOM, text.as_bytes()].concat();
        mods.file(0, r"ui\said.xml", as_is("<K><!-- 'Old' 'Fly' --><k Name='Jump' v='2'/></K>"));
        mods.file(1, r"ui\whole.xml", as_is("<K><k Name='Fly'/><k Name='Jump' v='2'/><k Name='Old'/></K>"));
        mods.file(1, r"ui\look.app_xml", as_is("<K><k Name='Jump' v='2'/></K>"));
        let making = mods.make().unwrap();
        assert_eq!(making.made.len(), 1, "the others are right as they are: {:?}", making.made);
        assert_eq!(text(&making, r"ui\keys.xml"), "<K><k Name='Jump' v='2'/><k Name='Fly'/></K>");
        assert_eq!(making.made[0].from, [packs::GROUPS], "made anew after a game update");
        assert_eq!(making.told, ["One: keys.xml: an entry missing in it stayed as in the game: \"Fly\""]);
        assert!(making.notes.is_empty(), "{:?}", making.notes);
    }

    #[test]
    fn whole_copies_of_a_games_file_come_together_or_say_so() {
        use crate::tables::{info::tests::table, texts::tests as texts};
        let mut mods = Mods::new();
        let [header, body] = table();
        let words = texts::file(7, &[("5", "Sword"), ("6", "Axe"), ("7", "Bow")]);
        let group: &[(&str, &[u8], u16)] = &[
            ("text/eng/item.paloc", &words, 2),
            ("gamedata/bin/iteminfo.staticinfoheader", &header, 2),
            ("gamedata/bin/iteminfo.staticinfobody", &body, 2),
        ];
        crate::packs::tests::group(&mods.game().join("0000"), group);
        mods.file(0, r"text\eng\item.paloc", texts::file(7, &[("5", "Blade"), ("6", "Hatchet"), ("7", "Bow")]));
        mods.file(1, r"text\eng\item.paloc", texts::file(7, &[("5", "Sword"), ("6", "Cleaver"), ("8", "New")]));
        // (there is no exe here: the tables can't be told apart)
        let last = body.iter().map(|_| 9).collect::<Vec<u8>>();
        mods.file(0, r"gamedata\bin\iteminfo.staticinfobody", &body);
        mods.file(2, r"gamedata\bin\iteminfo.staticinfobody", &last);
        let making = mods.make().unwrap();
        let of_texts = making.made.iter().find(|m| m.path.ends_with("item.paloc")).unwrap();
        let pair = |(n, t): (&str, &str)| (n.to_owned(), t.to_owned());
        let expected = [("5", "Blade"), ("6", "Cleaver"), ("7", "Bow"), ("8", "New")].map(pair);
        assert_eq!(texts::list(bytes(of_texts)), expected, "by text, the last wins, none is lost");
        assert_eq!(making.made.len(), 1, "the last mod's table is used as it is: {:?}", making.made);
        assert!(
            making.notes.iter().any(|n| n.starts_with("One: ") && n.contains("Three's copy is")),
            "{:?}",
            making.notes
        );

        // (it fits the game's file, and not that mod's)
        let [a, b, c, d] = [0, 1, 2, 3].map(|at| body[at]);
        let change = format!(r#"{{"offset":0,"original":"{a:02x}{b:02x}{c:02x}{d:02x}","patched":"01020304"}}"#);
        let patch =
            format!(r#"{{"patches":[{{"game_file":"gamedata/bin/iteminfo.staticinfobody","changes":[{change}]}}]}}"#);
        mods.file(1, "p.json", patch);
        let making = mods.make().unwrap();
        assert!(making.notes.iter().any(|n| n.starts_with("Two: p.json: ")), "{:?}", making.notes);
    }

    #[test]
    fn the_mods_for_a_table_have_one_order_whatever_files_they_bring() {
        let path = |part: &str| format!(r"gamedata\iteminfo{part}.staticinfobody");
        let copy = |order: usize, from: &'static str| ModCopy { order, from, source: PathBuf::new(), over: &[] };
        let (one, two, three) = (copy(1, "One"), copy(2, "Two"), copy(3, "Three"));
        let target = |files: &[(&'static str, usize, Does)]| {
            let of = |order| [&one, &two, &three][order - 1];
            let files = files.iter().map(|(path, order, does)| (of(*order), *path, does.clone())).collect();
            Target { path: String::new(), files }
        };
        let patches = Does::Bytes(Patches::default().into());
        // (a rule lets the first win over the third in one of the files; the second only patches the DLC's)
        let mut targets = BTreeMap::from([
            (path(""), target(&[("a", 3, Does::Replace), ("a", 1, Does::Replace)])),
            (path(".dlc_01"), target(&[("b", 2, patches.clone())])),
            (r"gamedata\other.staticinfobody".to_owned(), target(&[("c", 2, patches)])),
        ]);
        for (key, target) in &mut targets {
            target.arrange(key);
        }
        let change = |order: usize, table: &str| Change {
            order,
            over: &[],
            from: ["One", "Two", "Three"][order - 1],
            file: "",
            source: Path::new(""),
            target: format!("{table}.pabgb"),
            json: std::rc::Rc::default(),
        };
        let mut changes = vec![change(1, "iteminfo"), change(1, "shops"), change(3, "iteminfo")];
        let ranks = Ranks::of(&targets, &mut changes);
        assert!(ranks.come_together(&path(".dlc_01")), "what patches another part of the table belongs to it");
        assert!(!ranks.come_together(r"gamedata\other.staticinfobody"));
        assert_eq!([2, 3, 1].map(|order| ranks.rank(&path(""), order)), [0, 1, 2]);
        assert_eq!(changes.iter().map(|c| c.order).collect::<Vec<_>>(), [3, 1, 1], "the changes too");

        let new = |rank: usize, path: String| Copy {
            order: rank,
            rank,
            after: Vec::new(),
            from: "",
            file: "",
            path,
            bytes: Vec::new(),
        };
        let mut copies = vec![new(1, path(".dlc_01")), new(3, path(".dlc_01")), new(1, path("")), new(3, path(""))];
        tables::sort(&mut copies);
        let order: Vec<_> = copies.iter().map(|c| (c.rank, c.path.contains("dlc"))).collect();
        assert_eq!(order, [(1, false), (1, true), (3, false), (3, true)]);
    }

    /// The mods' places among those for each packed file: `files`: its path, and the mods that have it in its order; `over`: the
    /// mods each one's rules let it win over.
    fn places(mods: &[(&str, &[usize])], files: &[(&str, &[usize])]) -> Vec<Vec<usize>> {
        let copies: Vec<ModCopy> = mods
            .iter()
            .enumerate()
            .map(|(order, &(from, over))| ModCopy { order, from, source: PathBuf::new(), over })
            .collect();
        let of = |(path, its): &(&str, &[usize])| {
            let files = its.iter().map(|&at| (&copies[at], "a", Does::Replace)).collect();
            (path.to_string(), Target { path: path.to_string(), files })
        };
        let mut targets: BTreeMap<String, Target> = files.iter().map(of).collect();
        for (key, target) in &mut targets {
            target.arrange(key);
        }
        let ranks = Ranks::of(&targets, &mut []);
        files
            .iter()
            .map(|(path, _)| {
                let mut order: Vec<usize> =
                    (0..mods.len()).filter(|at| ranks.0[&tables::together(path)].contains_key(at)).collect();
                order.sort_by_key(|at| ranks.rank(path, *at));
                order
            })
            .collect()
    }

    #[test]
    fn a_rule_for_a_file_counts_over_one_for_the_mods_and_for_that_file_alone() {
        const TABLE: &str = r"gamedata\iteminfo.staticinfobody";
        const DLC: &str = r"gamedata\iteminfo.dlc_01.staticinfobody";
        const ITEMS: &str = r"text\eng\item.paloc";
        const QUESTS: &str = r"text\eng\quest.paloc";
        // (A wins over B with all its files, but the file's order has B last: by a rule for it)
        assert_eq!(places(&[("A", &[1]), ("B", &[])], &[(TABLE, &[0, 1])]), [[0, 1]]);
        assert_eq!(places(&[("B", &[]), ("A", &[0])], &[(TABLE, &[1, 0])]), [[1, 0]]);
        assert_eq!(places(&[("A", &[1]), ("B", &[])], &[(TABLE, &[1, 0])]), [[1, 0]]);
        // (a rule for one file of texts, and none for the other)
        let texts = [(ITEMS, &[1, 0][..]), (QUESTS, &[0, 1][..])];
        assert_eq!(places(&[("A", &[]), ("B", &[])], &texts), [[1, 0], [0, 1]]);
        // (a table's files have one order, and a mod's part stays after its own files)
        let mods: &[(&str, &[usize])] = &[("A", &[]), ("A > Extra", &[]), ("B", &[])];
        assert_eq!(places(mods, &[(TABLE, &[2, 0]), (DLC, &[1])]), [[2, 0, 1], [2, 0, 1]]);
    }

    #[test]
    fn a_file_that_changes_nothing_says_why() {
        let mut mods = Mods::new();
        crate::packs::tests::group(&mods.game().join("0000"), &[("ui/menu.xml", b"<M/>", 2)]);
        mods.file(1, "Old.json", r#"{"patches":[{"game_file":"gamedata/inventory.pabgb","changes":[]}]}"#);
        mods.file(1, "Odd.json", r#"{"format":3,"changes":[]}"#);
        mods.file(1, "settings.json", r#"{"format":2}"#);
        let mut notes = mods.make().unwrap().notes;
        notes.sort();
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes[0].contains("Odd.json: it names nothing to change"), "{notes:?}");
        assert!(notes[1].contains("Old.json: it is made for an older version of the game"), "{notes:?}");
    }

    /// On the game itself: `STROMA_GAME_EXE` names its exe. Run after each game update (`--ignored`).
    #[test]
    #[ignore = "needs the game"]
    fn the_installed_games_tables_are_known() {
        let exe = std::env::var("STROMA_GAME_EXE").expect("STROMA_GAME_EXE names the game's exe");
        let game = Path::new(&exe).ancestors().nth(2).expect("(in bin64)");
        let textures = HashSet::from([texture_key(r"character\texture\phm_00_nude_00_0001.dds")]);
        for (table, rows) in tables(game).expect("(read)").into_iter().zip([1, 0]) {
            let bytes = std::fs::read(game.join(&table)).expect("(read)");
            assert_eq!(without_rows(&bytes, &HashSet::new()).as_deref(), Some(&bytes[..]), "{table} is as known");
            let changed = without_rows(&bytes, &textures).expect("known");
            assert_eq!(bytes.len() - changed.len(), rows * 24, "{table}");
        }
    }
}
