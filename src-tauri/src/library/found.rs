//! Found Files: what a clean-up took out of the game's folder ([`super::FOUND_DIR`], a folder per clean-up named by its
//! day, each file at its path in the game's folder). The Explorer lists them; they can be put back, made a mod
//! (`GameSetup::mod_from_found`) or deleted.
//!
//! [`GameSetup::put_back`]: each file goes to its place in the game's folder again. What is there now goes to the Recycle
//! Bin, once the found one is in. The copy a clean-up gave Game Output goes too, unless the game changed it since.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::GameSetup;
use crate::error::{Error, Result};
use crate::files::{self, name_key, FolderName};

/// One clean-up's files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundFolder {
    /// Its folder's name: the day of the clean-up.
    pub folder: String,
    /// Its files, by path.
    pub files: Vec<FoundFile>,
}

/// A file found in the game's folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundFile {
    /// Its path in the game's folder.
    pub path: String,
    /// Its size in bytes.
    pub size: u64,
    /// It is one of Steam's files that was changed, not one added to the folder.
    pub steam: bool,
}

/// What putting files back did.
#[derive(Debug, Default, Serialize)]
pub struct PutBack {
    /// The files back in the game's folder.
    pub files: Vec<String>,
    /// Those that couldn't be put back, and why.
    pub failed: Vec<(String, String)>,
    /// Those Game Output has a version of its own of, which the game gets instead.
    pub kept: Vec<String>,
}

impl GameSetup {
    /// The clean-ups' files, the newest first; `steam`: the [`name_key`]s of the files Steam installed.
    pub fn found_files(&self, steam: &HashSet<String>) -> Result<Vec<FoundFolder>> {
        let all = self.found_folders().into_iter().map(|folder| {
            let root = self.found_dir().join(&folder);
            let mut list: Vec<FoundFile> = files::files_in(&root)?
                .into_iter()
                .map(|(path, meta)| {
                    let path = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
                    FoundFile { size: meta.len(), steam: steam.contains(&name_key(&path)), path }
                })
                .collect();
            list.sort_by_cached_key(|f| name_key(&f.path));
            Ok(FoundFolder { folder, files: list })
        });
        all.collect()
    }

    /// The files of the clean-up `folder` that `paths` names (none: all); one that isn't there is left out.
    pub fn found_in(&self, folder: &str, paths: &[String]) -> Result<Vec<String>> {
        let root = self.found(folder)?;
        let asked: HashSet<String> = paths.iter().map(|p| name_key(p)).collect();
        let there = files::files_in(&root)?;
        let all = there.iter().map(|(path, _)| path.strip_prefix(&root).unwrap_or(path).display().to_string());
        Ok(all.filter(|p| paths.is_empty() || asked.contains(&name_key(p))).collect())
    }

    /// The clean-up `folder`.
    pub fn found(&self, folder: &str) -> Result<PathBuf> {
        let root = self.found_dir().join(FolderName::new(folder)?);
        if root.is_dir() {
            Ok(root)
        } else {
            Err(Error::not_found("Found Files", folder))
        }
    }

    /// The file `path` of the clean-up `folder` (none: the clean-up itself).
    pub fn found_file(&self, folder: &str, path: Option<&str>) -> Result<PathBuf> {
        let root = self.found(folder)?;
        path.map_or(Ok(root.clone()), |path| Ok(root.join(super::mod_files::inside(path)?)))
    }

    /// Puts `paths` of the clean-up `folder` back into the `game`'s folder. `taken`: the places Stroma's own files are at;
    /// `progress`: the bytes done and in all, told file by file.
    pub fn put_back(
        &self,
        folder: &str,
        paths: &[String],
        game: &Path,
        taken: &[String],
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<PutBack> {
        let root = self.found(folder)?;
        let mut done = PutBack::default();
        let outputs = self.output_dirs();
        let sizes: Vec<u64> = paths.iter().map(|p| files::size_of(&root.join(p))).collect();
        let (mut bytes, total) = (0, sizes.iter().sum());
        progress(0, total);
        for (path, size) in paths.iter().zip(sizes) {
            progress(bytes, total);
            bytes += size;
            let (from, to) = (root.join(path), game.join(path));
            let put = if taken.iter().any(|t| files::same_name(t, path)) {
                Err(Error::refused("File", path, "Stroma's own file is in its place"))
            } else if files::literal(&to).exists() {
                files::copy_in_place_of(&from, &to).and_then(|()| files::delete_for_good(&files::literal(&from)))
            } else {
                crate::games::vanilla::move_file(&from, &to)
            };
            if let Err(e) = put {
                log::warn!("{path} couldn't be put back: {e}");
                done.failed.push((path.clone(), e.to_string()));
                continue;
            }
            files::remove_empty_parents(&from, &self.found_dir());
            let mut is_kept = false;
            for output in &outputs {
                let copy = output.join(path);
                if !copy.is_file() {
                    continue;
                }
                // (the same file: the one now in the game's folder is all there is to keep)
                if files::same_file(&copy, &to) && files::delete_for_good(&copy).is_ok() {
                    files::remove_empty_parents(&copy, output);
                } else {
                    is_kept = true;
                }
            }
            if is_kept {
                done.kept.push(path.clone());
            }
            done.files.push(path.clone());
        }
        self.remove_found_if_empty(&root);
        Ok(done)
    }

    /// Deletes `paths` of the clean-up `folder` (none: all of it), to the Recycle Bin.
    pub fn delete_found(&self, folder: &str, paths: &[String]) -> Result<()> {
        let root = self.found(folder)?;
        if paths.is_empty() {
            files::recycle(&root)?;
        } else {
            let list: Vec<PathBuf> = self.found_in(folder, paths)?.iter().map(|p| root.join(p)).collect();
            files::recycle_all(&list)?;
            for file in &list {
                files::remove_empty_parents(file, &self.found_dir());
            }
        }
        self.remove_found_if_empty(&root);
        log::info!("Found Files: deleted {} of {folder}", if paths.is_empty() { "all" } else { "some" });
        Ok(())
    }

    fn remove_found_if_empty(&self, root: &Path) {
        let _ = std::fs::remove_dir(root);
        let _ = std::fs::remove_dir(self.found_dir());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| (*p).to_owned()).collect()
    }

    #[test]
    fn found_files_go_back_where_they_were() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("Game");
        let setup = GameSetup::at(tmp.path().join("Library"));
        setup.create_folders().unwrap();
        let day = setup.found_dir().join("2026-12-25");
        let list = [("bin/mod.asi", "asi"), ("bin/mod.ini", "old"), ("0.paz", "changed"), ("version.dll", "loader")];
        crate::testing::files(&day, &list);
        // (given to Game Output by the clean-up: the game has written one of them since)
        crate::testing::files(&setup.output_dir(), &[("bin/mod.asi", "asi"), ("bin/mod.ini", "new")]);
        crate::testing::files(&game, &[("0.paz", "Steam's"), ("version.dll", "Stroma's")]);

        let read = |path: PathBuf| std::fs::read_to_string(path).unwrap();
        let found = setup.found_files(&HashSet::from(["0.paz".to_owned()])).unwrap();
        let about: Vec<_> = found[0].files.iter().map(|f| (f.path.as_str(), f.steam)).collect();
        assert_eq!(about, [("0.paz", true), ("bin\\mod.asi", false), ("bin\\mod.ini", false), ("version.dll", false)]);
        assert_eq!(setup.found_in("2026-12-25", &paths(&["BIN\\mod.asi", "..\\x"])).unwrap(), ["bin\\mod.asi"]);
        assert!(setup.found("..").is_err() && setup.found("2020-01-01").is_err());
        assert_eq!(read(setup.found_file("2026-12-25", Some("bin\\mod.ini")).unwrap()), "old");
        assert!(setup.found_file("2026-12-25", Some("..\\x")).is_err(), "only what is in it");

        let all = setup.found_in("2026-12-25", &[]).unwrap();
        let done = setup.put_back("2026-12-25", &all, &game, &paths(&["Version.dll"]), &mut |_, _| {}).unwrap();
        assert_eq!((done.files.len(), done.failed.len()), (3, 1));
        assert_eq!(done.kept, ["bin\\mod.ini"]);
        assert_eq!(read(game.join("0.paz")), "changed");
        assert_eq!(read(game.join("version.dll")), "Stroma's");
        assert!(game.join("bin\\mod.asi").is_file() && !setup.output_dir().join("bin\\mod.asi").exists());
        assert_eq!(read(setup.output_dir().join("bin\\mod.ini")), "new", "what the game wrote stays");
        assert_eq!(setup.found_in("2026-12-25", &[]).unwrap(), ["version.dll"], "what couldn't go back is still here");

        setup.delete_found("2026-12-25", &paths(&["version.dll"])).unwrap();
        assert!(!setup.found_dir().exists(), "nothing left");
    }
}
