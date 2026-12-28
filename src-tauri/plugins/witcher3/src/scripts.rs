//! The game's scripts that mods bring changed copies of (`Mods\<mod>\content\scripts\game\r4Player.ws`): the game takes the
//! first mod's alone. What several mods change goes into one copy ([`merge`]), in a folder of Stroma's that comes first. So does
//! a copy made for an earlier version of the game, with what the update changed ([`versions`](crate::versions)).
//! Scripts of a mod's own, also those that add to the game's by annotations, need nothing.
//!
//! What Script Merger made (`mod0000_MergedFiles`) stays in use where a mod in the list has it.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use stroma_game_api::{io, mod_of, Clash, ClashSide, Clashes, Content, Made, Making, ModFile, Result, Settled, Unfit};

use crate::functions;
use stroma_game_api::text::text_of;

use crate::merge::{merge, Merged, Remark};
use crate::order::{self, split, Folder, MERGED};
use crate::versions::{self, Versions};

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
}

/// The scripts that `folders` have; of one that a merging program put together, only its copy.
fn scripts<'a>(files: &'a [ModFile<'a>], folders: &[Folder]) -> Vec<Script<'a>> {
    const SCRIPTS: &str = r"content\scripts\";
    let mut found: BTreeMap<String, Vec<(usize, &str, Copy)>> = BTreeMap::new();
    for file in files.iter().filter(|file| file.path.to_ascii_lowercase().ends_with(".ws")) {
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
        if order::is_merged(&folders[copies[0].0].name) {
            copies.truncate(1);
        }
        Script { name: copies[0].1, copies: copies.into_iter().map(|(.., copy)| copy).collect() }
    });
    each.collect()
}

fn read(path: &Path) -> Result<String> {
    std::fs::read(path).map(|bytes| text_of(&bytes)).map_err(io("read", path))
}

/// A script made into one.
struct Ready {
    merged: Merged,
    old: Vec<Old>,
}

/// A mod's copy that was made for an earlier version of the game.
struct Old {
    /// Its place among the copies.
    at: usize,
    /// The functions with the mod's lines where the update changed the same ones, and with the update's.
    both: Vec<String>,
    without: Vec<String>,
}

/// What the mods' scripts are looked at with.
struct Known<'a> {
    versions: Versions,
    game: &'a Path,
    files: &'a [ModFile<'a>],
    names: OnceCell<HashSet<String>>,
}

impl<'a> Known<'a> {
    /// `kept` as [`make`] gets it.
    fn of(game: &'a Path, files: &'a [ModFile<'a>], kept: &Path) -> Self {
        Self { versions: Versions::known(kept), game, files, names: OnceCell::new() }
    }

    /// Every name in the game's scripts and in the mods' own, and the functions that mods add in their copies of the game's
    /// (another name in those may be one the game had): read once it is needed.
    fn names(&self) -> &HashSet<String> {
        self.names.get_or_init(|| {
            let own = versions::scripts(&self.game.join(OWN)).unwrap_or_default();
            let texts = own.iter().filter_map(|(_, path)| read(path).ok());
            let mut all: HashSet<String> = texts.flat_map(|text| functions::names(&text)).collect();
            for file in self.files {
                let path = file.path.to_ascii_lowercase();
                let Some((_, name)) = path.split_once(r"\content\scripts\") else { continue };
                if path.split('.').next_back() != Some("ws") {
                    continue;
                }
                let is_copy = own.iter().any(|(own, _)| own == name);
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
}

/// `script` made into one; None: the first mod's copy does as it is, or the game has no such script.
fn ready(game: &Path, script: &Script, known: &Known) -> Result<Option<Ready>> {
    let own = game.join(OWN).join(script.name);
    if !own.is_file() {
        return Ok(None);
    }
    let own = read(&own)?;
    let mut copies = script.copies.iter().map(|copy| read(&copy.source)).collect::<Result<Vec<_>>>()?;
    let mut old = Vec::new();
    for (at, copy) in copies.iter_mut().enumerate() {
        if let Some(carried) = known.versions.carried(script.name, &own, copy, &|name| known.names().contains(name)) {
            *copy = carried.text;
            old.push(Old { at, both: carried.both, without: carried.without });
        }
    }
    if copies.len() < 2 && old.is_empty() {
        return Ok(None);
    }
    let merged = merge(&own, &copies.iter().map(String::as_str).collect::<Vec<_>>());
    Ok(Some(Ready { merged, old }))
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
    let mut contested: BTreeMap<(String, Contested), Vec<String>> = BTreeMap::new();
    for script in scripts {
        let Some(Ready { merged, old }) = ready(game, &script, &known)? else { continue };
        any = true;
        for old in old {
            let copy = &script.copies[old.at];
            let merged = split(copy.path).is_some_and(|(folder, _)| order::is_merged(folder));
            let both = if merged { Contested::Merged } else { Contested::Mods };
            for (whose, functions) in [(both, old.both), (Contested::Games, old.without)] {
                if !functions.is_empty() {
                    let place =
                        format!("{}: {}", script.name.rsplit('\\').next().unwrap_or_default(), functions.join(", "));
                    contested.entry((mod_of(copy.from).to_owned(), whose)).or_default().push(place);
                }
            }
        }
        for remark in &merged.remarks {
            let to = if matches!(remark, Remark::Call { .. }) { &mut making.notes } else { &mut making.told };
            to.push(told(remark, script.name, |at| mod_of(script.copies[at].from)));
        }
        making.made.push(Made {
            path: format!(r"Mods\{MERGED}\content\scripts\{}", script.name),
            content: Content::Bytes(merged.text.into_bytes()),
            from: vec![format!(r"{OWN}\{}", script.name)],
        });
    }
    for ((name, whose), places) in contested {
        let to = if whose == Contested::Games { &mut making.notes } else { &mut making.told };
        to.push(whose.told(&name, &places));
    }
    Ok(any)
}

/// What the user is told of a merged `script` in which every mod's lines are; `of`: a mod's name.
fn told<'a>(remark: &Remark, script: &str, of: impl Fn(usize) -> &'a str) -> String {
    let script = script.rsplit('\\').next().unwrap_or(script);
    let values = |count: usize| if count == 1 { "1 value".to_owned() } else { format!("{count} values") };
    match remark {
        Remark::Call { function, changed_by, called_by, wants, gets } => format!(
            "{} and {} don't go together in {script}: {function} takes {} with the first one, and the second one calls it \
             with {gets}. The game may not start with these scripts; if so, turn one of the two off.",
            of(*changed_by),
            of(*called_by),
            values(*wants)
        ),
        Remark::Twice { function, calls, mods } => {
            let names: Vec<&str> = mods.iter().map(|at| of(*at)).collect();
            format!(
                "{} each add {} to {function} in {script}, in different places. Both are used, so it runs twice there.",
                names.join(" and "),
                calls.iter().map(|call| call.trim_end_matches(';')).collect::<Vec<_>>().join(", ")
            )
        }
    }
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
struct Names {
    classes: HashSet<String>,
    functions: HashSet<String>,
}

impl Names {
    fn add(&mut self, text: &str) {
        self.classes.extend(functions::classes(text));
        // (one that only changes another's looks like it, but doesn't have it)
        let wrapped = functions::wrapped(text);
        let outside = functions::functions(text).into_iter().filter(|function| function.key.0.is_empty());
        self.functions.extend(outside.map(|its| its.key.1.to_lowercase()).filter(|name| !wrapped.contains(name)));
    }
}

/// The names in the game's `scripts`; None: one can't be read. Kept, as the mod list asks after each change.
fn names_of(scripts: &[(String, PathBuf)]) -> Option<Arc<Names>> {
    static KEPT: Mutex<Option<(u64, Arc<Names>)>> = Mutex::new(None);
    let stamp = versions::stamp(scripts);
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, names)) = kept.as_ref().filter(|(of, _)| *of == stamp) {
        return Some(names.clone());
    }
    let mut names = Names::default();
    for (_, path) in scripts {
        names.add(&read(path).ok()?);
    }
    let names = Arc::new(names);
    *kept = Some((stamp, names.clone()));
    Some(names)
}

/// The mods' scripts that change by annotations what is nowhere, neither in the game nor in a mod ([`GamePlugin::unfit`]):
/// a class, or a function outside of classes. The game switches such a mod's scripts off at its start, and says no more than its
/// name.
///
/// [`GamePlugin::unfit`]: stroma_game_api::GamePlugin::unfit
pub fn unfit(game: &Path, _: &str, files: &[ModFile]) -> Vec<Unfit> {
    let scripts = files.iter().filter(|file| file.path.to_ascii_lowercase().ends_with(".ws"));
    let copies = scripts.filter_map(|file| Some((file.path, file.copies.last()?)));
    let texts: Vec<_> = copies.filter_map(|(path, copy)| Some((path, copy.order, read(&copy.source).ok()?))).collect();
    let mut wanted: Vec<_> = texts
        .iter()
        .map(|(path, order, text)| (*path, *order, functions::annotated(text), functions::wrapped(text)))
        .collect();
    wanted.retain(|(.., classes, wrapped)| !classes.is_empty() || !wrapped.is_empty());
    let Some(own) = versions::scripts(&game.join(OWN)).ok().filter(|own| !wanted.is_empty() && !own.is_empty()) else {
        return Vec::new();
    };
    let Some(own) = names_of(&own) else { return Vec::new() }; // (what can't be read may have it)
    let mut theirs = Names::default();
    for (.., text) in &texts {
        theirs.add(text);
    }
    let lost = |(path, order, classes, wrapped): (&str, usize, BTreeSet<String>, BTreeSet<String>)| {
        let classes =
            classes.into_iter().filter(|class| !own.classes.contains(class) && !theirs.classes.contains(class));
        let is_there = |name: &String| own.functions.contains(name) || theirs.functions.contains(name);
        let functions = wrapped.into_iter().filter(|name| !is_there(name));
        let lost: Vec<String> = classes.chain(functions).collect();
        let (shown, more) = lost.split_at(lost.len().min(3));
        let more = if more.is_empty() { String::new() } else { format!(" and {} more", more.len()) };
        let why = format!(
            "changes {}{more}, which neither the game nor another mod has, so the game won't use the mod's scripts",
            shown.join(", ")
        );
        let file = path.rsplit('\\').next().unwrap_or(path).to_owned();
        (!lost.is_empty()).then_some(Unfit { order: Some(order), file, why, ..Unfit::default() })
    };
    wanted.into_iter().filter_map(lost).collect()
}

/// Where the mods' scripts contradict each other. `kept` as [`make`] gets it.
pub fn clashes(game: &Path, files: &[ModFile], kept: &Path) -> Clashes {
    let mut all = Clashes::default();
    let known = Known::of(game, files, kept);
    for script in scripts(files, &order::folders(files)).into_iter().filter(|script| script.copies.len() > 1) {
        let side = |at: usize| ClashSide { order: script.copies[at].order, path: script.copies[at].path.to_owned() };
        let mut tell = |at: Option<String>, won: (usize, &str), lost: (usize, &str)| {
            let (won_by, lost_by) = (side(won.0), side(lost.0));
            if won_by.order == lost_by.order {
                return; // (one mod's own folders)
            }
            let settled = if won_by.order > lost_by.order { Settled::Later } else { Settled::First };
            all.found.push(Clash {
                file: format!(r"scripts\{}", script.name),
                at,
                gets: won.1.to_owned(),
                instead: lost.1.to_owned(),
                lost: lost_by,
                won: won_by,
                settled,
            });
        };
        match ready(game, &script, &known) {
            Ok(Some(Ready { merged, .. })) => {
                for clash in merged.clashes {
                    let line = clash.line;
                    let at = clash.function.map_or(format!("line {line}"), |name| format!("{name}, line {line}"));
                    let at = (line > 0).then_some(at);
                    let (first, others) = (&clash.mods[0], &clash.mods[1..]);
                    for other in others {
                        tell(at.clone(), (first.0, &first.1), (other.0, &other.1));
                    }
                }
            }
            Ok(None) => {
                let same = |at: usize| {
                    let bytes = |copy: &Copy| std::fs::read(&copy.source).ok();
                    bytes(&script.copies[0]) == bytes(&script.copies[at])
                };
                for at in (1..script.copies.len()).filter(|&at| !same(at)) {
                    tell(None, (0, ""), (at, ""));
                }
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
    use crate::merge::plain;

    #[test]
    fn what_a_merge_leaves_open_is_told_by_the_mods_names() {
        let of = |at: usize| ["Harder Fights", "Easy Stamina"][at];
        let call = Remark::Call { function: "Heal".to_owned(), changed_by: 0, called_by: 1, wants: 2, gets: 1 };
        assert_eq!(
            told(&call, r"game\player\a.ws", of),
            "Harder Fights and Easy Stamina don't go together in a.ws: Heal takes 2 values with the first one, and the second \
             one calls it with 1. The game may not start with these scripts; if so, turn one of the two off."
        );
        let twice =
            Remark::Twice { function: "One".to_owned(), calls: vec!["CountHit();".to_owned()], mods: vec![0, 1] };
        assert!(
            told(&twice, "a.ws", of).starts_with("Harder Fights and Easy Stamina each add CountHit() to One in a.ws")
        );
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
        let found = unfit(dir.path(), "", &files);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].order, found[0].file.as_str()), (Some(1), "lost.ws"));
        assert!(found[0].why.starts_with("changes CGone, which"));
        // (a patch for a mod that isn't there)
        let patch = write("patch.ws", "@wrapMethod\nfunction swx1()\n{\n}\n");
        let its_mod = write("its.ws", "function SWX1()\n{\n}\n");
        let patched = [file(paths[0], patch, 0), file(paths[1], its_mod, 1)];
        let alone = unfit(dir.path(), "", &patched[..1]);
        assert!(alone[0].why.starts_with("changes swx1, which neither the game nor"), "{alone:?}");
        assert_eq!(unfit(dir.path(), "", &patched), []);
        // (a game whose scripts aren't there tells nothing)
        assert_eq!(unfit(&dir.path().join("none"), "", &files), []);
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
        println!("{:#?} in {:?}", unfit(&game, "", &files), start.elapsed());
        for _ in 0..2 {
            let start = std::time::Instant::now();
            println!("{:#?} in {:?}", crate::natives::unfit(&game, &files), start.elapsed());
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
                            println!("{name}: {}", told(remark, name, |at| if at == 0 { "A" } else { "B" }));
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
}
