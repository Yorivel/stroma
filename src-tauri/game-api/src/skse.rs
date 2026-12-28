//! Which of Skyrim's script extender (SKSE64), its plugins and Address Library's files don't work with the installed
//! version of the game ([`GamePlugin::unfit`](crate::GamePlugin::unfit)).
//!
//! The rules are those of SKSE's own check, which leaves such a plugin out when the game starts (`PluginManager.cpp` in the
//! sources of SKSE64 2.3.1 for 1.7.104 and 2.0.20 for 1.5.97). A mod is only named where they are sure: what can't be read,
//! or which SKSE could still refuse for a reason of its own, isn't.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::{ModCopy, ModFile, PageFile, Unfit};

/// A version of the game: 1.7.104.
type Version = (u32, u32, u32);

/// From here on SKSE reads what a plugin says of itself (`SKSEPlugin_Version`) instead of asking it (`SKSEPlugin_Query`).
const VERSION_DATA: Version = (1, 6, 0);
/// From here on the game's own data has another layout.
const NEW_LAYOUT: Version = (1, 6, 629);
/// From here on Address Library's files are written in another way.
const NEW_LIBRARY: Version = (1, 7, 99);
/// The build times (seconds since 1970) of plugins that can't read those files, unless they say so: older or newer ones
/// aren't times at all. SKSE's own numbers.
const OLD_LIBRARY_BUILDS: std::ops::Range<u32> = 520_128_000..1_748_217_600;

/// What `SKSEPlugin_Version` points to: this many bytes, with what is read of them at these places.
const DATA_SIZE: usize = 848;
const NAME: usize = 8;
const INDEPENDENCE_EX: usize = 772;
const INDEPENDENCE: usize = 776;
const VERSIONS: std::ops::Range<usize> = 780..844;

/// Its flags: it goes by Address Library, looks for its places by itself, knows the new layout.
const BY_LIBRARY: u32 = 1;
const BY_SIGNATURES: u32 = 2;
const KNOWS_NEW_LAYOUT: u32 = 4;
/// Its further flags: it uses none of the game's own data, reads the new Address Library.
const NO_LAYOUT: u32 = 1;
const READS_NEW_LIBRARY: u32 = 2;

/// SKSE, as a game's file describes it (`[script-extender]`).
#[derive(Debug)]
pub(crate) struct Extender {
    /// The folder its plugins are in.
    pub plugins: String,
    /// Its page on Nexus Mods, and Address Library's.
    pub page: Option<u64>,
    pub library_page: Option<u64>,
}

impl Extender {
    /// Which of a page's `files` is for `version` ([`GamePlugin::file_for`](crate::GamePlugin::file_for)). SKSE's each name
    /// the one version they are for. Address Library's main file has those of all versions up to the one it names.
    pub fn file_for(&self, page: u64, version: &str, files: &[PageFile]) -> Option<usize> {
        let now = parse(version, '.')?;
        if self.page == Some(page) {
            files.iter().position(|file| versions_in(file).any(|of| of == now))
        } else if self.library_page == Some(page) {
            files.iter().position(|file| file.main && versions_in(file).max().is_none_or(|newest| newest >= now))
        } else {
            None
        }
    }

    /// The mods' `files` that don't work with `version` of the game in `game`.
    pub fn unfit(&self, game: &Path, version: &str, files: &[ModFile]) -> Vec<Unfit> {
        let plugins = &self.plugins;
        let Some(now) = parse(version, '.') else { return Vec::new() };
        // (its plugins are judged beside a wrong SKSE too: the right one won't load them either)
        let (is_there, extender) = match extender(game, now, files) {
            Ok(()) => (true, None),
            Err(wrong) => (wrong.is_some(), wrong.map(|w| Unfit { page: self.page, ..w })),
        };
        let in_plugins = |path: &str| {
            let (folder, name) = path.rsplit_once('\\')?;
            folder.eq_ignore_ascii_case(plugins).then(|| name.to_ascii_lowercase())
        };
        let mut unfit = Vec::new();
        let mut need_library = Vec::new();
        let mut need_extender = Vec::new();
        // (Address Library's files among the mods: the version each is for)
        let mut libraries: BTreeMap<Version, &ModCopy> = BTreeMap::new();
        for file in files {
            let (Some(name), Some(copy)) = (in_plugins(file.path), file.copies.last()) else { continue };
            if let Some(of) = library_version(&name) {
                libraries.insert(of, copy);
            } else if name.rsplit('.').next() == Some("dll") {
                let shown = file.path.rsplit('\\').next().unwrap_or(file.path);
                let Some(plugin) = Plugin::read(&copy.source) else { continue };
                need_extender.push(shown);
                match plugin.fits(now) {
                    Fit::Not(why) => {
                        unfit.push(Unfit { order: Some(copy.order), file: shown.to_owned(), why, ..Unfit::default() });
                    }
                    Fit::ByLibrary => need_library.push(shown),
                    Fit::Yes => {}
                }
            }
        }
        let library = library_file(now);
        if !libraries.contains_key(&now) && !game.join(plugins).join(&library).is_file() {
            // (an older plugin doesn't say that it needs it; that the mod is there does)
            let needed = needed_by(&need_library);
            let shown = shown(now);
            if let Some((_, copy)) = libraries.last_key_value() {
                let why = format!("has no file for {shown} ({library})");
                unfit.insert(
                    0,
                    Unfit {
                        order: Some(copy.order),
                        file: "Address Library".into(),
                        why,
                        needed,
                        page: self.library_page,
                    },
                );
            } else if !need_library.is_empty() {
                unfit.insert(0, missing("Address Library", needed, self.library_page));
            }
        }
        if !is_there && !need_extender.is_empty() {
            unfit.insert(0, missing("SKSE", needed_by(&need_extender), self.page));
        }
        extender.into_iter().chain(unfit).collect()
    }
}

/// The game's versions that a page's file names (all are 1.something).
fn versions_in<'a>(file: &PageFile<'a>) -> impl Iterator<Item = Version> + use<'a> {
    let parts = |text: &'a str| text.split(|c: char| !c.is_ascii_digit() && c != '.');
    parts(file.name).chain(parts(file.about)).filter_map(|n| parse(n.trim_matches('.'), '.')).filter(|of| of.0 == 1)
}

/// What none of the mods brings, and which of them need it.
fn missing(what: &str, needed: String, page: Option<u64>) -> Unfit {
    Unfit { order: None, file: what.to_owned(), why: "isn't among the mods".to_owned(), needed, page }
}

/// The plugins that need something, in words that go on from what is wrong with it.
fn needed_by(plugins: &[&str]) -> String {
    match plugins {
        [] => String::new(),
        [one] => format!(", and {one} needs it"),
        some => format!(", and {} plugins need it: {}", some.len(), list(some)),
    }
}

/// Whether SKSE itself is there for version `now`: `Err` with what is there instead, or with nothing when there is none.
fn extender(game: &Path, now: Version, files: &[ModFile]) -> Result<(), Option<Unfit>> {
    let of_mods = files.iter().filter_map(|f| Some((f.path.to_owned(), f.copies.last()?.order)));
    let in_folder = std::fs::read_dir(game).into_iter().flatten().flatten();
    let in_folder = in_folder.map(|e| (e.file_name().to_string_lossy().into_owned(), None));
    let found = of_mods.map(|(path, order)| (path, Some(order))).chain(in_folder);
    let found: Vec<_> = found.filter_map(|(path, order)| Some((extender_version(&path)?, path, order))).collect();
    if found.iter().any(|(of, ..)| *of == now) {
        return Ok(());
    }
    let newest = found.into_iter().max_by_key(|(of, _, order)| (order.is_some(), *of));
    Err(newest.map(|(of, file, order)| Unfit {
        order,
        file,
        why: format!("is SKSE for {}, so none of its plugins load", shown(of)),
        ..Unfit::default()
    }))
}

/// The game's version in the name of SKSE's own DLL (`skse64_1_7_104.dll`).
fn extender_version(path: &str) -> Option<Version> {
    let name = path.to_ascii_lowercase();
    parse(name.strip_prefix("skse64_")?.strip_suffix(".dll")?, '_')
}

/// The version one of Address Library's files is for (`versionlib-1-7-104-0.bin`), its name in lower case.
fn library_version(name: &str) -> Option<Version> {
    let (start, of) = name.strip_suffix(".bin")?.split_once('-')?;
    let of = parse(of, '-')?;
    // (each SKSE's plugins look for the one kind only)
    (start == if of >= VERSION_DATA { "versionlib" } else { "version" }).then_some(of)
}

/// The name of Address Library's file for version `of`.
fn library_file(of: Version) -> String {
    let start = if of >= VERSION_DATA { "versionlib" } else { "version" };
    format!("{start}-{}-{}-{}-0.bin", of.0, of.1, of.2)
}

/// A version written with `between` between its three or four numbers; the fourth is 0.
fn parse(text: &str, between: char) -> Option<Version> {
    let numbers: Vec<u32> = text.split(between).map(|n| n.parse().ok()).collect::<Option<_>>()?;
    match numbers[..] {
        [a, b, c] | [a, b, c, 0] => Some((a, b, c)),
        _ => None,
    }
}

fn shown((a, b, c): Version) -> String {
    format!("{a}.{b}.{c}")
}

/// `names` in words: "a, b and c", the first few of many.
fn list(names: &[impl AsRef<str>]) -> String {
    const MOST: usize = 5;
    let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    match &names[..] {
        [] => String::new(),
        [one] => (*one).to_owned(),
        _ if names.len() > MOST => format!("{} and {} more", names[..MOST].join(", "), names.len() - MOST),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// How a plugin goes with a version of the game.
#[derive(Debug, PartialEq, Eq)]
enum Fit {
    Yes,
    /// With Address Library's file for it.
    ByLibrary,
    /// It doesn't: why, in words for the user.
    Not(String),
}

/// What a DLL in SKSE's folder says of itself.
#[derive(Debug, Default)]
struct Plugin {
    /// It is for 64-bit programs.
    wide: bool,
    /// When it was built.
    built: u32,
    /// It can be asked (`SKSEPlugin_Query`).
    query: bool,
    /// What `SKSEPlugin_Version` points to.
    data: Option<Vec<u8>>,
}

impl Plugin {
    /// Reads the DLL at `path`. None: it isn't one of SKSE's, or can't be read.
    fn read(path: &Path) -> Option<Self> {
        let mut image = Image::open(path)?;
        let exports = image.exports("SKSEPlugin_")?;
        let has = |name: &str| exports.iter().find(|(n, _)| n == name).map(|(_, at)| *at);
        let query = has("SKSEPlugin_Query").is_some();
        let data = match has("SKSEPlugin_Version") {
            Some(at) => Some(image.read(at, DATA_SIZE)?),
            None => None,
        };
        (query || data.is_some()).then_some(Self { wide: image.wide, built: image.built, query, data })
    }

    fn fits(&self, now: Version) -> Fit {
        let not = |why: &str| Fit::Not(why.to_owned());
        if !self.wide {
            return not("is made for the older, 32-bit Skyrim");
        }
        if now < VERSION_DATA {
            return if self.query { Fit::Yes } else { not("is made for 1.6 and later") };
        }
        let Some(data) = &self.data else { return not("is made for 1.5.97 and earlier") };
        let number = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
        if number(0) == 0 || data[NAME] == 0 {
            return not("doesn't say which versions it is made for, so SKSE leaves it out");
        }
        let (flags, more) = (number(INDEPENDENCE), number(INDEPENDENCE_EX));
        if flags & !(BY_LIBRARY | BY_SIGNATURES | KNOWS_NEW_LAYOUT) != 0 {
            return not("is made for a newer SKSE");
        }
        // (packed: 1, 6, 1170 and the kind of store in one number; Steam's is 0)
        let packed = |(a, b, c): Version| a << 24 | b << 16 | c << 4;
        let mut listed: Vec<u32> = VERSIONS.step_by(4).map(number).take_while(|v| *v != 0).collect();
        let is_listed = listed.contains(&packed(now));
        let library = flags & BY_LIBRARY != 0;
        let mut any_version = flags & (BY_LIBRARY | BY_SIGNATURES) != 0;
        let mut why = None;
        let old_library = more & READS_NEW_LIBRARY == 0 && OLD_LIBRARY_BUILDS.contains(&self.built);
        if library && now >= NEW_LIBRARY && old_library {
            any_version = false;
            why = Some("is made for versions before 1.7.99");
        }
        if any_version && more & NO_LAYOUT == 0 {
            match (now >= NEW_LAYOUT, flags & KNOWS_NEW_LAYOUT != 0) {
                (true, false) => return not("is made for versions before 1.6.629"),
                (false, true) if !is_listed => return not("is made for 1.6.629 and later"),
                _ => {}
            }
        }
        if !any_version && !is_listed {
            listed.dedup_by_key(|v| *v >> 4);
            let listed: Vec<_> = listed.iter().map(|v| shown((v >> 24, (v >> 16) & 0xff, (v >> 4) & 0xfff))).collect();
            return match (why, &listed[..]) {
                (Some(why), _) => not(why),
                (None, []) => not("doesn't say which versions it is made for, so SKSE leaves it out"),
                (None, some) => Fit::Not(format!("is made for {}", list(some))),
            };
        }
        if library {
            Fit::ByLibrary
        } else {
            Fit::Yes
        }
    }
}

/// A DLL, read no further than needed: a profile can have hundreds.
struct Image {
    file: File,
    /// It is for 64-bit programs.
    wide: bool,
    /// Its build time.
    built: u32,
    /// Where its exports are once loaded, and their size.
    exports: (u32, u32),
    /// Its sections: where each is once loaded, its size then, where it is in the file, its size there.
    sections: Vec<[u32; 4]>,
}

impl Image {
    fn open(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let mut head = Vec::new();
        file.by_ref().take(4096).read_to_end(&mut head).ok()?;
        let start = usize::try_from(u32_at(&head, 0x3c)?).ok()?;
        if !head.starts_with(b"MZ") || head.get(start..start.checked_add(4)?)? != b"PE\0\0" {
            return None;
        }
        let coff = start + 4;
        let optional = coff + 20;
        // (the list of its tables, the exports' first, is 16 bytes further on in a 64-bit one)
        let tables = optional + if u16_at(&head, optional)? == 0x20b { 112 } else { 96 };
        let sections = optional + usize::from(u16_at(&head, coff + 16)?);
        let section = |at: usize| {
            let part = |to: usize| u32_at(&head, sections + at * 40 + to);
            Some([part(12)?, part(8)?, part(20)?, part(16)?])
        };
        Some(Self {
            wide: u16_at(&head, coff)? == 0x8664,
            built: u32_at(&head, coff + 4)?,
            exports: (u32_at(&head, tables)?, u32_at(&head, tables + 4)?),
            sections: (0..usize::from(u16_at(&head, coff + 2)?)).map(section).collect::<Option<_>>()?,
            file,
        })
    }

    /// The `size` bytes that are at `at` once it is loaded; those the file doesn't have are 0, as they are then.
    fn read(&mut self, at: u32, size: usize) -> Option<Vec<u8>> {
        let within = |s: &&[u32; 4]| at >= s[0] && at - s[0] < s[1].max(s[3]);
        let [start, _, in_file, length] = *self.sections.iter().find(within)?;
        let skip = at - start;
        let there = usize::try_from(length.saturating_sub(skip)).ok()?.min(size);
        let mut bytes = vec![0; size];
        self.file.seek(SeekFrom::Start(u64::from(in_file) + u64::from(skip))).ok()?;
        self.file.read_exact(&mut bytes[..there]).ok()?;
        Some(bytes)
    }

    /// Its exports whose names start with `start`, and where each is once loaded. None: it has none, or they can't be read.
    fn exports(&mut self, start: &str) -> Option<Vec<(String, u32)>> {
        /// More than any real DLL's.
        const MOST: u32 = 16 << 20;
        let (table, size) = self.exports;
        if size == 0 || size > MOST {
            return None;
        }
        let bytes = self.read(table, usize::try_from(size).ok()?)?;
        let inside = |at: u32| usize::try_from(at.checked_sub(table)?).ok();
        let names = usize::try_from(u32_at(&bytes, 24)?).ok()?;
        let [places, name_places, numbers] = [28, 32, 36].map(|at| u32_at(&bytes, at).and_then(inside));
        let (places, name_places, numbers) = (places?, name_places?, numbers?);
        let mut found = Vec::new();
        for at in 0..names {
            let name = bytes.get(inside(u32_at(&bytes, name_places + at * 4)?)?..)?;
            let name = &name[..name.iter().position(|b| *b == 0)?];
            if name.starts_with(start.as_bytes()) {
                let number = usize::from(u16_at(&bytes, numbers + at * 2)?);
                found.push((String::from_utf8_lossy(name).into_owned(), u32_at(&bytes, places + number * 4)?));
            }
        }
        Some(found)
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const NOW: Version = (1, 7, 104);
    const PLUGINS: &str = r"Data\SKSE\Plugins";

    fn known() -> Extender {
        Extender { plugins: PLUGINS.into(), page: Some(1), library_page: Some(2) }
    }

    /// A DLL's bytes with these exports, and the version data where it has `SKSEPlugin_Version`.
    fn dll(wide: bool, built: u32, names: &[&str], data: &[u8]) -> Vec<u8> {
        const AT: u32 = 0x1000;
        let n = u32::try_from(names.len()).unwrap();
        let mut table = vec![0; 40];
        let places = 40;
        let name_places = places + n * 4;
        let numbers = name_places + n * 4;
        for (at, value) in [(20, n), (24, n), (28, AT + places), (32, AT + name_places), (36, AT + numbers)] {
            table[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let text: Vec<u8> = names.iter().flat_map(|n| n.bytes().chain([0])).collect();
        let text_at = numbers + n * 2;
        let size = text_at + u32::try_from(text.len()).unwrap();
        (0..n).for_each(|_| table.extend((AT + size).to_le_bytes()));
        let mut at = AT + text_at;
        for name in names {
            table.extend(at.to_le_bytes());
            at += u32::try_from(name.len()).unwrap() + 1;
        }
        (0..n).for_each(|i| table.extend(u16::try_from(i).unwrap().to_le_bytes()));
        table.extend(text);
        table.extend(data);

        let mut file = vec![0; 0x200];
        file[..2].copy_from_slice(b"MZ");
        file[0x3c] = 0x40;
        file[0x40..0x44].copy_from_slice(b"PE\0\0");
        let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
        put(0x44, &if wide { 0x8664_u16 } else { 0x14c }.to_le_bytes());
        put(0x46, &1_u16.to_le_bytes());
        put(0x48, &built.to_le_bytes());
        let optional: u16 = if wide { 240 } else { 224 };
        put(0x54, &optional.to_le_bytes());
        put(0x58, &if wide { 0x20b_u16 } else { 0x10b }.to_le_bytes());
        let tables = 0x58 + if wide { 112 } else { 96 };
        put(tables, &AT.to_le_bytes());
        put(tables + 4, &size.to_le_bytes());
        let section = 0x58 + usize::from(optional);
        let raw = u32::try_from(table.len()).unwrap();
        // (larger once loaded than in the file: the rest is 0)
        for (at, value) in [(8, raw + 0x1000), (12, AT), (16, raw), (20, 0x200)] {
            put(section + at, &value.to_le_bytes());
        }
        file.extend(table);
        file
    }

    /// The version data with these flags and versions.
    fn data(flags: u32, more: u32, versions: &[Version]) -> Vec<u8> {
        let mut data = vec![0; DATA_SIZE];
        let mut put = |at: usize, value: u32| data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(0, 1);
        put(NAME, u32::from(b'x'));
        put(INDEPENDENCE_EX, more);
        put(INDEPENDENCE, flags);
        for (i, (a, b, c)) in versions.iter().enumerate() {
            put(VERSIONS.start + i * 4, a << 24 | b << 16 | c << 4);
        }
        data
    }

    fn fits(bytes: &[u8], now: Version) -> Option<Fit> {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("x.dll");
        std::fs::write(&path, bytes).unwrap();
        Plugin::read(&path).map(|plugin| plugin.fits(now))
    }

    fn not(why: &str) -> Fit {
        Fit::Not(why.to_owned())
    }

    const BEFORE: u32 = 1_700_000_000;
    const AFTER: u32 = 1_760_000_000;
    const BOTH: [&str; 2] = ["SKSEPlugin_Load", "SKSEPlugin_Version"];

    #[test]
    fn a_plugin_is_judged_as_skse_does() {
        let with = |built, flags, more, versions: &[Version]| dll(true, built, &BOTH, &data(flags, more, versions));
        let layout = "is made for versions before 1.6.629";
        let library = "is made for versions before 1.7.99";
        for (plugin, now, expected) in [
            (with(AFTER, 5, 2, &[]), NOW, Fit::ByLibrary),
            (with(BEFORE, 5, 2, &[]), NOW, Fit::ByLibrary),
            (with(AFTER, 5, 0, &[]), NOW, Fit::ByLibrary),
            (with(BEFORE, 5, 0, &[]), NOW, not(library)),
            (with(BEFORE, 5, 0, &[NOW]), NOW, Fit::ByLibrary),
            (with(BEFORE, 5, 0, &[]), (1, 6, 1170), Fit::ByLibrary),
            // (a made-up build time, as builds that always come out the same have)
            (with(0xf000_0000, 5, 0, &[]), NOW, Fit::ByLibrary),
            (with(AFTER, 1, 0, &[NOW]), NOW, not(layout)),
            (with(AFTER, 2, 0, &[]), NOW, not(layout)),
            (with(BEFORE, 2, 1, &[]), NOW, Fit::Yes),
            (with(BEFORE, 5, 0, &[]), (1, 6, 353), not("is made for 1.6.629 and later")),
            (with(BEFORE, 1, 0, &[]), (1, 6, 353), Fit::ByLibrary),
            (with(AFTER, 0, 0, &[NOW]), NOW, Fit::Yes),
            (with(AFTER, 0, 0, &[(1, 6, 640), (1, 6, 1170)]), NOW, not("is made for 1.6.640 and 1.6.1170")),
            (with(AFTER, 8, 0, &[NOW]), NOW, not("is made for a newer SKSE")),
        ] {
            assert_eq!(fits(&plugin, now), Some(expected), "{now:?}");
        }
        let nothing = Some(not("doesn't say which versions it is made for, so SKSE leaves it out"));
        assert_eq!(fits(&with(AFTER, 0, 0, &[]), NOW), nothing);
        assert_eq!(fits(&dll(true, AFTER, &BOTH, &[]), NOW), nothing, "its data is only there once loaded");
    }

    #[test]
    fn older_plugins_and_those_of_the_first_skyrim_dont_fit() {
        let old = ["SKSEPlugin_Load", "SKSEPlugin_Query"];
        let all = ["Other", "SKSEPlugin_Load", "SKSEPlugin_Query", "SKSEPlugin_Version"];
        let good = data(5, 2, &[]);
        assert_eq!(fits(&dll(true, BEFORE, &old, &[]), NOW), Some(not("is made for 1.5.97 and earlier")));
        assert_eq!(fits(&dll(true, BEFORE, &old, &[]), (1, 5, 97)), Some(Fit::Yes));
        assert_eq!(fits(&dll(true, BEFORE, &BOTH, &good), (1, 5, 97)), Some(not("is made for 1.6 and later")));
        assert_eq!(fits(&dll(true, BEFORE, &all, &good), (1, 5, 97)), Some(Fit::Yes));
        assert_eq!(fits(&dll(false, BEFORE, &old, &[]), NOW), Some(not("is made for the older, 32-bit Skyrim")));
        // (not SKSE's, or no DLL at all)
        assert_eq!(fits(&dll(true, BEFORE, &["Other"], &[]), NOW), None);
        assert_eq!(fits(b"MZ", NOW), None);
        assert_eq!(fits(b"", NOW), None);
        let whole = dll(true, AFTER, &BOTH, &good);
        for cut in [0x30, 0x60, 0x200, 0x210, whole.len() - 1] {
            assert_eq!(fits(&whole[..cut], NOW), None, "cut short at {cut}");
        }
    }

    #[test]
    fn what_doesnt_fit_is_named_with_its_mod() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        std::fs::create_dir(&game).unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let by_library = write("a.dll", &dll(true, AFTER, &BOTH, &data(5, 2, &[])));
        let old = write("b.dll", &dll(true, AFTER, &BOTH, &data(0, 0, &[(1, 6, 1170)])));
        let empty = write("empty", b"");
        let judge = |files: &[(usize, &str, &PathBuf)]| -> Vec<(Option<usize>, String)> {
            let copy = |order, source: &PathBuf| ModCopy { order, from: "", source: source.clone(), over: &[] };
            let files: Vec<ModFile> = files
                .iter()
                .map(|(order, path, source)| ModFile { path, copies: vec![copy(*order, source)] })
                .collect();
            known()
                .unfit(&game, "1.7.104.0", &files)
                .into_iter()
                .map(|u| (u.order, format!("{} {}", u.file, u.why + &u.needed)))
                .collect()
        };
        let skse = (0, "skse64_1_7_104.dll", &empty);
        let a = (1, r"data\skse\plugins\A.dll", &by_library);
        let b = (2, r"Data\SKSE\Plugins\B.dll", &old);
        let library = (3, r"Data\SKSE\Plugins\versionlib-1-7-104-0.bin", &empty);
        let of_old = (3, r"Data\SKSE\Plugins\versionlib-1-6-1170-0.bin", &empty);
        let of_se = (4, r"Data\SKSE\Plugins\version-1-5-97-0.bin", &empty);
        let deeper = (5, r"Data\SKSE\Plugins\More\B.dll", &old);

        let without = |needed: &str| (None, format!("SKSE isn't among the mods, and {needed}"));
        let steam_loader = (0, "skse64_steam_loader.dll", &empty);
        assert_eq!(judge(&[steam_loader, a, library]), [without("A.dll needs it")]);
        let both = without("2 plugins need it: A.dll and B.dll");
        assert_eq!(judge(&[a, b, library]), [both, (Some(2), "B.dll is made for 1.6.1170".to_owned())]);
        assert_eq!(judge(&[library, (1, r"Data\SKSE\Plugins\other.dll", &empty)]), [], "nothing there needs it");
        let no_match = (0, "skse64_1_6_1170.dll", &empty);
        let of_no_match = (Some(0), "skse64_1_6_1170.dll is SKSE for 1.6.1170, so none of its plugins load".to_owned());
        let b_told = (Some(2), "B.dll is made for 1.6.1170".to_owned());
        assert_eq!(judge(&[no_match, b, library]), [of_no_match, b_told.clone()]);
        assert_eq!(judge(&[skse, no_match, a, b, library, of_old, deeper]), std::slice::from_ref(&b_told));
        let gone = (None, "Address Library isn't among the mods, and A.dll needs it".to_owned());
        assert_eq!(judge(&[skse, a, b]), [gone, b_told]);
        let other = "Address Library has no file for 1.7.104 (versionlib-1-7-104-0.bin)";
        assert_eq!(judge(&[skse, a, of_old, of_se]), [(Some(3), format!("{other}, and A.dll needs it"))]);
        assert_eq!(judge(&[skse, of_se]), [(Some(4), other.to_owned())]);

        // (what lies in the game's own folder counts)
        std::fs::write(game.join("skse64_1_7_104.dll"), "").unwrap();
        std::fs::create_dir_all(game.join(PLUGINS)).unwrap();
        std::fs::write(game.join(PLUGINS).join("versionlib-1-7-104-0.bin"), "").unwrap();
        assert_eq!(judge(&[a]), []);
        assert_eq!(known().unfit(&game, "a version", &[]), []);
    }

    /// The two pages' own files, as they were on 2026-12-28.
    #[test]
    fn the_file_for_the_installed_version_is_known() {
        let file = |name, about, main| PageFile { name, about, main };
        let (steam, gog) = ("Skyrim Script Extender (SKSE64) Steam", "Skyrim Script Extender (SKSE64) GOG");
        let files = [
            file(steam, "Compatible with Skyrim Special Edition 1.7.104 from Steam", true),
            file(steam, "Compatible with Skyrim Special Edition 1.6.1170 from Steam", false),
            file(gog, "Compatible with Skyrim Special Edition 1.6.1179 from GOG.com", true),
            file(steam, "Compatible with Skyrim Special Edition 1.6.1170 from Steam", false),
            file("Skyrim Script Extender (SKSE64)", "", false),
        ];
        let of = |version| known().file_for(1, version, &files);
        assert_eq!([of("1.7.104.0"), of("1.6.1170.0"), of("1.6.1179")], [Some(0), Some(1), Some(2)], "the newest");
        assert_eq!([of("1.7.105.0"), of("1.6.117.0"), of("2.3")], [None; 3], "not a near one");

        let files = [
            file("Offsets 1 7 104 0", "ID to offset. For game version 1.7.104.0 (Steam) specifically.", false),
            file("Address Library All in One (1.7.104.0) v13", "This is for ALL game versions up to 1.7.104.0.", true),
            file("Address Library All in One (1.7.99.0) v12", "This is for all game versions up to 1.7.99.0.", false),
        ];
        let of = |version| known().file_for(2, version, &files);
        assert_eq!([of("1.7.104.0"), of("1.6.1170.0"), of("1.5.97.0")], [Some(1); 3]);
        assert_eq!(of("1.7.105.0"), None, "not out yet");
        assert_eq!(known().file_for(3, "1.7.104.0", &files), None, "another page");
    }

    #[test]
    fn many_names_are_cut_short() {
        assert_eq!(list(&["a"]), "a");
        assert_eq!(list(&["a", "b", "c"]), "a, b and c");
        assert_eq!(list(&["a", "b", "c", "d", "e", "f", "g"]), "a, b, c, d, e and 2 more");
    }

    /// Real plugins: `STROMA_SKSE_PLUGINS` is a folder of them, `STROMA_SKSE_VERSION` the game's version (1.7.104).
    #[test]
    #[ignore = "needs a folder of real plugins"]
    fn real_plugins() {
        let version = std::env::var("STROMA_SKSE_VERSION").unwrap_or_else(|_| "1.7.104".into());
        let now = parse(&version, '.').unwrap();
        let dir = std::env::var_os("STROMA_SKSE_PLUGINS").unwrap();
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let fit = Plugin::read(&entry.path()).map(|plugin| plugin.fits(now));
            println!("{}: {fit:?}", entry.file_name().to_string_lossy());
        }
    }
}
