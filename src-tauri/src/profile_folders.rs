//! A profile's own saves and settings (#74). A game names where it keeps them (`GamePlugin::profile_folders`); a
//! profile that has its own of one kind keeps them in its folder, `Profiles\<Profile>\Saves\` or `Settings\`, one copy
//! of each folder or file the game names, by its name (`Saves\Cyberpunk 2077`, `Settings\UserSettings.json`). That
//! folder is the switch: there, the profile has its own; gone, it shares the game's.
//!
//! While the game (or a tool) runs from Stroma, or a start outside Stroma plays the default profile, the virtual file
//! system opens the profile's copies in place of the real ones ([`mappings`], `stroma_vfs::launch::FOLDERS_VAR`),
//! written beside the index the start plays ([`write`]). The real ones, and so a store's cloud sync, keep the shared
//! saves and settings.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stroma_game_api::{GamePlugin, ProfileFolders, SaveForm};
use stroma_vfs::launch::Mapping;

use crate::error::{io, Result};
use crate::files;

/// Saves, settings, or what else the game writes (#147). That last one isn't a place of the game's own: the virtual file
/// system already sends it to `Game Output\`, and [`crate::library::GameSetup::output_dir`] says to whose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Saves,
    Settings,
    Output,
}

impl Kind {
    /// Those with a place of the game's own on this PC.
    pub const ALL: [Self; 2] = [Self::Saves, Self::Settings];
    /// Every kind a profile can have its own of.
    pub const EVERY: [Self; 3] = [Self::Saves, Self::Settings, Self::Output];

    /// Its folder in a profile's.
    pub fn dir(self) -> &'static str {
        match self {
            Self::Saves => "Saves",
            Self::Settings => "Settings",
            Self::Output => "Game Output",
        }
    }

    /// Where a profile keeps the ones it turned off and kept.
    pub fn kept_dir(self) -> String {
        format!("{} (off)", self.dir())
    }

    fn paths(self, folders: ProfileFolders) -> &'static [&'static str] {
        match self {
            Self::Saves => folders.saves,
            Self::Settings => folders.settings,
            Self::Output => &[],
        }
    }
}

/// The file beside an index that maps the folders of the profile it was made from ([`write`]): `Index.bin`'s is
/// `Folders.txt`, `Launch Index.bin`'s `Launch Folders.txt`.
pub fn file_for(index: &Path) -> PathBuf {
    let name = index.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    index.with_file_name(name.replace(crate::session::INDEX, "Folders.txt"))
}

/// A real folder or file of the game's and its copy in a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub real: PathBuf,
    pub own: PathBuf,
    /// A file (its last part has an ending), not a folder.
    pub file: bool,
}

/// The path of those `path` stands for ([`stroma_game_api::either`]) that the game uses on this PC: the one it wrote to
/// last. The first when it has none of them yet.
fn in_use(path: &str) -> String {
    let mut paths = stroma_game_api::either(path);
    if paths.len() == 1 {
        return paths.remove(0);
    }
    let written = |path: &String| real(path).iter().filter_map(|at| last_written(at)).max();
    // (of two as new, the first: `max_by_key` takes the last)
    paths.iter().rev().max_by_key(|path| written(path)).cloned().unwrap_or_else(|| path.to_owned())
}

/// When the file at `path`, or the newest in the folder there, was written.
fn last_written(path: &Path) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.is_dir() {
        files::written_in(path)
    } else {
        Some(crate::clock::modified(&meta))
    }
}

/// The real paths `path` names on this PC: its user's folder, then each part; a `*` part is each folder there.
pub(crate) fn real(path: &str) -> Vec<PathBuf> {
    let mut parts = path.split('\\');
    let Some(root) = parts.next().and_then(crate::desktop::known_folder) else { return Vec::new() };
    parts.fold(vec![root], |found, part| match part {
        "*" => found
            .iter()
            .flat_map(|dir| files::subfolders(dir).unwrap_or_default().into_iter().map(|s| dir.join(s)))
            .collect(),
        part => found.into_iter().map(|dir| dir.join(part)).collect(),
    })
}

/// The real paths `path` names: those on this PC, and where its last part is a `*`, also those of the folders in the
/// profile's own copy (`own_dir`). An account the shared place doesn't have (another PC's, or a cleaned one) is still one.
fn named(path: &str, own_dir: &Path) -> Vec<PathBuf> {
    let mut found = real(path);
    let Some(parents) = path.strip_suffix(r"\*") else { return found };
    for name in files::subfolders(own_dir).unwrap_or_default() {
        for at in real(parents).into_iter().map(|dir| dir.join(&name)) {
            if !found.iter().any(|there| crate::libraries::same_dir(there, &at)) {
                found.push(at);
            }
        }
    }
    found
}

/// Each of the game's folders and files of `kind` with its copy in the profile at `profile` (its folder).
pub fn pairs(plugin: &dyn GamePlugin, kind: Kind, profile: &Path) -> Vec<Pair> {
    let own_dir = profile.join(kind.dir());
    let pairs = kind.paths(plugin.profile_folders()).iter().map(|path| in_use(path)).flat_map(|path| {
        let file = path.rsplit('\\').next().is_some_and(|last| last.contains('.'));
        let own_dir = &own_dir;
        named(&path, own_dir).into_iter().filter_map(move |real| {
            let own = own_dir.join(real.file_name()?);
            Some(Pair { real, own, file })
        })
    });
    pairs.collect()
}

/// The places of `kind` the game doesn't use on this PC now, but may after an update, or did before one: each with the same
/// copy in the profile as the one it uses.
fn other_places(plugin: &dyn GamePlugin, kind: Kind, profile: &Path, used: &[Pair]) -> Vec<Pair> {
    let all = kind.paths(plugin.profile_folders()).iter().flat_map(|path| stroma_game_api::either(path));
    let all = all.flat_map(|path| real(&path)).filter(|at| !used.iter().any(|pair| pair.real == *at));
    let own_dir = profile.join(kind.dir());
    all.filter_map(|real| {
        let own = own_dir.join(real.file_name()?);
        let file = used.iter().find(|pair| pair.own == own)?.file;
        Some(Pair { real, own, file })
    })
    .collect()
}

/// Whether the game names folders of `kind` (a profile can have its own of them).
pub fn offered(plugin: &dyn GamePlugin, kind: Kind) -> bool {
    !kind.paths(plugin.profile_folders()).is_empty()
}

/// Whether the profile at `profile` has its own of `kind`.
pub fn has(profile: &Path, kind: Kind) -> bool {
    profile.join(kind.dir()).is_dir()
}

/// Whether the profile at `profile` kept some of `kind` when it stopped having its own ([`turn_off`]).
pub fn kept(profile: &Path, kind: Kind) -> bool {
    profile.join(kind.kept_dir()).is_dir()
}

/// What a question before a game goes says of its profiles' own folders, which go with it: a sentence with a
/// space before it, or nothing.
pub fn said_to_go(setup: &crate::library::GameSetup) -> String {
    let profiles = setup.profile_names().unwrap_or_default();
    let owners: Vec<String> = profiles
        .iter()
        .filter_map(|name| {
            let dir = setup.profile_dir(name);
            let kinds: Vec<&str> = Kind::EVERY
                .into_iter()
                .filter(|&kind| has(&dir, kind) || kept(&dir, kind))
                .map(|kind| match kind {
                    Kind::Saves => "saves",
                    Kind::Settings => "settings",
                    Kind::Output => "Game Output",
                })
                .collect();
            let (last, before) = kinds.split_last()?;
            let listed =
                if before.is_empty() { (*last).to_owned() } else { format!("{} and {last}", before.join(", ")) };
            Some(format!("'{name}' has its own {listed}"))
        })
        .collect();
    if owners.is_empty() {
        String::new()
    } else {
        format!(" {}.", owners.join(", "))
    }
}

/// What the game opens in place of the real ones while the profile at `profile` plays: each kind it has its own of.
/// A folder copy that isn't there yet is made (empty), so the game finds its own place, never the shared one. An optional
/// file ([`ProfileFolders::optional`]) that the profile has none of stays the shared one.
pub fn mappings(plugin: &dyn GamePlugin, profile: &Path) -> Result<Vec<Mapping>> {
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let mut maps = Vec::new();
    let mut whole = Vec::new();
    let optional: Vec<PathBuf> = plugin.profile_folders().optional.iter().flat_map(|path| real(path)).collect();
    for kind in Kind::ALL.into_iter().filter(|&kind| has(profile, kind)) {
        // (whichever of its places the game asks for, it gets the profile's)
        let mut places = pairs(plugin, kind, profile);
        places.extend(other_places(plugin, kind, profile, &places));
        for Pair { real, own, file } in places {
            if optional.contains(&real) && !own.is_file() {
                continue;
            }
            if !file {
                std::fs::create_dir_all(&own).map_err(io("create", &own))?;
            }
            maps.push(Mapping { from: text(&real), to: text(&own), file });
        }
        // (a game that hasn't run on this PC has no account's folder yet: the one it makes is made in the profile)
        let own = profile.join(kind.dir());
        for path in kind.paths(plugin.profile_folders()) {
            let Some(parents) = path.strip_suffix(r"\*") else { continue };
            if named(path, &own).is_empty() {
                whole.extend(real(parents).iter().map(|from| Mapping {
                    from: text(from),
                    to: text(&own),
                    file: false,
                }));
            }
        }
    }
    // (last, as the first that fits counts: a settings file in there is the profile's own above, or stays the shared one)
    if !whole.is_empty() {
        for kind in Kind::ALL.into_iter().filter(|&kind| !has(profile, kind)) {
            for Pair { real, .. } in pairs(plugin, kind, profile).into_iter().filter(|pair| pair.file) {
                // (its folder made: the one the game makes is made in the profile, and nothing could be written here)
                if let Some(folder) = real.parent() {
                    std::fs::create_dir_all(folder).map_err(io("create", folder))?;
                }
                maps.push(Mapping { from: text(&real), to: text(&real), file: true });
            }
        }
    }
    maps.extend(whole);
    Ok(maps)
}

/// Writes the profile's mappings beside `index` ([`file_for`]), or removes that file when it has none. `first`: other
/// files it plays with, which count before them (the game's list of plugins, also where its own settings hold one).
pub fn write(plugin: Option<&dyn GamePlugin>, profile: &Path, first: Vec<Mapping>, index: &Path) -> Result<()> {
    let at = file_for(index);
    let mut maps = first;
    if let Some(plugin) = plugin {
        maps.extend(mappings(plugin, profile)?);
    }
    if maps.is_empty() {
        return files::missing_ok(std::fs::remove_file(&at)).map(drop).map_err(io("remove", &at));
    }
    files::write_atomic(&at, stroma_vfs::launch::folders_value(&maps).to_string_lossy().as_bytes())
}

/// What the profile starts its own `kind` with ([`turn_on`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Start {
    /// Nothing: a new game, the game's default settings.
    Empty,
    /// A copy of the shared ones as they are now.
    Copy,
    /// The ones it kept when it turned them off.
    Kept,
}

/// Gives the profile at `profile` its own `kind`, started as `start` says.
pub fn turn_on(plugin: &dyn GamePlugin, profile: &Path, kind: Kind, start: Start) -> Result<()> {
    if start == Start::Kept && kept(profile, kind) {
        return take_back_kept(profile, kind);
    }
    start_with(profile, kind, |new| if start == Start::Copy { copy_played(plugin, profile, kind, new) } else { Ok(()) })
}

/// The `kind` the profile at `profile` kept is its own again.
pub fn take_back_kept(profile: &Path, kind: Kind) -> Result<()> {
    let kept = profile.join(kind.kept_dir());
    std::fs::rename(&kept, profile.join(kind.dir())).map_err(io("rename", &kept))?;
    log::info!("{}: own {} on, as it was kept", profile.display(), kind.dir());
    Ok(())
}

/// Makes the folder `to` a stand-in for the profile at `profile`: copies of the saves and settings it plays, its own or the
/// shared ones, for a run that may do anything to them. What an earlier one left there goes first.
pub fn stand_in(plugin: &dyn GamePlugin, profile: &Path, to: &Path) -> Result<()> {
    files::missing_ok(std::fs::remove_dir_all(to)).map_err(io("remove", to))?;
    std::fs::create_dir_all(to).map_err(io("create", to))?;
    for kind in Kind::ALL.into_iter().filter(|&kind| offered(plugin, kind)) {
        start_with(to, kind, |new| copy_played(plugin, profile, kind, new))?;
    }
    Ok(())
}

/// Gives the profile at `profile` its own `kind`, with what `fill` puts into the folder it is given (each folder and file
/// by its name: [`Pair::own`]). When that fails, the profile is as it was.
pub fn start_with(profile: &Path, kind: Kind, fill: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let dir = profile.join(kind.dir());
    // (made beside it and named once it is complete: the folder being there is what turns them on)
    let new = profile.join(format!("{}.new", kind.dir()));
    files::missing_ok(std::fs::remove_dir_all(&new)).map_err(io("remove", &new))?;
    std::fs::create_dir_all(&new).map_err(io("create", &new))?;
    let placed = fill(&new).and_then(|()| files::rename(&new, &dir).map_err(io("rename", &new)));
    if placed.is_err() {
        let _ = std::fs::remove_dir_all(&new);
    }
    placed?;
    log::info!("{}: own {} on", profile.display(), kind.dir());
    Ok(())
}

/// Undoes a [`turn_on`] with `start` that was for something which then failed: the kept ones are kept again, the copies just
/// made go.
pub fn take_back(profile: &Path, kind: Kind, start: Start) -> Result<()> {
    let (dir, kept) = (profile.join(kind.dir()), profile.join(kind.kept_dir()));
    if start == Start::Kept {
        return std::fs::rename(&dir, &kept).map_err(io("rename", &dir));
    }
    // (off at once by its name, then removed)
    let new = profile.join(format!("{}.new", kind.dir()));
    files::rename(&dir, &new).map_err(io("rename", &dir))?;
    std::fs::remove_dir_all(&new).map_err(io("remove", &new))
}

/// Copies the `kind` that the profile at `profile` plays, its own or the shared ones, into the folder `new`, as a profile's
/// own are laid out.
fn copy_played(plugin: &dyn GamePlugin, profile: &Path, kind: Kind, new: &Path) -> Result<()> {
    let has_own = has(profile, kind);
    for Pair { real, own, file } in pairs(plugin, kind, profile) {
        let to = new.join(own.file_name().unwrap_or_default());
        let from = if has_own { own } else { real };
        if file && from.is_file() {
            std::fs::copy(&from, &to).map_err(io("copy", &from))?;
        } else if !file && from.is_dir() {
            files::copy_dir(&from, &to)?;
        }
    }
    Ok(())
}

/// What happens to a profile's own `kind` when it shares the game's again ([`turn_off`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Off {
    /// Kept aside, for when they are turned on again (an earlier kept set to the Recycle Bin).
    Keep,
    /// Copied over the shared ones (the same names there to the Recycle Bin), then removed.
    Merge,
    /// To the Recycle Bin.
    Delete,
}

/// The profile at `profile` shares the game's `kind` again; its own go as `off` says.
pub fn turn_off(plugin: &dyn GamePlugin, profile: &Path, kind: Kind, off: Off) -> Result<()> {
    if !has(profile, kind) {
        return Ok(());
    }
    if off == Off::Merge {
        copy_all(&copies(plugin, kind, profile, None)?)?;
    }
    put_away(profile, kind, off)
}

/// The last step of [`turn_off`]: the profile's own `kind` is out of its place, as `off` says.
pub fn put_away(profile: &Path, kind: Kind, off: Off) -> Result<()> {
    let dir = profile.join(kind.dir());
    match off {
        Off::Keep => {
            let kept = profile.join(kind.kept_dir());
            if kept.is_dir() {
                files::recycle(&kept)?;
            }
            std::fs::rename(&dir, &kept).map_err(io("rename", &dir))?;
        }
        // (merged: what the shared ones have no place for stays behind, and is never just gone)
        Off::Merge | Off::Delete => files::recycle(&dir)?,
    }
    log::info!("{}: own {} off ({off:?})", profile.display(), kind.dir());
    Ok(())
}

/// What copying the `kind` of the profile at `from` (its own, or the shared ones when it has none) to the profile at `to`
/// (its own, or the shared ones when it has none; None: the shared ones) copies, each save or settings file with where it
/// goes.
fn copies(plugin: &dyn GamePlugin, kind: Kind, from: &Path, to: Option<&Path>) -> Result<Vec<(PathBuf, PathBuf)>> {
    let own = has(from, kind);
    let to = to.filter(|to| has(to, kind));
    let mut copies = Vec::new();
    for pair in pairs(plugin, kind, from) {
        let name = pair.own.file_name().unwrap_or_default().to_owned();
        let target = to.map_or_else(|| pair.real.clone(), |to| to.join(kind.dir()).join(name));
        let source = if own { pair.own } else { pair.real };
        for item in saves_in(&source, pair.file)? {
            let to = if pair.file { target.clone() } else { target.join(item.file_name().unwrap_or_default()) };
            copies.push((item, to));
        }
    }
    Ok(copies)
}

/// Copies each, what is there by the same name to the Recycle Bin.
fn copy_all(copies: &[(PathBuf, PathBuf)]) -> Result<()> {
    copies.iter().try_for_each(|(from, to)| files::copy_in_place_of(from, to))
}

/// The names of what a copy ([`copy_saves`]; of the `items` alone, with their parts: [`copy_save`]; of `kind` to the shared ones:
/// [`Off::Merge`]) would replace with something else.
pub fn replaced(
    plugin: &dyn GamePlugin,
    kind: Kind,
    from: &Path,
    to: Option<&Path>,
    items: Option<&[PathBuf]>,
) -> Result<Vec<String>> {
    let mut copies = copies(plugin, kind, from, to)?;
    let form = plugin.profile_folders().save.filter(|_| kind == Kind::Saves);
    let is_of = |from: &Path, items: &[PathBuf]| items.iter().any(|item| item == from || goes_with(form, from, item));
    copies.retain(|(from, to)| {
        items.is_none_or(|items| is_of(from, items)) && from != to && to.exists() && !files::same_file(from, to)
    });
    Ok(copies.iter().filter_map(|(_, to)| Some(to.file_name()?.to_string_lossy().into_owned())).collect())
}

/// Copies the saves of the profile at `from` (its own, or the shared ones when it has none) to the profile at `to`
/// (into its own, or the shared ones when it has none; `to` None: the shared ones): the same names replaced, those to the
/// Recycle Bin. Refused when both are the shared ones: there is nothing to copy.
pub fn copy_saves(plugin: &dyn GamePlugin, from: &Path, to: Option<&Path>) -> Result<()> {
    if !has(from, Kind::Saves) && !to.is_some_and(|to| has(to, Kind::Saves)) {
        return Err(crate::error::Error::refused(
            "Saves",
            from.file_name().map_or_default(|n| n.to_string_lossy().into_owned()),
            "both profiles play the shared saves",
        ));
    }
    copy_all(&copies(plugin, Kind::Saves, from, to)?)
}

/// The saves or settings files at `at`, one of the game's places for them (a file itself, or a folder of them); none when
/// it isn't there. One that can't be read is an error: taken for empty, its saves would be left behind.
fn saves_in(at: &Path, file: bool) -> Result<Vec<PathBuf>> {
    if file {
        return Ok(Some(at.to_owned()).into_iter().filter(|at| at.is_file()).collect());
    }
    let Some(entries) = files::missing_ok(std::fs::read_dir(at)).map_err(io("read", at))? else {
        return Ok(Vec::new());
    };
    let paths = entries.map(|e| e.map(|e| e.path()).map_err(io("read", at))).collect::<Result<Vec<_>>>()?;
    // (Steam Cloud's own record of the folder: not a save, and Steam's to keep)
    Ok(paths.into_iter().filter(|p| !p.ends_with("steam_autocloud.vdf")).collect())
}

/// A save or settings file, as the Saves view lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    pub path: PathBuf,
    /// A folder (a save of several files, Cyberpunk 2077's).
    pub folder: bool,
    /// When it was last written, in seconds since 1970; a folder when the last of its files was.
    pub modified: Option<u64>,
    /// Its size, a folder's files and its `parts` counted.
    pub size: u64,
    /// The files that go along with a save (its picture, what a script extender keeps beside it): by themselves they are
    /// nothing, and what is done with the save is done with them.
    pub parts: Vec<PathBuf>,
}

impl Item {
    /// The one at `path`; none when it is gone meanwhile. One that can't be read is an error, as in [`saves_in`].
    fn of(path: PathBuf) -> Result<Option<Self>> {
        let Some(meta) = files::missing_ok(std::fs::metadata(&path)).map_err(io("read", &path))? else {
            return Ok(None);
        };
        let modified =
            meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
        Ok(Some(Self {
            name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            folder: meta.is_dir(),
            size: if meta.is_dir() { files::size_of(&path) } else { meta.len() },
            modified: if meta.is_dir() { files::written_in(&path).or(modified) } else { modified },
            path,
            parts: Vec::new(),
        }))
    }

    /// Those at `paths`.
    fn all(paths: Vec<PathBuf>) -> Result<Vec<Self>> {
        paths.into_iter().filter_map(|path| Self::of(path).transpose()).collect()
    }

    /// Its own path and its parts'.
    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.path).chain(&self.parts)
    }
}

/// Whether `path` is a file that goes along with the save `main`, in the game's `form`.
fn goes_with(form: Option<SaveForm>, path: &Path, main: &Path) -> bool {
    let Some(SaveForm::Files([first, others @ ..])) = form else { return false };
    let parted = |path: &Path| {
        let ending = path.extension().map(|ending| format!(".{}", ending.to_string_lossy().to_lowercase()));
        Some((path.with_extension(""), ending?))
    };
    let (Some((name, ending)), Some((main, main_ending))) = (parted(path), parted(main)) else { return false };
    main_ending == *first && others.contains(&ending.as_str()) && crate::libraries::same_dir(&name, &main)
}

/// `items` with the files that go along with a save as its [`Item::parts`].
fn together(form: Option<SaveForm>, items: Vec<Item>) -> Vec<Item> {
    let Some(SaveForm::Files([first, ..])) = form else { return items };
    let is_main = |item: &Item| !item.folder && item.name.to_lowercase().ends_with(first);
    let (mut saves, others): (Vec<_>, Vec<_>) = items.into_iter().partition(is_main);
    let name = |path: &Path| path.with_extension("").to_string_lossy().to_lowercase();
    let at: std::collections::HashMap<_, _> =
        saves.iter().enumerate().map(|(at, save)| (name(&save.path), at)).collect();
    let mut alone = Vec::new();
    for item in others {
        match at.get(&name(&item.path)).map(|at| &mut saves[*at]) {
            Some(save) if !item.folder && goes_with(form, &item.path, &save.path) => {
                save.size += item.size;
                save.parts.push(item.path);
            }
            _ => alone.push(item),
        }
    }
    saves.extend(alone);
    saves
}

/// What the profile at `profile` plays of `kind` now, its own or the shared ones: each save in the save folders, or
/// each settings file; the newest first. A folder that can't be read is an error: taken for empty, the saves look lost.
pub fn items(plugin: &dyn GamePlugin, profile: &Path, kind: Kind) -> Result<Vec<Item>> {
    let own = has(profile, kind);
    let mut items = Vec::new();
    for pair in pairs(plugin, kind, profile) {
        let at = if own { pair.own } else { pair.real };
        items.extend(Item::all(saves_in(&at, pair.file)?)?);
    }
    if kind == Kind::Saves {
        items = together(plugin.profile_folders().save, items);
    }
    items.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    Ok(items)
}

/// The profile's own files of `kind`, by the game's place each is a copy of: as [`items`] has them, none when it shares the
/// game's.
pub fn own_items(plugin: &dyn GamePlugin, profile: &Path, kind: Kind) -> Result<Vec<(Pair, Vec<Item>)>> {
    let form = plugin.profile_folders().save.filter(|_| kind == Kind::Saves);
    let of = |pair: Pair| {
        let items = Item::all(saves_in(&pair.own, pair.file)?)?;
        Ok((pair, together(form, items)))
    };
    pairs(plugin, kind, profile).into_iter().map(of).collect()
}

/// The settings file `name` the profile at `profile` plays. An error when there is none, or more than one: which one is
/// meant can't be told then.
pub fn settings_file(plugin: &dyn GamePlugin, profile: &Path, name: &str) -> Result<PathBuf> {
    let mut found = items(plugin, profile, Kind::Settings)?.into_iter().filter(|i| !i.folder && i.name == name);
    match (found.next(), found.next()) {
        (Some(item), None) => Ok(item.path),
        (Some(_), Some(_)) => {
            Err(crate::error::Error::refused("File", name.to_owned(), "the game has more than one of that name"))
        }
        (None, _) => Err(crate::error::Error::not_found("settings file", name.to_owned())),
    }
}

/// Every save there is: the shared ones, and each of the `profiles`' own, those it kept aside too. A folder that can't be
/// read is an error.
pub fn every_save(plugin: &dyn GamePlugin, profiles: &[PathBuf]) -> Result<Vec<Item>> {
    let mut places = std::collections::BTreeMap::new();
    for profile in profiles {
        let (own, kept) = (profile.join(Kind::Saves.dir()), profile.join(Kind::Saves.kept_dir()));
        let mut pairs = pairs(plugin, Kind::Saves, profile);
        pairs.extend(other_places(plugin, Kind::Saves, profile, &pairs));
        for pair in pairs {
            if let Ok(inside) = pair.own.strip_prefix(&own) {
                places.insert(kept.join(inside), pair.file);
            }
            places.extend([(pair.real, pair.file), (pair.own, pair.file)]);
        }
    }
    let mut saves = Vec::new();
    for (place, file) in &places {
        saves.extend(Item::all(saves_in(place, *file)?)?);
    }
    Ok(together(plugin.profile_folders().save, saves))
}

/// `files` as [`items`] lists them, each of them one of those: what the Saves view's actions take, so they never reach
/// another file.
pub fn listed<'a>(
    plugin: &dyn GamePlugin,
    profile: &Path,
    files: impl Iterator<Item = (Kind, &'a Path)>,
) -> Result<Vec<Item>> {
    let of = |kind| Ok::<_, crate::error::Error>((kind, items(plugin, profile, kind)?));
    let all = Kind::ALL.into_iter().map(of).collect::<Result<Vec<_>>>()?;
    let one = |(kind, path): (Kind, &Path)| {
        let items = all.iter().filter(|(k, _)| *k == kind).flat_map(|(_, items)| items);
        let found = items.into_iter().find(|item| item.path == path).cloned();
        found.ok_or_else(|| crate::error::Error::not_found(kind.dir(), path.display().to_string()))
    };
    files.map(one).collect()
}

/// Copies one save of the profile at `from` (`item`, one of its [`items`]), its parts too, into the profile at `to`'s saves (its own,
/// or the shared ones when it has none; `to` None: the shared ones), the same name replaced. Refused onto itself.
pub fn copy_save(plugin: &dyn GamePlugin, from: &Path, item: &Item, to: Option<&Path>) -> Result<()> {
    let mut copies = copies(plugin, Kind::Saves, from, to)?;
    copies.retain(|(from, _)| item.paths().any(|path| path == from));
    // (the save itself last: with a part missing it isn't there yet)
    copies.sort_by_key(|(from, _)| *from == item.path);
    match copies.last() {
        Some((from, to)) if *from == item.path && from != to => copy_all(&copies),
        Some((from, _)) if *from == item.path => {
            Err(crate::error::Error::refused("Save", item.name.clone(), "it is already there"))
        }
        _ => Err(crate::error::Error::not_found("save", item.name.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use crate::testing::{keeps_under_local, Keeps};

    #[test]
    fn an_index_has_its_folders_file_beside_it() {
        let dir = Path::new(r"D:\Library\Game\Generated");
        assert_eq!(file_for(&dir.join("Index.bin")), dir.join("Folders.txt"));
        assert_eq!(file_for(&dir.join("Launch Index.bin")), dir.join("Launch Folders.txt"));
    }

    #[test]
    fn files_that_go_along_with_a_save_are_one_with_it() {
        let item = |path: &str, size| Item {
            name: Path::new(path).file_name().unwrap().to_string_lossy().into_owned(),
            path: path.into(),
            folder: false,
            modified: Some(1),
            size,
            parts: Vec::new(),
        };
        let form = Some(SaveForm::Files(&[".sav", ".png", ".json"]));
        let all = [r"C:\S\One.sav", r"C:\S\one.PNG", r"C:\S\Two.png", r"C:\T\One.json", r"C:\S\One.txt"];
        let all = all.map(|path| item(path, 2)).to_vec();
        let found = together(form, all.clone());
        let found: Vec<_> = found.iter().map(|item| (item.name.as_str(), item.size, item.parts.len())).collect();
        assert_eq!(found, [("One.sav", 4, 1), ("Two.png", 2, 0), ("One.json", 2, 0), ("One.txt", 2, 0)]);
        assert_eq!(together(None, all.clone()), all, "(a game that says nothing of it)");
    }

    #[cfg(windows)]
    #[test]
    fn a_profile_has_its_own_saves_and_settings_and_shares_them_again() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(game) = keeps_under_local(tmp.path()) else { return };
        let (real, profiles) = (tmp.path().to_owned(), tmp.path().join("Profiles"));
        crate::testing::files(
            &real,
            &[
                ("Saves\\1.sav", "shared"),
                ("Saves\\steam_autocloud.vdf", "Steam's"),
                ("Settings\\a.ini", "shared"),
                ("Settings\\b.ini", "not named"),
            ],
        );
        let (p, q) = (profiles.join("P"), profiles.join("Q"));
        for dir in [&p, &q] {
            std::fs::create_dir_all(dir).unwrap();
        }
        assert_eq!(mappings(&game, &p).unwrap(), [], "(shares them)");

        turn_on(&game, &p, Kind::Saves, Start::Copy).unwrap();
        turn_on(&game, &p, Kind::Settings, Start::Empty).unwrap();
        assert_eq!(std::fs::read_to_string(p.join(r"Saves\Saves\1.sav")).unwrap(), "shared");
        assert!(!p.join(r"Settings\a.ini").exists(), "(empty: the game's defaults)");
        std::fs::create_dir_all(q.join(r"Saves (off)\Saves\Slot")).unwrap();
        std::fs::write(q.join(r"Saves (off)\Saves\Slot\data"), "kept").unwrap();
        let all = every_save(&game, &[p.clone(), q.clone()]).unwrap();
        let mut all: Vec<_> = all.iter().map(|save| save.path.clone()).collect();
        all.sort();
        let mut wanted =
            [p.join(r"Saves\Saves\1.sav"), q.join(r"Saves (off)\Saves\Slot"), real.join(r"Saves\1.sav")].to_vec();
        wanted.sort();
        assert_eq!(all, wanted);
        std::fs::remove_dir_all(q.join("Saves (off)")).unwrap();
        let text = |path: &Path| path.to_string_lossy().into_owned();
        assert_eq!(
            mappings(&game, &p).unwrap(),
            [
                Mapping { from: text(&real.join("Saves")), to: text(&p.join(r"Saves\Saves")), file: false },
                Mapping { from: text(&real.join(r"Settings\a.ini")), to: text(&p.join(r"Settings\a.ini")), file: true },
            ]
        );
        // (one the game runs without: the shared one, until the profile has its own)
        let game = Keeps(ProfileFolders { optional: game.0.settings, ..game.0 });
        assert_eq!(mappings(&game, &p).unwrap().len(), 1);
        std::fs::write(p.join(r"Settings\a.ini"), "P's").unwrap();
        assert_eq!(mappings(&game, &p).unwrap().len(), 2);
        std::fs::remove_file(p.join(r"Settings\a.ini")).unwrap();
        let game = Keeps(ProfileFolders { optional: &[], ..game.0 });
        let index = tmp.path().join("Index.bin");
        write(Some(&game), &p, Vec::new(), &index).unwrap();
        assert!(std::fs::read_to_string(file_for(&index)).unwrap().contains(r"a.ini*>"));
        write(Some(&game), &q, Vec::new(), &index).unwrap();
        assert!(!file_for(&index).exists(), "(a profile sharing them: none)");

        // (its own saves go to Q, which shares the game's: into the shared ones)
        std::fs::write(p.join(r"Saves\Saves\1.sav"), "P's").unwrap();
        assert_eq!(replaced(&game, Kind::Saves, &p, Some(&q), None).unwrap(), ["1.sav"]);
        assert_eq!(replaced(&game, Kind::Saves, &q, Some(&q), None).unwrap(), Vec::<String>::new(), "(the same file)");
        copy_saves(&game, &p, Some(&q)).unwrap();
        assert!(copy_saves(&game, &q, Some(&q)).is_err(), "(shared to shared: refused)");
        assert_eq!(std::fs::read_to_string(real.join(r"Saves\1.sav")).unwrap(), "P's");
        std::fs::write(real.join(r"Saves\1.sav"), "shared").unwrap();

        turn_off(&game, &p, Kind::Saves, Off::Keep).unwrap();
        assert!(!has(&p, Kind::Saves) && kept(&p, Kind::Saves));
        turn_on(&game, &p, Kind::Saves, Start::Kept).unwrap();
        assert_eq!(std::fs::read_to_string(p.join(r"Saves\Saves\1.sav")).unwrap(), "P's", "(the kept ones)");
        turn_off(&game, &p, Kind::Saves, Off::Merge).unwrap();
        assert!(!has(&p, Kind::Saves));
        assert_eq!(std::fs::read_to_string(real.join(r"Saves\1.sav")).unwrap(), "P's", "(merged into the shared ones)");
        assert_eq!(std::fs::read_to_string(real.join(r"Settings\b.ini")).unwrap(), "not named");

        let setup = crate::library::GameSetup::at(&real);
        assert_eq!(said_to_go(&setup), " 'P' has its own settings.");

        // (the Saves view: the shared ones while it has none, its own after; only those reach its actions)
        let names = |kind| items(&game, &p, kind).unwrap().into_iter().map(|item| item.name).collect::<Vec<_>>();
        assert_eq!(names(Kind::Saves), ["1.sav"]);
        assert_eq!(names(Kind::Settings), Vec::<String>::new(), "(its own: none yet)");
        let one = |profile: &Path, kind, path: &Path| {
            listed(&game, profile, [(kind, path)].into_iter()).map(|mut items| items.remove(0))
        };
        assert!(one(&q, Kind::Settings, &real.join(r"Settings\b.ini")).is_err(), "(not one the game names)");
        assert_eq!(settings_file(&game, &q, "a.ini").unwrap(), real.join(r"Settings\a.ini"));
        assert!(settings_file(&game, &p, "a.ini").is_err(), "(its own: none yet)");
        assert!(settings_file(&game, &q, "b.ini").is_err() && settings_file(&game, &q, r"..\Saves\1.sav").is_err());
        turn_on(&game, &p, Kind::Saves, Start::Empty).unwrap();
        mappings(&game, &p).unwrap(); // (makes its folders, as a start does)
        std::fs::write(p.join(r"Saves\Saves\2.sav"), "P's second").unwrap();
        let second = one(&p, Kind::Saves, &p.join(r"Saves\Saves\2.sav")).unwrap();
        assert_eq!((second.size, second.folder), (10, false));
        assert!(copy_save(&game, &p, &second, Some(&p)).is_err(), "(onto itself)");
        copy_save(&game, &p, &second, Some(&q)).unwrap();
        assert_eq!(std::fs::read_to_string(real.join(r"Saves\2.sav")).unwrap(), "P's second", "(Q shares the game's)");
    }

    #[cfg(windows)]
    #[test]
    fn a_game_whose_folder_has_two_names_gets_the_profiles_copy_for_both() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(game) = keeps_under_local(tmp.path()) else { return };
        let saves = game.0.saves[0].replace("Saves", r"New|Old\Saves");
        let game = Keeps(ProfileFolders { saves: Box::leak(Box::new([&*saves.leak()])), ..game.0 });
        let (new, old, p) = (tmp.path().join(r"New\Saves"), tmp.path().join(r"Old\Saves"), tmp.path().join("P"));
        std::fs::create_dir_all(&p).unwrap();
        let used = |wanted: &Path| {
            let pairs = pairs(&game, Kind::Saves, &p);
            assert_eq!(pairs, [Pair { real: wanted.into(), own: p.join(r"Saves\Saves"), file: false }]);
        };
        used(&new); // (neither is there)
        crate::testing::files(&old, &[("1.sav", "old")]);
        used(&old);
        crate::testing::files(&new, &[("2.sav", "new")]);
        let at = |path: PathBuf, seconds| {
            let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            std::fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
        };
        at(old.join("1.sav"), 1_000);
        at(new.join("2.sav"), 1_000);
        used(&new); // (as new as each other: the first)
        at(old.join("1.sav"), 2_000);
        used(&old);

        turn_on(&game, &p, Kind::Saves, Start::Copy).unwrap();
        assert!(p.join(r"Saves\Saves\1.sav").is_file() && !p.join(r"Saves\Saves\2.sav").exists());
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let map = |from: &Path| Mapping { from: text(from), to: text(&p.join(r"Saves\Saves")), file: false };
        assert_eq!(mappings(&game, &p).unwrap(), [map(&old), map(&new)]);
        assert_eq!(every_save(&game, std::slice::from_ref(&p)).unwrap().len(), 3, "(both places' and its own)");
    }

    #[cfg(windows)]
    #[test]
    fn an_accounts_saves_the_shared_place_lacks_are_kept() {
        let local = crate::desktop::known_folder("%LOCALAPPDATA%").expect("(Windows has one)");
        let tmp = tempfile::tempdir().unwrap();
        let Ok(under_local) = tmp.path().strip_prefix(&local) else { return }; // (a temp folder elsewhere: nothing to test)
        let saves: &str = Box::leak(format!(r"%LOCALAPPDATA%\{}\save\*", under_local.display()).into_boxed_str());
        let options: &str = Box::leak(saves.replace('*', "options.xml").into_boxed_str());
        let game = Keeps(ProfileFolders {
            saves: Box::leak(Box::new([saves])),
            settings: Box::leak(Box::new([options])),
            optional: &[],
            save: None,
        });
        let (shared, p) = (tmp.path().join("save"), tmp.path().join("P"));
        std::fs::create_dir_all(&p).unwrap();

        // (the game never ran here: what it makes is the profile's from the first run on)
        turn_on(&game, &p, Kind::Saves, Start::Copy).unwrap();
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let whole = Mapping { from: text(&shared), to: text(&p.join("Saves")), file: false };
        // (but its settings file in there: the shared one, or the profile's own; before the folder, as the first counts)
        let settings = |to: &Path| Mapping { from: text(&shared.join("options.xml")), to: text(to), file: true };
        assert_eq!(mappings(&game, &p).unwrap(), [settings(&shared.join("options.xml")), whole.clone()]);
        assert!(shared.is_dir(), "(the shared settings can be written)");
        turn_on(&game, &p, Kind::Settings, Start::Copy).unwrap();
        assert_eq!(mappings(&game, &p).unwrap(), [settings(&p.join(r"Settings\options.xml")), whole]);
        turn_off(&game, &p, Kind::Settings, Off::Merge).unwrap();

        crate::testing::files(&p.join("Saves"), &[("1\\a.sav", "first"), ("2\\a.sav", "second")]);
        crate::testing::files(&shared, &[("2\\a.sav", "shared")]);
        assert_eq!(mappings(&game, &p).unwrap().len(), 2, "(both accounts)");
        assert_eq!(replaced(&game, Kind::Saves, &p, None, None).unwrap(), ["a.sav"]);
        turn_off(&game, &p, Kind::Saves, Off::Merge).unwrap();
        let read = |path: &str| std::fs::read_to_string(shared.join(path)).unwrap();
        assert_eq!((read("1\\a.sav").as_str(), read("2\\a.sav").as_str()), ("first", "second"));
        assert!(!has(&p, Kind::Saves));
    }

    #[cfg(windows)]
    #[test]
    fn the_users_folders_are_found_and_a_star_is_each_folder_there() {
        let local = crate::desktop::known_folder("%LOCALAPPDATA%").expect("(Windows has one)");
        assert_eq!(real(r"%LocalAppData%\Game\a.ini"), [local.join(r"Game\a.ini")]);
        assert_eq!(real(r"%TEMP%\Game"), Vec::<PathBuf>::new());
        let tmp = tempfile::tempdir().unwrap();
        let rel = tmp.path().strip_prefix(&local);
        if let Ok(rel) = rel {
            for account in ["1", "2"] {
                std::fs::create_dir_all(tmp.path().join(account)).unwrap();
            }
            std::fs::write(tmp.path().join("file.save"), "").unwrap();
            let found = real(&format!(r"%LOCALAPPDATA%\{}\*", rel.display()));
            assert_eq!(found, [tmp.path().join("1"), tmp.path().join("2")], "(folders only)");
        }
    }
}
