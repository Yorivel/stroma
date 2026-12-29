//! Compares an installed mod with the archive it came from (#121): which of its files are the user's own work, and what
//! its FOMOD installer was answered. A mod that came with another mod manager's setup has neither in its `Mod.toml`, so an
//! update would replace the edits as if they were the author's files, and Change Options... couldn't start from what was
//! picked. The comparison changes nothing; what it found is written down by [`GameSetup::keep_found`] alone.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use stroma_game_api::{GamePlugin, Use};

use super::fomod::{Answer, FileState, Guess};
use super::install::Unpacker;
use super::mod_changes::{apply, still_held};
use super::mod_files::{list, shown_path};
use super::mod_info::{Edited, ModInfo, Moved};
use super::{mod_texts, GameSetup};
use crate::error::{io, Error, Result};
use crate::files::{name_key, same_name, Document, FolderName};

/// What the comparison of a mod with its archive found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Found {
    /// Files that aren't the archive's (changed, or not in it at all), but for those `Mod.toml` has as the user's.
    pub edited: Vec<Edited>,
    /// The archive's files that aren't in the mod, but for those `Mod.toml` has as moved or deleted.
    pub missing: Vec<String>,
    /// What is known of its installer's answers; none: it has no installer that asks, or they are in `Mod.toml`.
    pub options: Option<Options>,
}

/// What the files say of an installer's answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Options {
    /// Only these give the files that are there.
    Fit(Vec<Answer>),
    /// Several sets of answers do, or none.
    Unknown,
}

impl Found {
    /// The mod is as its archive makes it, and nothing about it is unknown.
    pub fn is_clean(&self) -> bool {
        self.edited.is_empty() && self.missing.is_empty() && self.options.is_none()
    }
}

/// The comparisons done of a game's mods that came with another mod manager's setup ([`Checks::at`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Checks {
    /// One for each mod compared (`[[mod]]` tables).
    #[serde(rename = "mod", skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<Check>,
}

/// The comparison of one mod. It counts as long as the mod is the one that was compared, by any name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Check {
    /// `ModInfo::imported_from`: no two mods of a game have the same.
    pub from: String,
    /// `ModInfo::installed` then: an update or other options make it another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed: Option<toml::value::Datetime>,
    /// What was found.
    #[serde(default)]
    pub found: Found,
}

impl Checks {
    /// Where a game's are kept.
    pub fn at(game: &GameSetup) -> PathBuf {
        game.generated_dir().join("Archive Check.toml")
    }

    /// The one that counts for the mod `info` is of.
    pub fn of(&self, info: &ModInfo) -> Option<&Check> {
        let from = info.imported_from.as_ref()?;
        self.mods.iter().find(|c| c.from == *from && c.installed == info.installed)
    }

    /// Whether the mod `info` is of needs no comparison any more: it was compared, or was installed anew since then
    /// (an update, other options), and `Mod.toml` has all that was done to it from there on.
    pub fn settled(&self, info: &ModInfo) -> bool {
        info.imported_from.as_ref().is_some_and(|from| self.mods.iter().any(|c| c.from == *from))
    }

    /// Notes what was `found` of the mod `info` is of, in place of an earlier one.
    pub fn note(&mut self, info: &ModInfo, found: Found) {
        let Some(from) = info.imported_from.clone() else { return };
        self.mods.retain(|c| c.from != from);
        self.mods.push(Check { from, installed: info.installed, found });
    }
}

impl Document for Checks {
    const HEADER: &'static str =
        "How the mods brought in from another mod manager compare with the archives they came from.
Safe to delete (the import's report in Stroma then offers to compare them again).";
    const NOTES: &'static [(&'static str, &'static str)] = &[];
}

/// Whether two files hold the same.
pub(super) fn same_content(a: &Path, b: &Path) -> Result<bool> {
    let open = |path: &Path| File::open(path).map_err(io("read", path));
    let (one, other) = (open(a)?, open(b)?);
    let size = |file: &File, path: &Path| file.metadata().map(|m| m.len()).map_err(io("read", path));
    if size(&one, a)? != size(&other, b)? {
        return Ok(false);
    }
    let (mut one, mut other) = (BufReader::new(one), BufReader::new(other));
    let (mut left, mut right) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let read = one.read(&mut left).map_err(io("read", a))?;
        if read == 0 {
            return Ok(true);
        }
        other.read_exact(&mut right[..read]).map_err(io("read", b))?;
        if left[..read] != right[..read] {
            return Ok(false);
        }
    }
}

/// The folder of an archive (`whole`: its files) that the most of a mod's files (`there`, by `key`) are in as they are in
/// the mod, written as its paths start with it, and how many those are.
fn folder_taken(whole: &[String], there: &HashSet<String>, key: impl Fn(&str) -> String) -> Option<(String, usize)> {
    let mut fits: HashMap<&str, usize> = HashMap::new();
    for path in whole {
        let starts = std::iter::once(0).chain(path.match_indices('\\').map(|(at, _)| at + 1));
        for start in starts.filter(|&start| there.contains(&key(&path[start..]))) {
            *fits.entry(&path[..start]).or_default() += 1;
        }
    }
    // (of two that fit as well, the outer one: then nothing of the archive is overlooked)
    let best = fits.into_iter().max_by_key(|(folder, fit)| (*fit, std::cmp::Reverse((folder.len(), *folder))));
    best.map(|(folder, fit)| (folder.to_owned(), fit))
}

impl GameSetup {
    /// Compares the mod `name` with its archive. None: the archive is gone or was never known, so nothing can be said.
    /// `state`: what the files are in the game that its installer asks about.
    pub fn compare_with_archive(
        &self,
        name: &FolderName,
        judge: super::check::Judge,
        unpacker: Unpacker,
        state: impl Fn(&str) -> FileState,
    ) -> Result<Option<Found>> {
        let info = self.mod_info(name);
        let Some(archive) = info.source.as_deref().map(Path::new).filter(|a| a.is_file()) else { return Ok(None) };
        let never = AtomicBool::new(false);
        let stop = unpacker.stop.unwrap_or(&never);
        let dir = self.mods_dir().join(name);
        // (as they are on the disk, and as the game sees them)
        let files: Vec<(String, String)> =
            self.mod_files(name)?.into_iter().filter(|f| !f.dir).map(|f| (shown_path(&f.path), f.path)).collect();

        let mut staged = self.stage(archive, judge, unpacker, Some(name))?;
        staged.fomod_ready(state, judge)?;
        let mut found = Found::default();
        if staged.question().is_some() {
            match staged.guess_fomod(&dir, &files, judge, stop)? {
                Some(Guess::One(answers)) => {
                    staged.answer_fomod(&answers, judge)?;
                    found.options = Some(Options::Fit(answers));
                }
                Some(_) if stop.load(Ordering::Relaxed) => return Err(Error::Stopped),
                // (without the answers there is nothing to compare the files with)
                _ => return Ok(Some(Found { options: Some(Options::Unknown), ..found })),
            }
        }
        let root = staged.root();
        apply(&root, &still_held(&dir, &info))?;
        // (a file is the same one in the folder the game's mods start in and beside it: managers differ in that)
        let start = judge.plugin.and_then(GamePlugin::mods_start_in).map(|s| format!("{}\\", name_key(s)));
        let key = |path: &str| {
            let key = name_key(path);
            start.as_ref().and_then(|start| key.strip_prefix(start.as_str())).map_or(key.clone(), str::to_owned)
        };
        let there: HashSet<String> = files.iter().map(|(shown, _)| key(shown)).collect();
        let laid: Vec<String> = list(&root, &[])?.into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
        let whole: Vec<String> = staged.files()?.into_iter().filter(|f| !f.dir).map(|f| f.path).collect();
        // (the other manager may have taken another folder of the archive for the mod, or the user did there)
        let as_laid = laid.iter().filter(|path| there.contains(&key(path))).count();
        let (own, root, as_it_is): (Vec<(String, String)>, _, bool) = match folder_taken(&whole, &there, key) {
            Some((folder, fit)) if fit > as_laid => {
                let inside = whole.iter().filter_map(|path| Some((path.get(folder.len()..)?, path)));
                let inside = inside.filter(|(_, path)| path.starts_with(&folder));
                (inside.map(|(shown, path)| (shown.to_owned(), path.clone())).collect(), staged.all(), true)
            }
            _ => (laid.into_iter().map(|path| (path.clone(), path)).collect(), root, false),
        };
        let theirs: HashMap<String, &str> = own.iter().map(|(shown, path)| (key(shown), path.as_str())).collect();
        for (shown, path) in &files {
            if stop.load(Ordering::Relaxed) {
                return Err(Error::Stopped);
            }
            if info.edited.iter().any(|e| same_name(&e.file, shown)) {
                continue;
            }
            let original = match theirs.get(&key(shown)).map(|p| root.join(p)) {
                Some(there) if same_content(&there, &dir.join(path))? => continue,
                Some(there) => mod_texts::hash_of(&there)?,
                None => String::new(),
            };
            found.edited.push(Edited { file: shown.clone(), original });
        }
        // (what the game has no use for was left out by the other manager, not by the user: a readme, a program's source)
        let of_use = |shown: &str, file: &str| {
            if !shown.contains('\\') && (stroma_game_api::is_document(shown) || !shown.contains('.')) {
                return false;
            }
            let used = |path: &str| {
                judge
                    .plugin
                    .is_none_or(|p| matches!(p.uses(path, &root.join(file), judge.game), Use::Used | Use::Broken(_)))
            };
            // (in a folder of the archive that isn't laid out for the game, it is meant for where the mods start)
            let start = judge.plugin.and_then(GamePlugin::mods_start_in).filter(|_| as_it_is);
            used(shown) || start.is_some_and(|start| used(&super::layout::join(start, shown)))
        };
        let known = |path: &str| info.moved.iter().any(|m| same_name(&m.from, path));
        let gone = own.iter().filter(|(shown, _)| !there.contains(&key(shown)) && !known(shown));
        found.missing = gone.filter(|(shown, file)| of_use(shown, file)).map(|(shown, _)| shown.clone()).collect();
        Ok(Some(found))
    }

    /// Writes down what [`Self::compare_with_archive`] found: the files that differ as the user's edits, those missing as
    /// deleted by them, and the answers. Updates then respect them.
    pub fn keep_found(&self, name: &FolderName, found: &Found) -> Result<()> {
        self.edit_mod_info(name, |info| {
            for edit in &found.edited {
                if !info.edited.iter().any(|e| same_name(&e.file, &edit.file)) {
                    info.edited.push(edit.clone());
                }
            }
            for gone in &found.missing {
                if !info.moved.iter().any(|m| same_name(&m.from, gone)) {
                    info.moved.push(Moved { from: gone.clone(), to: None });
                }
            }
            if let Some(Options::Fit(answers)) = &found.options {
                info.fomod.clone_from(answers);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::library::check::Judge;

    const FOMOD: &str = r#"<config><moduleName>M</moduleName>
        <requiredInstallFiles><folder source="Core" destination=""/></requiredInstallFiles>
        <installSteps><installStep name="S"><optionalFileGroups><group name="Size" type="SelectExactlyOne"><plugins>
        <plugin name="Small"><files><folder source="Small" destination=""/></files></plugin>
        <plugin name="Large"><files><folder source="Large" destination=""/></files></plugin>
        </plugins></group></optionalFileGroups></installStep></installSteps></config>"#;

    /// A mod as an import brings it: its files, and in `Mod.toml` only where its archive is.
    fn imported(
        archive: &[(&str, &str)],
        files: &[(&str, &str)],
    ) -> (tempfile::TempDir, GameSetup, FolderName, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        let path = tmp.path().join("A.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for (name, content) in archive {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let name = FolderName::new("A").unwrap();
        crate::testing::files(&setup.mods_dir().join(&name), files);
        let info = ModInfo { source: Some(path.display().to_string()), ..ModInfo::default() };
        crate::files::Document::write(&info, &setup.mods_dir().join(&name).join(crate::library::mod_info::FILE))
            .unwrap();
        (tmp, setup, name, path)
    }

    fn compare(setup: &GameSetup, name: &FolderName) -> Option<Found> {
        setup.compare_with_archive(name, Judge::default(), Unpacker::default(), |_| FileState::Missing).unwrap()
    }

    #[test]
    fn a_mod_as_its_archive_is_clean_a_hidden_file_too() {
        let (_tmp, setup, name, _) = imported(
            &[("a.txt", "1"), ("d/b.txt", "2"), ("Readme.txt", ""), ("LICENSE", "")],
            &[("a.txt.mohidden", "1"), ("d/b.txt", "2")],
        );
        assert_eq!(compare(&setup, &name), Some(Found::default()));
    }

    #[test]
    fn the_folder_another_manager_took_is_found() {
        let archive = [
            ("Pack/1 Light/Weathers/a.png", "light"),
            ("Pack/1 Light/w.esp", "light"),
            ("Pack/2 Full/Weathers/a.png", "full"),
            ("Pack/2 Full/Weathers/b.png", "b"),
            ("Pack/2 Full/w.esp", "full"),
        ];
        let judge = Judge { plugin: crate::games::plugin_for(489_830), game: None };
        let compare = |files: &[(&str, &str)]| {
            let (_tmp, setup, name, _) = imported(&archive, files);
            setup.compare_with_archive(&name, judge, Unpacker::default(), |_| FileState::Missing).unwrap().unwrap()
        };
        // (picked by hand in Mod Organizer 2, and brought into the game's `Data` whole)
        let full = [("Data/Weathers/a.png", "full"), ("Data/Weathers/b.png", "b"), ("Data/w.esp", "full")];
        assert_eq!(compare(&full), Found::default());
        let mine = [("Data/Weathers/a.png", "mine"), ("Data/Weathers/b.png", "b"), ("Data/w.esp", "full")];
        let edited: Vec<String> = compare(&mine).edited.into_iter().map(|e| e.file).collect();
        assert_eq!(edited, [r"Data\Weathers\a.png"]);
        let less = [("Data/Weathers/a.png", "full"), ("Data/Weathers/b.png", "b")];
        assert_eq!(compare(&less).missing, ["w.esp"]);
    }

    #[test]
    fn what_differs_is_named_and_kept_only_when_asked() {
        let (_tmp, setup, name, _) = imported(
            &[("a.txt", "1"), ("d/b.txt", "2"), ("c.txt", "3")],
            &[("a.txt", "mine"), ("c.txt", "3"), ("new.txt", "4")],
        );
        let found = compare(&setup, &name).unwrap();
        let edited: Vec<(&str, bool)> = found.edited.iter().map(|e| (e.file.as_str(), e.is_new())).collect();
        assert_eq!(edited, [("a.txt", false), ("new.txt", true)]);
        assert_eq!((found.missing.clone(), found.options.clone()), (vec![r"d\b.txt".to_owned()], None));
        assert_eq!(setup.mod_info(&name).changes(), 0, "comparing changes nothing");
        setup.keep_found(&name, &found).unwrap();
        assert_eq!(setup.mod_info(&name).changes(), 3);
        assert!(compare(&setup, &name).unwrap().is_clean(), "known now");
    }

    #[test]
    fn an_installers_answers_are_found_where_only_one_set_fits() {
        let archive =
            [("fomod/ModuleConfig.xml", FOMOD), ("Core/c.txt", "c"), ("Small/s.txt", "s"), ("Large/s.txt", "l")];
        let (_tmp, setup, name, _) = imported(&archive, &[("c.txt", "c"), ("s.txt", "l")]);
        let found = compare(&setup, &name).unwrap();
        let Some(Options::Fit(answers)) = &found.options else { panic!("{found:?}") };
        assert_eq!(answers[0].chosen, ["Large"]);
        assert!(found.edited.is_empty() && found.missing.is_empty());
        setup.keep_found(&name, &found).unwrap();
        assert!(compare(&setup, &name).unwrap().is_clean());

        let (_tmp, setup, name, _) = imported(&archive, &[("c.txt", "c"), ("s.txt", "mine")]);
        let found = compare(&setup, &name).unwrap();
        assert_eq!(found, Found { options: Some(Options::Unknown), ..Found::default() });
    }

    #[test]
    fn without_its_archive_nothing_is_said_and_a_stopped_one_says_so() {
        let (_tmp, setup, name, archive) = imported(&[("a.txt", "1")], &[("a.txt", "2")]);
        let stop = AtomicBool::new(true);
        let unpacker = Unpacker { stop: Some(&stop), ..Unpacker::default() };
        assert!(setup.compare_with_archive(&name, Judge::default(), unpacker, |_| FileState::Missing).is_err());
        assert!(setup.mods_dir().join(&name).join("a.txt").is_file());
        std::fs::remove_file(archive).unwrap();
        assert_eq!(compare(&setup, &name), None);
    }

    #[test]
    fn a_comparison_counts_as_long_as_the_mod_is_the_same_one() {
        let at = |text: &str| Some(text.parse::<toml::value::Datetime>().unwrap());
        let info = |from: &str, installed: &str| ModInfo {
            imported_from: Some(from.into()),
            installed: at(installed),
            ..ModInfo::default()
        };
        let (rain, roads) = (info(r"C:\MO2\mods\Rain", "2025-01-01"), info(r"C:\MO2\mods\Roads", "2025-01-01"));
        let found = Found {
            edited: vec![Edited { file: "a.txt".into(), original: String::new() }],
            options: Some(Options::Unknown),
            ..Found::default()
        };
        let mut checks = Checks::default();
        checks.note(&rain, Found::default());
        checks.note(&rain, found.clone());
        assert_eq!(checks.mods.len(), 1, "the later one only");
        checks.note(&ModInfo::default(), found.clone());
        let tmp = tempfile::tempdir().unwrap();
        checks.write(&tmp.path().join("C.toml")).unwrap();
        let read = Checks::read(&tmp.path().join("C.toml")).unwrap().unwrap();
        assert_eq!(read, checks);
        assert_eq!(read.of(&rain).map(|c| &c.found), Some(&found));
        assert_eq!(read.of(&roads), None);
        let anew = info(r"C:\MO2\mods\Rain", "2025-02-02");
        assert!(read.of(&anew).is_none() && read.settled(&anew) && !read.settled(&roads), "installed anew since");
    }

    /// Compares the mods of the game folder `STROMA_LIBRARY` (a copy: it is unpacked into) with their archives, and says
    /// what differs. `STROMA_APP_ID`: the game's in Steam; `STROMA_SEVEN_ZIP`: `7z.exe`.
    #[test]
    #[ignore = "reads a real list"]
    fn real_archives() {
        let var = |name: &str| std::env::var(name).unwrap();
        let game = GameSetup::at(var("STROMA_LIBRARY"));
        let seven_zip = PathBuf::from(var("STROMA_SEVEN_ZIP"));
        let judge = Judge { plugin: crate::games::plugin_for(var("STROMA_APP_ID").parse().unwrap()), game: None };
        let unpacker = Unpacker { seven_zip: Some(&seven_zip), ..Unpacker::default() };
        for name in game.mod_names().unwrap() {
            let start = std::time::Instant::now();
            let found = game.compare_with_archive(&name, judge, unpacker, |_| FileState::Missing);
            let took = start.elapsed().as_secs_f32();
            match found {
                Ok(None) => println!("NONE {name}"),
                Ok(Some(found)) if found.is_clean() => println!("SAME {took:.1} {name}"),
                Ok(Some(found)) => {
                    let (new, changed): (Vec<_>, Vec<_>) = found.edited.iter().partition(|e| e.is_new());
                    let some = |of: Vec<&Edited>| of.iter().take(3).map(|e| e.file.clone()).collect::<Vec<_>>();
                    println!(
                        "DIFF {took:.1} {name}: {} changed, {} added, {} missing",
                        changed.len(),
                        new.len(),
                        found.missing.len()
                    );
                    let missing: Vec<_> = found.missing.iter().take(3).collect();
                    println!("     {:?} {:?} {missing:?} {:?}", some(changed), some(new), found.options);
                }
                Err(e) => println!("FAIL {name}: {e}"),
            }
        }
    }
}
