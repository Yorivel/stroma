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
//! through = ['skse64_loader.exe']         # a script extender's loader: started in the exe's place when a mod brings it
//! folder-dll = 'bin\x64\powrprof.dll'      # a system DLL the exe imports, beside it: Stroma's folder DLL goes there,
//!                                         # so a start outside Stroma plays the mods ([`FolderDll`], [`FOLDER_DLLS`])
//!
//! [mods]
//! folders = ["archive", "bin"]            # the game's folders mods add to
//! inside = 'Data'                         # most archives start in this folder: with a top folder or a loose file of it,
//!                                         # all else at the archive's top goes there too, but documents and top files
//! top-files = ["*.dll", "*enblocal.ini"]  # files that belong beside the exe, at the game folder's top
//! [mods.loose-files]
//! "*.archive" = 'archive\pc\mod'          # loose in a mod's archive: where these go, and with each the files of its name
//!                                         # (`a.ini` beside `a.esp`; not a readme); also by more of the name, "*_KID.ini"
//! [mods.top-folders]
//! Override = 'Data\Override'              # a folder at a mod's top that belongs further in (The Witcher's)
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
//!
//! [profile-folders]                       # where its saves and settings are, for profiles with their own
//! saves = ['%SAVEDGAMES%\Game']           # ([`ProfileFolders`], [`PROFILE_ROOTS`])
//! settings = ['%LOCALAPPDATA%\Game\settings.json']
//! ```
//!
//! ```toml
//! [official]                              # official files Steam's record of the game doesn't have ([`Official`])
//! listed = { list = 'Game.ccc', folder = 'Data', files = ["*.esl", "*.bsa"] } # what the game downloads itself
//! tools = [1946180]                       # Steam apps that put their files into the game's folder
//! unpacked = { 'Data\Scripts.zip' = 'Data' } # their archives, and where they are unpacked to
//! written = ['Debug.log', 'Logs\*']       # what the game or its tools write
//! ```
//!
//! ```toml
//! [plugin-files]                          # the game's own plugins, which load by a list ([`PluginFiles`])
//! folder = 'Data'
//! files = ["*.esm", "*.esl", "*.esp"]
//! always = ["Game.esm"]                   # those it loads itself, first, and its list of more of them
//! always-listed = 'Game.ccc'
//! list = '%LOCALAPPDATA%\Game\Plugins.txt'
//! ```
//!
//! ```toml
//! [requirements]                          # what mods' Nexus pages list as required ([`Needs`])
//! by-stroma = [633]                       # pages of programs whose work Stroma does: nothing is missing without them
//! elsewhere = { "skse.silverlock.org" = 30379 } # a mod named by an address of its own: its Nexus page
//! by-file = { 'skse64_loader.exe' = 30379 } # a mod known by a file, wherever it was downloaded
//! ```
//!
//! Only `[game]` and `folders` have to be there. A name it doesn't know is an error, so a typing mistake is found.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::packed::{Archives, Contest, Format};
use crate::{
    check_profile_path, io, is_document, is_leftover, FolderDll, Game, GamePlugin, Listed, Making, ModFile, Needs,
    Official, PluginFiles, Prepared, ProfileFolders, Progress, Result, Start, Use, FOLDER_DLLS,
};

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
    #[serde(default)]
    profile_folders: ProfileFoldersTable,
    official: Option<OfficialTable>,
    plugin_files: Option<PluginFilesTable>,
    requirements: Option<RequirementsTable>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RequirementsTable {
    #[serde(default)]
    by_stroma: Vec<u64>,
    #[serde(default)]
    elsewhere: BTreeMap<String, u64>,
    #[serde(default)]
    by_file: BTreeMap<String, u64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct PluginFilesTable {
    folder: String,
    files: Vec<String>,
    #[serde(default)]
    always: Vec<String>,
    always_listed: Option<String>,
    list: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct OfficialTable {
    listed: Option<ListedTable>,
    #[serde(default)]
    tools: Vec<u32>,
    #[serde(default)]
    unpacked: BTreeMap<String, String>,
    #[serde(default)]
    written: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ListedTable {
    list: String,
    folder: String,
    files: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ProfileFoldersTable {
    #[serde(default)]
    saves: Vec<String>,
    #[serde(default)]
    settings: Vec<String>,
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
    #[serde(default)]
    arguments: Vec<String>,
    #[serde(default)]
    through: Vec<String>,
    folder_dll: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ModsTable {
    folders: Vec<String>,
    inside: Option<String>,
    #[serde(default)]
    top_files: Vec<String>,
    #[serde(default)]
    loose_files: BTreeMap<String, String>,
    #[serde(default)]
    top_folders: BTreeMap<String, String>,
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
    through: Vec<&'static str>,
    folder_dll: Option<&'static str>,
    folders: Vec<&'static str>,
    /// What a mod's content can start with: `folders`, and the top folders' names.
    content: Vec<&'static str>,
    /// The endings of loose files (`.archive`), each with the folder they go to.
    loose_files: Vec<(String, String)>,
    /// The folder most archives start in.
    inside: Option<String>,
    /// The endings of the files that belong at the game folder's top.
    top_files: Vec<String>,
    /// Folders at a mod's top (`Override`), each with the folder it belongs in (`Data\Override`).
    top_folders: Vec<(String, String)>,
    packed: Option<Archives>,
    rebuilt: Vec<&'static str>,
    profile_folders: ProfileFolders,
    official: Option<Official>,
    plugin_files: Option<PluginFiles>,
    needs: Option<Needs>,
}

/// Moves the folder `from` to `to`, into what is there already (a file of the same name there gives way).
fn merge_into(from: &Path, to: &Path) -> Result<()> {
    if !to.exists() {
        let parent = to.parent().unwrap_or(to);
        std::fs::create_dir_all(parent).map_err(io("create", parent))?;
        return std::fs::rename(from, to).map_err(io("move", from));
    }
    for entry in std::fs::read_dir(from).map_err(io("read", from))? {
        let entry = entry.map_err(io("read", from))?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() && target.is_dir() {
            merge_into(&entry.path(), &target)?;
        } else {
            if target.is_file() {
                std::fs::remove_file(&target).map_err(io("replace", &target))?;
            }
            std::fs::rename(entry.path(), &target).map_err(io("move", entry.path()))?;
        }
    }
    std::fs::remove_dir(from).map_err(io("remove", from))
}

/// `text` for the rest of the run: the plugins are read once, at its start.
fn keep(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// Whether `path` is one in the game's folder.
fn inside(path: &String) -> std::result::Result<(), String> {
    let ok = !path.is_empty()
        && !path.contains([':', '/'])
        && path.split('\\').all(|p| !["", "."].contains(&p) && p != "..");
    ok.then_some(()).ok_or_else(|| format!("\"{path}\" isn't a path in the game's folder, like bin\\x64"))
}

/// The end of the names `pattern` means, lower case (`*.archive`: `.archive`).
fn ending(pattern: &str) -> std::result::Result<String, String> {
    match pattern.strip_prefix('*') {
        Some(end) if end.contains('.') && !end.ends_with('.') && !end.contains('*') => Ok(end.to_ascii_lowercase()),
        _ => Err(format!("\"{pattern}\" isn't a kind of file, like *.archive")),
    }
}

fn plugin_files(table: PluginFilesTable) -> std::result::Result<PluginFiles, String> {
    let PluginFilesTable { folder, files, always, always_listed, list } = table;
    [&folder].into_iter().chain(&always_listed).try_for_each(inside)?;
    check_profile_path(&list)?;
    let endings = files.iter().map(|p| ending(p)).collect::<std::result::Result<_, _>>()?;
    Ok(PluginFiles { folder, endings, always, always_listed, list: keep(list) })
}

/// Whether the folder DLL is one Stroma carries, beside the exe of a game it starts itself.
fn folder_dll(file: &File) -> std::result::Result<(), String> {
    let Some(dll) = &file.start.folder_dll else { return Ok(()) };
    // (the loader would start a game that has the virtual file system twice: not built, as no game needs it)
    if !file.start.through.is_empty() {
        return Err(format!("\"{dll}\" can't be the folder DLL of a game started through a loader"));
    }
    let (folder, name) = dll.rsplit_once('\\').unwrap_or(("", dll));
    let exe_folder = file.game.exe.rsplit_once('\\').map_or("", |(folder, _)| folder);
    if !FOLDER_DLLS.iter().any(|known| known.eq_ignore_ascii_case(name)) {
        return Err(format!("\"{dll}\" can't be the folder DLL: Stroma's is built as {}", FOLDER_DLLS.join(" or ")));
    }
    if !folder.eq_ignore_ascii_case(exe_folder) {
        return Err(format!("\"{dll}\" can't be the folder DLL: it goes beside the exe, which imports it"));
    }
    Ok(())
}

impl Described {
    /// Reads the file's `text`.
    ///
    /// # Errors
    /// What is wrong with it, and where.
    pub fn read(text: &str) -> std::result::Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        let paths = [&file.game.exe].into_iter().chain(&file.start.folder_dll).chain(&file.mods.folders);
        let paths = paths.chain(file.mods.loose_files.values()).chain(file.mods.top_folders.values());
        let packed = file.packed.iter().flat_map(|p| [&p.folder, &p.order]);
        let known = file.requirements.iter().flat_map(|r| r.by_file.keys());
        paths
            .chain(known)
            .chain(&file.mods.inside)
            .chain(&file.rebuilt.folders)
            .chain(&file.start.through)
            .chain(packed)
            .try_for_each(inside)?;
        if let Some(official) = &file.official {
            let listed = official.listed.iter().flat_map(|l| [&l.list, &l.folder]);
            listed.chain(official.unpacked.iter().flat_map(|(zip, to)| [zip, to])).try_for_each(inside)?;
            let folder = |path: &String| path.strip_suffix(r"\*").unwrap_or(path).to_owned();
            official.written.iter().map(folder).try_for_each(|path| {
                if path.contains('*') {
                    return Err(format!("\"{path}\" has a * that isn't its last folder's, like Logs\\*"));
                }
                inside(&path)
            })?;
        }
        folder_dll(&file)?;
        if let Some(name) = file.mods.top_folders.keys().find(|name| inside(name).is_err() || name.contains('\\')) {
            return Err(format!("\"{name}\" isn't a folder's name, like Override"));
        }
        let profile = &file.profile_folders;
        profile.saves.iter().chain(&profile.settings).try_for_each(|p| check_profile_path(p))?;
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
        let official = |table: OfficialTable| {
            let listed = |l: ListedTable| {
                let endings = l.files.iter().map(|p| ending(p)).collect::<std::result::Result<_, _>>()?;
                Ok::<_, String>(Listed { list: l.list, folder: l.folder, endings })
            };
            Ok::<_, String>(Official {
                listed: table.listed.map(listed).transpose()?,
                tools: table.tools,
                unpacked: table.unpacked.into_iter().collect(),
                written: table.written,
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
            through: file.start.through.into_iter().map(keep).collect(),
            folder_dll: file.start.folder_dll.map(keep),
            content: file.mods.folders.iter().chain(file.mods.top_folders.keys()).cloned().map(keep).collect(),
            folders: file.mods.folders.into_iter().map(keep).collect(),
            loose_files: loose.collect::<std::result::Result<_, String>>()?,
            inside: file.mods.inside,
            top_files: file.mods.top_files.iter().map(|p| ending(p)).collect::<std::result::Result<_, _>>()?,
            top_folders: file.mods.top_folders.into_iter().collect(),
            packed: file.packed.map(archives).transpose()?,
            rebuilt: file.rebuilt.folders.into_iter().map(keep).collect(),
            profile_folders: ProfileFolders {
                saves: Vec::leak(file.profile_folders.saves.into_iter().map(keep).collect()),
                settings: Vec::leak(file.profile_folders.settings.into_iter().map(keep).collect()),
            },
            official: file.official.map(official).transpose()?,
            plugin_files: file.plugin_files.map(plugin_files).transpose()?,
            needs: file.requirements.map(|r| Needs {
                by_stroma: r.by_stroma,
                elsewhere: r.elsewhere.into_iter().collect(),
                by_file: r.by_file.into_iter().collect(),
            }),
        })
    }
}

/// The names in `dir`, each with whether it is a folder.
fn names(dir: &Path) -> Result<Vec<(String, bool)>> {
    let entry = |e: std::io::Result<std::fs::DirEntry>| {
        let e = e.map_err(io("read", dir))?;
        Ok((e.file_name().to_string_lossy().into_owned(), e.path().is_dir()))
    };
    std::fs::read_dir(dir).map_err(io("read", dir))?.map(entry).collect()
}

/// Whether anything in `dir` is more than a document (a folder of screenshots has nothing else).
fn has_content(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        if e.path().is_dir() {
            has_content(&e.path())
        } else {
            !is_document(&e.file_name().to_string_lossy())
        }
    })
}

impl Described {
    /// The folder that files named `name` go to when they lie loose.
    fn loose_place(&self, name: &str) -> Option<&String> {
        let name = name.to_ascii_lowercase();
        self.loose_files.iter().find(|(end, _)| name.ends_with(end)).map(|(_, folder)| folder)
    }

    /// Whether a file named `name` belongs at the game folder's top.
    fn is_top_file(&self, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        self.top_files.iter().any(|end| lower.ends_with(end))
            || self.through.iter().any(|t| t.eq_ignore_ascii_case(name))
    }

    /// Whether these names, a folder's, are a tool's: it has a program that isn't the script extender's loader.
    fn is_tool(&self, names: &[(String, bool)]) -> bool {
        names.iter().any(|(name, dir)| !dir && name.to_ascii_lowercase().ends_with(".exe") && !self.is_top_file(name))
    }

    /// Whether the archive's files at `root` start in the `inside` folder: something of it is there, and neither a tool
    /// nor any of the game's own top folders.
    fn starts_inside(&self, root: &Path) -> bool {
        let Ok(names) = names(root) else { return false };
        let is_in = |folder: &str, name: &str| folder.eq_ignore_ascii_case(name);
        !self.is_tool(&names)
            && !names.iter().any(|(name, dir)| *dir && self.folders.iter().any(|f| is_in(f, name)))
            && names.iter().any(|(name, dir)| {
                if *dir {
                    self.top_folders.iter().any(|(top, _)| is_in(top, name))
                } else {
                    self.loose_place(name).is_some()
                }
            })
    }

    /// Moves what is at `root` into its folder `inside`, but documents, top files, and what has a place of its own.
    fn gather(&self, root: &Path, inside: &str) -> Result<()> {
        for (name, dir) in names(root)? {
            let stays = if dir {
                is_leftover(&format!("{name}\\"))
                    || self.top_folders.iter().any(|(top, _)| top.eq_ignore_ascii_case(&name))
                    || !has_content(&root.join(&name))
            } else {
                is_leftover(&name) || is_document(&name) || self.is_top_file(&name) || self.loose_place(&name).is_some()
            };
            if !stays {
                let to = root.join(inside).join(&name);
                std::fs::create_dir_all(root.join(inside)).map_err(io("create", root.join(inside)))?;
                std::fs::rename(root.join(&name), &to).map_err(io("move", root.join(&name)))?;
            }
        }
        Ok(())
    }
}

impl GamePlugin for Described {
    fn game(&self) -> &Game {
        &self.game
    }

    fn start(&self) -> Start<'_> {
        Start::Exe { arguments: &self.arguments, through: &self.through }
    }

    fn content_folders(&self) -> &[&'static str] {
        &self.content
    }

    /// Puts the top folders and the loose files at the archive's top into their folders.
    fn prepare(&self, root: &Path) -> Result<Prepared> {
        if let Some(inside) = self.inside.as_ref().filter(|_| self.starts_inside(root)) {
            self.gather(root, inside)?;
        }
        for entry in std::fs::read_dir(root).map_err(io("read", root))? {
            let entry = entry.map_err(io("read", root))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let place = self.top_folders.iter().find(|(top, _)| top.eq_ignore_ascii_case(&name));
            if let Some((_, place)) = place.filter(|_| entry.path().is_dir()) {
                merge_into(&entry.path(), &root.join(place))?;
            }
        }
        let mut loose = Vec::new();
        for entry in std::fs::read_dir(root).map_err(io("read", root))? {
            let entry = entry.map_err(io("read", root))?;
            if entry.path().is_file() {
                loose.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        let stem = |name: &str| name.rsplit_once('.').map_or(name, |(stem, _)| stem).to_lowercase();
        let place = |name: &str| self.loose_place(name);
        let known: BTreeMap<String, &String> = loose.iter().filter_map(|n| Some((stem(n), place(n)?))).collect();
        for name in &loose {
            // (`a.ini` goes with `a.esp`: it is that plugin's)
            let beside = || known.get(&stem(name)).copied().filter(|_| !is_document(name));
            let Some(folder) = place(name).or_else(beside) else { continue };
            let (from, folder) = (root.join(name), root.join(folder));
            std::fs::create_dir_all(&folder).map_err(io("create", &folder))?;
            std::fs::rename(&from, folder.join(name)).map_err(io("move", &from))?;
        }
        Ok(Prepared::default())
    }

    fn shares(&self, path: &str) -> bool {
        is_leftover(path) || !path.contains('\\') && is_document(path)
    }

    fn packed(&self, game: &Path, files: &[ModFile]) -> Vec<Contest> {
        self.packed.as_ref().map_or_default(|a| a.contests(game, files))
    }

    fn packed_order(&self) -> Option<String> {
        self.packed.as_ref().map(Archives::order_path)
    }

    fn packed_names(&self) -> Option<&crate::packed::NameList> {
        self.packed.as_ref()?.names.as_ref()
    }

    /// The order of the mods' archives, where the user chose another than the game's.
    fn make(&self, game: &Path, files: &[ModFile], _: &Path, _: Progress) -> Result<Making> {
        let made = self.packed.as_ref().and_then(|a| a.order_for_choices(game, files)).into_iter().collect();
        Ok(Making { made, ..Making::default() })
    }

    fn uses(&self, path: &str, file: &Path, game: Option<&Path>) -> Use {
        let top = path.split('\\').next().unwrap_or(path);
        if is_leftover(path) {
            return Use::Nothing;
        }
        // (a program with its DLLs is a tool: the DLLs aren't the game's)
        let of_a_tool = || self.is_tool(&file.parent().and_then(|dir| names(dir).ok()).unwrap_or_default());
        if !path.contains('\\') && self.is_top_file(path) && !of_a_tool() {
            return Use::Used;
        }
        // (the game looks for its plugins in their folder, not in one there: an author's other version of it)
        if self.plugin_files.as_ref().is_some_and(|p| {
            let name = path.to_ascii_lowercase();
            p.endings.iter().any(|end| name.ends_with(end))
                && !name.rsplit_once('\\').is_some_and(|(folder, _)| folder.eq_ignore_ascii_case(&p.folder))
        }) {
            return Use::Elsewhere;
        }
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

    fn profile_folders(&self) -> ProfileFolders {
        self.profile_folders
    }

    fn official(&self) -> Option<&Official> {
        self.official.as_ref()
    }

    fn plugin_files(&self) -> Option<&PluginFiles> {
        self.plugin_files.as_ref()
    }

    fn needs(&self) -> Option<&Needs> {
        self.needs.as_ref()
    }

    /// `folder-dll`: the mods' DLLs that take the place of the exe's imports (`RED4ext`'s `winmm.dll`) load with the
    /// virtual file system there, as in a launch from Stroma.
    fn folder_dll(&self) -> Option<FolderDll> {
        self.folder_dll.map(|path| FolderDll { path, asi_exe: Some(self.game.exe), loader: None })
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
        assert_eq!(game.start(), Start::Exe { arguments: &[], through: &[] });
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
    fn plugin_files_load_by_a_list_in_the_users_folders() {
        assert_eq!(Described::read(TEXT).unwrap().plugin_files(), None);
        let table = "folder = 'Data'\nfiles = ['*.ESM', '*.esp']\nalways-listed = 'G.ccc'\nlist = '%LOCALAPPDATA%\\G\\Plugins.txt'";
        let with =
            |table: &str| Described::read(&format!("{}\n[plugin-files]\n{table}", TEXT.replace("bin\"]", "Data\"]")));
        let game = with(table).unwrap();
        let read = game.plugin_files().unwrap();
        assert_eq!((read.folder.as_str(), read.list), ("Data", r"%LOCALAPPDATA%\G\Plugins.txt"));
        let used = |path: &str| game.uses(path, Path::new(""), None);
        assert_eq!((used(r"data\a.esp"), used(r"Data\esp\a.esp")), (Use::Used, Use::Elsewhere));
        assert_eq!((read.endings.as_slice(), read.always.len()), (&[".esm".to_owned(), ".esp".to_owned()][..], 0));
        for (from, to) in [("'Data'", r"'..\Data'"), ("%LOCALAPPDATA%", "C:"), ("*.esp", "esp")] {
            assert!(with(&table.replace(from, to)).is_err(), "{to}");
        }
    }

    #[test]
    fn a_loader_that_starts_the_game_is_named_by_its_path() {
        let with = |start: &str| Described::read(&TEXT.replace("[mods]", &format!("[start]\n{start}\n[mods]")));
        let game = with(r"through = ['bin\loader.exe']").unwrap();
        assert_eq!(game.start(), Start::Exe { arguments: &[], through: &[r"bin\loader.exe"] });
        for (start, says) in [
            (r"through = ['..\loader.exe']", "isn't a path in the game's folder"),
            ("through = ['loader.exe']\nfolder-dll = 'bin\\powrprof.dll'", "started through a loader"),
        ] {
            let e = with(start).unwrap_err();
            assert!(e.contains(says), "{start}: {e}");
        }
    }

    #[test]
    fn a_folder_dll_is_one_stroma_carries_beside_the_exe() {
        assert_eq!(Described::read(TEXT).unwrap().folder_dll(), None);
        let with =
            |dll: &str| Described::read(&TEXT.replace("[mods]", &format!("[start]\nfolder-dll = '{dll}'\n[mods]")));
        let dll = with(r"bin\PowrProf.dll").unwrap().folder_dll();
        assert_eq!(dll, Some(FolderDll { path: r"bin\PowrProf.dll", asi_exe: Some(r"bin\game.exe"), loader: None }));
        for (dll, says) in
            [(r"bin\winmm.dll", "Stroma's is built as"), ("pdh.dll", "beside the exe"), (r"..\pdh.dll", "isn't a path")]
        {
            let e = with(dll).unwrap_err();
            assert!(e.contains(says), "{dll}: {e}");
        }
    }

    #[test]
    fn profile_folders_are_paths_in_the_users_folders() {
        assert_eq!(Described::read(TEXT).unwrap().profile_folders(), ProfileFolders::default());
        let with = |saves: &str| {
            Described::read(&format!(
                "{TEXT}\n[profile-folders]\nsaves = ['{saves}']\nsettings = ['%APPDATA%\\G\\a.ini']"
            ))
        };
        let read = with(r"%SavedGames%\G\*").unwrap().profile_folders();
        assert_eq!((read.saves, read.settings), (&[r"%SavedGames%\G\*"][..], &[r"%APPDATA%\G\a.ini"][..]));
        for wrong in [r"C:\Saves", r"%TEMP%\G", r"%APPDATA%", r"%APPDATA%\..\G", r"%APPDATA%\G\a*", r"%APPDATA%\G/x"] {
            let e = with(wrong).unwrap_err();
            assert!(e.contains("isn't a path in one of the user's folders"), "{wrong}: {e}");
        }
    }

    #[test]
    fn official_files_are_named_by_paths_in_the_game() {
        assert_eq!(Described::read(TEXT).unwrap().official(), None);
        let with = |table: &str| Described::read(&format!("{TEXT}\n[official]\n{table}"));
        let read = with(
            "listed = { list = 'G.ccc', folder = 'Data', files = ['*.ESL'] }\ntools = [7]\nunpacked = { 'Data\\S.zip' = 'Data' }\nwritten = ['Logs\\*']",
        );
        let official = Official {
            listed: Some(Listed { list: "G.ccc".into(), folder: "Data".into(), endings: vec![".esl".into()] }),
            tools: vec![7],
            unpacked: vec![(r"Data\S.zip".into(), "Data".into())],
            written: vec![r"Logs\*".into()],
        };
        assert_eq!(read.unwrap().official(), Some(&official));
        for (table, says) in [
            (r"written = ['..\a.log']", "isn't a path in the game's folder"),
            ("written = ['*.log']", "has a * that"),
            (r"unpacked = { 'a.zip' = 'C:\' }", "isn't a path in the game's folder"),
            ("listed = { list = 'G.ccc', folder = 'Data', files = ['esl'] }", "isn't a kind of file"),
        ] {
            let e = with(table).unwrap_err();
            assert!(e.contains(says), "{table}: {e}");
        }
    }

    #[test]
    fn loose_files_go_to_their_folder() {
        let tmp = tempfile::tempdir().unwrap();
        for file in ["a.archive", "A.ini", "a.txt", "other.ini", "b_kid.ini", "README.txt"] {
            std::fs::write(tmp.path().join(file), "").unwrap();
        }
        let text = TEXT.replace("loose-files = {", "loose-files = { \"*_KID.ini\" = 'bin',");
        Described::read(&text).unwrap().prepare(tmp.path()).unwrap();
        // (a file named as one that goes there goes with it, but a readme; another stays)
        for file in
            [r"archive\mod\a.archive", r"archive\mod\A.ini", r"bin\b_kid.ini", "a.txt", "other.ini", "README.txt"]
        {
            assert!(tmp.path().join(file).is_file(), "{file}");
        }
    }

    #[test]
    fn an_archive_that_starts_in_the_data_folder_goes_there_whole() {
        let text = TEXT
            .replace("[mods]", "[mods]\ninside = 'Data'\ntop-files = ['*.dll']")
            .replace(r#""archive", "bin""#, r#""Data", "enb""#)
            .replace(
                r#"{ "*.Archive" = 'archive\mod' }"#,
                r"{ '*.esp' = 'Data' }
top-folders = { Meshes = 'Data\meshes' }",
            );
        let game = Described::read(&text).unwrap();
        let laid = |files: &[&str]| {
            let tmp = tempfile::tempdir().unwrap();
            for file in files {
                let path = tmp.path().join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "").unwrap();
            }
            game.prepare(tmp.path()).unwrap();
            move |file: &str| tmp.path().join(file).is_file()
        };
        let there = laid(&[
            "a.esp",
            "other.ini",
            r"Seasons\a.ini",
            r"meshes\b.nif",
            r"Pictures\c.png",
            r"fomod\info.xml",
            "d.dll",
            "readme.txt",
        ]);
        for file in [
            r"Data\a.esp",
            r"Data\other.ini",
            r"Data\Seasons\a.ini",
            r"Data\meshes\b.nif",
            r"Pictures\c.png",
            r"fomod\info.xml",
            "d.dll",
            "readme.txt",
        ] {
            assert!(there(file), "{file}");
        }
        // (it starts at the game's folder; and nothing says where it starts)
        assert!(laid(&["a.ini", r"enb\b.fx", r"meshes\c.nif"])("a.ini"));
        assert!(laid(&["a.ini", r"Option\b.nif"])(r"Option\b.nif"));
        assert!(laid(&["Tool.exe", "Tool.ini", r"meshes\b.nif"])("Tool.ini"));
    }

    #[test]
    fn a_dll_beside_the_exe_is_used_but_not_a_tools() {
        let text = TEXT.replace("[mods]", "[start]\nthrough = ['loader.exe']\n[mods]\ntop-files = ['*.dll']");
        let game = Described::read(&text).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let used = |file: &str| game.uses(file, &tmp.path().join(file), None);
        for file in ["loader.exe", "a.dll"] {
            std::fs::write(tmp.path().join(file), "").unwrap();
            assert_eq!(used(file), Use::Used, "{file}");
        }
        std::fs::write(tmp.path().join("Tool.exe"), "").unwrap();
        assert_eq!(used("a.dll"), Use::Elsewhere);
        assert_eq!(used("meta.ini"), Use::Nothing);
        assert!(game.shares("meta.ini") && game.shares(r"fomod\ModuleConfig.xml") && !game.shares(r"bin\meta.ini"));
    }

    #[test]
    fn top_folders_go_where_they_belong_and_merge() {
        let text = format!("{TEXT}\n[mods.top-folders]\noverride = 'Data\\Override'\nModules = 'Data\\Modules'");
        let game = Described::read(&text).unwrap();
        assert!(game.content_folders().contains(&"override"), "(not taken for a wrapping folder)");
        let tmp = tempfile::tempdir().unwrap();
        for (file, text) in [(r"Override\a.2da", "new"), (r"Override\sub\b.tga", ""), (r"Data\Override\a.2da", "old")] {
            let path = tmp.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        std::fs::create_dir_all(tmp.path().join(r"modules\m")).unwrap();
        game.prepare(tmp.path()).unwrap();
        let data = tmp.path().join("Data");
        assert_eq!(std::fs::read_to_string(data.join(r"Override\a.2da")).unwrap(), "new");
        assert!(data.join(r"Override\sub\b.tga").is_file() && data.join(r"Modules\m").is_dir());
        assert!(!tmp.path().join("Override").exists() && !tmp.path().join("modules").exists());
        let wrong = format!("{TEXT}\n[mods.top-folders]\n'a\\b' = 'Data'");
        assert!(Described::read(&wrong).unwrap_err().contains("isn't a folder's name"));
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
