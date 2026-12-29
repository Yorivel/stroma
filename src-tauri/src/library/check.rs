//! Whether the game gets anything from a mod (#55): a mod it gets nothing from is broken. Installing one asks the user to
//! sort its files ([`super::layout`]), the mod list marks it, and a launch leaves it out.
//!
//! What a file is to the game is its plugin's to say (`GamePlugin::uses`); without one, every file counts.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use serde::Serialize;
use stroma_game_api::{GamePlugin, Use};

use super::install::is_archive;
use super::load_order::{Entry, LoadOrder};
use super::mod_files::shown_path;
use super::mod_info::{self, ModInfo};
use super::{relations, GameSetup};
use crate::files;

/// Who is asked what the game does with a file: its plugin, with the game's folder when it is known.
#[derive(Clone, Copy, Default)]
pub struct Judge<'a> {
    pub plugin: Option<&'a dyn GamePlugin>,
    pub game: Option<&'a Path>,
}

/// Why a mod is broken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trouble {
    pub kind: Kind,
    /// It in words for the user: a sentence about the mod ("It has no files.").
    pub why: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// No files at all.
    Empty,
    /// Only files that are nothing to the game.
    Useless,
    /// None of its files is where the game looks for it.
    Misplaced,
    /// Its files are in an archive in it.
    Archive,
    /// A file of it can't be used.
    Broken,
    /// Its files are still to come: it was restored from a Lite backup.
    ToRestore,
    /// It needs the game's DLC, which isn't there.
    Dlc,
    /// It is an add-on of a mod that isn't on ([`super::relations`]).
    Needs,
}

/// What the game gets from a mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Look {
    /// How many of its files.
    pub used: usize,
    /// The first few of them.
    pub some: Vec<String>,
    /// Why it gets none.
    pub trouble: Option<Trouble>,
}

/// How many files [`Look::some`] names.
const SOME: usize = 3;

impl Judge<'_> {
    /// What the game gets from the mod in `dir`. A mod with parts: from its own files and all its parts'.
    pub fn look(&self, dir: &Path, info: &ModInfo) -> Look {
        self.judge(dir, info, usize::MAX)
    }

    /// Why the mod in `dir` is broken, if it is. (Reads no further than the first file of use.) A tool mod never is:
    /// the game needn't get anything from it.
    pub fn trouble(&self, dir: &Path, info: &ModInfo) -> Option<Trouble> {
        if info.to_restore.is_some() {
            let why = "It was restored from a Lite backup, and its files aren't downloaded again yet.".into();
            return Some(Trouble { kind: Kind::ToRestore, why });
        }
        if info.tool.is_some() {
            return None;
        }
        self.judge(dir, info, 1).trouble.or_else(|| {
            let why = "It needs the game's DLC, which isn't installed.".into();
            (info.needs_dlc && self.lacks_dlc()).then_some(Trouble { kind: Kind::Dlc, why })
        })
    }

    /// Whether the game is known to be without its DLC.
    pub fn lacks_dlc(&self) -> bool {
        self.plugin.zip(self.game).is_some_and(|(plugin, game)| !plugin.has_dlc(game))
    }

    /// [`Self::look`] until `enough` files of use are found.
    fn judge(&self, dir: &Path, info: &ModInfo, enough: usize) -> Look {
        let parts: Vec<String> = info.parts().map_or_default(|p| p.list.into_iter().map(|p| p.folder).collect());
        let own: Vec<String> =
            [mod_info::FILE.to_owned()].into_iter().chain(info.picture.clone()).chain(parts.clone()).collect();
        let (mut used, mut some, mut any) = (0, Vec::new(), false);
        let (mut broken, mut archive, mut elsewhere) = (None, None, false);
        let mut each = |path: &str, file: &Path| {
            any = true;
            // (a file the user hid from the game is as good as it was)
            let path = shown_path(path);
            match self.plugin.map_or(Use::Used, |p| p.uses(&path, file, self.game)) {
                Use::Used => {
                    used += 1;
                    if some.len() < SOME {
                        some.push(path);
                    }
                }
                Use::Nothing => {}
                Use::Elsewhere if is_archive(file) => archive = archive.take().or(Some(path)),
                Use::Elsewhere => elsewhere = true,
                Use::Broken(why) => broken = broken.take().or_else(|| Some(format!("{path} {why}."))),
            }
            if used < enough {
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            }
        };
        let mut seen = walk(dir, "", &own, &mut each);
        for part in &parts {
            if seen.is_continue() {
                seen = walk(&dir.join(part), "", &[], &mut each);
            }
        }
        let trouble = (used == 0).then(|| {
            let (kind, why) = if !any {
                (Kind::Empty, "It has no files.".into())
            } else if let Some(why) = broken {
                (Kind::Broken, why)
            } else if elsewhere {
                (Kind::Misplaced, "The game doesn't use any of its files where they are.".into())
            } else if let Some(archive) = archive {
                (Kind::Archive, format!("Its files are in another archive inside it ({archive})."))
            } else {
                (Kind::Useless, "It only has files the game doesn't read, such as readmes and pictures.".into())
            };
            Trouble { kind, why }
        });
        Look { used, some, trouble }
    }
}

/// Gives `each` the files in `dir` (named `inside` in the mod) but its top names in `skip`, a folder's own files before
/// its folders', until it has enough. What can't be read isn't there.
fn walk(
    dir: &Path,
    inside: &str,
    skip: &[String],
    each: &mut dyn FnMut(&str, &Path) -> ControlFlow<()>,
) -> ControlFlow<()> {
    let mut folders: Vec<(String, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if inside.is_empty() && skip.iter().any(|s| files::same_name(s, &name)) {
            continue;
        }
        let path = if inside.is_empty() { name } else { format!("{inside}\\{name}") };
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            folders.push((path, entry.path()));
        } else {
            each(&path, &entry.path())?;
        }
    }
    folders.into_iter().try_for_each(|(path, dir)| walk(&dir, &path, &[], each))
}

impl GameSetup {
    /// `order` with its broken mods off, as a launch takes it, and those left out with the reason, in words for the user.
    /// Tool mods whose files stay in their own folder are off too, without a word: the game is to get none of them.
    pub fn without_broken(&self, order: &LoadOrder, judge: Judge) -> (LoadOrder, Vec<String>) {
        let (was, mut order, mut left) = (order, order.clone(), Vec::new());
        // (a tool's output mod may well be empty before its first run: the list marks it, nothing is amiss)
        let tools = super::tools::tools(self).unwrap_or_default();
        let waits = |name: &str| tools.iter().any(|t| files::same_name(&t.output, name));
        // (each mod that is on: None is gone, else whether its files stay with it, and what is wrong with it)
        let looked = files::at_once(&was.entries, |entry| {
            let Entry::Mod { name, enabled: true, .. } = entry else { return None };
            let dir = self.mods_dir().join(name);
            let info = dir.is_dir().then(|| self.mod_info(name))?;
            let own = info.tool == Some(mod_info::ToolFiles::Own);
            Some((own, if own { None } else { judge.trouble(&dir, &info) }))
        });
        for (entry, looked) in order.entries.iter_mut().zip(looked) {
            let Entry::Mod { name, enabled: enabled @ true, .. } = entry else { continue };
            let Some((own, trouble)) = looked else {
                *enabled = false; // (the mod list says it is gone)
                continue;
            };
            if own {
                *enabled = false;
            } else if let Some(trouble) = trouble {
                *enabled = false;
                if trouble.kind != Kind::Empty || !waits(name) {
                    left.push(format!("{name} was left out. {}", trouble.why));
                }
            }
        }
        let without = relations::without_their_mod(&mut order, was, |name| {
            self.mods_dir().join(name).is_dir().then(|| self.mod_info(name))
        });
        left.extend(without.into_iter().map(|(name, why)| format!("{name} was left out. {why}")));
        (order, left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FolderName;

    const JUDGE: Judge = Judge { plugin: Some(&stroma_crimson_desert::PLUGIN), game: None };

    fn tool(name: &str) -> crate::library::tools::Tool {
        crate::library::tools::Tool {
            name: name.into(),
            exe: "a.exe".into(),
            arguments: String::new(),
            start_in: String::new(),
            sees_mods: true,
            output: String::new(),
        }
    }

    /// What is wrong with a mod of these files.
    fn kind(files: &[(&str, &str)], judge: Judge) -> Option<Kind> {
        let dir = tempfile::tempdir().unwrap();
        crate::testing::files(dir.path(), files);
        judge.trouble(dir.path(), &ModInfo::default()).map(|t| t.kind)
    }

    #[test]
    fn a_mod_the_game_gets_nothing_from_is_broken() {
        for (files, wrong) in [
            (&[("Mod.toml", "")][..], Some(Kind::Empty)),
            (&[("README.txt", ""), ("Screenshots\\a.png", "")], Some(Kind::Useless)),
            (&[("Root\\bin64\\x.asi", ""), ("README.txt", "")], Some(Kind::Misplaced)),
            (&[("Inner.zip", ""), ("README.txt", "")], Some(Kind::Archive)),
            (&[("Old.zip", ""), ("Root\\bin64\\x.asi", "")], Some(Kind::Misplaced)),
            (&[("x.json", "{"), ("README.txt", "")], Some(Kind::Broken)),
            (&[("x.json", "{"), ("bin64\\x.asi", "")], None),
            (&[("bin64\\x.asi.stromahidden", "")], None),
        ] {
            assert_eq!(kind(files, JUDGE), wrong, "{files:?}");
        }
        // (a game without a plugin: only an empty mod)
        assert_eq!(kind(&[("README.txt", "")], Judge::default()), None);
        assert_eq!(kind(&[], Judge::default()), Some(Kind::Empty));
    }

    #[test]
    fn what_the_game_gets_is_counted_and_named() {
        let dir = tempfile::tempdir().unwrap();
        crate::testing::files(
            dir.path(),
            &[("ui\\a.css", ""), ("ui\\b.css", ""), ("ui\\c.css", ""), ("ui\\d.css", ""), ("a.txt", "")],
        );
        let look = JUDGE.look(dir.path(), &ModInfo::default());
        assert_eq!((look.used, look.some.len(), look.trouble), (4, 3, None));
    }

    #[test]
    fn a_launch_leaves_broken_mods_out_and_names_them() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        crate::testing::files(&setup.mods_dir(), &[("Good\\bin64\\x.asi", ""), ("Bad\\x.txt", ""), ("Off\\x.txt", "")]);
        let mut order = setup.load_order(&FolderName::new("Default").unwrap()).unwrap().0;
        order.set_enabled("Good", true).unwrap();
        order.set_enabled("Bad", true).unwrap();
        let (kept, left) = setup.without_broken(&order, JUDGE);
        let on = |order: &LoadOrder| {
            let name = |e: &Entry| match e {
                Entry::Mod { name, enabled: true, .. } => Some(name.to_string()),
                _ => None,
            };
            order.entries.iter().filter_map(name).collect::<Vec<_>>()
        };
        assert_eq!(on(&kept), ["Good"]);
        assert_eq!(left.len(), 1);
        assert!(left[0].starts_with("Bad was left out. It only has files"), "{left:?}");

        // (empty, waiting for its tool's first run: no word; an empty one of nobody's is named)
        for name in ["Made", "Nobody's"] {
            setup.new_mod(name).unwrap();
        }
        let mut order = setup.load_order(&FolderName::new("Default").unwrap()).unwrap().0;
        order.set_enabled("Made", true).unwrap();
        order.set_enabled("Nobody's", true).unwrap();
        let tool = crate::library::tools::Tool { output: "Made".into(), ..tool("Maker") };
        crate::library::tools::save(&setup, &[tool]).unwrap();
        assert_eq!(setup.without_broken(&order, JUDGE).1, ["Nobody's was left out. It has no files."]);
        for name in ["Made", "Nobody's"] {
            std::fs::remove_dir_all(setup.mods_dir().join(name)).unwrap();
        }

        // (an add-on of a mod whose folder is gone)
        crate::testing::files(
            &setup.mods_dir(),
            &[("Add\\bin64\\y.asi", ""), ("Add\\Mod.toml", "relations = { needs = ['Good'] }")],
        );
        let mut order = setup.load_order(&FolderName::new("Default").unwrap()).unwrap().0;
        order.set_enabled("Add", true).unwrap();
        order.set_enabled("Good", true).unwrap();
        assert_eq!(on(&setup.without_broken(&order, JUDGE).0).len(), 2);
        std::fs::remove_dir_all(setup.mods_dir().join("Good")).unwrap();
        let (kept, left) = setup.without_broken(&order, JUDGE);
        assert_eq!((on(&kept).len(), left.len()), (0, 1), "{left:?}");
        assert!(left[0].contains("'Good', which isn't installed"), "{left:?}");
    }

    #[test]
    fn a_tool_mod_is_never_broken_and_one_in_its_own_folder_stays_out_of_the_game() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        setup.create_folders().unwrap();
        crate::testing::files(&setup.mods_dir(), &[("Beside\\Tool.exe", ""), ("Own\\Tool.exe", "")]);
        setup.set_mod_tool("Beside", Some(mod_info::ToolFiles::Game)).unwrap();
        setup.set_mod_tool("Own", Some(mod_info::ToolFiles::Own)).unwrap();
        assert_eq!(
            JUDGE.trouble(&setup.mods_dir().join("Own"), &setup.mod_info(&FolderName::new("Own").unwrap())),
            None
        );
        let mut order = setup.load_order(&FolderName::new("Default").unwrap()).unwrap().0;
        order.set_enabled("Beside", true).unwrap();
        order.set_enabled("Own", true).unwrap();
        let (kept, left) = setup.without_broken(&order, JUDGE);
        let on: Vec<_> = kept
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Mod { name, enabled: true, .. } => Some(name.to_string()),
                _ => None,
            })
            .collect();
        assert_eq!((on, left), (vec!["Beside".to_owned()], Vec::<String>::new()));
    }

    #[test]
    fn a_mod_that_needs_the_dlc_is_left_out_without_it() {
        let tmp = tempfile::tempdir().unwrap();
        crate::testing::files(tmp.path(), &[("Mod\\ui\\a.css", ""), ("Game\\bin64\\x.exe", "")]);
        let (dir, game) = (tmp.path().join("Mod"), tmp.path().join("Game"));
        let judge = Judge { game: Some(&game), ..JUDGE };
        let needs = ModInfo { needs_dlc: true, ..ModInfo::default() };
        assert_eq!(judge.trouble(&dir, &needs).map(|t| t.kind), Some(Kind::Dlc));
        assert_eq!(judge.look(&dir, &needs).trouble, None, "installing it asks nobody to sort its files");
        assert_eq!(judge.trouble(&dir, &ModInfo::default()), None);
        assert_eq!(JUDGE.trouble(&dir, &needs), None, "where the game is isn't known");
        std::fs::create_dir_all(game.join("dlc\\dlc_01")).unwrap();
        assert_eq!(judge.trouble(&dir, &needs), None);
    }

    /// What a real library's mods come to: `STROMA_LIBRARY` names the game's folder in it, `STROMA_GAME` the game's,
    /// `STROMA_PLUGIN` its Steam number (Crimson Desert's else). Only reads. And `STROMA_ARCHIVES`, a folder of archives:
    /// what installing each would come to, a line of JSON each, with the files the game would have no use for where they
    /// end up.
    #[test]
    #[ignore = "reads a real library"]
    fn real_mods() {
        let var = |name: &str| std::env::var(name).ok().map(PathBuf::from);
        let game = var("STROMA_GAME");
        let plugin =
            std::env::var("STROMA_PLUGIN").ok().map(|id| crate::plugins::for_steam(id.parse().unwrap()).unwrap());
        let judge = Judge { game: game.as_deref(), plugin: plugin.or(JUDGE.plugin) };
        if let Some(dir) = var("STROMA_LIBRARY") {
            let setup = GameSetup::at(dir);
            let start = std::time::Instant::now();
            for name in setup.mod_names().unwrap() {
                if let Some(trouble) = judge.trouble(&setup.mods_dir().join(&name), &setup.mod_info(&name)) {
                    println!("{name}: {:?}: {}", trouble.kind, trouble.why);
                }
            }
            println!("all in {:?}", start.elapsed());
        }
        let seven = var("STROMA_7ZIP");
        let tmp = tempfile::tempdir().unwrap();
        let setup = GameSetup::at(tmp.path().join("Game"));
        for file in var("STROMA_ARCHIVES").into_iter().flat_map(|dir| std::fs::read_dir(dir).unwrap()) {
            let file = file.unwrap().path();
            if !is_archive(&file) || (seven.is_none() && super::super::install::needs_seven_zip(&file)) {
                continue;
            }
            let start = std::time::Instant::now();
            let archive = file.file_name().unwrap().to_string_lossy().into_owned();
            let unpacker = crate::library::install::Unpacker { seven_zip: seven.as_deref(), ..Default::default() };
            let ready = setup.stage(&file, judge, unpacker, None).and_then(|mut staged| {
                let state = crate::library::fomod::file_state(judge, &LoadOrder::default(), &setup.mods_dir());
                staged.fomod_ready(state, judge)?;
                let asked = staged.question();
                if asked.is_some() {
                    // (its own suggestions, or everything it offers)
                    let all = std::env::var_os("STROMA_ALL").map_or_default(|_| staged.everything());
                    staged.answer_fomod(&all, judge)?;
                }
                Ok((staged, asked))
            });
            let line = match ready {
                Ok((staged, asked)) => {
                    let (look, root) = (staged.look(), staged.root());
                    // (each part's files are at their paths in it)
                    let parts = staged.info.parts();
                    let part = |path: &str| {
                        let (top, rest) = path.split_once('\\')?;
                        parts.iter().flat_map(|p| &p.list).any(|p| p.folder == top).then(|| rest.to_owned())
                    };
                    let mut dead = Vec::new();
                    let _ = walk(&root, "", &[], &mut |path, file| {
                        let inside = part(path).unwrap_or_else(|| path.to_owned());
                        if matches!(
                            judge.plugin.unwrap().uses(&inside, file, judge.game),
                            Use::Elsewhere | Use::Broken(_)
                        ) {
                            dead.push(path.to_owned());
                        }
                        ControlFlow::Continue(())
                    });
                    serde_json::json!({ "archive": archive, "root": staged.layout().root, "used": look.used,
                        "some": look.some, "trouble": look.trouble, "dead": dead,
                        "parts": parts.map(|p| (p.kind, p.list.into_iter().map(|p| p.folder).collect::<Vec<_>>())), "installer": asked.is_some(), "answers": staged.info.fomod, "unfound": staged.unfound(),
                        "ms": u64::try_from(start.elapsed().as_millis()).unwrap() })
                }
                Err(e) => serde_json::json!({ "archive": archive, "error": e.to_string() }),
            };
            println!("{line}");
        }
    }
}
