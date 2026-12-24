//! Files and folders from elsewhere on the PC that the user puts into a mod: dropped on its files in the mod window, or
//! copied in Windows and pasted there, as VS Code's Explorer takes them (`fileImportExport.ts` `ExternalFileImport`,
//! `fileActions.ts` `pasteFileHandler`). They are copied; the originals stay. In the mod they are the user's own
//! (`mod_changes.rs`), so an update asks before it goes over them.
//!
//! A dropped folder goes in among the files of the one that has its name, as in Windows' Explorer: VS Code puts it in
//! the other's place, which would take away what the mod's `archive` has when another `archive` is dropped beside it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use stroma_vfs::is_hidden;

use super::mod_changes::{join, next_copy, split};
use super::mod_files::{inside, list, shown_path, FileView};
use super::mod_info;
use super::GameSetup;
use crate::error::{io, Error, Result};
use crate::files::{self, name_key, Document as _};

/// A file on its way into a mod.
struct Coming {
    from: PathBuf,
    /// Its path in the mod's folder, as on the disk.
    to: String,
    /// The mod's file of that name now, as it is on the disk (it may be hidden).
    over: Option<String>,
}

/// All that goes into a mod at once.
#[derive(Default)]
struct ComingAll {
    files: Vec<Coming>,
    folders: Vec<String>,
}

/// What a mod's folder has, by the names the game sees.
struct There(HashMap<String, FileView>);

impl There {
    fn read(dir: &Path) -> Result<Self> {
        let mut found = HashMap::new();
        for file in list(dir, &[])? {
            let key = name_key(&shown_path(&file.path));
            // (of a hidden one and one that shows, the one that shows)
            if !is_hidden(&file.path) || !found.contains_key(&key) {
                found.insert(key, file);
            }
        }
        Ok(Self(found))
    }

    fn at(&self, path: &str) -> Option<&FileView> {
        self.0.get(&name_key(&shown_path(path)))
    }

    /// `path` with the folders it lies in as they are called on the disk (one may be hidden).
    fn place(&self, path: &str) -> Result<String> {
        let (folders, name) = split(path);
        let mut at = String::new();
        for folder in folders.split('\\').filter(|f| !f.is_empty()) {
            let next = join(&at, folder);
            at = match self.at(&next) {
                Some(there) if !there.dir => return Err(Error::exists("file", folder)),
                Some(there) => there.path.clone(),
                None => next,
            };
        }
        Ok(join(&at, name))
    }
}

impl GameSetup {
    /// Where the files and folders `paths` go in the folder `at` of a mod (empty: its top). Those that are there
    /// already stay as they are; with `beside`, what has a name that is taken gets one of its own.
    fn coming(&self, name: &str, at: &str, paths: &[PathBuf], beside: bool) -> Result<ComingAll> {
        let dir = self.mods_dir().join(self.existing_mod(name)?);
        let folder = if at.is_empty() { dir.clone() } else { dir.join(inside(at)?) };
        let home = folder.canonicalize().map_err(io("read", &folder))?;
        let there = There::read(&dir)?;
        let mut coming = ComingAll::default();
        let mut taken = HashSet::new();
        for path in paths {
            let real = path.canonicalize().map_err(io("read", path))?;
            let Some(own) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                return Err(Error::refused("Folder", path.display().to_string(), "it is a whole drive"));
            };
            if home.starts_with(&real) {
                return Err(Error::refused("Folder", own, "it can't go into itself"));
            }
            if !beside && real.parent() == Some(&home) {
                continue;
            }
            let is_folder = real.is_dir();
            let mut to = join(at, &own);
            while beside && (there.at(&to).is_some() || taken.contains(&name_key(&to))) {
                to = join(at, &next_copy(split(&to).1, is_folder));
            }
            if !taken.insert(name_key(&to)) {
                return Err(Error::refused("File", own, "there are two of that name"));
            }
            let mut within = Vec::new();
            if is_folder {
                coming.folders.push(there.place(&join(&to, "x")).map(|p| split(&p).0.to_owned())?);
                within = list(path, &[])?;
            } else {
                coming.files.push(Coming { from: path.clone(), to: there.place(&to)?, over: None });
            }
            for FileView { path: rest, dir, .. } in within {
                let to = there.place(&join(&to, &rest))?;
                if dir {
                    coming.folders.push(to);
                } else {
                    coming.files.push(Coming { from: path.join(&rest), to, over: None });
                }
            }
        }
        for file in &mut coming.files {
            match there.at(&file.to) {
                Some(there) if there.dir => return Err(Error::exists("folder", split(&file.to).1)),
                there => file.over = there.map(|f| f.path.clone()),
            }
        }
        Ok(coming)
    }

    /// The files of a mod that dropping `paths` into its folder `at` would replace, as the game sees them.
    pub fn replaced_by(&self, name: &str, at: &str, paths: &[PathBuf]) -> Result<Vec<String>> {
        let coming = self.coming(name, at, paths, false)?;
        Ok(coming.files.into_iter().filter_map(|f| f.over).map(|path| shown_path(&path)).collect())
    }

    /// Copies files and folders from anywhere on the PC into the folder `at` of a mod: under names of their own where
    /// those are taken (`beside`: pasted), or in place of the files there when `replace` says so.
    pub fn add_to_mod(&self, name: &str, at: &str, paths: &[PathBuf], beside: bool, replace: bool) -> Result<()> {
        let (name, mut info) = self.to_change(name)?;
        let coming = self.coming(&name, at, paths, beside)?;
        for Coming { to, over, .. } in &coming.files {
            Self::may_change(&info, to)?;
            if over.is_some() && !replace {
                return Err(Error::exists("file", split(to).1));
            }
        }
        // (all copied before anything changes in the mod: a full disk or a drive pulled out leaves it as it was)
        let staging = self.staging_place();
        files::create_dirs([&staging])?;
        let result = self.put_in(&name, &mut info, &coming, &staging);
        if let Err(e) = files::missing_ok(std::fs::remove_dir_all(&staging)) {
            log::warn!("{} couldn't be cleared: {e}", staging.display());
        }
        result?;
        let from = paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ");
        log::info!("{name}: {} files copied in from {from}", coming.files.len());
        Ok(())
    }

    fn put_in(
        &self,
        name: &files::FolderName,
        info: &mut mod_info::ModInfo,
        coming: &ComingAll,
        staging: &Path,
    ) -> Result<()> {
        let dir = self.mods_dir().join(name);
        let copy = |n: usize| staging.join(n.to_string());
        for (n, file) in coming.files.iter().enumerate() {
            crate::desktop::copy_file(&file.from, &copy(n), &AtomicBool::new(false), &mut |_| {})?;
        }
        let going: Vec<String> = coming.files.iter().filter_map(|f| f.over.clone()).collect();
        // (what the Recycle Bin refuses is asked about, and this is called again)
        let recycled = files::recycle_all(&going.iter().map(|path| dir.join(path)).collect::<Vec<_>>());
        for path in going.iter().map(|path| (path, shown_path(path))).filter(|(path, _)| !dir.join(path).exists()) {
            info.record_delete(&path.1, std::slice::from_ref(&path.1));
        }
        let result = recycled.and_then(|()| {
            files::create_dirs(coming.folders.iter().map(|folder| dir.join(folder)))?;
            for (n, file) in coming.files.iter().enumerate() {
                let to = dir.join(&file.to);
                files::create_dirs(to.parent())?;
                files::rename(&copy(n), &to).map_err(io("move into place", &to))?;
                info.record_new(&shown_path(&file.to));
            }
            Ok(())
        });
        // (some may have gone in before one failed)
        info.write(&dir.join(mod_info::FILE))?;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::super::mod_changes::Change;
    use super::*;
    use crate::files::FolderName;
    use crate::testing;

    /// A mod "A" with `files`, and a folder elsewhere with `outside`.
    fn setup(files: &[(&str, &[u8])], outside: &[(&str, &[u8])]) -> (tempfile::TempDir, GameSetup, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        let dir = setup.mods_dir().join("A");
        testing::files(&dir, files);
        let elsewhere = tmp.path().join("Desktop");
        testing::files(&elsewhere, outside);
        (tmp, setup, dir, elsewhere)
    }

    fn files_in(dir: &Path) -> Vec<String> {
        let found = list(dir, &[mod_info::FILE.to_owned()]).unwrap();
        found.into_iter().filter(|f| !f.dir).map(|f| f.path).collect()
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn dropped_files_and_folders_go_in_among_the_others() {
        let (_tmp, setup, dir, out) = setup(
            &[("archive\\old.txt", b"old"), ("archive\\same.txt", b"theirs"), ("bin.stromahidden\\b.txt", b"b")],
            &[("archive\\Same.txt", b"mine"), ("archive\\new\\n.txt", b"n"), ("bin\\c.txt", b"c"), ("one.ini", b"1")],
        );
        std::fs::create_dir(out.join("empty")).unwrap();
        let paths = ["archive", "bin", "one.ini", "empty"].map(|name| out.join(name));
        assert_eq!(setup.replaced_by("a", "", &paths).unwrap(), ["archive\\same.txt"]);
        assert!(setup.add_to_mod("a", "", &paths, false, false).is_err(), "not without the answer");
        assert_eq!(files_in(&dir).len(), 3, "and then nothing changed");
        setup.add_to_mod("a", "", &paths, false, true).unwrap();
        assert_eq!(
            files_in(&dir),
            [
                "archive\\new\\n.txt",
                "archive\\old.txt",
                "archive\\Same.txt",
                "bin.stromahidden\\b.txt",
                "bin.stromahidden\\c.txt",
                "one.ini"
            ]
        );
        assert!(dir.join("empty").is_dir());
        assert_eq!(
            (read(&dir.join("archive\\same.txt")), read(&dir.join("archive\\old.txt"))),
            ("mine".into(), "old".into())
        );
        assert_eq!(files_in(&out).len(), 4, "the originals stay");
        let info = setup.mod_info(&FolderName::new("A").unwrap());
        for new in ["archive\\new\\n.txt", "bin\\c.txt", "one.ini", "archive\\same.txt"] {
            assert_eq!(info.change_of(new), Some(Change::New), "{new}");
        }
        assert_eq!(info.change_of("archive\\old.txt"), None);
        assert_eq!(std::fs::read_dir(setup.dir.join(".installing")).unwrap().count(), 0);
    }

    #[test]
    fn pasted_ones_get_names_of_their_own() {
        let (_tmp, setup, dir, out) = setup(&[("d\\a.txt", b"1")], &[("a.txt", b"2"), ("d\\x.txt", b"3")]);
        setup.add_to_mod("A", "d", &[out.join("a.txt")], true, false).unwrap();
        setup.add_to_mod("A", "", &[out.join("d")], true, false).unwrap();
        // (one of its own, copied in Windows' Explorer)
        setup.add_to_mod("A", "d", &[dir.join("d\\a.txt")], true, false).unwrap();
        assert_eq!(files_in(&dir), ["d copy\\x.txt", "d\\a copy 2.txt", "d\\a copy.txt", "d\\a.txt"]);
        assert_eq!(read(&dir.join("d\\a copy.txt")), "2");
    }

    #[test]
    fn what_cannot_go_in_changes_nothing() {
        let (_tmp, setup, dir, out) = setup(
            &[("d\\a.txt", b"1"), ("f", b"2")],
            &[("Mod.toml", b""), ("f\\x.txt", b"3"), ("s\\d", b"4"), ("g\\f\\y", b"")],
        );
        let refused = |at: &str, path: PathBuf| {
            assert!(setup.add_to_mod("A", at, std::slice::from_ref(&path), false, true).is_err(), "{}", path.display());
        };
        refused("", out.join("Mod.toml"));
        refused("", out.join("f")); // (a file has that name)
        refused("", out.join("s\\d")); // (a folder has it)
        refused("", out.join("gone"));
        refused("d", dir.join("d"));
        refused("d", dir.clone());
        refused("..", out.join("s\\d"));
        // (dropped where it is)
        setup.add_to_mod("A", "d", &[dir.join("d\\a.txt")], false, true).unwrap();
        assert_eq!(files_in(&dir), ["d\\a.txt", "f"]);
        assert_eq!(setup.mod_info(&FolderName::new("A").unwrap()).changes(), 0);
    }
}
