//! Installing a mod from an archive (#5). The archive is unpacked into a staging folder next to `Mods\` (same drive,
//! so the finished mod moves into place whole), then moved to `Mods\<name>\` with its `Mod.toml`. The archive itself
//! stays where it is; `Mod.toml` records where it came from. Load orders pick the new folder up as they read it: at
//! the bottom, off (`LoadOrder::sync`).
//!
//! zip and 7z archives (built in: the `zip` and `sevenz-rust2` crates), with a plain layout. rar, DMM layouts,
//! variants and ASIs come next (#5).

use std::path::{Path, PathBuf};

use crate::error::{io, Error, Result};
use crate::files::{self, Document, FolderName};
use crate::library::mod_info::{self, ModInfo};
use crate::library::GameSetup;

/// The archive types Stroma installs (their extensions, lower case), for the file picker and dropped files.
pub const ARCHIVES: &[&str] = &["zip", "7z"];

/// Folders a mod's content starts with, kept even when one is all an archive holds (unwrapping it would lose it):
/// DMM's `files\` and the game's `bin64\`.
const CONTENT_FOLDERS: &[&str] = &["files", "bin64"];

/// Whether Stroma can install `path` (by its extension).
pub fn is_archive(path: &Path) -> bool {
    extension(path).is_some_and(|e| ARCHIVES.contains(&e.as_str()))
}

/// What a file that isn't an archive Stroma installs gets told: ".zip and .7z archives".
pub fn archives_named() -> String {
    let named: Vec<String> = ARCHIVES.iter().map(|e| format!(".{e}")).collect();
    match named.split_last() {
        Some((last, [])) => format!("{last} archives"),
        Some((last, rest)) => format!("{} and {last} archives", rest.join(", ")),
        None => String::new(),
    }
}

fn extension(path: &Path) -> Option<String> {
    path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase)
}

/// The mod's name for an archive: its file name without the extension.
pub fn mod_name(archive: &Path) -> Result<FolderName> {
    FolderName::new(&archive.file_stem().map_or_default(|s| s.to_string_lossy()))
}

impl GameSetup {
    /// Whether a mod of that name is installed.
    pub fn has_mod(&self, name: &FolderName) -> bool {
        self.mods_dir().join(name).is_dir()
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

    /// Installs `archive` as the mod `name`. An installed mod of that name is replaced (it goes to the Recycle Bin;
    /// its place in the load orders and whether it is on stay, as they are kept by name).
    pub fn install(&self, archive: &Path, name: &FolderName) -> Result<()> {
        let staging = self.dir.join(".installing");
        if staging.exists() {
            std::fs::remove_dir_all(&staging).map_err(io("clear", &staging))?;
        }
        std::fs::create_dir_all(&staging).map_err(io("create", &staging))?;
        let result = self.install_from(archive, name, &staging);
        if let Err(e) = std::fs::remove_dir_all(&staging) {
            log::warn!("{}", io("clear", &staging)(e));
        }
        result
    }

    fn install_from(&self, archive: &Path, name: &FolderName, staging: &Path) -> Result<()> {
        unpack(archive, staging)?;
        let root = content_root(staging)?;
        let info =
            ModInfo { source: Some(archive.display().to_string()), installed: Some(now()), ..ModInfo::default() };
        info.write(&root.join(mod_info::FILE))?;
        let target = self.mods_dir().join(name);
        if target.exists() {
            files::recycle(&target)?;
        }
        std::fs::create_dir_all(self.mods_dir()).map_err(io("create", self.mods_dir()))?;
        std::fs::rename(&root, &target).map_err(io("move into place", &target))
    }
}

/// Unpacks an archive into `into`, by its type. (Both crates keep every entry inside `into`: names that would leave
/// it, `..`, a drive or an alternate data stream, are refused.)
fn unpack(archive: &Path, into: &Path) -> Result<()> {
    let bad = |message: String| Error::Parse { path: archive.to_owned(), message };
    let file = std::fs::File::open(archive).map_err(io("open", archive))?;
    match extension(archive).as_deref() {
        Some("7z") => sevenz_rust2::decompress(file, into).map_err(|e| bad(e.to_string())),
        _ => zip::ZipArchive::new(file).and_then(|mut zip| zip.extract(into)).map_err(|e| bad(e.to_string())),
    }
}

/// Where the mod's files start: the staging folder, or the one folder it holds when that is all there is (most
/// archives wrap their files in a folder named after the mod), unless that folder is content itself.
fn content_root(staging: &Path) -> Result<PathBuf> {
    let entries: Vec<_> = std::fs::read_dir(staging)
        .map_err(io("read", staging))?
        .collect::<std::io::Result<_>>()
        .map_err(io("read", staging))?;
    match entries.as_slice() {
        [] => Err(Error::Refused { what: "Archive", name: String::new(), reason: "it holds no files" }),
        [only] if only.path().is_dir() && !is_content_folder(&only.file_name().to_string_lossy()) => Ok(only.path()),
        _ => Ok(staging.to_owned()),
    }
}

fn is_content_folder(name: &str) -> bool {
    CONTENT_FOLDERS.iter().any(|c| c.eq_ignore_ascii_case(name))
}

/// Now, in UTC, as Mod.toml's `installed` takes it.
fn now() -> toml::value::Datetime {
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
        let name = mod_name(&archive).unwrap();
        assert_eq!(name.as_str(), "Cool Mod-1.0");
        lib.install(&archive, &name).unwrap();
        let mod_dir = lib.mods_dir().join("Cool Mod-1.0");
        assert_eq!(std::fs::read_to_string(mod_dir.join("a.txt")).unwrap(), "a");
        assert!(mod_dir.join("sub").join("b.txt").is_file());
        let info = lib.mod_info(&name);
        assert_eq!(info.source.as_deref(), Some(archive.display().to_string().as_str()));
        assert!(info.installed.is_some());
        assert!(!lib.dir.join(".installing").exists());
        assert!(archive.is_file(), "the archive stays where it was");
    }

    #[test]
    fn keeps_content_folders_and_loose_files() {
        let (dir, lib) = library();
        let asi = dir.path().join("asi.zip");
        zip_with(&asi, &[("bin64/x.asi", "x")]);
        lib.install(&asi, &mod_name(&asi).unwrap()).unwrap();
        assert!(lib.mods_dir().join("asi").join("bin64").join("x.asi").is_file());
        let loose = dir.path().join("loose.zip");
        zip_with(&loose, &[("a.txt", "a"), ("b/c.txt", "c")]);
        lib.install(&loose, &mod_name(&loose).unwrap()).unwrap();
        assert!(lib.mods_dir().join("loose").join("a.txt").is_file());
    }

    #[test]
    fn replaces_and_keeps_both() {
        let (dir, lib) = library();
        let archive = dir.path().join("m.zip");
        zip_with(&archive, &[("new.txt", "new")]);
        let name = mod_name(&archive).unwrap();
        std::fs::create_dir_all(lib.mods_dir().join("m")).unwrap();
        std::fs::write(lib.mods_dir().join("m").join("old.txt"), "old").unwrap();
        assert_eq!(lib.free_mod_name(&name).unwrap().as_str(), "m (2)");
        lib.install(&archive, &name).unwrap();
        assert!(!lib.mods_dir().join("m").join("old.txt").exists());
        assert!(lib.mods_dir().join("m").join("new.txt").is_file());
    }

    #[test]
    fn refuses_empty_and_broken_archives() {
        let (dir, lib) = library();
        let empty = dir.path().join("empty.zip");
        zip_with(&empty, &[]);
        assert!(lib.install(&empty, &mod_name(&empty).unwrap()).is_err());
        let broken = dir.path().join("broken.zip");
        std::fs::write(&broken, "not a zip").unwrap();
        assert!(lib.install(&broken, &mod_name(&broken).unwrap()).is_err());
        assert!(!lib.has_mod(&mod_name(&broken).unwrap()));
    }

    #[test]
    fn knows_its_archives() {
        assert!(is_archive(Path::new("a.ZIP")));
        assert!(is_archive(Path::new("a.7z")));
        assert!(!is_archive(Path::new("a.txt")));
        assert_eq!(archives_named(), ".zip and .7z archives");
    }

    #[test]
    fn installs_7z() {
        let (dir, lib) = library();
        let content = dir.path().join("content");
        std::fs::create_dir_all(content.join("Seven").join("files")).unwrap();
        std::fs::write(content.join("Seven").join("files").join("a.txt"), "a").unwrap();
        let archive = dir.path().join("Seven.7z");
        sevenz_rust2::compress_to_path(content.join("Seven"), &archive).unwrap();
        lib.install(&archive, &mod_name(&archive).unwrap()).unwrap();
        assert_eq!(std::fs::read_to_string(lib.mods_dir().join("Seven").join("files").join("a.txt")).unwrap(), "a");
    }

    #[test]
    fn dates_are_utc() {
        let text = now().to_string();
        assert!(text.len() == 20 && text.ends_with('Z') && text.starts_with("20"), "{text}");
    }
}
