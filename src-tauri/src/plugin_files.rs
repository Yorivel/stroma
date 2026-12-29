//! A game's own plugin files ([`stroma_game_api::PluginFiles`]: Skyrim's `.esp`, `.esm` and `.esl`): which there are with
//! the profile's mods, in which order the game loads them and which are on. Not Stroma's plugins for games (`plugins.rs`).
//!
//! The order is the profile's, in its `Load order.toml` ([`LoadOrder::plugins`]), so it is undone, copied and backed up
//! with it. A file whose mod is off keeps its place there. The game reads its own list, which a launch writes from it
//! beside the index ([`write`]) and the virtual file system shows in the place of the user's.
//!
//! What the game does itself is done here too, so the order shown is the one it loads: its own files come first, and
//! master files before all others, whatever the list says.
//!
//! A tool (LOOT) or the game's own menu may write that list anew during a run: what it changed ([`Given::rewritten`]) is
//! then done to the profile's order ([`take_over`]).

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stroma_game_api::{NewerHeader, PluginFiles};
use stroma_vfs::launch::Mapping;

use crate::error::{io, Error, Result};
use crate::files::{self, name_key, same_name};
use crate::library::load_order::{LoadOrder, PluginEntry};
use crate::library::mod_texts::{decode, encode, Encoding};

/// How many full plugins the game loads, its own among them (`00` to `FD`).
pub const MAX_FULL: usize = 254;
/// How many light ones (`FE 000` to `FE FFF`).
pub const MAX_LIGHT: usize = 4096;

/// What a plugin's header says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Header {
    /// It loads with the master files.
    pub master: bool,
    /// It takes none of the full plugins' places.
    pub light: bool,
    /// The plugins it needs, loaded before it.
    pub masters: Vec<String>,
    /// Who made it, and what they say about it.
    pub author: String,
    pub description: String,
    /// The header's version (1.7), and that of the forms (44).
    pub version: f32,
    pub form: u16,
}

impl Header {
    /// Reads the header of the plugin `file`: its first record, `TES4`.
    ///
    /// # Errors
    /// It can't be read, or isn't a plugin.
    pub fn read(file: &Path) -> std::io::Result<Self> {
        /// (no header comes near it: a damaged size must not fill the memory)
        const MOST: u32 = 64 << 20;
        const MASTER: u32 = 0x1;
        const LIGHT: u32 = 0x200;
        let damaged = || std::io::Error::new(std::io::ErrorKind::InvalidData, "it isn't a plugin file");
        let mut input = std::io::BufReader::new(std::fs::File::open(file)?);
        let mut head = [0u8; 24];
        input.read_exact(&mut head).map_err(|_| damaged())?;
        let number = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
        let (size, flags) = (number(4), number(8));
        if &head[..4] != b"TES4" || size > MOST {
            return Err(damaged());
        }
        let mut data = Vec::new();
        input.take(size.into()).read_to_end(&mut data)?;
        if data.len() != size as usize {
            return Err(damaged());
        }
        let ending = file.extension().map_or_default(|e| e.to_string_lossy().to_ascii_lowercase());
        let mut header = Self {
            master: flags & MASTER != 0 || ending == "esm" || ending == "esl",
            light: flags & LIGHT != 0 || ending == "esl",
            form: u16::from_le_bytes([head[20], head[21]]),
            ..Self::default()
        };
        let mut rest = data.as_slice();
        let mut large = None;
        while let [a, b, c, d, low, high, more @ ..] = rest {
            // (a field too large for its own size has it in an XXXX field before it)
            let size = large.take().unwrap_or(usize::from(u16::from_le_bytes([*low, *high])));
            let Some((field, after)) = more.split_at_checked(size) else { return Err(damaged()) };
            rest = after;
            match &[*a, *b, *c, *d] {
                b"XXXX" => large = field.first_chunk().map(|n| u32::from_le_bytes(*n) as usize),
                b"HEDR" => header.version = field.first_chunk().map_or_default(|n| f32::from_le_bytes(*n)),
                b"MAST" => header.masters.push(text(field)),
                b"CNAM" => header.author = text(field),
                b"SNAM" => header.description = text(field),
                _ => {}
            }
        }
        Ok(header)
    }
}

/// A header's text, up to its zero: UTF-8 where it is, else Windows-1252, as the games write it.
pub(crate) fn text(field: &[u8]) -> String {
    let field = field.split(|b| *b == 0).next().unwrap_or_default();
    decode(field).map_or_default(|(text, _)| text)
}

/// A plugin file the game finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    /// The file: a mod's, or the game's own.
    pub file: PathBuf,
    /// The mod it is of; None: it is in the game's folder.
    pub owner: Option<String>,
}

/// The plugin files the game in `folder` finds with the mods compiled into `index` over it: those in the game's folder,
/// then the mods' in their order.
///
/// # Errors
/// The game's folder can't be read.
pub fn found(
    files: &PluginFiles,
    folder: &Path,
    index: &stroma_vfs::Index,
    layers: &[stroma_vfs::Layer],
) -> Result<Vec<Found>> {
    let is_one = |name: &str| {
        let name = name.to_ascii_lowercase();
        files.endings.iter().any(|ending| name.ends_with(ending))
    };
    let mut mods: Vec<(usize, Found)> = Vec::new();
    for provided in index.files() {
        let Some((place, name)) = provided.path.rsplit_once('\\') else { continue };
        if place.eq_ignore_ascii_case(&files.folder) && is_one(name) {
            let owner = crate::session::owner(&layers[provided.winner]).to_owned();
            let file = provided.source.clone();
            mods.push((provided.winner, Found { name: name.to_owned(), file, owner: Some(owner) }));
        }
    }
    mods.sort_by_key(|(layer, one)| (*layer, name_key(&one.name)));
    let taken: HashSet<String> = mods.iter().map(|(_, one)| name_key(&one.name)).collect();
    let at = folder.join(&files.folder);
    let mut all = Vec::new();
    for entry in std::fs::read_dir(&at).map_err(io("read", &at))? {
        let entry = entry.map_err(io("read", &at))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_one(&name) && !taken.contains(&name_key(&name)) && entry.path().is_file() {
            all.push(Found { name, file: entry.path(), owner: None });
        }
    }
    all.sort_by_key(|one| name_key(&one.name));
    all.extend(mods.into_iter().map(|(_, one)| one));
    Ok(all)
}

/// A plugin at its place.
#[derive(Debug, Clone, PartialEq)]
pub struct Plugin {
    pub found: Found,
    /// The game loads it.
    pub enabled: bool,
    /// The game's own: always on, always first.
    pub fixed: bool,
    pub header: Header,
    /// Why its header can't be read; the game can't load it either.
    pub damaged: Option<String>,
}

/// The game's own plugins that load by themselves, in its order: the ones it always has, then its list's
/// (`Skyrim.ccc`: the Creations).
fn fixed(files: &PluginFiles, folder: &Path) -> Vec<String> {
    let mut names = files.always.clone();
    if let Some(list) = &files.always_listed {
        let text = std::fs::read(folder.join(list)).unwrap_or_default();
        names.extend(String::from_utf8_lossy(&text).lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()));
    }
    names
}

/// Whether any of `plugins` (a save's) isn't one of the game's own; `folder`: where these are.
pub fn any_of_mods(files: &PluginFiles, folder: &Path, plugins: &[String]) -> bool {
    let own: HashSet<String> = fixed(files, folder).iter().map(|name| name_key(name)).collect();
    plugins.iter().any(|name| !own.contains(&name_key(name)))
}

/// The plugins `found` in the order the game loads them, with the profile's `saved` order: the game's own first, then the
/// master files, then the others. One the order doesn't have yet is on, and comes last among its kind, or right before the
/// first that needs it.
pub fn arrange(files: &PluginFiles, folder: &Path, saved: &[PluginEntry], found: Vec<Found>) -> Vec<Plugin> {
    let own: HashMap<String, usize> =
        fixed(files, folder).iter().enumerate().map(|(at, name)| (name_key(name), at)).collect();
    let places: HashMap<String, usize> = saved.iter().enumerate().map(|(at, p)| (name_key(&p.name), at)).collect();
    let headers = crate::files::at_once(&found, |found| Header::read(&found.file));
    let mut plugins: Vec<((u8, usize), Plugin)> = found
        .into_iter()
        .zip(headers)
        .map(|(found, header)| {
            let key = name_key(&found.name);
            let (header, damaged) = match header {
                Ok(header) => (header, None),
                Err(e) => (Header::default(), Some(e.to_string())),
            };
            let (own, place) = (own.get(&key), places.get(&key));
            let kind = if own.is_some() { 0 } else { 2 - u8::from(header.master) };
            let enabled = own.is_some() || place.is_none_or(|at| saved[*at].enabled);
            let at = own.or(place).copied().unwrap_or(usize::MAX);
            ((kind, at), Plugin { found, enabled, fixed: own.is_some(), header, damaged })
        })
        .collect();
    plugins.sort_by_key(|(place, _)| *place); // (stable: the new ones stay as they were found)
    let (new, mut order): (Vec<_>, Vec<_>) = plugins.into_iter().partition(|((_, at), _)| *at == usize::MAX);
    let mut wanted: HashSet<String> = order.iter().flat_map(|(_, p)| masters_of(p)).collect();
    for one in needed_first(new) {
        let kind = one.0 .0;
        let last = order.iter().position(|((k, _), _)| *k > kind).unwrap_or(order.len());
        let mut at = last;
        if wanted.contains(&name_key(&one.1.found.name)) {
            let own: HashSet<String> = masters_of(&one.1).collect();
            let after = order.iter().rposition(|(_, p)| own.contains(&name_key(&p.found.name))).map_or(0, |at| at + 1);
            let needs = |p: &Plugin| p.header.masters.iter().any(|m| same_name(m, &one.1.found.name));
            let before = order.iter().position(|((k, _), p)| *k == kind && needs(p));
            at = before.map_or(last, |before| before.max(after).min(last));
        }
        wanted.extend(masters_of(&one.1));
        order.insert(at, one);
    }
    order.into_iter().map(|(_, plugin)| plugin).collect()
}

fn masters_of(plugin: &Plugin) -> impl Iterator<Item = String> + '_ {
    plugin.header.masters.iter().map(|m| name_key(m))
}

/// A plugin with its kind (the game's own, masters, others) and its place in the saved order.
type Placed = ((u8, usize), Plugin);

/// `plugins` in their order, but each after those of them it needs.
fn needed_first(plugins: Vec<Placed>) -> Vec<Placed> {
    let places: HashMap<String, usize> =
        plugins.iter().enumerate().map(|(at, (_, p))| (name_key(&p.found.name), at)).collect();
    let needs: Vec<Vec<usize>> =
        plugins.iter().map(|(_, p)| masters_of(p).filter_map(|m| places.get(&m).copied()).collect()).collect();
    let mut left: Vec<Option<Placed>> = plugins.into_iter().map(Some).collect();
    let mut seen = vec![false; left.len()];
    let mut sorted = Vec::with_capacity(left.len());
    for first in 0..left.len() {
        // (one is taken once those it needs are; two that need each other: the one come to first is last)
        let mut waiting = vec![(first, false)];
        while let Some((at, ready)) = waiting.pop() {
            if ready {
                sorted.extend(left[at].take());
            } else if !std::mem::replace(&mut seen[at], true) {
                waiting.push((at, true));
                waiting.extend(needs[at].iter().rev().map(|&master| (master, false)));
            }
        }
    }
    sorted
}

/// The order `plugins` have now, to be saved: those of `saved` whose file isn't there now stay behind the one they were
/// behind.
pub fn entries(saved: &[PluginEntry], plugins: &[Plugin]) -> Vec<PluginEntry> {
    let there: HashSet<String> = plugins.iter().map(|p| name_key(&p.found.name)).collect();
    let mut order: Vec<PluginEntry> = plugins
        .iter()
        .filter(|p| !p.fixed)
        .map(|p| PluginEntry { name: p.found.name.clone(), enabled: p.enabled })
        .collect();
    let mut before: Option<&str> = None;
    for entry in saved {
        if !there.contains(&name_key(&entry.name)) {
            let at = before.and_then(|b| order.iter().position(|e| same_name(&e.name, b))).map_or(0, |at| at + 1);
            order.insert(at, entry.clone());
        }
        before = Some(&entry.name);
    }
    order
}

/// Turns the plugins `names` on or off. The game's own stay on.
///
/// # Errors
/// One isn't there, or is the game's own.
pub fn set_enabled(plugins: &mut [Plugin], names: &[String], enabled: bool) -> Result<()> {
    for name in names {
        let plugin = plugins.iter_mut().find(|p| same_name(&p.found.name, name));
        let plugin = plugin.ok_or_else(|| Error::not_found("plugin", name))?;
        if plugin.fixed {
            return Err(Error::refused("Plugin", name, "the game always loads it itself"));
        }
        plugin.enabled = enabled;
    }
    Ok(())
}

/// Moves the plugins `names`, as they are in order, right before `above` (None: to the end). Master files stay before the
/// others: each kind goes as far as it can.
///
/// # Errors
/// One isn't there, or is the game's own.
pub fn move_to(plugins: &mut Vec<Plugin>, names: &[String], above: Option<&str>) -> Result<()> {
    for name in names {
        match plugins.iter().find(|p| same_name(&p.found.name, name)) {
            None => return Err(Error::not_found("plugin", name)),
            Some(p) if p.fixed => return Err(Error::refused("Plugin", name, "the game always loads it first")),
            Some(_) => {}
        }
    }
    let moving = |p: &Plugin| names.iter().any(|n| same_name(n, &p.found.name));
    // (its neighbour may be one of those that move: the next that stays is meant)
    let at = match above {
        None => None,
        Some(above) => {
            let at = plugins.iter().position(|p| same_name(&p.found.name, above));
            let at = at.ok_or_else(|| Error::not_found("plugin", above))?;
            plugins[at..].iter().find(|p| !moving(p)).map(|p| p.found.name.clone())
        }
    };
    let (moved, mut rest): (Vec<_>, Vec<_>) = std::mem::take(plugins).into_iter().partition(moving);
    let at = at.and_then(|name| rest.iter().position(|p| p.found.name == name)).unwrap_or(rest.len());
    rest.splice(at..at, moved);
    by_kind(&mut rest);
    *plugins = rest;
    Ok(())
}

/// Moves the plugin `name` right behind the plugin `below`, where [`cannot_follow`] says nothing against it.
///
/// # Errors
/// As [`move_to`]'s, or it can't load after it.
pub fn move_below(plugins: &mut Vec<Plugin>, name: &str, below: &str) -> Result<()> {
    if let Some(why) = cannot_follow(plugins, name, below) {
        return Err(Error::refused("Plugin", name, why));
    }
    let at = plugins.iter().position(|p| same_name(&p.found.name, below));
    let at = at.ok_or_else(|| Error::not_found("plugin", below))?;
    let next = plugins[at + 1..].iter().find(|p| !same_name(&p.found.name, name)).map(|p| p.found.name.clone());
    move_to(plugins, &[name.to_owned()], next.as_deref())
}

/// Why the plugin `name` can't load after the plugin `other`: what `other` needs, or what loads before it now, needs `name`
/// before it. None: it can.
pub fn cannot_follow(plugins: &[Plugin], name: &str, other: &str) -> Option<String> {
    let of = |name: &str| plugins.iter().find(|p| same_name(&p.found.name, name));
    let (one, two) = (of(name)?, of(other)?);
    if one.fixed {
        return Some(format!("the game always loads {name} first"));
    }
    if one.header.master && !two.header.master && !two.fixed {
        return Some(format!("{name} is a master file, and those load before the others"));
    }
    let (mut waiting, mut seen) = (vec![two], HashSet::new());
    while let Some(plugin) = waiting.pop() {
        for master in &plugin.header.masters {
            if same_name(master, name) {
                return Some(format!("{other} needs {name}"));
            }
            if seen.insert(name_key(master)) {
                waiting.extend(of(master));
            }
        }
    }
    let place = |plugin: &Plugin| plugins.iter().position(|p| std::ptr::eq(p, plugin));
    let between = plugins.get(place(one)? + 1..place(two)?).unwrap_or_default();
    let needs = |p: &&Plugin| p.enabled && p.header.masters.iter().any(|m| same_name(m, name));
    between.iter().find(needs).map(|p| format!("{} needs {name} and loads before {other}", p.found.name))
}

/// The list as the game reads it (`Plugins.txt`): a line for each plugin but its own, `*` before one that is on. Those
/// whose names it can't hold are left out, and named.
pub fn list(plugins: &[Plugin]) -> (Vec<u8>, Vec<String>) {
    let mut text = b"# Written by Stroma for this launch: the order is the profile's.\r\n".to_vec();
    let mut left = Vec::new();
    for plugin in plugins.iter().filter(|p| !p.fixed) {
        let shown = &plugin.found.name;
        let name = encode(shown, Encoding::Windows1252);
        // (a name Windows-1252 can't hold comes back as UTF-8)
        if !shown.is_ascii() && name == shown.as_bytes() {
            left.push(shown.clone());
            continue;
        }
        if plugin.enabled {
            text.push(b'*');
        }
        text.extend_from_slice(&name);
        text.extend_from_slice(b"\r\n");
    }
    (text, left)
}

/// The list a run was given, to be compared once it has ended. It is kept beside the list too: Stroma may be closed while
/// the run goes on, and looks at its next start ([`Given::left`]).
#[derive(Debug, Serialize, Deserialize)]
pub struct Given {
    /// The profile it is of.
    pub profile: String,
    #[serde(rename = "plugin", default)]
    plugins: Vec<PluginEntry>,
    /// The list.
    #[serde(skip)]
    at: PathBuf,
}

/// What a run changed in its list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rewritten {
    /// The plugins as it lists them; none when their order is as it was.
    pub order: Vec<String>,
    /// How many of them it moved.
    pub moved: usize,
    pub on: Vec<String>,
    pub off: Vec<String>,
}

impl Given {
    /// Notes the list written beside the index at `index` for a run with `profile`; None when the game has none.
    pub fn note(index: &Path, profile: &str) -> Option<Self> {
        let at = file_for(index);
        let text = std::fs::read(&at).ok()?;
        let given = Self { profile: profile.to_owned(), plugins: order_in(&text), at };
        given.keep();
        Some(given)
    }

    /// The list a run was given that nobody saw the end of; None: there was none.
    pub fn left(index: &Path) -> Option<Self> {
        let at = file_for(index);
        let note = Self::file(&at);
        let text = std::fs::read_to_string(&note).ok()?;
        match toml::from_str::<Self>(&text) {
            Ok(given) => Some(Self { at, ..given }),
            Err(e) => {
                log::warn!("{}: what the last run was given can't be read: {e}", note.display());
                None
            }
        }
    }

    fn file(list: &Path) -> PathBuf {
        let name = list.file_stem().map_or_default(|n| n.to_string_lossy().into_owned());
        list.with_file_name(format!("{name} given.toml"))
    }

    fn keep(&self) {
        const ABOUT: &str = "The plugin list the last run was given. Stroma compares it with the list afterwards, to take over what a\n\
                             tool or the game changed in it, also when Stroma was closed meanwhile.";
        if let Err(e) = files::write_toml(&Self::file(&self.at), self, ABOUT, &[]) {
            log::warn!("changes to the plugin list are only taken over while Stroma stays open: {e}");
        }
    }

    /// What the run changed in the list so far; None: nothing.
    ///
    /// # Errors
    /// It can't be read, or no plugin is left in it: a list cut short is no order.
    pub fn rewritten(&self) -> Result<Option<Rewritten>> {
        let after = order_in(&std::fs::read(&self.at).map_err(io("read", &self.at))?);
        if after.is_empty() && !self.plugins.is_empty() {
            return Err(Error::refused("Plugin list", self.at.display().to_string(), "no plugin is left in it"));
        }
        Ok(changes(&self.plugins, &after))
    }

    /// `changed` is in the profile now. The run may still go on (a tool's, with Stroma closed in between): from here on only
    /// what changes after this counts. With more changed meanwhile all of it is still to be taken over.
    pub fn taken_over(&mut self, changed: &Rewritten) {
        if self.rewritten().ok().flatten().as_ref() != Some(changed) {
            return;
        }
        if let Ok(text) = std::fs::read(&self.at) {
            self.plugins = order_in(&text);
            self.keep();
        }
    }

    /// The run is over and changed nothing.
    pub fn done(self) {
        Self::forget(&self.at);
    }

    fn forget(list: &Path) {
        let note = Self::file(list);
        if let Err(e) = files::missing_ok(std::fs::remove_file(&note)) {
            log::warn!("{}: can't be removed: {e}", note.display());
        }
    }
}

/// The order another program's list (`text`, as the game reads it) has the plugins in.
pub fn order_in(text: &[u8]) -> Vec<PluginEntry> {
    let mut seen = HashSet::new();
    let text = decode(text).map_or_default(|(text, _)| text);
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.strip_prefix('*').map_or((line, false), |name| (name.trim_start(), true)))
        .filter(|(name, _)| seen.insert(name_key(name)))
        .map(|(name, enabled)| PluginEntry { name: name.to_owned(), enabled })
        .collect()
}

/// What `after` says otherwise than `before` of the plugins both name. Skyrim itself writes the list anew at every start,
/// with those that are off gathered at its top: that is no place given to them, so they keep theirs.
fn changes(before: &[PluginEntry], after: &[PluginEntry]) -> Option<Rewritten> {
    let was: HashMap<String, (usize, bool)> =
        before.iter().enumerate().map(|(at, p)| (name_key(&p.name), (at, p.enabled))).collect();
    let mut changed = Rewritten::default();
    let gathered = !after.iter().skip_while(|p| !p.enabled).any(|p| !p.enabled);
    let counts = |on: bool| on || !gathered;
    let mut places = Vec::new();
    for PluginEntry { name, enabled: on } in after {
        let Some((at, was_on)) = was.get(&name_key(name)) else { continue };
        if counts(*on) {
            places.push(*at);
        }
        if on != was_on {
            if *on { &mut changed.on } else { &mut changed.off }.push(name.clone());
        }
    }
    changed.moved = places.len() - longest_rising(&places);
    if changed.moved > 0 {
        changed.order = after.iter().filter(|p| counts(p.enabled)).map(|p| p.name.clone()).collect();
    }
    (changed != Rewritten::default()).then_some(changed)
}

/// How many of `numbers` can stay where they are for them to be in order.
fn longest_rising(numbers: &[usize]) -> usize {
    let mut ends: Vec<usize> = Vec::new(); // (the smallest end of a rising run of each length)
    for &number in numbers {
        let at = ends.partition_point(|&end| end < number);
        if at == ends.len() {
            ends.push(number);
        } else {
            ends[at] = number;
        }
    }
    ends.len()
}

/// Does to `plugins` what a run changed in its list. Those it doesn't name, and the game's own, stay where they are; one
/// that is gone by now is passed over.
pub fn take_over(plugins: &mut [Plugin], changed: &Rewritten) {
    for (names, on) in [(&changed.on, true), (&changed.off, false)] {
        for plugin in plugins.iter_mut().filter(|p| !p.fixed && names.iter().any(|n| same_name(n, &p.found.name))) {
            plugin.enabled = on;
        }
    }
    let ranks: HashMap<String, usize> = changed.order.iter().enumerate().map(|(at, n)| (name_key(n), at)).collect();
    let rank = |p: &Plugin| ranks.get(&name_key(&p.found.name)).copied().filter(|_| !p.fixed);
    let mut sorted: Vec<Plugin> = plugins.iter().filter(|p| rank(p).is_some()).cloned().collect();
    sorted.sort_by_key(|p| rank(p));
    let mut sorted = sorted.into_iter();
    for plugin in plugins.iter_mut().filter(|p| rank(p).is_some()) {
        if let Some(next) = sorted.next() {
            *plugin = next;
        }
    }
    by_kind(plugins);
}

/// The game's own first, then the master files, then the others, each kind in its order.
fn by_kind(plugins: &mut [Plugin]) {
    plugins.sort_by_key(|p| if p.fixed { 0 } else { 2 - u8::from(p.header.master) });
}

/// The list's place beside the index at `index` (`Launch Index.bin`: `Launch Plugins.txt`).
pub fn file_for(index: &Path) -> PathBuf {
    let name = index.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    index.with_file_name(name.replace(crate::session::INDEX, "Plugins.txt"))
}

/// Which plugins the installed game reads as they are.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reads {
    /// The newest header; None: any.
    header: Option<f32>,
    /// The form version of its own time; None: any.
    form: Option<u16>,
}

impl Reads {
    /// What the game `exe` reads, with the mods compiled into `index` over its folder.
    pub fn of(files: &PluginFiles, folder: &Path, exe: &str, index: &stroma_vfs::Index) -> Self {
        let version = || crate::desktop::exe_version(&folder.join(exe));
        Self::by(files, version, |path| folder.join(path).is_file() || index.files().any(|f| same_name(&f.path, path)))
    }

    fn by(files: &PluginFiles, version: impl Fn() -> Option<String>, has: impl Fn(&str) -> bool) -> Self {
        let number = |version: &str| version.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
        // (a version that can't be read refuses nothing)
        let refused = |newer: &&NewerHeader| {
            let is =
                version().and_then(|v| number(&v)).zip(number(&newer.since)).is_some_and(|(now, since)| now < since);
            is && !has(&newer.with)
        };
        let header = files.newer_header.as_ref().filter(refused).map(|newer| newer.version);
        Self { header, form: files.form }
    }
}

/// Writes the game's list for a start with the index at `index`, of the profile's `order`; what makes the game open it in
/// place of the user's, and what is wrong with the plugins, for the user. `exe`: the game's, in its folder.
///
/// # Errors
/// The game's folder can't be read, or the list written.
pub fn write(
    files: &PluginFiles,
    folder: &Path,
    order: &LoadOrder,
    (compiled, layers): (&stroma_vfs::Index, &[stroma_vfs::Layer]),
    (exe, index): (&str, &Path),
) -> Result<Written> {
    let plugins = arrange(files, folder, &order.plugins, found(files, folder, compiled, layers)?);
    let (text, left) = list(&plugins);
    let at = file_for(index);
    Given::forget(&at); // (what an earlier run was given says nothing about this list)
    files::write_atomic(&at, &text)?;
    let mut notes: Vec<String> = left
        .iter()
        .map(|name| format!("The game can't load {name}: its name has characters its list can't hold."))
        .collect();
    let (stop, others): (Vec<_>, Vec<_>) =
        troubles(&plugins, Reads::of(files, folder, exe, compiled)).into_iter().partition(|(_, t)| t.stops());
    notes.extend(stop.into_iter().map(|(name, t)| t.told(&name)));
    notes.extend(too_many(&plugins));
    let is_old = others.iter().any(|(_, t)| matches!(t, Trouble::OldForm { .. }));
    let told = is_old.then(|| OLD_FORMS.to_owned());
    let to = at.to_string_lossy().into_owned();
    let maps = crate::profile_folders::real(files.list)
        .iter()
        .map(|real| Mapping { from: real.to_string_lossy().into_owned(), to: to.clone(), file: true })
        .collect();
    Ok(Written { maps, notes, told })
}

/// What a launch says once of plugins made for the game before this one.
const OLD_FORMS: &str =
    "Some plugins were made for the old Skyrim and never converted. Most work, but parts of them may \
                         not. The Plugins view marks them.";

/// The game's list, written ([`write`]).
#[derive(Debug, Default)]
pub struct Written {
    /// What makes the game open it in place of the user's.
    pub maps: Vec<Mapping>,
    /// What is wrong with the plugins.
    pub notes: Vec<String>,
    /// What there is to know about them, once.
    pub told: Option<String>,
}

/// What is wrong with a plugin that is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Trouble {
    /// It needs plugins that aren't there: the game closes at its start.
    Missing { masters: Vec<String> },
    /// It needs plugins that are off: as if they weren't there.
    Off { masters: Vec<String> },
    /// It needs plugins that load after it.
    Late { masters: Vec<String> },
    /// Its file can't be read.
    Damaged { why: String },
    /// Its header is of a newer version of the game: this one can't load it.
    Newer { version: String },
    /// It was made for the game before this one, and not converted.
    OldForm { form: u16 },
}

impl Trouble {
    /// Whether the game can't start with it.
    fn stops(&self) -> bool {
        matches!(self, Self::Missing { .. } | Self::Off { .. } | Self::Damaged { .. } | Self::Newer { .. })
    }

    /// In words, for the plugin `name`.
    pub fn told(&self, name: &str) -> String {
        match self {
            Self::Missing { masters } => format!("{name} needs {}, which isn't there.", masters.join(", ")),
            Self::Off { masters } => format!("{name} needs {}, which is off.", masters.join(", ")),
            Self::Late { masters } => format!("{name} loads before {}, which it needs.", masters.join(", ")),
            Self::Damaged { why } => format!("{name} can't be read: {why}."),
            Self::Newer { version } => format!(
                "{name} is made for a newer version of the game (its header is {version}), which this one can't load. Update \
                 the game, or install Backported Extended ESL Support."
            ),
            Self::OldForm { form } => format!(
                "{name} was made for the old Skyrim and never converted (form {form}). Most of it may work; look for a \
                 version for Special Edition, or save it anew in the Creation Kit."
            ),
        }
    }
}

/// What is wrong with each of `plugins` that is on, the worst first; `reads`: what the installed game can.
pub fn troubles(plugins: &[Plugin], reads: Reads) -> Vec<(String, Trouble)> {
    let places: HashMap<String, usize> =
        plugins.iter().enumerate().map(|(at, p)| (name_key(&p.found.name), at)).collect();
    let mut troubles = Vec::new();
    for (at, plugin) in plugins.iter().enumerate().filter(|(_, p)| p.enabled) {
        let name = &plugin.found.name;
        if let Some(why) = &plugin.damaged {
            troubles.push((name.clone(), Trouble::Damaged { why: why.clone() }));
            continue;
        }
        let Header { version, form, .. } = plugin.header;
        if reads.header.is_some_and(|newer| version >= newer) {
            troubles.push((name.clone(), Trouble::Newer { version: format!("{version:.2}") }));
        }
        let (mut missing, mut off, mut late) = (Vec::new(), Vec::new(), Vec::new());
        for master in &plugin.header.masters {
            match places.get(&name_key(master)) {
                None => missing.push(master.clone()),
                Some(there) if !plugins[*there].enabled => off.push(master.clone()),
                Some(there) if *there > at && !plugin.fixed => late.push(master.clone()),
                Some(_) => {}
            }
        }
        let kinds = [
            (missing, (|masters| Trouble::Missing { masters }) as fn(_) -> _),
            (off, |masters| Trouble::Off { masters }),
            (late, |masters| Trouble::Late { masters }),
        ];
        troubles.extend(
            kinds.into_iter().filter(|(masters, _)| !masters.is_empty()).map(|(m, kind)| (name.clone(), kind(m))),
        );
        if !plugin.fixed && reads.form.is_some_and(|own| form < own) {
            troubles.push((name.clone(), Trouble::OldForm { form }));
        }
    }
    troubles
}

/// That more plugins are on than the game takes, for the user.
fn too_many(plugins: &[Plugin]) -> Option<String> {
    let (_, full, light) = numbers(plugins);
    let over = |on: usize, most: usize, kind: &str| {
        (on > most).then(|| format!("{on} {kind} plugins are on, and the game takes {most}"))
    };
    let over = [over(full, MAX_FULL, "full"), over(light, MAX_LIGHT, "light")];
    let over: Vec<String> = over.into_iter().flatten().collect();
    (!over.is_empty())
        .then(|| format!("{}. It can't start with them: turn some off in the Plugins view.", over.join("; ")))
}

/// Each plugin's number as the game gives it (`0A`, `FE 01C`; the first two digits of its forms' ids), None for one that is
/// off; and how many full and light ones are on.
pub fn numbers(plugins: &[Plugin]) -> (Vec<Option<String>>, usize, usize) {
    let (mut full, mut light) = (0, 0);
    let numbers = plugins
        .iter()
        .map(|p| {
            if !p.enabled {
                return None;
            }
            let (count, number) = if p.header.light {
                let number = format!("FE {light:03X}");
                (&mut light, number)
            } else {
                let number = format!("{full:02X}");
                (&mut full, number)
            };
            *count += 1;
            Some(number)
        })
        .collect();
    (numbers, full, light)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A plugin file's bytes.
    pub(crate) fn plugin(flags: u32, masters: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        let mut field = |kind: &[u8; 4], bytes: &[u8]| {
            data.extend_from_slice(kind);
            data.extend_from_slice(&u16::try_from(bytes.len()).unwrap().to_le_bytes());
            data.extend_from_slice(bytes);
        };
        field(b"HEDR", &[0; 12]);
        field(b"CNAM", b"Ren\xe9\0");
        for master in masters {
            field(b"MAST", &[master.as_bytes(), b"\0"].concat());
            field(b"DATA", &[0; 8]);
        }
        // (a field of 5 bytes whose size is in the one before it)
        field(b"XXXX", &5u32.to_le_bytes());
        data.extend_from_slice(b"ONAM\0\0hello");
        data.extend_from_slice(b"SNAM\x03\0Hi\0");
        let size = u32::try_from(data.len()).unwrap();
        [&b"TES4"[..], &size.to_le_bytes(), &flags.to_le_bytes(), &[0; 12], &data, b"GRUP and the rest"].concat()
    }

    pub(crate) fn files() -> PluginFiles {
        PluginFiles {
            folder: "Data".into(),
            endings: [".esm", ".esl", ".esp"].map(String::from).to_vec(),
            always: vec!["Game.esm".into()],
            always_listed: Some("Game.ccc".into()),
            list: r"%LOCALAPPDATA%\A Game\Plugins.txt",
            form: None,
            newer_header: None,
            masterlist: None,
            saves: None,
        }
    }

    #[test]
    fn a_plugin_moves_below_another_unless_that_needs_it() {
        let (dir, found) =
            game(&[("a.esp", 0, &[]), ("b.esp", 0, &["a.esp"]), ("c.esp", 0, &["b.esp"]), ("d.esp", 0, &[])]);
        let mut plugins = arrange(&files(), dir.path(), &[], found);
        let names = |plugins: &[Plugin]| {
            let of_mods = plugins.iter().filter(|p| !p.fixed).map(|p| p.found.name.clone());
            of_mods.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(names(&plugins), "a.esp b.esp c.esp d.esp");
        assert_eq!(cannot_follow(&plugins, "A.esp", "c.esp").unwrap(), "c.esp needs A.esp", "through b.esp");
        assert!(move_below(&mut plugins, "a.esp", "b.esp").is_err());
        assert!(cannot_follow(&plugins, "Game.esm", "d.esp").unwrap().contains("always loads"));
        let why = cannot_follow(&plugins, "b.esp", "d.esp").unwrap();
        assert_eq!(why, "c.esp needs b.esp and loads before d.esp");
        set_enabled(&mut plugins, &["c.esp".into()], false).unwrap();
        move_below(&mut plugins, "b.esp", "d.esp").unwrap();
        assert_eq!(names(&plugins), "a.esp c.esp d.esp b.esp", "one that is off needs nothing");
        move_below(&mut plugins, "b.esp", "a.esp").unwrap();
        assert_eq!(names(&plugins), "a.esp b.esp c.esp d.esp", "up as well");
    }

    /// A game with its own two plugins, and a mod for each of `mods` (its plugin's name, flags, masters).
    fn game(mods: &[(&str, u32, &[&str])]) -> (tempfile::TempDir, Vec<Found>) {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("Data");
        std::fs::create_dir(&data).unwrap();
        for own in ["Game.esm", "ccB.esl", "ccA.esl"] {
            std::fs::write(data.join(own), plugin(1, &[])).unwrap();
        }
        std::fs::write(dir.path().join("Game.ccc"), "ccB.esl\r\nccGone.esl\r\nccA.esl").unwrap();
        let mut layers = Vec::new();
        for (name, flags, masters) in mods {
            let of = dir.path().join("mods").join(name);
            std::fs::create_dir_all(of.join("Data")).unwrap();
            std::fs::write(of.join("Data").join(name), plugin(*flags, masters)).unwrap();
            std::fs::write(of.join("Data").join("readme.txt"), "").unwrap();
            layers.push(stroma_vfs::Layer {
                name: format!("Mod {name}"),
                dir: of,
                target: String::new(),
                skip: Vec::new(),
            });
        }
        let index = stroma_vfs::Index::compile(dir.path(), &layers).unwrap();
        let found = found(&files(), dir.path(), &index, &layers).unwrap();
        (dir, found)
    }

    fn shown(plugins: &[Plugin]) -> String {
        plugins
            .iter()
            .map(|p| format!("{}{}", if p.enabled { "*" } else { "" }, p.found.name))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn saved(names: &[(&str, bool)]) -> Vec<PluginEntry> {
        names.iter().map(|(name, enabled)| PluginEntry { name: (*name).into(), enabled: *enabled }).collect()
    }

    #[test]
    fn a_header_says_what_the_plugin_is_and_needs() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.esp");
        std::fs::write(&file, plugin(0x200, &["Game.esm", "B.esp"])).unwrap();
        let header = Header::read(&file).unwrap();
        assert!(header.light && !header.master);
        assert_eq!(header.masters, ["Game.esm", "B.esp"]);
        assert_eq!((header.author.as_str(), header.description.as_str()), ("René", "Hi"));
        // (the ending counts as the flags do)
        let light = dir.path().join("a.ESL");
        std::fs::copy(&file, &light).unwrap();
        assert!(Header::read(&light).unwrap().master);
        for broken in [&b"TES4"[..], b"not a plugin, but long enough to be one", &plugin(0, &["Game.esm"])[..60]] {
            std::fs::write(&file, broken).unwrap();
            assert!(Header::read(&file).is_err());
        }
    }

    #[test]
    fn the_games_own_come_first_then_masters_and_new_ones_last() {
        let (dir, found) = game(&[("a.esp", 0, &[]), ("b.esp", 0, &[]), ("m.esm", 1, &[]), ("n.esp", 1, &[])]);
        assert_eq!(found[3].owner.as_deref(), Some("Mod a.esp"));
        let arrange = |saved: &[PluginEntry]| arrange(&files(), dir.path(), saved, found.clone());
        assert_eq!(shown(&arrange(&[])), "*Game.esm *ccB.esl *ccA.esl *m.esm *n.esp *a.esp *b.esp");
        let order = saved(&[("B.esp", false), ("gone.esp", true), ("n.esp", true)]);
        let plugins = arrange(&order);
        assert_eq!(shown(&plugins), "*Game.esm *ccB.esl *ccA.esl *n.esp *m.esm b.esp *a.esp");
        // (saved again, the one that isn't there now keeps its place)
        let names: Vec<_> = entries(&order, &plugins).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["n.esp", "m.esm", "b.esp", "gone.esp", "a.esp"]);
        let (text, left) = list(&plugins);
        let text = String::from_utf8(text).unwrap();
        assert_eq!(text.split_once("\r\n").unwrap().1, "*n.esp\r\n*m.esm\r\nb.esp\r\n*a.esp\r\n");
        assert_eq!(left, [] as [String; 0]);
    }

    #[test]
    fn more_plugins_than_the_game_takes_are_told() {
        let (dir, found) = game(&[("a.esp", 0, &[]), ("light.esl", 0, &[])]);
        let plugins = arrange(&files(), dir.path(), &[], found);
        let is = |name: &str| plugins.iter().find(|p| p.found.name == name).unwrap().clone();
        let own = plugins.iter().filter(|p| !p.header.light).count() - 1;
        let with = |full: usize, light: usize| [vec![is("a.esp"); full], vec![is("light.esl"); light]].concat();
        assert_eq!((own, too_many(&with(MAX_FULL, MAX_LIGHT))), (1, None));
        let told = too_many(&with(MAX_FULL + 1, 1)).unwrap();
        assert_eq!(
            told,
            "255 full plugins are on, and the game takes 254. It can't start with them: turn some off in the Plugins view."
        );
        assert!(too_many(&with(300, 5000)).unwrap().contains("; 5000 light plugins are on, and the game takes 4096."));
        let mut off = with(MAX_FULL + 1, 0);
        off[0].enabled = false;
        assert_eq!(too_many(&off), None);
    }

    #[test]
    fn a_new_plugin_comes_before_those_that_need_it() {
        let (dir, found) = game(&[
            ("alpha.esp", 0, &["Game.esm", "Beta.esp"]),
            ("beta.esp", 0, &["omega.esp"]),
            ("omega.esp", 0, &[]),
            ("patch.esp", 0, &["alpha.esp", "omega.esp"]),
        ]);
        let arrange = |saved: &[PluginEntry]| shown(&arrange(&files(), dir.path(), saved, found.clone())[3..]);
        assert_eq!(arrange(&[]), "*omega.esp *beta.esp *alpha.esp *patch.esp");
        assert_eq!(
            arrange(&saved(&[("patch.esp", true), ("alpha.esp", false)])),
            "*omega.esp *patch.esp *beta.esp alpha.esp",
            "(what the user ordered stays)"
        );
    }

    #[test]
    fn plugins_move_together_and_masters_stay_before_the_others() {
        let (dir, found) = game(&[("a.esp", 0, &[]), ("b.esp", 0, &[]), ("c.esp", 0, &[]), ("m.esm", 1, &[])]);
        let mut plugins = arrange(&files(), dir.path(), &[], found);
        let names = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        let tail = |plugins: &[Plugin]| shown(&plugins[3..]);
        move_to(&mut plugins, &names(&["a.esp", "C.esp"]), Some("b.esp")).unwrap();
        assert_eq!(tail(&plugins), "*m.esm *a.esp *c.esp *b.esp");
        move_to(&mut plugins, &names(&["a.esp", "c.esp"]), Some("c.esp")).unwrap();
        assert_eq!(tail(&plugins), "*m.esm *a.esp *c.esp *b.esp", "(before itself: it stays)");
        move_to(&mut plugins, &names(&["a.esp"]), None).unwrap();
        assert_eq!(tail(&plugins), "*m.esm *c.esp *b.esp *a.esp");
        move_to(&mut plugins, &names(&["b.esp"]), Some("Game.esm")).unwrap();
        assert_eq!(tail(&plugins), "*m.esm *b.esp *c.esp *a.esp", "(no further than after the masters)");
        for (name, says) in [("Game.esm", "always loads it first"), ("gone.esp", "gone.esp")] {
            let e = move_to(&mut plugins, &names(&[name]), None).unwrap_err().to_string();
            assert!(e.contains(says), "{e}");
        }
        assert_eq!(plugins.len(), 7, "(a refused move loses nothing)");
        assert!(set_enabled(&mut plugins, &names(&["Game.esm"]), false).is_err());
        set_enabled(&mut plugins, &names(&["b.esp"]), false).unwrap();
        assert_eq!(tail(&plugins), "*m.esm b.esp *c.esp *a.esp");
    }

    #[test]
    fn what_a_tool_changes_in_the_list_is_taken_over() {
        let (dir, found) =
            game(&[("a.esp", 0, &[]), ("b.esp", 0, &[]), ("c.esp", 0, &[]), ("d.esp", 0, &[]), ("m.esm", 1, &[])]);
        let mut plugins = arrange(&files(), dir.path(), &[], found);
        let index = dir.path().join(crate::folder_dll::LAUNCH_INDEX);
        let (text, _) = list(&plugins);
        let run = |after: &str| {
            std::fs::write(file_for(&index), &text).unwrap();
            Given::note(&index, "Default").unwrap();
            std::fs::write(file_for(&index), after).unwrap();
            // (Stroma was closed and started again meanwhile)
            let given = Given::left(&index).unwrap();
            assert_eq!(given.profile, "Default");
            let changed = given.rewritten();
            if let Ok(Some(changed)) = &changed {
                let mut given = Given::left(&index).unwrap();
                assert_eq!(given.rewritten().unwrap().as_ref(), Some(changed), "until it is taken over");
                given.taken_over(&Rewritten { moved: 99, ..changed.clone() });
                assert_eq!(given.rewritten().unwrap().as_ref(), Some(changed), "(there is more by now)");
                given.taken_over(changed);
                assert_eq!(Given::left(&index).unwrap().rewritten().unwrap(), None, "taken over once");
            }
            given.done();
            assert!(Given::left(&index).is_none());
            changed
        };
        let same = String::from_utf8(text.clone()).unwrap();
        assert_eq!(run(&same).unwrap(), None);
        assert_eq!(run(&same.replace("# Written by Stroma", "# Written by a tool")).unwrap(), None);
        for gone in ["", "# nothing\r\n"] {
            assert!(run(gone).is_err(), "(cut short: no order)");
        }
        // (Skyrim's own writing: those that are off come first, which is no place given to them)
        let changed = run("c.esp\n*m.esm\n*a.esp\n*b.esp\n*d.esp\n").unwrap().unwrap();
        assert_eq!((changed.moved, changed.order.len(), changed.off.join(" ").as_str()), (0, 0, "c.esp"));
        let changed = run("c.esp\n*m.esm\n*b.esp\n*a.esp\n*d.esp\n").unwrap().unwrap();
        let mut others = plugins.clone();
        take_over(&mut others, &changed);
        assert_eq!(shown(&others), "*Game.esm *ccB.esl *ccA.esl *m.esm *b.esp *a.esp c.esp *d.esp");
        // (b isn't named, Game.esm is the game's own, new.esp isn't there)
        let changed = run("*Game.esm\n*D.esp\n*m.esm\n*new.esp\n*a.esp\nc.esp\n*D.esp\n").unwrap().unwrap();
        assert_eq!((changed.moved, changed.on.len(), changed.off.join(" ").as_str()), (1, 0, "c.esp"));
        take_over(&mut plugins, &changed);
        assert_eq!(shown(&plugins), "*Game.esm *ccB.esl *ccA.esl *m.esm *d.esp *b.esp *a.esp c.esp");
        assert!(run("m.esm\n").unwrap().unwrap().order.is_empty(), "(only turned off)");
    }

    #[test]
    fn what_is_wrong_is_found_and_only_for_those_on() {
        let (dir, found) = game(&[
            ("a.esp", 0, &["Game.esm", "b.esp", "gone.esp"]),
            ("b.esp", 0x200, &["off.esp"]),
            ("off.esp", 0, &["gone.esp"]),
        ]);
        let mut plugins =
            arrange(&files(), dir.path(), &saved(&[("a.esp", true), ("b.esp", true), ("off.esp", false)]), found);
        let masters = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(
            troubles(&plugins, Reads::default()),
            [
                ("a.esp".into(), Trouble::Missing { masters: masters(&["gone.esp"]) }),
                ("a.esp".into(), Trouble::Late { masters: masters(&["b.esp"]) }),
                ("b.esp".into(), Trouble::Off { masters: masters(&["off.esp"]) }),
            ]
        );
        let (numbers, full, light) = numbers(&plugins);
        let numbers: Vec<_> = numbers.iter().map(|n| n.as_deref().unwrap_or("-")).collect();
        assert_eq!(numbers, ["00", "FE 000", "FE 001", "01", "FE 002", "-"]);
        assert_eq!((full, light), (2, 3));
        plugins[3].damaged = Some("cut short".into());
        assert_eq!(troubles(&plugins, Reads::default())[0].1.told("a.esp"), "a.esp can't be read: cut short.");
    }

    #[test]
    fn plugins_of_another_version_of_the_game_are_told() {
        let (dir, found) = game(&[("new.esp", 0, &[]), ("old.esp", 0, &[]), ("own.esp", 0, &[])]);
        let mut plugins = arrange(&files(), dir.path(), &[], found);
        for p in &mut plugins {
            (p.header.version, p.header.form) = match &*p.found.name {
                "new.esp" => (1.71, 44),
                "old.esp" => (0.94, 43),
                _ => (1.7, 44),
            };
        }
        let newer = NewerHeader { version: 1.71, since: "1.6.1130".into(), with: r"Data\Reads.dll".into() };
        let its = PluginFiles { form: Some(44), newer_header: Some(newer), ..files() };
        let told = |version: &str, has: bool| {
            let reads = Reads::by(&its, || Some(version.to_owned()), |path| has && path == r"Data\Reads.dll");
            troubles(&plugins, reads).into_iter().map(|(name, _)| name).collect::<Vec<_>>()
        };
        assert_eq!(told("1.5.97.0", false), ["new.esp", "old.esp"]);
        assert_eq!(told("1.6.659.0", true), ["old.esp"], "a mod has it read them");
        assert_eq!(told("1.6.1130.0", false), ["old.esp"]);
        assert_eq!(told("1.7.104.0", false), ["old.esp"]);
        assert_eq!(told("?", false), ["old.esp"], "an unknown version refuses nothing");
        assert_eq!(troubles(&plugins, Reads::default()), []);
    }
}
