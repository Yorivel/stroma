//! A game described by a file: the plugin of a game whose mods are files for the game's own folder, where only what
//! goes where is the game's own. `src-tauri\plugins\cyberpunk2077.toml` is the one to copy.
//!
//! ```toml
//! [game]                                  # which game it is ([`Game`])
//! name = "Cyberpunk 2077"
//! steam-app-id = 1091500
//! exe = 'bin\x64\Cyberpunk2077.exe'
//! nexus-mods = "cyberpunk2077"            # its name in Nexus Mods' addresses, and its number there
//! nexus-mods-id = 3333
//!
//! [start]                                 # Stroma starts the exe itself ([`Start::Exe`])
//! arguments = ["--launcher-skip"]
//!
//! [mods]
//! folders = ["archive", "bin"]            # the game's folders mods add to
//! [mods.loose-files]
//! "*.archive" = 'archive\pc\mod'          # loose in a mod's archive: where these go
//!
//! [packed]                                # mods' archives with files packed inside ([`packed`](crate::packed))
//! folder = 'archive\pc\mod'               # where they are, and their names
//! files = "*.archive"
//! format = "redengine"                    # how they are read ([`Format`](crate::packed::Format))
//! order = "modlist.txt"                   # the file there that says in which order they load: the first wins
//! names = { url = "https://...", sha256 = "...", file = "paths.csv", source = "..." }
//!                                         # the game's own paths, for files no list names ([`NameList`](crate::packed::NameList))
//!
//! [rebuilt]
//! folders = ['r6\cache']                  # in Game Output, dropped after a game update
//! ```
//!
//! Only `[game]` and `folders` have to be there. A name it doesn't know is an error, so a typing mistake is found.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::packed::{Archives, Contest, Format};
use crate::{io, is_document, Game, GamePlugin, Making, ModFile, Prepared, Progress, Result, Start, Use};

/// The file, as it is written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct File {
    game: GameTable,
    #[serde(default)]
    start: StartTable,
    mods: ModsTable,
    packed: Option<PackedTable>,
    #[serde(default)]
    rebuilt: RebuiltTable,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct GameTable {
    name: String,
    steam_app_id: u32,
    exe: String,
    nexus_mods: String,
    nexus_mods_id: u64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct StartTable {
    arguments: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ModsTable {
    folders: Vec<String>,
    #[serde(default)]
    loose_files: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct PackedTable {
    folder: String,
    files: String,
    format: Format,
    order: String,
    names: Option<crate::packed::NameList>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RebuiltTable {
    folders: Vec<String>,
}

/// A game described by a file.
#[derive(Debug)]
pub struct Described {
    /// The game's name, for people.
    pub name: String,
    game: Game,
    arguments: Vec<&'static str>,
    folders: Vec<&'static str>,
    /// The endings of loose files (`.archive`), each with the folder they go to.
    loose_files: Vec<(String, String)>,
    packed: Option<Archives>,
    rebuilt: Vec<&'static str>,
}

/// `text` for the rest of the run: the plugins are read once, at its start.
fn keep(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

impl Described {
    /// Reads the file's `text`.
    ///
    /// # Errors
    /// What is wrong with it, and where.
    pub fn read(text: &str) -> std::result::Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        let inside = |path: &String| {
            let ok = !path.is_empty()
                && !path.contains([':', '/'])
                && path.split('\\').all(|p| !["", "."].contains(&p) && p != "..");
            ok.then_some(()).ok_or_else(|| format!("\"{path}\" isn't a path in the game's folder, like bin\\x64"))
        };
        let paths = [&file.game.exe].into_iter().chain(&file.mods.folders).chain(file.mods.loose_files.values());
        let packed = file.packed.iter().flat_map(|p| [&p.folder, &p.order]);
        paths.chain(&file.rebuilt.folders).chain(packed).try_for_each(inside)?;
        let ending = |pattern: &str| match pattern.strip_prefix('*') {
            Some(end) if end.starts_with('.') && !end.contains('*') => Ok(end.to_ascii_lowercase()),
            _ => Err(format!("\"{pattern}\" isn't a kind of file, like *.archive")),
        };
        let loose = file.mods.loose_files.into_iter().map(|(pattern, folder)| Ok((ending(&pattern)?, folder)));
        let archives = |p: PackedTable| {
            let ending = ending(&p.files)?;
            if let Some(names) = &p.names {
                names.check()?;
            }
            Ok::<_, String>(Archives {
                folder: keep(p.folder),
                ending,
                order_file: p.order,
                format: p.format,
                names: p.names,
            })
        };
        Ok(Self {
            name: file.game.name,
            game: Game {
                steam_app_id: file.game.steam_app_id,
                exe: keep(file.game.exe),
                nexus_domain: keep(file.game.nexus_mods),
                nexus_game_id: file.game.nexus_mods_id,
            },
            arguments: file.start.arguments.into_iter().map(keep).collect(),
            folders: file.mods.folders.into_iter().map(keep).collect(),
            loose_files: loose.collect::<std::result::Result<_, String>>()?,
            packed: file.packed.map(archives).transpose()?,
            rebuilt: file.rebuilt.folders.into_iter().map(keep).collect(),
        })
    }
}

impl GamePlugin for Described {
    fn game(&self) -> &Game {
        &self.game
    }

    fn start(&self) -> Start<'_> {
        Start::Exe { arguments: &self.arguments }
    }

    fn content_folders(&self) -> &[&'static str] {
        &self.folders
    }

    /// Puts the loose files at the archive's top into their folders.
    fn prepare(&self, root: &Path) -> Result<Prepared> {
        for entry in std::fs::read_dir(root).map_err(io("read", root))? {
            let entry = entry.map_err(io("read", root))?;
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let folder = self.loose_files.iter().find(|(end, _)| name.ends_with(end));
            let Some((_, folder)) = folder.filter(|_| entry.path().is_file()) else { continue };
            let folder = root.join(folder);
            std::fs::create_dir_all(&folder).map_err(io("create", &folder))?;
            std::fs::rename(entry.path(), folder.join(entry.file_name())).map_err(io("move", entry.path()))?;
        }
        Ok(Prepared::default())
    }

    fn shares(&self, path: &str) -> bool {
        !path.contains('\\') && is_document(path)
    }

    fn packed(&self, game: &Path, files: &[ModFile]) -> Vec<Contest> {
        self.packed.as_ref().map_or_default(|a| a.contests(game, files))
    }

    fn packed_names(&self) -> Option<&crate::packed::NameList> {
        self.packed.as_ref()?.names.as_ref()
    }

    /// The order of the mods' archives, where the user chose another than the game's.
    fn make(&self, game: &Path, files: &[ModFile], _: &Path, _: Progress) -> Result<Making> {
        let made = self.packed.as_ref().and_then(|a| a.order_for_choices(game, files)).into_iter().collect();
        Ok(Making { made, ..Making::default() })
    }

    fn uses(&self, path: &str, _: &Path, game: Option<&Path>) -> Use {
        let top = path.split('\\').next().unwrap_or(path);
        // (what the game has at its top is its own, also when the file here doesn't name it)
        if path.contains('\\') && self.folders.iter().any(|f| f.eq_ignore_ascii_case(top))
            || game.is_some_and(|game| game.join(top).exists())
        {
            Use::Used
        } else if is_document(path) {
            Use::Nothing
        } else {
            Use::Elsewhere
        }
    }

    fn rebuilt(&self) -> &[&'static str] {
        &self.rebuilt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"
        [game]
        name = "A Game"
        steam-app-id = 1
        exe = 'bin\game.exe'
        nexus-mods = "agame"
        nexus-mods-id = 2
        [mods]
        folders = ["archive", "bin"]
        loose-files = { "*.Archive" = 'archive\mod' }
    "#;

    #[test]
    fn a_game_is_read_from_its_file() {
        let game = Described::read(TEXT).unwrap();
        assert_eq!((game.game().exe, game.game().nexus_domain), (r"bin\game.exe", "agame"));
        assert_eq!(game.start(), Start::Exe { arguments: &[] });
        for (from, to, says) in [
            ("nexus-mods-id = 2", "nexus-mod-id = 2", "nexus-mod-id"),
            (r"bin\game.exe", r"..\game.exe", "isn't a path in the game's folder"),
            (r"archive\mod", r"C:\Windows", "isn't a path in the game's folder"),
            ("*.Archive", "x.archive", "isn't a kind of file"),
        ] {
            let e = Described::read(&TEXT.replace(from, to)).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
    }

    #[test]
    fn loose_files_go_to_their_folder() {
        let tmp = tempfile::tempdir().unwrap();
        for file in ["a.archive", "README.txt"] {
            std::fs::write(tmp.path().join(file), "").unwrap();
        }
        Described::read(TEXT).unwrap().prepare(tmp.path()).unwrap();
        assert!(tmp.path().join(r"archive\mod\a.archive").is_file() && tmp.path().join("README.txt").is_file());
    }

    #[test]
    fn the_game_uses_what_is_in_its_folders() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("tools")).unwrap();
        let game = Described::read(TEXT).unwrap();
        for (path, used) in [
            (r"Archive\mod\a.archive", Use::Used),
            (r"tools\x.exe", Use::Used),
            (r"other\x.exe", Use::Elsewhere),
            ("a.archive", Use::Elsewhere),
            ("README.md", Use::Nothing),
            (r"Screenshots\a.png", Use::Nothing),
        ] {
            assert_eq!(game.uses(path, Path::new(""), Some(tmp.path())), used, "{path}");
        }
    }
}
