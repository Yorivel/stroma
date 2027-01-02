//! A game described by a file: the plugin of a game whose mods are files for the game's own folder, where only what
//! goes where is the game's own. `src-tauri\plugins\witcher.toml` is the one to copy.
//!
//! ```toml
//! [game]                                  # which game it is ([`Game`])
//! name = "Cyberpunk 2077"
//! called = "Cyberpunk"                    # left out: the name in its exe; what Stroma calls it, when that is no good
//! steam-app-id = 1091500
//! exe = 'bin\x64\Cyberpunk2077.exe'
//! nexus-mods = "cyberpunk2077"            # its name in Nexus Mods' addresses, and its number there
//! nexus-mods-id = 3333
//!
//! [start]                                 # Stroma starts the exe itself ([`Start::Exe`])
//! arguments = ["--launcher-skip"]
//! through = ['skse64_loader.exe']         # a script extender's loader: started in the exe's place when a mod brings it
//! folder-dll = 'bin\x64\hid.dll'           # a system DLL the exe imports, beside it: Stroma's folder DLL goes there,
//!                                         # so a start outside Stroma plays the mods ([`FolderDll`], [`FOLDER_DLLS`])
//! most-processors = 31                     # threads the game gets at most, when it doesn't run with more; needs `folder-dll`
//! from-store = ["--launcher-skip"]        # what gets the store's start past its launcher, when the mods need arguments
//!
//! [mods]
//! folders = ["archive", "bin"]            # the game's folders mods add to
//! inside = 'Data'                         # most archives start in this folder: with a top folder or a loose file of it,
//!                                         # all else at the archive's top goes there too, but documents and top files
//! game-folder = 'Root'                    # a folder beside those that stands for the game's own (Root Builder's, for Mod
//!                                         # Organizer 2): what is in it goes to the top
//! top-files = ["*.dll", "*enblocal.ini"]  # files that belong beside the exe, at the game folder's top
//! foundations = ['red4ext\plugins\*']     # files of mods that others build on, `*` any part, besides the DLLs beside the
//!                                         # exe ([`GamePlugin::is_foundation`]): "Find the Faulty Mod" leaves them in longest
//! [mods.loose-files]
//! "*.archive" = 'archive\pc\mod'          # loose in a mod's archive: where these go, and with each the files of its name
//!                                         # (`a.ini` beside `a.esp`; not a readme); also by more of the name, "*_KID.ini"
//! [mods.other-folders]                    # any other folder with files `loose-files` puts in one of these: it goes there as
//! "z_*" = 'Data'                          # it is, by the start of its name, "*" the others (The Witcher's mods bring
//! "*" = 'Data\Override'                   # folders of their own names, which the game reads in its folders)
//! [mods.top-folders]
//! Override = 'Data\Override'              # a folder at a mod's top that belongs further in (The Witcher's)
//!
//! [packed]                                # mods' archives with files packed inside ([`packed`](crate::packed))
//! folder = 'archive\pc\mod'               # where they are, and their names
//! files = "*.archive"
//! format = "redengine"                    # how they are read ([`Format`](crate::packed::Format))
//! order = "modlist.txt"                   # the file there that says in which order they load: the first wins; without
//!                                         # it the plugins do, a later one's archive wins, a loose file over all
//! names = { url = "https://...", sha256 = "...", file = "paths.csv", source = "..." }
//!                                         # the game's own paths, for files no list names ([`NameList`](crate::packed::NameList))
//!
//! [rebuilt]
//! folders = ['r6\cache']                  # in Game Output, dropped after a game update
//!
//! [profile-folders]                       # where its saves and settings are, for profiles with their own
//! saves = ['%SAVEDGAMES%\Game']           # ([`ProfileFolders`], [`PROFILE_ROOTS`]; `One|Other`: [`either`])
//! settings = ['%LOCALAPPDATA%\Game\settings.json']
//! optional = []                           # settings files a profile without its own shares ([`ProfileFolders::optional`])
//! save-files = ['*.sav']                  # what one save is, to know downloaded ones by ([`SaveForm`]): a file (others
//!                                         # of its name, listed after it, go along), or a folder with that file in it
//! save-folder = { with = 'sav.dat', name = 'Save-1' }   # (its name, when an archive has the files without it)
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
//! form = 44                               # a lower one is of the game before it
//! masterlist = "https://..."               # what LOOT's team knows of them ([`PluginFiles::masterlist`])
//! newer-header = { version = 1.71, since = "1.6.1130", with = 'Data\Reads it.dll' } # ([`NewerHeader`])
//! ```
//!
//! ```toml
//! [requirements]                          # what mods' Nexus pages list as required ([`Needs`])
//! by-stroma = [633]                       # pages of programs whose work Stroma does: nothing is missing without them
//! elsewhere = { "skse.silverlock.org" = 30379 } # a mod named by an address of its own: its Nexus page
//! by-file = { 'skse64_loader.exe' = 30379 } # a mod known by a file, wherever it was downloaded
//! ```
//!
//! ```toml
//! [[tool]]                                # a program people run for the game ([`KnownTool`]), one table for each
//! name = "Checker"
//! programs = ["Checker64.exe", "Checker.exe"] # its file's names, the first that is there is meant
//! arguments = '--game-path="%GAME%"'
//! place = "game"                          # where its files go ([`ToolPlace`]); left out: a folder of its own
//! installed = ['%LOCALAPPDATA%\Programs\Checker\Checker.exe'] # where its installer puts it
//! makes = "Checker_Output"                # the folder beside its program that it fills with a finished mod
//! last = "Checker.esp"                    # the file in it that only a finished run leaves
//! anew = true                             # the one of its last run is left out while it runs
//! reads = ['Data\Checks\*.txt']           # the mods' files it works with, `*` any part: with others its work is outdated
//! ```
//!
//! ```toml
//! [script-extender]                       # tells which of its plugins don't fit the game's version ([`Unfit`])
//! format = "skse64"                       # whose rules
//! plugins = 'Data\SKSE\Plugins'           # where its plugins are
//! page = 30379                            # its page on Nexus Mods: a file for each version of the game
//! library-page = 32444                    # Address Library's: a file for all versions up to the newest it names
//! crash-logs = '%DOCUMENTS%\My Games\A Game\SKSE' # where Crash Logger writes down the game's crashes
//! ```
//!
//! Only `[game]` and `folders` have to be there. A name it doesn't know is an error, so a typing mistake is found.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::packed::{Archives, Contest, Format, Order};
use crate::{
    are_variants, check_profile_path, io, is_document, is_leftover, is_reshade_preset, skse::Extender, subfolders,
    Clashes, CrashLogs, FolderDll, Game, GamePlugin, KnownTool, Listed, Making, ModFile, ModOrder, ModThere, Needs,
    NewerHeader, Official, PageFile, Part, Parts, PartsKind, PluginFiles, PluginSaves, Prepared, ProfileFolders,
    Progress, Result, SaveForm, Start, ToolPlace, Unfit, Use, FOLDER_DLLS, GAME_ROOT, PROGRAMS_ROOT,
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
    script_extender: Option<ScriptExtenderTable>,
    #[serde(default, rename = "tool")]
    tools: Vec<ToolTable>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ScriptExtenderTable {
    format: ScriptExtender,
    plugins: String,
    page: Option<u64>,
    library_page: Option<u64>,
    crash_logs: Option<String>,
}

/// The script extenders whose rules are known.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum ScriptExtender {
    /// Skyrim's (`skse.rs`).
    Skse64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ToolTable {
    name: String,
    programs: Vec<String>,
    #[serde(default)]
    arguments: String,
    #[serde(default)]
    place: ToolPlace,
    #[serde(default)]
    installed: Vec<String>,
    #[serde(default)]
    makes: Option<String>,
    #[serde(default)]
    last: Option<String>,
    #[serde(default)]
    anew: bool,
    #[serde(default)]
    reads: Vec<String>,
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
    form: Option<u16>,
    newer_header: Option<NewerHeaderTable>,
    masterlist: Option<String>,
    saves: Option<PluginSaves>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct NewerHeaderTable {
    version: f32,
    since: String,
    with: String,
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
    #[serde(default)]
    optional: Vec<String>,
    #[serde(default)]
    save_files: Vec<String>,
    save_folder: Option<SaveFolderTable>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct SaveFolderTable {
    with: String,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct GameTable {
    name: String,
    called: Option<String>,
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
    most_processors: Option<u32>,
    #[serde(default)]
    from_store: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ModsTable {
    folders: Vec<String>,
    #[serde(default)]
    by_name: Vec<String>,
    #[serde(default)]
    foundations: Vec<String>,
    inside: Option<String>,
    game_folder: Option<String>,
    #[serde(default)]
    top_files: Vec<String>,
    #[serde(default)]
    loose_files: BTreeMap<String, String>,
    #[serde(default)]
    top_folders: BTreeMap<String, String>,
    #[serde(default)]
    other_folders: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct PackedTable {
    folder: String,
    files: String,
    format: Format,
    order: Option<String>,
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
    called: Option<String>,
    game: Game,
    arguments: Vec<&'static str>,
    through: Vec<&'static str>,
    folder_dll: Option<&'static str>,
    most_processors: Option<u32>,
    from_store: Vec<&'static str>,
    folders: Vec<&'static str>,
    /// What a mod's content can start with: `folders`, and the top folders' names.
    content: Vec<&'static str>,
    /// The folders in which the game finds loose files by their names alone.
    by_name: Vec<String>,
    /// The files of mods that others build on, in lower case.
    foundations: Vec<String>,
    /// The endings of loose files (`.archive`), each with the folder they go to.
    loose_files: Vec<(String, String)>,
    /// The folder most archives start in.
    inside: Option<String>,
    /// The folder of a mod that stands for the game's own.
    game_folder: Option<String>,
    /// The endings of the files that belong at the game folder's top.
    top_files: Vec<String>,
    /// Folders at a mod's top (`Override`), each with the folder it belongs in (`Data\Override`).
    top_folders: Vec<(String, String)>,
    /// The starts of other folders' names (longest first), each with the folder they go to.
    other_folders: Vec<(String, String)>,
    packed: Option<Archives>,
    rebuilt: Vec<&'static str>,
    profile_folders: ProfileFolders,
    official: Option<Official>,
    plugin_files: Option<PluginFiles>,
    needs: Option<Needs>,
    script_extender: Option<(ScriptExtender, Extender)>,
    crash_logs: Option<CrashLogs>,
    tools: Vec<KnownTool>,
    own: Own,
}

/// What a game's file can't say, and its plugin has code for: each a part of the [`GamePlugin`] of the same name, beside what
/// the file says.
#[derive(Debug, Clone, Copy, Default)]
pub struct Own {
    /// [`GamePlugin::make`].
    pub make: Option<Make>,
    /// The end of [`GamePlugin::prepare`], once the file's folders have what is theirs: for the mod in this folder.
    pub place: Option<fn(&Path) -> Result<()>>,
    /// [`GamePlugin::is_whole`].
    pub whole: Option<fn(&Path) -> bool>,
    /// [`GamePlugin::merges_scripts`].
    pub merges_scripts: bool,
    /// [`GamePlugin::shares`].
    pub shares: Option<fn(&str) -> bool>,
    /// [`GamePlugin::ordered`].
    pub ordered: Option<fn(&str) -> bool>,
    /// [`GamePlugin::mods_in_save`].
    pub in_save: Option<NamedInSave>,
    /// [`GamePlugin::clashes`].
    pub clashes: Option<Clashing>,
    /// [`GamePlugin::unfit`], beside a script extender's.
    pub unfit: Option<Judging>,
    /// [`GamePlugin::packed`], in place of `[packed]`.
    pub packed: Option<Contests>,
    /// [`GamePlugin::mod_order`].
    pub order: Option<ModOrder>,
    /// [`GamePlugin::mods_there`].
    pub there: Option<fn(&Path) -> Vec<ModThere>>,
}

/// The folders of the mods that a save says it was made with.
pub type NamedInSave = fn(&Path) -> Option<Vec<String>>;

/// Where mods' files contradict each other, looked for by code.
pub type Clashing = fn(&Path, &[ModFile], &Path) -> Clashes;

/// What of the mods doesn't work with the installed version, looked for by code.
pub type Judging = fn(&Path, &str, &[ModFile]) -> Vec<Unfit>;

/// The packed files several mods have, looked for by code.
pub type Contests = fn(&Path, &[ModFile]) -> Vec<Contest>;

/// A part of [`GamePlugin::make`] that is the game's own, and code.
pub type Make = fn(&Path, &[ModFile], &Path, Progress) -> Result<Making>;

/// Moves the file `from` to `to`. What is there already gives way, but a readme or a picture: both are kept, the one that
/// comes with a number (`Readme (2).txt`).
fn move_file(from: &Path, to: &Path) -> Result<()> {
    let name = |path: &Path, part: fn(&Path) -> Option<&std::ffi::OsStr>| {
        part(path).map_or_default(|s| s.to_string_lossy().into_owned())
    };
    let mut free = to.to_path_buf();
    if is_document(&name(to, Path::file_name)) {
        let (stem, end) = (name(to, Path::file_stem), name(to, Path::extension));
        let mut number = 2;
        while free.exists() {
            free = to.with_file_name(format!("{stem} ({number}).{end}"));
            number += 1;
        }
    } else if to.is_file() {
        std::fs::remove_file(to).map_err(io("replace", to))?;
    }
    std::fs::rename(from, &free).map_err(io("move", from))
}

/// Moves the folder `from` to `to`, into what is there already ([`move_file`]).
///
/// # Errors
/// A file or folder that can't be read or moved.
pub fn merge_into(from: &Path, to: &Path) -> Result<()> {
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
            move_file(&entry.path(), &target)?;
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

/// Where the saves and settings are, and what a save is.
fn profile_folders(table: ProfileFoldersTable) -> std::result::Result<ProfileFolders, String> {
    let save = save_form(&table)?;
    let paths = |paths: Vec<String>| {
        for path in &paths {
            crate::either(path).iter().try_for_each(|one| check_profile_path(one))?;
            if path.rsplit('\\').next().is_some_and(|last| last.contains('|')) {
                return Err(format!("\"{path}\" ends in two names: a profile's copy has one"));
            }
        }
        Ok::<_, String>(&*Vec::leak(paths.into_iter().map(keep).collect()))
    };
    if let Some(other) = table.optional.iter().find(|path| !table.settings.contains(path)) {
        return Err(format!("optional {other}: not one of the settings"));
    }
    let optional = paths(table.optional)?;
    Ok(ProfileFolders { saves: paths(table.saves)?, settings: paths(table.settings)?, optional, save })
}

/// What a save is, when the description says.
fn save_form(table: &ProfileFoldersTable) -> std::result::Result<Option<SaveForm>, String> {
    let kept = |name: &String| {
        inside(name)?;
        if name.contains('\\') {
            return Err(format!("\"{name}\" isn't a name, like Save-1"));
        }
        Ok(keep(name.clone()))
    };
    match (&table.save_files[..], &table.save_folder) {
        ([], None) => Ok(None),
        ([], Some(folder)) => Ok(Some(SaveForm::Folder { with: kept(&folder.with)?, unnamed: kept(&folder.name)? })),
        (files, None) => {
            let endings: Vec<_> = files.iter().map(|p| ending(p).map(keep)).collect::<std::result::Result<_, _>>()?;
            Ok(Some(SaveForm::Files(Vec::leak(endings))))
        }
        _ => Err("a save is one of save-files or save-folder, not both".into()),
    }
}

fn needs(table: RequirementsTable) -> Needs {
    let RequirementsTable { by_stroma, elsewhere, by_file } = table;
    Needs { by_stroma, elsewhere: elsewhere.into_iter().collect(), by_file: by_file.into_iter().collect() }
}

fn crash_logs(table: &ScriptExtenderTable) -> Option<std::result::Result<CrashLogs, String>> {
    let folder = table.crash_logs.clone()?;
    let logs = || CrashLogs { folder: keep(folder.clone()), plugins: keep(table.plugins.clone()) };
    Some(check_profile_path(&folder).map(|()| logs()))
}

fn plugin_files(table: PluginFilesTable) -> std::result::Result<PluginFiles, String> {
    let PluginFilesTable { folder, files, always, always_listed, list, form, newer_header, masterlist, saves } = table;
    let with = newer_header.as_ref().map(|newer| &newer.with);
    [&folder].into_iter().chain(&always_listed).chain(with).try_for_each(inside)?;
    check_profile_path(&list)?;
    let endings = files.iter().map(|p| ending(p)).collect::<std::result::Result<_, _>>()?;
    let newer_header =
        newer_header.map(|NewerHeaderTable { version, since, with }| NewerHeader { version, since, with });
    Ok(PluginFiles { folder, endings, always, always_listed, list: keep(list), form, newer_header, masterlist, saves })
}

/// A known tool, its names and paths looked at.
fn known_tool(table: ToolTable) -> std::result::Result<KnownTool, String> {
    let ToolTable { name, programs, arguments, place, installed, makes, last, anew, reads } = table;
    let is_program = |p: &String| inside(p).is_ok() && !p.contains('\\') && p.to_ascii_lowercase().ends_with(".exe");
    if programs.is_empty() || !programs.iter().all(is_program) {
        return Err(format!("the tool \"{name}\" has no program's names, like Checker.exe"));
    }
    for path in &installed {
        let rest = path.split_once('\\').filter(|(root, _)| [GAME_ROOT, PROGRAMS_ROOT].contains(root));
        match rest {
            Some((_, rest)) => inside(&rest.to_owned())?,
            None => check_profile_path(path)?,
        }
    }
    for path in [&makes, &last].into_iter().flatten() {
        inside(path)?;
    }
    if let Some(path) = reads.iter().find(|path| path.starts_with(['*', '\\']) || path.contains('/')) {
        return Err(format!("the tool \"{name}\" reads \"{path}\", which is no path in the game's folder"));
    }
    if (anew || last.is_some()) && makes.is_none() {
        return Err(format!("the tool \"{name}\" has `anew` or `last`, but no folder says what it makes"));
    }
    let reads = reads.iter().map(|path| path.to_lowercase()).collect();
    Ok(KnownTool { name, programs, arguments, place, installed, makes, last, anew, reads })
}

/// Whether the folder DLL is one Stroma carries, beside the exe of a game it starts itself.
fn folder_dll(file: &File) -> std::result::Result<(), String> {
    let Some(dll) = &file.start.folder_dll else {
        let none = file.start.most_processors.is_none();
        return none.then_some(()).ok_or_else(|| "`most-processors` needs a `folder-dll`, which sees to it".to_owned());
    };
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
        let paths = paths.chain(&file.mods.by_name).chain(&file.mods.foundations);
        let paths = paths.chain(file.mods.loose_files.values()).chain(file.mods.top_folders.values());
        let packed = file.packed.iter().flat_map(|p| std::iter::once(&p.folder).chain(&p.order));
        let known = file.requirements.iter().flat_map(|r| r.by_file.keys());
        paths
            .chain(known)
            .chain(&file.mods.inside)
            .chain(file.mods.other_folders.values())
            .chain(&file.rebuilt.folders)
            .chain(&file.start.through)
            .chain(file.script_extender.as_ref().map(|s| &s.plugins))
            .chain(packed)
            .try_for_each(inside)?;
        if let Some(official) = &file.official {
            official_places(official)?;
        }
        folder_dll(&file)?;
        let mut names = file.mods.top_folders.keys().chain(&file.mods.game_folder);
        if let Some(name) = names.find(|name| inside(name).is_err() || name.contains('\\')) {
            return Err(format!("\"{name}\" isn't a folder's name, like Override"));
        }
        let mut other_folders = Vec::new();
        for (pattern, folder) in file.mods.other_folders {
            match pattern.strip_suffix('*') {
                Some(start) if !start.contains(['*', '\\']) => other_folders.push((start.to_ascii_lowercase(), folder)),
                _ => return Err(format!("\"{pattern}\" isn't the start of a folder's name, like z_*")),
            }
        }
        other_folders.sort_by_key(|(start, _)| std::cmp::Reverse(start.len()));
        let folders = profile_folders(file.profile_folders)?;
        let loose = file.mods.loose_files.into_iter().map(|(pattern, folder)| Ok((ending(&pattern)?, folder)));
        let has_plugins = file.plugin_files.is_some();
        let archives = |p: PackedTable| {
            let ending = ending(&p.files)?;
            let order = match p.order {
                Some(name) => Order::File(name),
                None if has_plugins => Order::Plugins,
                None => return Err("[packed] has no order, and there are no [plugin-files] that give one".into()),
            };
            if let Some(names) = &p.names {
                names.check()?;
            }
            Ok::<_, String>(Archives { folder: keep(p.folder), ending, order, format: p.format, names: p.names })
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
            called: file.game.called,
            game: Game {
                name: keep(file.game.name),
                steam_app_id: file.game.steam_app_id,
                exe: keep(file.game.exe),
                nexus_domain: keep(file.game.nexus_mods),
                nexus_game_id: file.game.nexus_mods_id,
            },
            arguments: file.start.arguments.into_iter().map(keep).collect(),
            through: file.start.through.into_iter().map(keep).collect(),
            folder_dll: file.start.folder_dll.map(keep),
            most_processors: file.start.most_processors,
            from_store: file.start.from_store.into_iter().map(keep).collect(),
            content: (file.mods.folders.iter().chain(file.mods.top_folders.keys()))
                .chain(&file.mods.game_folder)
                .cloned()
                .map(keep)
                .collect(),
            game_folder: file.mods.game_folder,
            folders: file.mods.folders.into_iter().map(keep).collect(),
            by_name: file.mods.by_name,
            foundations: file.mods.foundations.iter().map(|path| path.to_lowercase()).collect(),
            loose_files: loose.collect::<std::result::Result<_, String>>()?,
            other_folders,
            inside: file.mods.inside,
            top_files: file.mods.top_files.iter().map(|p| ending(p)).collect::<std::result::Result<_, _>>()?,
            top_folders: file.mods.top_folders.into_iter().collect(),
            packed: file.packed.map(archives).transpose()?,
            rebuilt: file.rebuilt.folders.into_iter().map(keep).collect(),
            profile_folders: folders,
            official: file.official.map(official).transpose()?,
            plugin_files: file.plugin_files.map(plugin_files).transpose()?,
            needs: file.requirements.map(needs),
            crash_logs: file.script_extender.as_ref().and_then(crash_logs).transpose()?,
            script_extender: file
                .script_extender
                .map(|s| (s.format, Extender { plugins: s.plugins, page: s.page, library_page: s.library_page })),
            tools: file.tools.into_iter().map(known_tool).collect::<std::result::Result<_, _>>()?,
            own: Own::default(),
        })
    }

    /// The same, for a game with code of its `own`: what a file can't say.
    #[must_use]
    pub fn with(self, own: Own) -> Self {
        Self { own, ..self }
    }
}

/// Checks the places the file names of the game's own files.
fn official_places(official: &OfficialTable) -> std::result::Result<(), String> {
    let listed = official.listed.iter().flat_map(|l| [&l.list, &l.folder]);
    listed.chain(official.unpacked.iter().flat_map(|(zip, to)| [zip, to])).try_for_each(inside)?;
    let folder = |path: &String| path.strip_suffix(r"\*").unwrap_or(path).to_owned();
    official.written.iter().map(folder).try_for_each(|path| {
        if path.contains('*') {
            return Err(format!("\"{path}\" has a * that isn't its last folder's, like Logs\\*"));
        }
        inside(&path)
    })
}

/// The names in `dir`, each with whether it is a folder.
fn names(dir: &Path) -> Result<Vec<(String, bool)>> {
    let entry = |e: std::io::Result<std::fs::DirEntry>| {
        let e = e.map_err(io("read", dir))?;
        Ok((e.file_name().to_string_lossy().into_owned(), e.path().is_dir()))
    };
    std::fs::read_dir(dir).map_err(io("read", dir))?.map(entry).collect()
}

/// The files in `dir` and its folders, by their paths in it, lower case.
fn files_in(dir: &Path) -> Result<BTreeSet<String>> {
    let mut files = BTreeSet::new();
    let mut folders = vec![String::new()];
    while let Some(folder) = folders.pop() {
        for (name, is_dir) in names(&dir.join(&folder))? {
            let path = if folder.is_empty() { name } else { format!("{folder}\\{name}") };
            if is_dir {
                folders.push(path);
            } else {
                files.insert(path.to_lowercase());
            }
        }
    }
    Ok(files)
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

    /// The exe's folder in the game's; empty: the game's folder itself.
    fn exe_folder(&self) -> &str {
        self.game.exe.rsplit_once('\\').map_or_default(|(folder, _)| folder)
    }

    /// Whether these names, a folder's, are a tool's: it has a program that isn't the script extender's loader, nor one
    /// that goes where the mods' files go.
    fn is_tool(&self, names: &[(String, bool)]) -> bool {
        let inside = |name: &String| {
            let mut all = self.tools.iter().filter(|t| t.place == ToolPlace::Inside).flat_map(|t| &t.programs);
            all.any(|p| p.eq_ignore_ascii_case(name))
        };
        names.iter().any(|(name, dir)| {
            !dir && name.to_ascii_lowercase().ends_with(".exe") && !self.is_top_file(name) && !inside(name)
        })
    }

    /// Whether a mod's folder `name` has a place of its own.
    fn is_top_folder(&self, name: &str) -> bool {
        self.top_folders.iter().map(|(top, _)| top).chain(&self.game_folder).any(|top| top.eq_ignore_ascii_case(name))
    }

    /// Whether the archive's files at `root` start in the `inside` folder: something of it is there, and neither a tool
    /// nor any of the game's own top folders.
    fn starts_inside(&self, root: &Path) -> bool {
        let Ok(names) = names(root) else { return false };
        let is_in = |folder: &str, name: &str| folder.eq_ignore_ascii_case(name);
        !self.is_tool(&names)
            && !names.iter().any(|(name, dir)| *dir && self.folders.iter().any(|f| is_in(f, name)))
            && names.iter().any(
                |(name, dir)| {
                    if *dir {
                        self.is_top_folder(name)
                    } else {
                        self.loose_place(name).is_some()
                    }
                },
            )
    }

    /// Moves what is at `root` into its folder `inside`, but documents, top files, and what has a place of its own.
    fn gather(&self, root: &Path, inside: &str) -> Result<()> {
        for (name, dir) in names(root)? {
            let stays = if dir {
                is_leftover(&format!("{name}\\")) || self.is_top_folder(&name) || !has_content(&root.join(&name))
            } else {
                is_leftover(&name)
                    || is_document(&name)
                    || self.is_top_file(&name)
                    || self.loose_place(&name).is_some()
                    || is_reshade_preset(&root.join(&name))
            };
            if !stays {
                let to = root.join(inside).join(&name);
                std::fs::create_dir_all(root.join(inside)).map_err(io("create", root.join(inside)))?;
                std::fs::rename(root.join(&name), &to).map_err(io("move", root.join(&name)))?;
            }
        }
        Ok(())
    }

    /// Where another folder (`folder`) goes that holds files the game knows: the start of its name that says so, and there.
    fn other_place(&self, folder: &str) -> Option<&(String, String)> {
        let name = folder.to_ascii_lowercase();
        self.other_folders.iter().find(|(start, _)| name.starts_with(start))
    }

    /// The folder that the files in `name` belong in, when that is one of its name (`Scripts` with compiled scripts: the
    /// game's `System\Scripts`).
    fn folder_of_its_kind(&self, root: &Path, name: &str) -> Option<&String> {
        let named = |place: &&String| {
            place.rsplit_once('\\').is_some_and(|(_, last)| last.eq_ignore_ascii_case(name))
                && !place.eq_ignore_ascii_case(name)
        };
        let here = names(&root.join(name)).ok()?;
        here.iter().filter(|(_, dir)| !dir).filter_map(|(file, _)| self.loose_place(file)).find(named)
    }

    /// Whether `dir`, a folder the game doesn't know, holds files that go into its other folders, and isn't a tool's.
    fn has_known_files(&self, dir: &Path) -> bool {
        let known = |name: &String| {
            self.loose_place(name).is_some_and(|place| self.other_folders.iter().any(|(_, folder)| folder == place))
        };
        let Ok(files) = files_in(dir) else { return false };
        let name = dir.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        // (what the mod's scripts were made from, for those who want to change them)
        let sources =
            ["source", "sources", "src"].iter().any(|end| name.split([' ', '_', '-']).next_back() == Some(end));
        !sources && files.iter().any(known) && !files.iter().any(|f| f.to_ascii_lowercase().ends_with(".exe"))
    }

    /// Where a mod's files start in `dir`: there, or in the one folder it holds, and on inwards. None: nowhere.
    fn top_of(&self, dir: &Path) -> Result<Option<PathBuf>> {
        let here = names(dir)?;
        if self.is_tool(&here) {
            return Ok(None);
        }
        let content = |(name, is_dir): &(String, bool)| {
            if *is_dir {
                self.is_content(name) || self.is_whole(&dir.join(name))
            } else {
                self.loose_place(name).is_some()
            }
        };
        if here.iter().any(content) {
            return Ok(Some(dir.to_owned()));
        }
        let mut folders = here.iter().filter(|(name, is_dir)| *is_dir && has_content(&dir.join(name)));
        if let (Some((only, _)), None) = (folders.next(), folders.next()) {
            if let Some(top) = self.top_of(&dir.join(only))? {
                return Ok(Some(top));
            }
        }
        Ok(self.has_known_files(dir).then(|| dir.to_owned()))
    }

    /// The archive's parts at `root`: folders side by side that are each a mod of their own. They replace each other
    /// when they have the same files; else each is one to have or not, unless the game takes any folder as it is.
    fn parts(&self, root: &Path) -> Result<Option<(PartsKind, Vec<String>)>> {
        let here = names(root)?;
        let known = |(name, dir): &(String, bool)| {
            if *dir {
                self.is_content(name) || self.is_whole(&root.join(name))
            } else {
                self.loose_place(name).is_some() || self.is_top_file(name)
            }
        };
        if here.iter().any(known) || self.is_tool(&here) {
            return Ok(None);
        }
        let mut each = Vec::new();
        for folder in subfolders(root)? {
            let dir = root.join(&folder);
            if is_leftover(&format!("{folder}\\")) || !has_content(&dir) {
                continue;
            }
            let Some(top) = self.top_of(&dir)? else { return Ok(None) };
            // (a loose file counts where it goes)
            let placed = |file: String| match self.loose_place(&file).filter(|_| !file.contains('\\')) {
                Some(place) => format!("{}\\{file}", place.to_lowercase()),
                None => file,
            };
            each.push((folder, files_in(&top)?.into_iter().filter(|f| !is_document(f)).map(placed).collect()));
        }
        let kind = if are_variants(&each) {
            PartsKind::Variants
        } else if each.len() > 1 && !self.other_folders.iter().any(|(start, _)| start.is_empty()) {
            PartsKind::Modules
        } else {
            return Ok(None);
        };
        Ok(Some((kind, each.into_iter().map(|(folder, _)| folder).collect())))
    }

    /// Lays out the mod at `root`: by the game's file, then by its own code.
    fn settle_in(&self, root: &Path) -> Result<()> {
        self.lay_out(root)?;
        self.own.place.map_or(Ok(()), |place| place(root))
    }

    /// Puts the top folders, the loose files and the other folders at `root` into their folders.
    fn lay_out(&self, root: &Path) -> Result<()> {
        if let Some(inside) = self.inside.as_ref().filter(|_| self.starts_inside(root)) {
            self.gather(root, inside)?;
        }
        // (beside the mod's other files: at the top, or in the folder those start in)
        if let Some(name) = &self.game_folder {
            for dir in [Some(root.join(name)), self.inside.as_ref().map(|inside| root.join(inside).join(name))] {
                if let Some(dir) = dir.filter(|dir| dir.is_dir()) {
                    merge_into(&dir, root)?;
                }
            }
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
        let place = |name: &str| self.loose_place(name).map(String::as_str);
        let known: BTreeMap<String, &str> = loose.iter().filter_map(|n| Some((stem(n), place(n)?))).collect();
        for name in &loose {
            // (`a.ini` goes with `a.esp`: it is that plugin's)
            let beside = || known.get(&stem(name)).copied().filter(|_| !is_document(name));
            let preset = || {
                let beside_exe = Some(self.exe_folder()).filter(|folder| !folder.is_empty());
                beside_exe.filter(|_| !self.is_top_file(name) && is_reshade_preset(&root.join(name)))
            };
            let Some(folder) = place(name).or_else(beside).or_else(preset) else { continue };
            let (from, folder) = (root.join(name), root.join(folder));
            std::fs::create_dir_all(&folder).map_err(io("create", &folder))?;
            move_file(&from, &folder.join(name))?;
        }
        for (name, dir) in names(root)? {
            if let Some(place) = self.folder_of_its_kind(root, &name).filter(|_| dir) {
                merge_into(&root.join(&name), &root.join(place))?;
                continue;
            }
            let Some((_, place)) =
                self.other_place(&name).filter(|_| dir && !self.folders.iter().any(|f| f.eq_ignore_ascii_case(&name)))
            else {
                continue;
            };
            if self.has_known_files(&root.join(&name)) {
                merge_into(&root.join(&name), &root.join(place).join(&name))?;
            }
        }
        Ok(())
    }
}

impl GamePlugin for Described {
    fn game(&self) -> &Game {
        &self.game
    }

    fn called(&self) -> Option<&str> {
        self.called.as_deref()
    }

    fn start(&self) -> Start<'_> {
        Start::Exe { arguments: &self.arguments, through: &self.through }
    }

    fn store_arguments(&self) -> &[&'static str] {
        &self.from_store
    }

    fn is_content(&self, folder: &str) -> bool {
        self.content.iter().any(|c| c.eq_ignore_ascii_case(folder))
            || self.other_place(folder).is_some_and(|(start, _)| !start.is_empty())
    }

    fn is_whole(&self, dir: &Path) -> bool {
        self.own.whole.is_some_and(|whole| whole(dir))
    }

    fn mods_start_in(&self) -> Option<&str> {
        self.inside.as_deref()
    }

    /// Finds the archive's parts, and puts what lies at its top (each part's) into the folders the game looks in.
    fn prepare(&self, root: &Path) -> Result<Prepared> {
        let Some((kind, folders)) = self.parts(root)? else {
            self.settle_in(root)?;
            return Ok(Prepared::default());
        };
        for folder in &folders {
            let part = root.join(folder);
            if let Some(top) = self.top_of(&part)?.filter(|top| *top != part) {
                // (a folder too many; out of the way first, as what is in it may have its name)
                let aside = root.join("Stroma unwraps");
                std::fs::rename(&top, &aside).map_err(io("move", &top))?;
                merge_into(&aside, &part)?;
            }
            self.settle_in(&part)?;
        }
        let list = folders
            .into_iter()
            .map(|folder| Part { folder, description: None, required: false, one_of: None, needs_dlc: false })
            .collect();
        Ok(Prepared { parts: Some(Parts { kind, list }), ..Prepared::default() })
    }

    fn shares(&self, path: &str) -> bool {
        is_leftover(path)
            || !path.contains('\\') && is_document(path)
            || self.own.shares.is_some_and(|shares| shares(path))
    }

    fn ordered(&self, path: &str) -> bool {
        self.own.ordered.is_some_and(|ordered| ordered(path))
    }

    fn mods_in_save(&self, save: &Path) -> Option<Vec<String>> {
        self.own.in_save.and_then(|mods| mods(save))
    }

    fn merges_scripts(&self) -> bool {
        self.own.merges_scripts
    }

    fn clashes(&self, game: &Path, files: &[ModFile], kept: &Path) -> Clashes {
        self.own.clashes.map_or_else(Clashes::default, |clashes| clashes(game, files, kept))
    }

    fn packed(&self, game: &Path, files: &[ModFile], plugins: &[String]) -> Vec<Contest> {
        match self.own.packed {
            Some(packed) => packed(game, files),
            None => self.packed.as_ref().map_or_default(|a| a.contests(game, files, plugins)),
        }
    }

    fn mod_order(&self) -> Option<ModOrder> {
        self.own.order
    }

    fn mods_there(&self, game: &Path) -> Vec<ModThere> {
        self.own.there.map_or_default(|there| there(game))
    }

    fn packed_order(&self) -> Option<String> {
        self.packed.as_ref()?.order_path()
    }

    fn packed_names(&self) -> Option<&crate::packed::NameList> {
        self.packed.as_ref()?.names.as_ref()
    }

    /// The order of the mods' archives, where the user chose another than the game's, and what the game's own code makes.
    fn make(&self, game: &Path, files: &[ModFile], into: &Path, progress: Progress) -> Result<Making> {
        let mut making =
            self.own.make.map_or_else(|| Ok(Making::default()), |make| make(game, files, into, progress))?;
        making.made.extend(self.packed.as_ref().and_then(|a| a.order_for_choices(game, files)));
        Ok(making)
    }

    fn is_foundation(&self, path: &str) -> bool {
        let lower = path.to_lowercase();
        crate::is_dll_beside(path, self.game.exe)
            || self.foundations.iter().any(|pattern| crate::is_like(&lower, pattern))
    }

    fn by_name(&self, path: &str) -> bool {
        let is_in = |path: &str, folder: &String| {
            path.get(..folder.len()).is_some_and(|start| start.eq_ignore_ascii_case(folder))
                && matches!(path.as_bytes().get(folder.len()), None | Some(b'\\'))
        };
        self.by_name.iter().any(|folder| {
            is_in(path, folder)
                && path.rsplit_once('\\').and_then(|(_, name)| self.loose_place(name)).is_some_and(|p| is_in(p, folder))
        })
    }

    fn knows(&self, name: &str) -> bool {
        self.loose_place(name).is_some() || self.is_top_file(name)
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
        if !path.contains('\\') && self.exe_folder().is_empty() && is_reshade_preset(file) {
            return Use::Used;
        }
        let is_named = |part: Option<&str>, name: &Option<String>| {
            part.zip(name.as_deref()).is_some_and(|(part, name)| part.eq_ignore_ascii_case(name))
        };
        let mut parts = path.split('\\');
        if is_named(parts.next(), &self.inside) && is_named(parts.next(), &self.game_folder) && parts.next().is_some() {
            return Use::Elsewhere;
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

    fn crash_logs(&self) -> Option<CrashLogs> {
        self.crash_logs
    }

    fn judges_versions(&self) -> bool {
        self.script_extender.is_some() || self.own.unfit.is_some()
    }

    fn unfit(&self, game: &Path, version: &str, files: &[ModFile]) -> Vec<Unfit> {
        let mut unfit = self.own.unfit.map_or_default(|unfit| unfit(game, version, files));
        if let Some((ScriptExtender::Skse64, extender)) = &self.script_extender {
            unfit.extend(extender.unfit(game, version, files));
        }
        unfit
    }

    fn pages_by_version(&self) -> Vec<u64> {
        self.script_extender.iter().flat_map(|(_, extender)| [extender.page, extender.library_page]).flatten().collect()
    }

    fn file_for(&self, page: u64, version: &str, files: &[PageFile]) -> Option<usize> {
        self.script_extender.as_ref()?.1.file_for(page, version, files)
    }

    fn needs(&self) -> Option<&Needs> {
        self.needs.as_ref()
    }

    fn known_tools(&self) -> &[KnownTool] {
        &self.tools
    }

    /// `folder-dll`: the mods' DLLs that take the place of the exe's imports (`RED4ext`'s `winmm.dll`) load with the
    /// virtual file system there, as in a launch from Stroma.
    fn folder_dll(&self) -> Option<FolderDll> {
        let most_processors = self.most_processors;
        self.folder_dll.map(|path| FolderDll { path, asi_exe: Some(self.game.exe), loader: None, most_processors })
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
    fn a_tool_reads_the_files_its_patterns_name() {
        let tool = |reads: &str| KnownTool { reads: vec![reads.to_lowercase()], ..KnownTool::default() };
        let lists = tool(r"Data\meshes\*\FNIS_*_List.txt");
        assert!(lists.reads(r"DATA\Meshes\actors\character\animations\A\FNIS_A_List.txt"));
        assert!(!lists.reads(r"Data\meshes\actors\a\FNIS_A_List.txt.bak"));
        assert!(!lists.reads(r"Data\meshes\actors\a\a.hkx"));
        assert!(tool(r"Data\Shapes\*").reads(r"data\shapes\a\b.osd"));
        assert!(!tool(r"Data\Shapes\*").reads(r"data\other\shapes\b.osd"));
        assert!(!tool(r"Data\*a.esp").reads(r"Data\.esp"));
        assert!(!KnownTool::default().reads("a"));
    }

    #[test]
    fn known_tools_have_a_program_and_places_of_their_own() {
        let tool = "name = 'T'\nprograms = ['T.exe']\ninstalled = ['%GAME%\\T.exe', '%PROGRAMFILES%\\T\\T.exe', '%APPDATA%\\T.exe']";
        let with = |tool: &str| Described::read(&format!("{TEXT}\n[[tool]]\n{tool}"));
        assert_eq!(with(tool).unwrap().known_tools()[0].programs, ["T.exe"]);
        for (from, to) in [
            ("'T.exe']", "'x\\T.exe']"),
            ("'T.exe']", "]"),
            ("%GAME%\\", "%GAME%\\..\\"),
            ("%APPDATA%", "C:"),
            ("name = 'T'", "name = 'T'\nmakes = '..\\x'"),
            ("name = 'T'", "name = 'T'\nreads = ['*.esp']"),
            ("name = 'T'", "name = 'T'\nanew = true"),
            ("name = 'T'", "name = 'T'\nlast = 'T.esp'"),
        ] {
            assert!(with(&tool.replacen(from, to, 1)).is_err(), "{to}");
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
            ("through = ['loader.exe']\nfolder-dll = 'bin\\hid.dll'", "started through a loader"),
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
        let dll = with(r"bin\Hid.dll").unwrap().folder_dll();
        let beside =
            FolderDll { path: r"bin\Hid.dll", asi_exe: Some(r"bin\game.exe"), loader: None, most_processors: None };
        assert_eq!(dll, Some(beside));
        let fewer = |start: &str| Described::read(&TEXT.replace("[mods]", &format!("[start]\n{start}\n[mods]")));
        let dll = fewer("folder-dll = 'bin\\Hid.dll'\nmost-processors = 31").unwrap().folder_dll();
        assert_eq!(dll, Some(FolderDll { most_processors: Some(31), ..beside }));
        assert!(fewer("most-processors = 31").unwrap_err().contains("needs a `folder-dll`"));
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
        let two = r"%APPDATA%\New|Old\Saves";
        assert_eq!(with(two).unwrap().profile_folders().saves, [two]);
        assert_eq!(crate::either(two), [r"%APPDATA%\New\Saves", r"%APPDATA%\Old\Saves"]);
        assert_eq!(crate::either(r"%APPDATA%\G"), [r"%APPDATA%\G"]);
        assert!(with(r"%APPDATA%\New|Old").unwrap_err().contains("ends in two names"));
        for wrong in [r"%APPDATA%\New|\Saves", r"%APPDATA%\New|..\Saves", r"%APPDATA%\A|B\C|D\Saves"] {
            assert!(with(wrong).is_err(), "{wrong}");
        }
        for wrong in [r"C:\Saves", r"%TEMP%\G", r"%APPDATA%", r"%APPDATA%\..\G", r"%APPDATA%\G\a*", r"%APPDATA%\G/x"] {
            let e = with(wrong).unwrap_err();
            assert!(e.contains("isn't a path in one of the user's folders"), "{wrong}: {e}");
        }
    }

    #[test]
    fn a_save_is_a_file_or_a_folder() {
        let with = |table: &str| {
            Described::read(&format!("{TEXT}\n[profile-folders]\n{table}")).map(|d| d.profile_folders().save)
        };
        assert_eq!(with("save-files = ['*.Ess', '*.skse']").unwrap(), Some(SaveForm::Files(&[".ess", ".skse"])));
        let folder = "save-folder = { with = 'sav.dat', name = 'Save-1' }";
        assert_eq!(with(folder).unwrap(), Some(SaveForm::Folder { with: "sav.dat", unnamed: "Save-1" }));
        assert!(with(&format!("save-files = ['*.sav']\n{folder}")).unwrap_err().contains("not both"));
        assert!(with("save-folder = { with = 'sav.dat', name = '..' }").is_err());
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
    fn a_reshade_preset_goes_beside_the_exe_whatever_its_name() {
        let tmp = tempfile::tempdir().unwrap();
        let lay = |text: &str| {
            let game = Described::read(text).unwrap();
            let root = tempfile::tempdir_in(tmp.path()).unwrap().keep();
            std::fs::write(
                root.join("My Look 1.4.ini"),
                "\u{feff}PreprocessorDefinitions=\nTechniques=A@a.fx\n[a.fx]\n",
            )
            .unwrap();
            std::fs::write(root.join("other.ini"), "[Main]\nTechnique=1\n").unwrap();
            game.prepare(&root).unwrap();
            (game, root)
        };
        let (_, root) = lay(TEXT);
        assert!(root.join(r"bin\My Look 1.4.ini").is_file() && root.join("other.ini").is_file());
        // (the exe is at the game's top, and mods start in a folder there)
        let top = TEXT.replace(r"bin\game.exe", "game.exe").replace("[mods]", "[mods]\ninside = 'archive'");
        let (game, root) = lay(&top);
        let preset = root.join("My Look 1.4.ini");
        assert_eq!(game.uses("My Look 1.4.ini", &preset, None), Use::Used);
        assert_ne!(game.uses("other.ini", &root.join("other.ini"), None), Use::Used);
    }

    #[test]
    fn a_folder_that_stands_for_the_games_goes_to_the_top() {
        let text = TEXT
            .replace("[mods]", "[mods]\ninside = 'Data'\ngame-folder = 'Root'\ntop-files = ['*.dll']")
            .replace(r#""archive", "bin""#, r#""Data", "enb""#)
            .replace(r#"{ "*.Archive" = 'archive\mod' }"#, r"{ '*.esp' = 'Data', '*.pex' = 'Data\scripts' }")
            + "\n[mods.top-folders]\nScripts = 'Data\\scripts'\nMeshes = 'Data\\meshes'";
        let game = Described::read(&text).unwrap();
        let laid = |files: &[&str]| laid_out(&game, files).0;
        let skse = [r"data\scripts\a.pex", "loader.exe", "skse.dll"];
        for files in [
            [r"Root\loader.exe", r"Root\skse.dll", r"Scripts\a.pex"],
            [r"Data\Root\loader.exe", r"Data\Root\skse.dll", r"Data\Scripts\a.pex"],
            [r"root\loader.exe", r"root\skse.dll", r"root\Data\Scripts\a.pex"],
        ] {
            assert_eq!(laid(&files), skse);
        }
        assert_eq!(laid(&[r"Root\enb\a.fx", r"Pictures\b.dds"]), [r"data\pictures\b.dds", r"enb\a.fx"]);
        assert_eq!(laid(&[r"Root\meshes\a.nif"]), [r"data\meshes\a.nif"], "an author's own word for all of it");
        let uses = |path: &str| game.uses(path, Path::new(path), None);
        assert_eq!((uses(r"Data\Root\a.dll"), uses(r"Root\a.dll")), (Use::Elsewhere, Use::Elsewhere));
        assert_eq!(uses(r"Data\Root"), Use::Used, "a file of that name");
    }

    /// The files of a mod, laid out for `game`, with what it says of its parts.
    fn laid_out(game: &Described, files: &[&str]) -> (Vec<String>, Option<(PartsKind, Vec<String>)>) {
        let tmp = tempfile::tempdir().unwrap();
        for file in files {
            let path = tmp.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let parts = game.prepare(tmp.path()).unwrap().parts;
        let mut there: Vec<String> = files_in(tmp.path()).unwrap().into_iter().collect();
        there.sort();
        (there, parts.map(|p| (p.kind, p.list.into_iter().map(|p| p.folder).collect())))
    }

    #[test]
    fn a_tool_that_goes_where_mods_go_takes_its_files_along() {
        let text = TEXT.replace("[mods]", "[mods]\ninside = 'archive'\ntop-folders = { Engine = 'archive\\Engine' }");
        let files = [r"Engine\a.txt", "T.exe", "T.dat"];
        let laid = |place: &str| {
            let tool = format!("{text}\n[[tool]]\nname = 'T'\nprograms = ['T.exe']\n{place}");
            laid_out(&Described::read(&tool).unwrap(), &files).0
        };
        assert_eq!(laid("place = 'inside'"), [r"archive\engine\a.txt", r"archive\t.dat", r"archive\t.exe"]);
        assert!(laid("").contains(&"t.exe".to_owned()));
    }

    #[test]
    fn folders_that_are_each_a_mod_are_its_parts() {
        let game = Described::read(TEXT).unwrap();
        let of = |files: &[&str]| laid_out(&game, files);
        // (the same file, or one named after its folder: one of them is used; a folder too many in one is taken out)
        let (files, parts) =
            of(&[r"Red\coat_red.archive", r"Blue\Blue\archive\mod\coat-BLUE.archive", r"Pictures\a.png", "readme.txt"]);
        assert_eq!(parts, Some((PartsKind::Variants, vec!["Blue".into(), "Red".into()])));
        let blue = r"blue\archive\mod\coat-blue.archive";
        assert_eq!(files, [blue, r"pictures\a.png", "readme.txt", r"red\archive\mod\coat_red.archive"]);
        // (different ones: each to have or not)
        let (_, parts) = of(&[r"1 Lenses\lens.archive", r"2 Frames\frame.archive"]);
        assert_eq!(parts.unwrap().0, PartsKind::Modules);
        for one in [
            &[r"archive\mod\a.archive", r"Optional\a.archive"][..],
            &["a.archive", r"Red\b.archive", r"Blue\b.archive"],
            &[r"Red\b.archive", r"Source\b.psd2"],
            &[r"Tool\Tool.exe", r"Tool\b.archive", r"Red\b.archive"],
        ] {
            assert_eq!(of(one).1, None, "{one:?}");
        }
    }

    #[test]
    fn folders_of_a_mods_own_go_where_the_game_reads_them() {
        let text = format!("{TEXT}\n[mods.other-folders]\n'z_*' = 'archive'\n'*' = 'archive\\mod'");
        let game = Described::read(&text).unwrap();
        assert!(game.is_content("Z_Swords") && !game.is_content("Swords"));
        let files = [r"z_swords\a.archive", r"Fixes\deep\b.archive", r"Notes\c.doc", r"Tool\t.exe", r"Tool\d.archive"];
        let (files, parts) = laid_out(&game, &files);
        assert_eq!(parts, None);
        let there = [r"archive\mod\fixes\deep\b.archive", r"archive\z_swords\a.archive", r"notes\c.doc"];
        assert_eq!(files[..3], there);
        assert!(files.contains(&r"tool\d.archive".to_owned()));
        assert_eq!(laid_out(&game, &[r"Big\moon.archive", r"Small\moon.archive"]).1.unwrap().0, PartsKind::Variants);
        let wrong = Described::read(&text.replace("'z_*'", "'z_'")).unwrap_err();
        assert!(wrong.contains("isn't the start of a folder's name"), "{wrong}");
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
    fn a_readme_of_a_name_that_is_there_keeps_its_own() {
        let at = tempfile::tempdir().unwrap();
        let (from, to) = (at.path().join("from"), at.path().join("to"));
        for (file, text) in
            [("from/Readme.txt", "b"), ("from/a.esp", "new"), ("to/Readme.txt", "a"), ("to/a.esp", "old")]
        {
            let file = at.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        merge_into(&from, &to).unwrap();
        let read = |name: &str| std::fs::read_to_string(to.join(name)).unwrap();
        assert_eq!([read("Readme.txt"), read("Readme (2).txt"), read("a.esp")], ["a", "b", "new"]);
        assert!(!from.exists());
    }

    #[test]
    fn top_folders_go_where_they_belong_and_merge() {
        let text = format!("{TEXT}\n[mods.top-folders]\noverride = 'Data\\Override'\nModules = 'Data\\Modules'");
        let game = Described::read(&text).unwrap();
        assert!(game.is_content("override"), "(not taken for a wrapping folder)");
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
