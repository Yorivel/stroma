//! A game's downloads (#10): the archives in its downloads folder, grouped by the Nexus Mods page they come from (an
//! archive Nexus doesn't name is a group of its own), each with what its notes or name say of its Nexus file
//! (`nexus::lookup::offline`), and which installed mods came from them (`Mod.toml`'s source, file id or page id).
//! The pages of the other installed mods (their archive deleted, or a mod brought over from somewhere else) are listed
//! too, without archives: they have updates all the same.
//! Nothing here asks Nexus: the pages' names, pictures and summaries come separately (`nexus::pages`).

use std::path::Path;

use serde::Serialize;

use super::install::is_archive;
use super::GameSetup;
use crate::error::{io, Result};
use crate::files::{self, name_key, FolderName};
use crate::nexus::lookup;

/// One archive in the downloads folder.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Archive {
    /// Its file name.
    pub file: String,
    /// The file's own name, without the parts Nexus adds to a download's name (its id, version, date, key).
    pub title: String,
    pub size: u64,
    /// When it was last written (downloaded), in seconds since 1970.
    pub modified: u64,
    /// Its Nexus Mods file id, when its notes say.
    pub file_id: Option<u64>,
    /// Its version, as its notes or name say (a label: never compared).
    pub version: Option<String>,
    /// The installed mods that came from this very archive (by their folder names).
    pub installed: Vec<String>,
}

/// An installed mod that came from a download's page or archive.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    /// Its folder name in `Mods\`.
    pub name: String,
    pub version: Option<String>,
    /// Its Nexus Mods file id, when `Mod.toml` has it.
    pub file_id: Option<u64>,
}

/// A download: the archives of one Nexus Mods page (or one archive Nexus doesn't name), or an installed mod's page.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    /// Tells downloads apart: `nexus:<page id>`, or `file:<archive name>`.
    pub key: String,
    /// The Nexus Mods page's id.
    pub mod_id: Option<u64>,
    /// Its name until Nexus gives the page's: the notes' page name, else the newest archive's own name.
    pub name: String,
    /// Its archives, newest first (none: only its installed mods are left).
    pub archives: Vec<Archive>,
    /// The installed mods that came from it.
    pub installed: Vec<Installed>,
}

/// The downloads in `dir` (none when it doesn't exist) and the installed mods' pages, sorted by name, with the mods of
/// `setup` that came from them.
pub fn list(dir: &Path, setup: &GameSetup) -> Result<Vec<Download>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => Some(entries),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(io("read", dir)(e)),
    };
    let mods: Vec<(String, super::mod_info::ModInfo)> =
        setup.mod_names()?.into_iter().map(|name| (name.to_string(), setup.mod_info(&name))).collect();
    let mut downloads: Vec<Download> = Vec::new();
    for entry in entries.into_iter().flatten() {
        let entry = entry.map_err(io("read", dir))?;
        let path = entry.path();
        let meta = entry.metadata().map_err(io("read", &path))?;
        if !meta.is_file() || !is_archive(&path) {
            continue;
        }
        let file = entry.file_name().to_string_lossy().into_owned();
        let found = lookup::offline(&path);
        let stem = path.file_stem().map_or_else(|| file.clone(), |s| s.to_string_lossy().into_owned());
        let archive = Archive {
            title: found.as_ref().and_then(|f| f.file_name.clone()).unwrap_or(stem),
            size: meta.len(),
            modified: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs()),
            file_id: found.as_ref().and_then(|f| f.file_id),
            version: found.as_ref().and_then(|f| f.file_version.clone()),
            installed: mods
                .iter()
                .filter(|(_, info)| {
                    info.source.as_deref().is_some_and(|s| Path::new(s).as_os_str().eq_ignore_ascii_case(&path))
                })
                .map(|(name, _)| name.clone())
                .collect(),
            file,
        };
        let mod_id = found.as_ref().map(|f| f.mod_id);
        let key = mod_id.map_or_else(|| format!("file:{}", name_key(&archive.file)), |id| format!("nexus:{id}"));
        let page_name = found.and_then(|f| f.mod_name);
        match downloads.iter_mut().find(|d| d.key == key) {
            Some(download) => {
                if download.name.is_empty() {
                    download.name = page_name.unwrap_or_default();
                }
                download.archives.push(archive);
            }
            None => downloads.push(Download {
                key,
                mod_id,
                name: page_name.unwrap_or_default(),
                archives: vec![archive],
                installed: Vec::new(),
            }),
        }
    }
    for (name, info) in &mods {
        let Some(id) = info.nexus_id.filter(|id| downloads.iter().all(|d| d.mod_id != Some(*id))) else { continue };
        downloads.push(Download {
            key: format!("nexus:{id}"),
            mod_id: Some(id),
            name: name.clone(),
            archives: Vec::new(),
            installed: Vec::new(),
        });
    }
    for download in &mut downloads {
        download.archives.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.file.cmp(&b.file)));
        if download.name.is_empty() {
            download.name.clone_from(&download.archives[0].title);
        }
        // (a mod came from it: one of its archives, one of its Nexus files, or (installed some other way) its page)
        download.installed = mods
            .iter()
            .filter(|(name, info)| {
                download.archives.iter().any(|a| a.installed.contains(name))
                    || info.nexus_id.is_some() && info.nexus_id == download.mod_id
            })
            .map(|(name, info)| Installed {
                name: name.clone(),
                version: info.version.clone(),
                file_id: info.nexus_file_id,
            })
            .collect();
    }
    downloads.sort_by_cached_key(|d| name_key(&d.name));
    Ok(downloads)
}

/// Deletes archives from the downloads folder `dir` (each to the Recycle Bin, with its `.meta` notes). Only files
/// that are there and are archives: a name can't reach out of the folder.
pub fn delete(dir: &Path, files: &[String]) -> Result<()> {
    for file in files {
        let path = dir.join(FolderName::new(file)?);
        if !path.is_file() || !is_archive(&path) {
            return Err(crate::error::Error::not_found("download", file.as_str()));
        }
        let mut notes = path.as_os_str().to_owned();
        notes.push(".meta");
        let notes = std::path::PathBuf::from(notes);
        files::recycle(&path)?;
        if notes.is_file() {
            files::recycle(&notes)?;
        }
        log::info!("download deleted (to the Recycle Bin): {file}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Document;
    use crate::library::mod_info::{ModInfo, FILE};

    #[test]
    fn deleting_a_download_takes_its_notes_and_nothing_else() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for name in ["Mod.zip", "Mod.zip.meta", "Other.zip", "notes.txt"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        assert!(delete(dir, &["notes.txt".into()]).is_err(), "not an archive");
        assert!(delete(dir, &["..\\Other.zip".into()]).is_err(), "not a name in the folder");
        delete(dir, &["mod.zip".into()]).unwrap();
        let mut left: Vec<_> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["Other.zip", "notes.txt"]);
    }

    #[test]
    fn groups_archives_by_page_and_finds_what_came_from_them() {
        let tmp = tempfile::tempdir().unwrap();
        let downloads = tmp.path().join("Downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        for name in [
            "DamiElf - 01 - Body 3364 2.4.3 2026-11-07T01-34Z LVZD4oP7W.zip",
            "DamiElf - 03 - Shading 3364 2.4.3 2026-11-07T01-33Z ZarUP9LiI.zip",
            "Smaller Crosshair.7z",
            "notes.txt",
        ] {
            std::fs::write(downloads.join(name), "x").unwrap();
        }
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        let installed = |name: &str, info: ModInfo| {
            let dir = setup.mods_dir().join(FolderName::new(name).unwrap());
            std::fs::create_dir_all(&dir).unwrap();
            info.write(&dir.join(FILE)).unwrap();
        };
        let crosshair = downloads.join("Smaller Crosshair.7z").display().to_string();
        installed("Crosshair", ModInfo { source: Some(crosshair.to_uppercase()), ..ModInfo::default() });
        installed("Body", ModInfo { nexus_id: Some(3364), version: Some("2.4.2".into()), ..ModInfo::default() });

        let found = list(&downloads, &setup).unwrap();
        let keys: Vec<(&str, &str, usize)> =
            found.iter().map(|d| (d.key.as_str(), d.name.as_str(), d.archives.len())).collect();
        assert_eq!(
            keys,
            [("nexus:3364", "DamiElf - 01 - Body", 2), ("file:smaller crosshair.7z", "Smaller Crosshair", 1)]
        );
        assert_eq!(found[0].installed.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Body"]);
        assert!(found[0].archives.iter().all(|a| a.installed.is_empty()), "installed from the page, not these files");
        assert_eq!(found[1].archives[0].installed, ["Crosshair"], "the source path, whatever its case");
        assert_eq!(found[1].installed[0].name, "Crosshair");
        // (the archives gone: the installed mod's page is left, for its updates)
        let left = list(&tmp.path().join("missing"), &setup).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!((left[0].key.as_str(), left[0].name.as_str(), left[0].archives.len()), ("nexus:3364", "Body", 0));
        assert_eq!(left[0].installed[0].name, "Body");
    }
}
