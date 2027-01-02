//! The vanilla check (#41): whether a Steam game's folder holds exactly what Steam installed, before Stroma runs it
//! modded (docs/ROADMAP.md, "A changed game folder is asked about, not refused").
//!
//! Steam keeps a record of every file of the installed build: the appmanifest names each installed depot's manifest
//! (`SteamApp::depots`), and `<Steam>\depotcache\<depot>_<manifest>.manifest` lists the files with their size and
//! SHA-1 ([`read_manifest`]). No account and no network: Steam's own record of this exact build.
//!
//! - [`check`]: every file compared. Changed (size or SHA-1), missing, or extra (on disk, in no installed depot).
//!   Quick mode hashes only the files whose size or modified time differ from the last check that found them
//!   unchanged ([`Verified`], this PC's record per game); a full check hashes all.
//! - [`Verified::accept`]: a folder that isn't, played as it is once the user said so (Play Anyway): from then on only
//!   what is new in it is told, and no launch is stopped.
//! - [`take_out`]: the files the user picked of those found, moved out of the game's folder into the game's folder in
//!   its library (`Found in Game Folder\<when>\`, their paths kept), to put back or make into a mod, or deleted for
//!   good; Steam's own repair (`steam://validate/<app id>`) then restores the changed and missing ones. The one time
//!   Stroma writes into a game's folder, and only when asked.
//!
//! Files Steam marks as the user's configuration may change; only that they exist is checked.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use sha1::{Digest as _, Sha1};

use super::steam::SteamApp;
use crate::error::{io, Error, Result};
use crate::files::{literal, name_key, Document};

/// The manifest's file list section (`ContentManifestPayload`), as `SteamKit` names it.
const PAYLOAD_MAGIC: u32 = 0x71F6_17D0;
/// What an error says isn't there when Steam has no list of the installed build's files ([`expected`]).
pub const RECORD: &str = "Steam's record of the installed files of";
/// The section after it (`ContentManifestMetadata`): whether the names are encrypted.
const METADATA_MAGIC: u32 = 0x1F48_12BE;

/// A file's flags in a manifest (`SteamKit`'s `EDepotFileFlag`).
mod flag {
    /// The user's configuration: may change.
    pub const USER_CONFIG: u32 = 1;
    /// The same, kept per version.
    pub const VERSIONED_USER_CONFIG: u32 = 2;
    /// A folder, not a file.
    pub const DIRECTORY: u32 = 64;
    /// A link to another file.
    pub const SYMLINK: u32 = 512;
}

/// One file of a depot's manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFile {
    /// Its path in the game's folder (`bin64\CrimsonDesert.exe`).
    pub path: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-1.
    pub sha1: [u8; 20],
    /// The user's configuration: only that it exists is checked.
    pub user_config: bool,
}

/// Reads a depot manifest as Steam keeps it in `depotcache\` (`path`, for errors): its files (folders and links left
/// out).
pub fn read_manifest(bytes: &[u8], path: &Path) -> Result<Vec<ManifestFile>> {
    let broken = |why: &str| Error::Parse { path: path.to_owned(), message: why.into() };
    let (magic, payload, rest) = section(bytes).ok_or_else(|| broken("too short"))?;
    if magic != PAYLOAD_MAGIC {
        return Err(broken("not a depot manifest"));
    }
    // (the names are plain in Steam's own cache; encrypted ones would need the depot's key)
    if let Some((METADATA_MAGIC, metadata, _)) = section(rest) {
        let encrypted = fields(metadata).any(|(field, value)| field == 4 && matches!(value, Field::Int(1)));
        if encrypted {
            return Err(broken("its file names are encrypted"));
        }
    }
    let mut files = Vec::new();
    for (field, value) in fields(payload) {
        let (1, Field::Bytes(mapping)) = (field, value) else { continue };
        let (mut path, mut size, mut flags, mut sha1) = (String::new(), 0, 0, None);
        for (field, value) in fields(mapping) {
            match (field, value) {
                (1, Field::Bytes(name)) => {
                    path = String::from_utf8_lossy(name).trim_end_matches('\0').replace('/', "\\");
                }
                (2, Field::Int(n)) => size = n,
                (3, Field::Int(n)) => flags = u32::try_from(n).unwrap_or_default(),
                (5, Field::Bytes(hash)) => sha1 = <[u8; 20]>::try_from(hash).ok(),
                _ => {}
            }
        }
        if flags & (flag::DIRECTORY | flag::SYMLINK) != 0 || path.is_empty() {
            continue;
        }
        let sha1 = sha1.ok_or_else(|| broken("a file without its SHA-1"))?;
        let user_config = flags & (flag::USER_CONFIG | flag::VERSIONED_USER_CONFIG) != 0;
        files.push(ManifestFile { path, size, sha1, user_config });
    }
    Ok(files)
}

/// A manifest section: its magic number, its bytes, and what follows it.
fn section(bytes: &[u8]) -> Option<(u32, &[u8], &[u8])> {
    let magic = u32::from_le_bytes(bytes.get(0..4)?.try_into().ok()?);
    let len = usize::try_from(u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?)).ok()?;
    let body = bytes.get(8..8 + len)?;
    Some((magic, body, &bytes[8 + len..]))
}

/// A protobuf field's value, as far as the manifest needs.
enum Field<'a> {
    Int(u64),
    Bytes(&'a [u8]),
    Other,
}

/// A protobuf message's fields, in order; stops at the first one it can't read.
fn fields(mut bytes: &[u8]) -> impl Iterator<Item = (u32, Field<'_>)> {
    std::iter::from_fn(move || {
        let key = varint(&mut bytes)?;
        let field = u32::try_from(key >> 3).ok()?;
        let value = match key & 7 {
            0 => Field::Int(varint(&mut bytes)?),
            1 => take(&mut bytes, 8).map(|_| Field::Other)?,
            2 => {
                let len = usize::try_from(varint(&mut bytes)?).ok()?;
                Field::Bytes(take(&mut bytes, len)?)
            }
            5 => take(&mut bytes, 4).map(|_| Field::Other)?,
            _ => return None,
        };
        Some((field, value))
    })
}

fn varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 0x7F) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = (bytes.get(..n)?, bytes.get(n..)?);
    *bytes = rest;
    Some(head)
}

/// Every file Steam installed for `app` (each installed depot's manifest from `steam`'s `depotcache\`), by
/// [`name_key`] of its path. An error when Steam has no record of the build here (its cache was cleared): Steam's own
/// Verify brings it back.
pub fn expected(steam: &Path, app: &SteamApp) -> Result<HashMap<String, ManifestFile>> {
    if app.depots.is_empty() {
        return Err(Error::not_found(RECORD, &app.name));
    }
    let mut all = HashMap::new();
    for (depot, manifest) in &app.depots {
        let path = steam.join("depotcache").join(format!("{depot}_{manifest}.manifest"));
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(Error::not_found(RECORD, &app.name));
            }
            Err(e) => return Err(io("read", &path)(e)),
        };
        for file in read_manifest(&bytes, &path)? {
            all.insert(name_key(&file.path), file);
        }
    }
    Ok(all)
}

/// How thorough a [`check`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Hash only what changed since the last check found it unchanged.
    Quick,
    /// Hash every file.
    Full,
}

/// What a [`check`] found (paths in the game's folder, sorted).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Steam's files that differ from what it installed.
    pub changed: Vec<String>,
    /// Steam's files that aren't there.
    pub missing: Vec<String>,
    /// Files that aren't Steam's.
    pub extra: Vec<String>,
    /// How many of Steam's files there are.
    pub checked: usize,
    /// Those of `extra` and `changed` that Vortex put there: its own Purge Mods takes them out.
    pub vortex: Vec<String>,
    /// Those of `extra` that do nothing by themselves: logs, and settings without a mod beside them.
    pub idle: Vec<String>,
    /// Those of `extra` that look like saves: a clean-up never deletes them.
    pub saves: Vec<String>,
}

/// Whether the file at `path` is a log, a crash's dump or a copy an editor left (`log`), or settings (`!log`).
fn is_kind(path: &str, log: bool) -> bool {
    let kinds: &[&str] = if log { &["log", "dmp", "mdmp", "bak"] } else { &["ini", "cfg"] };
    Path::new(path).extension().is_some_and(|e| kinds.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

/// Whether the file at `path` looks like a save, by its folder's name or its own.
pub fn is_save(path: &str) -> bool {
    const SAVES: [&str; 5] = ["sav", "save", "savegame", "ess", "fos"];
    let mut parts = path.split(['\\', '/']).rev();
    let name = parts.next().unwrap_or_default();
    let in_saves = |folder: &str| {
        let folder = folder.to_lowercase().replace([' ', '_', '-'], "");
        matches!(folder.as_str(), "save" | "saves" | "saved" | "savedata" | "savegame" | "savegames" | "savedgames")
    };
    parts.any(in_saves) || Path::new(name).extension().is_some_and(|e| SAVES.iter().any(|s| e.eq_ignore_ascii_case(s)))
}

impl Report {
    /// Whether the folder is as Steam installed it.
    pub fn is_vanilla(&self) -> bool {
        self.changed.is_empty() && self.missing.is_empty() && self.extra.is_empty()
    }

    /// Notes what is known of the files found, in the game's `folder`.
    pub fn sort_out(&mut self, folder: &Path) {
        let of_vortex = crate::other_managers::vortex::deployed(folder);
        let theirs = |path: &&String| {
            let key = name_key(path);
            of_vortex.contains(&key) || key.ends_with(".vortex_backup")
        };
        self.vortex = self.extra.iter().chain(&self.changed).filter(theirs).cloned().collect();
        self.saves = self.extra.iter().filter(|p| is_save(p)).cloned().collect();
        // (settings beside a mod's files are that mod's, and go where it goes)
        let dir = |p: &str| Path::new(p).parent().map(|d| name_key(&d.display().to_string()));
        let of_mods: HashSet<_> =
            self.extra.iter().filter(|p| !is_kind(p, true) && !is_kind(p, false)).map(|p| dir(p)).collect();
        let is_idle = |p: &&String| is_kind(p, true) || (is_kind(p, false) && !of_mods.contains(&dir(p)));
        self.idle = self.extra.iter().filter(|p| is_idle(p) && !is_save(p)).cloned().collect();
    }

    /// What an anti-cheat could take for a cheat when the game starts without mods: what was found but for missing files,
    /// saves, and what does nothing by itself.
    fn mods_left(&self) -> impl Iterator<Item = (&String, Kind)> {
        let harmless = |path: &String| self.idle.contains(path) || self.saves.contains(path);
        self.found().filter(move |(path, kind)| *kind != Kind::Missing && !harmless(path))
    }

    /// What was found, each path with what is up with it.
    fn found(&self) -> impl Iterator<Item = (&String, Kind)> {
        let of = |list, kind| <[String]>::iter(list).map(move |path| (path, kind));
        of(&self.extra, Kind::Extra).chain(of(&self.changed, Kind::Changed)).chain(of(&self.missing, Kind::Missing))
    }
}

/// What is up with a file a [`check`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// It isn't Steam's.
    Extra,
    /// It differs from what Steam installed.
    Changed,
    /// It is Steam's, and not there.
    Missing,
}

/// This PC's record of a game's files the last check found unchanged: each one's size and modified time, so a quick
/// check hashes only what changed since (`User\Verified\<app id>.toml`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Verified {
    /// The build these files are of: another build (a game update) starts over.
    pub build: Option<String>,
    /// Path (as [`name_key`]) to `[size, modified]`, modified in seconds since 1970.
    pub files: BTreeMap<String, (u64, u64)>,
    /// The same for the files it read and found changed, so a folder played as it is isn't read at each launch.
    pub changed: BTreeMap<String, (u64, u64)>,
    /// What wasn't as Steam installed it when the user played the game anyway, as of its last launch; empty: never, or
    /// the folder was clean since. Kept over the game's updates.
    pub accepted: BTreeMap<String, Kind>,
    /// What could be a mod's in the folder when the user played without mods anyway. Apart from `accepted`: a yes for a
    /// start with mods says nothing about one that is meant to be safe online.
    pub accepted_without_mods: BTreeMap<String, Kind>,
    /// The build Steam had no record of, which the user was told.
    pub unrecorded: Option<String>,
}

impl Verified {
    /// The record for `build`: another build's files are read anew.
    pub fn of_build(self, build: Option<&String>) -> Self {
        if self.build.as_ref() == build {
            return self;
        }
        Self {
            build: build.cloned(),
            accepted: self.accepted,
            accepted_without_mods: self.accepted_without_mods,
            ..Self::default()
        }
    }

    /// Whether a game whose folder is as `report` says may start: it is clean, or was played as it was before, or the
    /// user says so now (`anyway`). Answers what is new since the last time, which the user is told then (nothing when
    /// they were just shown it); None: they are asked first.
    pub fn accept(&mut self, report: &Report, anyway: bool) -> Option<Vec<String>> {
        if !report.is_vanilla() && self.accepted.is_empty() && !anyway {
            return None;
        }
        let is_new = |(path, kind): &(&String, Kind)| !anyway && self.accepted.get(&name_key(path)) != Some(kind);
        let new = report.found().filter(is_new).map(|(path, _)| path.clone()).collect();
        self.accepted = report.found().map(|(path, kind)| (name_key(path), kind)).collect();
        Some(new)
    }

    /// Whether a game whose folder is as `report` says may start without mods: nothing in it could be a mod's but what
    /// the user played with that way before, or they say so now (`anyway`). Err: what is new, which they are asked about.
    pub fn accept_without_mods(&mut self, report: &Report, anyway: bool) -> std::result::Result<(), Vec<String>> {
        let is_new = |(path, kind): &(&String, Kind)| self.accepted_without_mods.get(&name_key(path)) != Some(kind);
        let new: Vec<_> = report.mods_left().filter(is_new).map(|(path, _)| path.clone()).collect();
        if !new.is_empty() && !anyway {
            return Err(new);
        }
        self.accepted_without_mods = report.mods_left().map(|(path, kind)| (name_key(path), kind)).collect();
        Ok(())
    }
}

impl Document for Verified {
    const HEADER: &'static str =
        "The files of this game that Stroma's last vanilla check found as Steam installed them,
with each one's size and modified time: a later check only reads the files that changed since. Safe to delete (the
next check reads every file).";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("build", "The game's build these are of."),
        ("files", "Each file: [size in bytes, modified time in seconds since 1970]."),
        ("changed", "The same for the files that weren't as Steam installed them."),
        ("accepted", "What wasn't as Steam installed it when you played the game anyway: only new ones are told."),
        ("accepted-without-mods", "The same for Play Without Mods: you are asked again when there is a new one."),
        ("unrecorded", "The build Steam had no list of files for, which you were told."),
    ];
}

/// Compares the game's `folder` with Steam's `expected` files. `verified` is this PC's record (updated with what was
/// found unchanged, also when cancelled: the next check reads only the rest); `progress` is told the bytes hashed so
/// far and the bytes to hash. None: `cancel` was set.
pub fn check(
    folder: &Path,
    expected: &HashMap<String, ManifestFile>,
    mode: Mode,
    verified: &mut Verified,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<Option<Report>> {
    let on_disk = walk(folder)?;
    let mut report = Report { checked: expected.len(), ..Report::default() };
    let mut to_hash = Vec::new();
    for (key, file) in expected {
        let Some((path, size, modified)) = on_disk.get(key) else {
            report.missing.push(file.path.clone());
            continue;
        };
        if file.user_config {
            continue;
        }
        if *size != file.size {
            report.changed.push(file.path.clone());
            verified.files.remove(key);
        } else if *size == 0 {
            // (an empty file has no SHA-1 in Steam's record, only zeros: its size is all there is to compare)
        } else if mode == Mode::Quick && verified.changed.get(key) == Some(&(*size, *modified)) {
            report.changed.push(file.path.clone());
        } else if mode == Mode::Full || verified.files.get(key) != Some(&(*size, *modified)) {
            to_hash.push((key, file, path, *size, *modified));
        }
    }
    report.extra =
        on_disk.iter().filter(|(k, _)| !expected.contains_key(*k)).map(|(_, (p, ..))| relative(folder, p)).collect();
    let total: u64 = to_hash.iter().map(|(_, _, _, size, _)| size).sum();
    let mut done = 0;
    progress(0, total);
    for (key, file, path, size, modified) in to_hash {
        let Some(sha1) = sha1_of(path, cancel, |n| progress(done + n, total))? else { return Ok(None) };
        if sha1 == file.sha1 {
            verified.files.insert(key.clone(), (size, modified));
            verified.changed.remove(key);
        } else {
            report.changed.push(file.path.clone());
            verified.files.remove(key);
            verified.changed.insert(key.clone(), (size, modified));
        }
        done += size;
    }
    for list in [&mut report.changed, &mut report.missing, &mut report.extra] {
        list.sort_by_key(|p| name_key(p));
    }
    Ok(Some(report))
}

/// Every file under `folder`: by [`name_key`] of its path inside it, its full path, size and modified time.
pub(crate) fn walk(folder: &Path) -> Result<HashMap<String, (PathBuf, u64, u64)>> {
    let found = crate::files::files_in(folder)?.into_iter();
    Ok(found
        .map(|(path, meta)| (name_key(&relative(folder, &path)), (path, meta.len(), crate::clock::modified(&meta))))
        .collect())
}

/// `path`'s path inside `folder` (`bin64\x.dll`).
fn relative(folder: &Path, path: &Path) -> String {
    path.strip_prefix(folder).unwrap_or(path).display().to_string()
}

impl ManifestFile {
    /// Whether the file at `path` is as Steam installed it.
    pub fn is_at(&self, path: &Path) -> bool {
        let has_size = std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == self.size);
        has_size && sha1_of(path, &AtomicBool::new(false), |_| {}).is_ok_and(|sum| sum == Some(self.sha1))
    }
}

/// A file's SHA-1; `read` is told the bytes read so far.
fn sha1_of(path: &Path, cancel: &AtomicBool, mut read: impl FnMut(u64)) -> Result<Option<[u8; 20]>> {
    let mut file = std::fs::File::open(path).map_err(io("read", path))?;
    let mut hasher = Sha1::new();
    let mut buffer = vec![0; 1 << 20];
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buffer).map_err(io("read", path))?;
        if n == 0 {
            break;
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        hasher.update(&buffer[..n]);
        total += n as u64;
        read(total);
    }
    Ok(Some(hasher.finalize().into()))
}

/// What [`take_out`] did.
#[derive(Debug, Default)]
pub struct Taken {
    /// The files no longer in the game's folder.
    pub files: Vec<String>,
    /// Those that couldn't be taken out, and why.
    pub failed: Vec<(String, String)>,
}

/// Takes the files at `paths` out of the game's `folder`: moved into `into`, each at its path inside the folder
/// (`into\bin64\x.ini`), or deleted for good (None). Folders left empty by it are removed. One that can't be taken out
/// (a program has it open) is named and stays whole; the others go on.
pub fn take_out(folder: &Path, paths: &[String], into: Option<&Path>) -> Taken {
    let mut taken = Taken::default();
    for path in paths {
        let from = folder.join(path);
        let gone = match into {
            Some(into) => move_file(&from, &into.join(path)),
            None => std::fs::remove_file(literal(&from)).map_err(io("delete", &from)),
        };
        if let Err(e) = gone {
            log::warn!("{}: {e}", from.display());
            taken.failed.push((path.clone(), e.to_string()));
            continue;
        }
        taken.files.push(path.clone());
        crate::files::remove_empty_parents(&from, folder);
    }
    taken
}

/// Moves a file; to another drive it is copied, then removed, and stays where it was when either fails.
pub fn move_file(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(io("create", parent))?;
    }
    let (source, target) = (literal(from), literal(to));
    if std::fs::rename(&source, &target).is_ok() {
        return Ok(());
    }
    let copied = std::fs::copy(&source, &target).map_err(io("copy", from));
    let moved = copied.and_then(|_| std::fs::remove_file(&source).map_err(io("remove", from)));
    if moved.is_err() {
        let _ = std::fs::remove_file(&target); // (half a file, or one that is still in the game's folder)
    }
    moved
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A protobuf varint.
    fn v(mut n: u64, out: &mut Vec<u8>) {
        while n >= 0x80 {
            out.push(u8::try_from(n & 0x7F).unwrap() | 0x80);
            n >>= 7;
        }
        out.push(u8::try_from(n).unwrap());
    }

    /// A manifest with `files` (path, content, flags) as Steam keeps one.
    pub(crate) fn manifest(files: &[(&str, &[u8], u32)]) -> Vec<u8> {
        let mut payload = Vec::new();
        for (path, content, flags) in files {
            let mut m = Vec::new();
            m.push(0x0A);
            v(path.len() as u64, &mut m);
            m.extend_from_slice(path.as_bytes());
            m.push(0x10);
            v(content.len() as u64, &mut m);
            m.push(0x18);
            v(u64::from(*flags), &mut m);
            m.push(0x2A);
            m.push(20);
            // (as Steam writes them: an empty file's is zeros)
            let sha1 = if content.is_empty() { [0; 20] } else { Sha1::digest(content).into() };
            m.extend_from_slice(&sha1);
            payload.push(0x0A);
            v(m.len() as u64, &mut payload);
            payload.extend(m);
        }
        let mut out = PAYLOAD_MAGIC.to_le_bytes().to_vec();
        out.extend(u32::try_from(payload.len()).unwrap().to_le_bytes());
        out.extend(payload);
        out
    }

    #[test]
    fn reads_a_manifest_leaving_out_folders() {
        let bytes = manifest(&[("bin64/a.dll", b"aa", 0), ("bin64", b"", flag::DIRECTORY), ("cfg.ini", b"c", 1)]);
        let files = read_manifest(&bytes, Path::new("m")).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!((files[0].path.as_str(), files[0].size), (r"bin64\a.dll", 2));
        assert!(files[1].user_config);
        assert!(read_manifest(b"nope", Path::new("m")).is_err());
    }

    #[test]
    fn finds_changed_missing_and_extra_files_and_moves_them_out() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        let write = |p: &str, c: &str| {
            let p = game.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, c).unwrap();
        };
        write(r"bin64\a.dll", "aa");
        write(r"bin64\b.dll", "XX"); // (same size, other content)
        write(r"bin64\mod.asi", "m");
        write(r"mods\.stub", "");
        write(r"cfg.ini", "edited by the user");
        let files = read_manifest(
            &manifest(&[
                ("bin64\\a.dll", b"aa", 0),
                ("bin64\\b.dll", b"bb", 0),
                ("data\\c.paz", b"cc", 0),
                ("mods\\.stub", b"", 0),
                ("cfg.ini", b"c", flag::USER_CONFIG),
            ]),
            Path::new("m"),
        )
        .unwrap();
        let expected: HashMap<_, _> = files.into_iter().map(|f| (name_key(&f.path), f)).collect();
        let mut verified = Verified::default();
        let go = AtomicBool::new(false);
        let report = check(&game, &expected, Mode::Quick, &mut verified, &go, |_, _| {}).unwrap().unwrap();
        assert_eq!(report.changed, [r"bin64\b.dll"]);
        assert_eq!(report.missing, [r"data\c.paz"]);
        assert_eq!(report.extra, [r"bin64\mod.asi"]);
        assert_eq!(report.checked, 5);
        assert!(verified.files.contains_key(&name_key(r"bin64\a.dll")), "(unchanged: recorded)");

        // (a quick check again hashes only what changed since; a full one hashes all)
        let mut hashed = 0;
        check(&game, &expected, Mode::Quick, &mut verified, &go, |_, total| hashed = total).unwrap();
        assert_eq!(hashed, 0, "(b.dll is known to be changed)");
        write(r"bin64\b.dll", "bb");
        verified.changed.insert(name_key(r"bin64\b.dll"), (2, 0));
        let mended = check(&game, &expected, Mode::Quick, &mut verified, &go, |_, _| {}).unwrap().unwrap();
        assert!(mended.changed.is_empty() && verified.changed.is_empty(), "(another time: read again)");
        write(r"bin64\b.dll", "XX");
        check(&game, &expected, Mode::Full, &mut verified, &go, |_, total| hashed = total).unwrap();
        assert_eq!(hashed, 4);
        let stop = AtomicBool::new(true);
        assert_eq!(check(&game, &expected, Mode::Full, &mut verified, &stop, |_, _| {}).unwrap(), None, "cancelled");

        let out = tmp.path().join("Found");
        let found = [report.extra.clone(), report.changed.clone()].concat();
        assert_eq!(take_out(&game, &found, Some(&out)).files.len(), 2);
        assert!(out.join(r"bin64\mod.asi").is_file() && out.join(r"bin64\b.dll").is_file());
        assert!(!game.join(r"bin64\mod.asi").exists() && game.join(r"bin64\a.dll").is_file());

        // (a name that means a device anywhere but in a literal path)
        std::fs::write(literal(&game.join("nul")), "").unwrap();
        let report = Report { extra: vec!["nul".into()], ..Report::default() };
        assert_eq!(take_out(&game, &report.extra, Some(&out)).files, ["nul"]);
        assert!(std::fs::metadata(literal(&game.join("nul"))).is_err());
        std::fs::remove_file(literal(&out.join("nul"))).expect("(moved there)");
    }

    #[test]
    fn a_file_that_cant_go_is_named_and_the_others_go() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        crate::testing::touch(&game, &["mods\\a.asi", "b.dll"]);
        let paths = ["gone.txt", "mods\\a.asi", "b.dll"].map(str::to_owned);
        let taken = take_out(&game, &paths, None);
        assert_eq!((taken.files.len(), taken.failed[0].0.as_str()), (2, "gone.txt"));
        assert!(game.is_dir() && !game.join("mods").exists(), "its empty folder went too, the game's own stayed");
    }

    #[test]
    fn what_is_found_is_told_apart() {
        let tmp = tempfile::tempdir().unwrap();
        let list = r#"{"files":[{"relPath":"mods\\v.archive","target":""},{"relPath":"0.paz","target":"data"}]}"#;
        crate::testing::files(tmp.path(), &[("vortex.deployment.json", list)]);
        let extra = [
            "Mods\\V.archive",
            "bin\\a.asi",
            "bin\\a.ini",
            "bin\\x.log",
            "cfg\\b.ini",
            "Save Games\\1.ini",
            "slot.sav",
            "fix\\savegame-fix.dll",
        ];
        let paths = |list: &[&str]| list.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
        let mut report = Report { extra: paths(&extra), changed: paths(&["data\\0.paz"]), ..Report::default() };
        report.sort_out(tmp.path());
        assert_eq!(report.vortex, ["Mods\\V.archive", "data\\0.paz"]);
        assert_eq!(report.idle, ["bin\\x.log", "cfg\\b.ini"], "a mod's own settings go with it");
        assert_eq!(report.saves, ["Save Games\\1.ini", "slot.sav"]);
    }

    /// A folder that isn't as Steam installed it is asked about once; from then on only what is new is told.
    #[test]
    fn a_modded_folder_is_asked_about_once() {
        let paths = |list: &[&str]| list.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
        let of = |extra: &[&str], changed: &[&str]| Report {
            extra: paths(extra),
            changed: paths(changed),
            ..Report::default()
        };
        let mut verified = Verified { build: Some("1".into()), ..Verified::default() };
        assert_eq!(verified.accept(&of(&[], &[]), false), Some(Vec::new()), "clean");
        let modded = of(&["dxgi.dll"], &["a.paz"]);
        assert_eq!(verified.accept(&modded, false), None, "asked first");
        assert_eq!(verified.accept(&modded, false), None, "asked again: they didn't say yes");
        assert_eq!(verified.accept(&modded, true), Some(Vec::new()), "they saw what there is");
        assert_eq!(verified.accept(&modded, false), Some(Vec::new()));
        let more = of(&["DXGI.dll", "a.paz", "new.ini"], &[]);
        assert_eq!(
            verified.accept(&more, false),
            Some(paths(&["a.paz", "new.ini"])),
            "new, or another way than before"
        );
        assert_eq!(verified.accept(&more, false), Some(Vec::new()), "told once");

        let mut verified = verified.of_build(Some(&"2".into()));
        assert_eq!(verified.accept(&more, false), Some(Vec::new()), "kept over an update");
        assert_eq!(verified.accept(&of(&[], &[]), false), Some(Vec::new()));
        assert_eq!(verified.accept(&modded, false), None, "clean since: asked again");
    }

    #[test]
    fn a_start_without_mods_asks_about_each_new_file() {
        let paths = |list: &[&str]| list.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
        let of = |extra: &[&str]| Report { extra: paths(extra), ..Report::default() };
        let mut verified = Verified::default();
        let harmless = Report {
            extra: paths(&["game.log", r"saves\1.sav"]),
            idle: paths(&["game.log"]),
            saves: paths(&[r"saves\1.sav"]),
            missing: paths(&["intro.bik"]),
            ..Report::default()
        };
        assert_eq!(verified.accept_without_mods(&harmless, false), Ok(()), "nothing that could be a mod");

        let modded = of(&["dxgi.dll"]);
        verified.accept(&modded, true).expect("played with mods");
        assert_eq!(verified.accept_without_mods(&modded, false), Err(paths(&["dxgi.dll"])), "a yes of its own");
        assert_eq!(verified.accept_without_mods(&modded, true), Ok(()));
        let mut verified = verified.of_build(Some(&"2".into()));
        assert_eq!(verified.accept_without_mods(&of(&["DXGI.dll"]), false), Ok(()), "asked once, also after an update");
        let more = of(&["dxgi.dll", "dinput8.dll"]);
        assert_eq!(verified.accept_without_mods(&more, false), Err(paths(&["dinput8.dll"])), "the new one is named");
        let changed = Report { changed: paths(&["dxgi.dll"]), ..Report::default() };
        assert_eq!(
            verified.accept_without_mods(&changed, false),
            Err(paths(&["dxgi.dll"])),
            "changed is another matter"
        );
        assert_eq!(verified.accept_without_mods(&of(&[]), false), Ok(()));
        assert!(verified.accept_without_mods(&modded, false).is_err(), "gone since: asked again");
    }
}
