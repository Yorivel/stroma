//! Installing a mod from an archive (#5), in two parts:
//!
//! 1. [`GameSetup::stage`]: the archive is unpacked into its own staging folder next to `Mods\` (same drive, so the
//!    finished mod moves into place whole), the folder its files start in found, and the game's plugin lays it out
//!    (`GamePlugin::prepare`: DMM's format for Crimson Desert). The result ([`Staged`]) knows the mod's name and facts.
//! 2. [`GameSetup::finish`]: `Mod.toml` written and the folder moved to `Mods\<name>\`. A staged mod that isn't
//!    finished (a question cancelled, an error) is removed with its staging folder.
//!
//! The archive itself stays where it is; `Mod.toml` records where it came from. Load orders pick the new folder up as
//! they read it: at the bottom, off (`LoadOrder::sync`).
//!
//! zip and 7z archives are unpacked by Stroma itself (the `zip` and `sevenz-rust2` crates), rar archives by 7-Zip
//! (fetched into `%APPDATA%\Stroma\Tools\`, `tools.rs`). A mod with parts (a DMM pack's modules, variants) is
//! installed whole, each part in its folder; which parts each profile uses is kept in its load order.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use stroma_game_api::GamePlugin;

use crate::error::{io, Error, Result};
use crate::files::{self, Document, FolderName};
use crate::library::mod_info::{self, ModInfo};
use crate::library::GameSetup;

/// The archive types Stroma installs (their extensions, lower case), for the file picker and dropped files.
pub const ARCHIVES: &[&str] = &["zip", "7z", "rar"];

/// An archive unpacked and prepared, waiting to go into `Mods\` ([`GameSetup::finish`]). Dropped unfinished, its
/// staging folder is removed.
#[derive(Debug)]
pub struct Staged {
    /// Its own staging folder.
    staging: PathBuf,
    /// Where the mod's files start in it.
    root: PathBuf,
    /// The archive.
    archive: PathBuf,
    /// The mod's title, when the archive names it (DMM's metadata).
    title: Option<String>,
    /// Its Nexus page's name, when known (it spells the archive's own name out: [`mod_name`]).
    pub page_name: Option<String>,
    /// What is known of the mod so far (`Mod.toml` to be).
    pub info: ModInfo,
}

impl Staged {
    /// Whether it is the version of the mod that is installed as `name`: the same file of its Nexus page, or the same
    /// archive.
    pub fn same_as(&self, installed: &ModInfo) -> bool {
        match (self.info.nexus_file_id, installed.nexus_file_id) {
            (Some(new), Some(old)) => new == old,
            _ => self.info.source.is_some() && self.info.source == installed.source,
        }
    }

    /// Where its files are until it is in place.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The mod's name: its title, else the archive's ([`mod_name`]).
    pub fn name(&self) -> Result<FolderName> {
        match self.title.as_deref().map(FolderName::new) {
            Some(Ok(name)) => Ok(name),
            _ => mod_name(&self.archive, self.page_name.as_deref()),
        }
    }

    /// Its title as the archive gives it, else its name.
    pub fn title(&self) -> String {
        self.title.clone().unwrap_or_else(|| self.name().map_or_default(String::from))
    }

    /// The archive it comes from.
    pub fn archive(&self) -> &Path {
        &self.archive
    }

    /// Puts a file of Stroma's next to where `Mod.toml` will be (the mod's picture).
    pub fn add_file(&self, name: &str, bytes: &[u8]) -> Result<()> {
        let path = self.root.join(name);
        std::fs::write(&path, bytes).map_err(io("write", &path))
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if self.staging.exists() {
            if let Err(e) = std::fs::remove_dir_all(&self.staging) {
                log::warn!("{}", io("clear", &self.staging)(e));
            }
        }
    }
}

/// Numbers staging folders apart within a run (several archives can be staged at once).
static STAGED: AtomicU64 = AtomicU64::new(0);

/// Whether Stroma can install `path` (by its extension).
pub fn is_archive(path: &Path) -> bool {
    extension(path).is_some_and(|e| ARCHIVES.contains(&e.as_str()))
}

/// What a file that isn't an archive Stroma installs gets told: ".zip, .7z and .rar archives".
pub fn archives_named() -> String {
    let named: Vec<String> = ARCHIVES.iter().map(|e| format!(".{e}")).collect();
    match named.split_last() {
        Some((last, [])) => format!("{last} archives"),
        Some((last, rest)) => format!("{} and {last} archives", rest.join(", ")),
        None => String::new(),
    }
}

/// Whether unpacking `path` takes 7-Zip (a rar archive).
pub fn needs_seven_zip(path: &Path) -> bool {
    extension(path).as_deref() == Some("rar")
}

fn extension(path: &Path) -> Option<String> {
    path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase)
}

/// The mod's name for an archive: its file name without the extension, what Nexus adds to a download's name (the
/// page's id, the version, the date, a key) and the version its author wrote in it; spelt as its Nexus page (`page`)
/// when that is the same name (`WaypointRoute 1.2.10 3931 ...` is "Waypoint Route"). A page's several files keep names
/// of their own.
pub fn mod_name(archive: &Path, page: Option<&str>) -> Result<FolderName> {
    let stem = archive.file_stem().map_or_default(|s| s.to_string_lossy().into_owned());
    let found = crate::nexus::lookup::offline(archive);
    let (own, version) = found.map_or((None, None), |f| (f.file_name, f.file_version));
    let name = without_version(own.as_deref().unwrap_or(&stem), version.as_deref());
    let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    page.filter(|page| letters(page) == letters(&name))
        .and_then(|page| FolderName::new(page).ok())
        .map_or_else(|| FolderName::new(&name).or_else(|_| FolderName::new(&stem)), Ok)
}

/// `name` without its file's `version`, wherever it stands, or a version at its end ("Cool Mod-1.0", "Cool Mod v1.2";
/// "for 6.00.01" is the game's, and stays).
fn without_version(name: &str, version: Option<&str>) -> String {
    fn number(word: &str) -> Option<&str> {
        let n = word.trim_start_matches(['v', 'V']);
        let dotted = n.contains('.') && n.split('.').all(|p| p.starts_with(|c: char| c.is_ascii_digit()));
        (dotted && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')).then(|| n.trim_end_matches(".0"))
    }
    let version = version.map(|v| v.trim_start_matches(['v', 'V']).trim_end_matches(".0"));
    let mut words: Vec<&str> =
        name.split_whitespace().filter(|w| number(w).is_none_or(|n| Some(n) != version)).collect();
    if let [.., before, last] = words[..] {
        if number(last).is_some() && !before.eq_ignore_ascii_case("for") {
            words.pop();
        }
    }
    let name = words.join(" ");
    match name.rsplit_once(['-', '_']) {
        Some((rest, end)) if number(end).is_some() && !rest.trim().is_empty() => rest.trim_end().to_owned(),
        _ => name.trim_end_matches([' ', '-', '_']).to_owned(),
    }
}

impl GameSetup {
    /// Whether a mod of that name is installed.
    pub fn has_mod(&self, name: &FolderName) -> bool {
        self.mods_dir().join(name).is_dir()
    }

    /// The installed mod that came from `staged`'s archive, or from another version of the same file of its Nexus page
    /// (whatever it is called by now).
    pub fn same_download(&self, staged: &Staged) -> Result<Option<FolderName>> {
        let own = |archive: &Path| mod_name(archive, None).ok().map(|n| files::name_key(&n));
        let name = own(&staged.archive);
        Ok(self.mod_names()?.into_iter().find(|installed| {
            let info = self.mod_info(installed);
            let Some(source) = info.source.as_deref().map(Path::new) else { return false };
            source.as_os_str().eq_ignore_ascii_case(&staged.archive)
                || info.nexus_id.is_some() && info.nexus_id == staged.info.nexus_id && own(source) == name
        }))
    }

    /// `name`, or the first of "<name> (2)", "<name> (3)", ... that no mod has yet (Keep Both).
    pub fn free_mod_name(&self, name: &FolderName) -> Result<FolderName> {
        if !self.has_mod(name) {
            return Ok(name.clone());
        }
        let mut n = 2;
        loop {
            let candidate = FolderName::new(&format!("{name} ({n})"))?;
            if !self.has_mod(&candidate) {
                return Ok(candidate);
            }
            n += 1;
        }
    }

    /// `.installing\`: where archives are unpacked before they go into `Mods\` (a run's leftovers are cleared at
    /// its next install).
    fn staging_dir(&self) -> PathBuf {
        self.dir.join(".installing")
    }

    /// Unpacks `archive` and lets the game's `plugin` lay it out (see the module notes; none: the files as they are). `seven_zip` is 7-Zip's `7z.exe`, for the
    /// archives that need it ([`needs_seven_zip`]).
    pub fn stage(&self, archive: &Path, plugin: Option<&dyn GamePlugin>, seven_zip: Option<&Path>) -> Result<Staged> {
        let n = STAGED.fetch_add(1, Ordering::Relaxed);
        if n == 0 && self.staging_dir().exists() {
            // (what an earlier run left: a crash mid-install)
            std::fs::remove_dir_all(self.staging_dir()).map_err(io("clear", self.staging_dir()))?;
        }
        let staging = self.staging_dir().join(n.to_string());
        std::fs::create_dir_all(&staging).map_err(io("create", &staging))?;
        let mut staged = Staged {
            root: staging.clone(),
            staging,
            archive: archive.to_owned(),
            title: None,
            page_name: None,
            info: ModInfo { source: Some(archive.display().to_string()), ..ModInfo::default() },
        };
        // (what the download's notes or name say of its Nexus page; the install dialog may ask Nexus itself)
        if let Some(found) = crate::nexus::lookup::offline(archive) {
            staged.info.nexus_id = Some(found.mod_id);
            staged.info.nexus_file_id = found.file_id;
            staged.info.version = found.file_version;
            staged.page_name = found.mod_name;
        }
        unpack(archive, &staged.staging, seven_zip)?;
        staged.root = content_root(&staged.staging, plugin)?;
        if let Some(plugin) = plugin {
            let meta = plugin.prepare(&staged.root)?;
            staged.title = meta.title;
            staged.info.version = meta.version.or(staged.info.version.take());
            staged.info.author = meta.author;
            staged.info.description = meta.description;
            staged.info.set_parts(meta.parts);
        }
        Ok(staged)
    }

    /// Puts a staged mod into `Mods\` as `name`, with its `Mod.toml`. An installed mod of that name is replaced (it
    /// goes to the Recycle Bin; its place in the load orders and whether it is on stay, as they are kept by name, and
    /// its update choice, the user's notes, the files hidden from the game and those the user edited with it, but
    /// the edits in `drop`). Answers with the hidden files the new one doesn't have.
    pub fn finish(&self, staged: Staged, name: &FolderName, drop_edits: &[String]) -> Result<Vec<String>> {
        let replaces = self.has_mod(name);
        let old = if replaces { self.mod_info(name) } else { ModInfo::default() };
        let edited = if replaces { self.carry_edits(name, &staged.root, drop_edits)? } else { Vec::new() };
        let kept = ModInfo { updates: old.updates, notes: old.notes, edited, ..staged.info.clone() };
        let info = ModInfo { installed: Some(now()), ..kept };
        info.write(&staged.root.join(mod_info::FILE))?;
        let target = self.mods_dir().join(name);
        let mut gone = Vec::new();
        if target.exists() {
            gone = super::mod_files::hide_again(&target, &staged.root)?;
            files::recycle(&target)?;
        }
        std::fs::create_dir_all(self.mods_dir()).map_err(io("create", self.mods_dir()))?;
        let moved = std::fs::rename(&staged.root, &target).map_err(io("move into place", &target));
        drop(staged); // (its staging folder goes; the mod itself has moved out of it)
        moved.map(|()| gone)
    }
}

/// Unpacks an archive into `into`, by its type. (Both crates and 7-Zip keep every entry inside `into`: names that
/// would leave it, `..`, a drive or an alternate data stream, are refused or made safe.)
fn unpack(archive: &Path, into: &Path, seven_zip: Option<&Path>) -> Result<()> {
    if needs_seven_zip(archive) {
        let seven_zip = seven_zip.ok_or_else(|| Error::seven_zip("unpacking", "it isn't set up"))?;
        return crate::tools::extract(seven_zip, archive, into);
    }
    let bad = |message: String| Error::Parse { path: archive.to_owned(), message };
    let file = std::fs::File::open(archive).map_err(io("open", archive))?;
    match extension(archive).as_deref() {
        Some("7z") => sevenz_rust2::decompress(file, into).map_err(|e| bad(e.to_string())),
        _ => zip::ZipArchive::new(file).and_then(|mut zip| zip.extract(into)).map_err(|e| bad(e.to_string())),
    }
}

/// Where the mod's files start: the staging folder, or the one folder it holds when that is all there is (most
/// archives wrap their files in a folder named after the mod), unless that folder is content itself.
fn content_root(staging: &Path, plugin: Option<&dyn GamePlugin>) -> Result<PathBuf> {
    let entries: Vec<_> = std::fs::read_dir(staging)
        .map_err(io("read", staging))?
        .collect::<std::io::Result<_>>()
        .map_err(io("read", staging))?;
    match entries.as_slice() {
        [] => Err(Error::Refused { what: "Archive", name: String::new(), reason: "it holds no files".into() }),
        [only] if only.path().is_dir() && !is_content_folder(&only.file_name().to_string_lossy(), plugin) => {
            Ok(only.path())
        }
        _ => Ok(staging.to_owned()),
    }
}

/// Whether `name` is one of the game's content folders (its plugin's), kept even alone in an archive.
fn is_content_folder(name: &str, plugin: Option<&dyn GamePlugin>) -> bool {
    plugin.is_some_and(|p| p.content_folders().iter().any(|c| c.eq_ignore_ascii_case(name)))
}

/// Now, in UTC, as Mod.toml's `installed` takes it.
pub(crate) fn now() -> toml::value::Datetime {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // (days since 1970-01-01 to a civil date: Howard Hinnant's algorithm)
    let z = days.cast_signed() + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
        .parse()
        .expect("(a well-formed date)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A zip at `path` holding `entries` (name, content; a name ending in / is a folder).
    fn zip_with(path: &Path, entries: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, content) in entries {
            if name.ends_with('/') {
                zip.add_directory(*name, zip::write::SimpleFileOptions::default()).unwrap();
            } else {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(content.as_bytes()).unwrap();
            }
        }
        zip.finish().unwrap();
    }

    /// Stages and finishes `archive` as `name` (plain format).
    fn install(lib: &GameSetup, archive: &Path, name: &FolderName) -> Result<()> {
        let staged = lib.stage(archive, None, None)?;
        lib.finish(staged, name, &[]).map(|_| ())
    }

    fn library() -> (tempfile::TempDir, GameSetup) {
        let dir = tempfile::tempdir().unwrap();
        let lib = GameSetup::at(dir.path().join("Game"));
        lib.create_folders().unwrap();
        (dir, lib)
    }

    #[test]
    fn unwraps_one_folder_and_records_the_source() {
        let (dir, lib) = library();
        let archive = dir.path().join("Cool Mod-1.0.zip");
        zip_with(&archive, &[("Cool Mod/", ""), ("Cool Mod/a.txt", "a"), ("Cool Mod/sub/b.txt", "b")]);
        let name = mod_name(&archive, None).unwrap();
        assert_eq!(name.as_str(), "Cool Mod");
        install(&lib, &archive, &name).unwrap();
        let mod_dir = lib.mods_dir().join("Cool Mod");
        assert_eq!(std::fs::read_to_string(mod_dir.join("a.txt")).unwrap(), "a");
        assert!(mod_dir.join("sub").join("b.txt").is_file());
        let info = lib.mod_info(&name);
        assert_eq!(info.source.as_deref(), Some(archive.display().to_string().as_str()));
        assert!(info.installed.is_some());
        assert_eq!(std::fs::read_dir(lib.dir.join(".installing")).unwrap().count(), 0, "staging cleared");
        assert!(archive.is_file(), "the archive stays where it was");
    }

    #[test]
    fn keeps_the_games_content_folders_and_loose_files() {
        let (dir, lib) = library();
        let asi = dir.path().join("asi.zip");
        zip_with(&asi, &[("bin64/x.asi", "x")]);
        // (the game's plugin names its content folders: alone in an archive, one stays)
        let staged = lib.stage(&asi, Some(&stroma_crimson_desert::PLUGIN), None).unwrap();
        lib.finish(staged, &mod_name(&asi, None).unwrap(), &[]).unwrap();
        assert!(lib.mods_dir().join("asi").join("bin64").join("x.asi").is_file());
        // (without a plugin, a folder alone is a wrapper)
        install(&lib, &asi, &FolderName::new("plain").unwrap()).unwrap();
        assert!(lib.mods_dir().join("plain").join("x.asi").is_file());
        let loose = dir.path().join("loose.zip");
        zip_with(&loose, &[("a.txt", "a"), ("b/c.txt", "c")]);
        install(&lib, &loose, &mod_name(&loose, None).unwrap()).unwrap();
        assert!(lib.mods_dir().join("loose").join("a.txt").is_file());
    }

    #[test]
    fn replaces_and_keeps_both() {
        let (dir, lib) = library();
        let archive = dir.path().join("m.zip");
        zip_with(&archive, &[("new.txt", "new")]);
        let name = mod_name(&archive, None).unwrap();
        std::fs::create_dir_all(lib.mods_dir().join("m")).unwrap();
        std::fs::write(lib.mods_dir().join("m").join("old.txt"), "old").unwrap();
        assert_eq!(lib.free_mod_name(&name).unwrap().as_str(), "m (2)");
        lib.set_mod_updates("m", Some(crate::library::mod_info::Updates::Ignore)).unwrap();
        install(&lib, &archive, &name).unwrap();
        assert!(!lib.mods_dir().join("m").join("old.txt").exists());
        assert!(lib.mods_dir().join("m").join("new.txt").is_file());
        // (an update keeps what the mod does with its updates)
        assert_eq!(lib.mod_info(&name).updates, Some(crate::library::mod_info::Updates::Ignore));
    }

    #[test]
    fn refuses_empty_and_broken_archives() {
        let (dir, lib) = library();
        let empty = dir.path().join("empty.zip");
        zip_with(&empty, &[]);
        assert!(install(&lib, &empty, &mod_name(&empty, None).unwrap()).is_err());
        let broken = dir.path().join("broken.zip");
        std::fs::write(&broken, "not a zip").unwrap();
        assert!(install(&lib, &broken, &mod_name(&broken, None).unwrap()).is_err());
        let rar = dir.path().join("Mod.rar");
        std::fs::write(&rar, "Rar!").unwrap();
        let e = install(&lib, &rar, &mod_name(&rar, None).unwrap()).unwrap_err();
        assert_eq!(e.to_string(), "7-Zip, unpacking: it isn't set up");
        assert!(!lib.has_mod(&mod_name(&broken, None).unwrap()));
    }

    #[test]
    fn knows_its_archives() {
        assert!(is_archive(Path::new("a.ZIP")));
        assert!(is_archive(Path::new("a.7z")));
        assert!(!is_archive(Path::new("a.txt")));
        assert!(is_archive(Path::new("a.rar")));
        assert_eq!(archives_named(), ".zip, .7z and .rar archives");
    }

    #[test]
    fn names_are_the_mods_without_what_nexus_adds() {
        let named = |file: &str, page: Option<&str>| mod_name(Path::new(file), page).unwrap().to_string();
        let way = "WaypointRoute 1.2.10 3931 1.2.10 2026-11-13T14-11Z bJyGDfUf5.zip";
        assert_eq!(named(way, None), "WaypointRoute");
        assert_eq!(named(way, Some("Waypoint Route")), "Waypoint Route");
        let body = "1_DamiElf - 01 - Body 3364 2.4.3 2026-11-07T01-34Z LVZD4oP7W.zip";
        assert_eq!(named(body, Some("DamiElf - Complete Elven Makeover")), "DamiElf - 01 - Body");
        for (file, name) in [
            (
                "Crimson Collection 1.3.1 - (everything included) 4190 1.3.1 2026-11-13T11-50Z F6Vo1vlvR.zip",
                "Crimson Collection - (everything included)",
            ),
            ("True Double Jump 1.0 4162 1 2026-11-08T22-00Z QnWuyN2Sq.zip", "True Double Jump"),
            ("Auto Mount for 6.00.01 4553 1.0.5 2026-12-01T11-24Z yz2XUgZbq.zip", "Auto Mount for 6.00.01"),
            ("Clean Death-495-1-4-1779441223.zip", "Clean Death"),
            ("Cool_Mod_v1.2b.zip", "Cool_Mod"),
            ("Witcher 3.zip", "Witcher 3"),
            ("1.0.zip", "1.0"),
        ] {
            assert_eq!(named(file, None), name);
        }
    }

    #[test]
    fn knows_a_mod_of_another_version_of_the_same_file() {
        let (dir, lib) = library();
        let archive = |file: &str| {
            let path = dir.path().join(file);
            zip_with(&path, &[("a.txt", "a")]);
            path
        };
        let old = archive("Way 1.0 3931 1.0 2026-11-13T14-11Z bJyGDfUf5.zip");
        install(&lib, &old, &FolderName::new("My Way").unwrap()).unwrap();
        let found = |path: &Path| lib.same_download(&lib.stage(path, None, None).unwrap()).unwrap();
        assert_eq!(found(&old).as_deref(), Some("My Way"));
        let new = archive("Way 1.1 3931 1.1 2026-11-14T14-11Z cJyGDfUf5.zip");
        assert_eq!(found(&new).as_deref(), Some("My Way"));
        let other = archive("Way Extras 3931 1.1 2026-11-14T14-11Z dJyGDfUf5.zip");
        assert_eq!(found(&other), None, "another file of the page");
    }

    #[test]
    fn installs_7z() {
        let (dir, lib) = library();
        let content = dir.path().join("content");
        std::fs::create_dir_all(content.join("Seven").join("files")).unwrap();
        std::fs::write(content.join("Seven").join("files").join("a.txt"), "a").unwrap();
        let archive = dir.path().join("Seven.7z");
        sevenz_rust2::compress_to_path(content.join("Seven"), &archive).unwrap();
        install(&lib, &archive, &mod_name(&archive, None).unwrap()).unwrap();
        // (a folder alone in the archive is a wrapper without a game plugin naming it content)
        assert_eq!(std::fs::read_to_string(lib.mods_dir().join("Seven").join("a.txt")).unwrap(), "a");
    }

    #[test]
    fn dmm_mods_are_flattened_and_named_by_their_title() {
        let (dir, lib) = library();
        let archive = dir.path().join("Smaller Crosshair 4100 1.2 2026-11-01T00-00Z abc.zip");
        zip_with(
            &archive,
            &[
                ("Smaller Crosshair/manifest.json", r#"{"title":"Smaller Crosshair","version":"1.2","author":"A"}"#),
                ("Smaller Crosshair/files/0012/ui/crosshair.css", "css"),
            ],
        );
        let staged = lib.stage(&archive, Some(&stroma_crimson_desert::PLUGIN), None).unwrap();
        let name = staged.name().unwrap();
        assert_eq!(name.as_str(), "Smaller Crosshair");
        lib.finish(staged, &name, &[]).unwrap();
        let mod_dir = lib.mods_dir().join("Smaller Crosshair");
        assert!(mod_dir.join("ui").join("crosshair.css").is_file());
        assert!(!mod_dir.join("manifest.json").exists() && !mod_dir.join("files").exists());
        let info = lib.mod_info(&name);
        assert_eq!((info.version.as_deref(), info.author.as_deref()), (Some("1.2"), Some("A")));
    }

    #[test]
    fn an_unfinished_stage_is_removed() {
        let (dir, lib) = library();
        let archive = dir.path().join("m.zip");
        zip_with(&archive, &[("a.txt", "a")]);
        let staged = lib.stage(&archive, None, None).unwrap();
        assert_eq!(std::fs::read_dir(lib.dir.join(".installing")).unwrap().count(), 1);
        drop(staged);
        assert_eq!(std::fs::read_dir(lib.dir.join(".installing")).unwrap().count(), 0);
    }

    #[test]
    fn dates_are_utc() {
        let text = now().to_string();
        assert!(text.len() == 20 && text.ends_with('Z') && text.starts_with("20"), "{text}");
    }
}
