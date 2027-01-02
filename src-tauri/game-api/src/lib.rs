//! What a Stroma game plugin implements (docs/ROADMAP.md, "The core knows no game").
//!
//! Stroma's core manages libraries, mods, profiles and load orders for any game, and lays mod files over a game
//! folder the same way for all of them. What only one game needs comes from that game's plugin:
//!
//! - [`Game`]: which game it is (its store id and exe) and its Nexus Mods names;
//! - [`GamePlugin::prepare`]: how an unpacked mod archive is laid out for this game (wrapper folders, metadata,
//!   modules and variants), turned into the files at their game paths that every mod in `Mods\` holds.
//!
//! - [`GamePlugin::deploys`] / [`GamePlugin::serves`]: which of the mods' files a session puts into the game's folder,
//!   and which the plugin's in-game loader serves (the rest is the virtual file system's).
//!
//! - [`GamePlugin::make`]: what is made from the mods' files before the game starts (merges, patches).
//!
//! More (load-order files) joins as the core gets those steps. Plugins are
//! fetched when Stroma finds their game (asked first, as VS Code offers an extension); until that exists, the app links
//! the ones in `src-tauri\plugins\`. `plugins\crimson-desert` is the example to copy.

mod at_once;
pub mod described;
pub mod order;
pub mod packed;
mod skse;
mod stamp;
pub mod text;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use at_once::at_once;
pub use stamp::{stamp, Stamp};

/// The facts about a game that Stroma needs to find and name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Game {
    /// Its name, as its maker writes it.
    pub name: &'static str,
    /// Steam's app id.
    pub steam_app_id: u32,
    /// The game's exe, relative to its install folder (its version info names the game).
    pub exe: &'static str,
    /// The game's name on Nexus Mods, as in its pages' addresses (`crimsondesert`).
    pub nexus_domain: &'static str,
    /// Nexus Mods' number for the game (its API asks for it with a page's files).
    pub nexus_game_id: u64,
}

/// A game plugin. One static value per game; the core asks it, never the other way round.
pub trait GamePlugin: Sync {
    /// Which game it is for.
    fn game(&self) -> &Game;

    /// What Stroma calls the game when its exe names it otherwise ("TESV: Skyrim"). None: the exe's own name.
    fn called(&self) -> Option<&str> {
        None
    }

    /// Whether a mod's content can start with a folder of this name: alone in an archive it is kept, not taken for a
    /// wrapping folder around the mod (Crimson Desert's `bin64\`). None by default.
    fn is_content(&self, folder: &str) -> bool {
        let _ = folder;
        false
    }

    /// Whether the folder `dir` of an unpacked archive is one mod to the game, by its own name (a script mod's folder): alone in
    /// an archive it is kept, like [`is_content`](Self::is_content), which knows only names. None by default.
    fn is_whole(&self, dir: &Path) -> bool {
        let _ = dir;
        false
    }

    /// The folder most mods' archives start in, when it isn't the game's own (Skyrim's `Data`): the paths a mod's
    /// installer names are from there too. None by default.
    fn mods_start_in(&self) -> Option<&str> {
        None
    }

    /// Lays out an unpacked mod archive whose content starts at `root` (one wrapping folder already removed) so its
    /// files are at their game paths, and says what the archive told about the mod. Plain archives (the files as the
    /// game sees them) need nothing: the default leaves them as they are.
    ///
    /// # Errors
    /// A file or folder that can't be read or moved, or an archive that can't be laid out ([`Error::Refused`]).
    fn prepare(&self, root: &Path) -> Result<Prepared> {
        let _ = root;
        Ok(Prepared::default())
    }

    /// Whether the mods' file at game path `path` (`bin64\x.asi`) is put into the game's folder for a session, as a
    /// real file, and taken out after (Crimson Desert's ASI loader and ASIs, which load before anything could serve
    /// them). None by default: the virtual file system serves mods' files.
    fn deploys(&self, path: &str) -> bool {
        let _ = path;
        false
    }

    /// Whether the plugin's own loader serves the mods' file at `path` to the game, from the index Stroma writes
    /// (Crimson Desert's packed data). None by default.
    fn serves(&self, path: &str) -> bool {
        let _ = path;
        false
    }

    /// Whether several mods' files at `path` don't get in each other's way: they are merged ([`make`](Self::make)), or
    /// the game reads none of them (a readme). The Conflicts view leaves them out. None by default: one mod wins.
    fn shares(&self, path: &str) -> bool {
        let _ = path;
        false
    }

    /// Whether, of several mods' files at `path` that are merged ([`shares`](Self::shares)), the last mod's counts where they
    /// contradict each other: the user's rules for the file say which that is. False by default.
    fn ordered(&self, path: &str) -> bool {
        let _ = path;
        false
    }

    /// Where the mods' files still contradict each other once they are what [`make`](Self::make) makes of them: a value in a
    /// merged file that two mods change, or files at different paths that are one to the game. `game` and `files` as
    /// `make` gets them, `kept` the folder that `make`'s `into` is in: what it left there is told from here. The Conflicts
    /// view shows them beside the files that several mods have at one path. None by default.
    fn clashes(&self, game: &Path, files: &[ModFile], kept: &Path) -> Clashes {
        let _ = (game, files, kept);
        Clashes::default()
    }

    /// Whether the scripts that several mods change are put together ([`Clashes::together`]): the player is told so, as for
    /// such games merged versions of mods are common. The default: no.
    fn merges_scripts(&self) -> bool {
        false
    }

    /// Whether [`unfit`](Self::unfit) can tell. The default: no.
    fn judges_versions(&self) -> bool {
        false
    }

    /// The mods' files that don't work with the installed version of the game (`version`, as its exe says it): told before
    /// it starts, and in the mod list. `game` and `files` as [`make`](Self::make) gets them. Only what is sure. None by
    /// default.
    fn unfit(&self, game: &Path, version: &str, files: &[ModFile]) -> Vec<Unfit> {
        let _ = (game, version, files);
        Vec::new()
    }

    /// The mod pages on Nexus Mods (their numbers) whose files go by the game's version: which one is for the installed
    /// version, [`file_for`](Self::file_for) says. None by default.
    fn pages_by_version(&self) -> Vec<u64> {
        Vec::new()
    }

    /// Which of `files`, those of such a `page` from the newest to the oldest, is for `version` of the game (as its exe
    /// says it). None: none of them, as after an update of the game.
    fn file_for(&self, page: u64, version: &str, files: &[PageFile]) -> Option<usize> {
        let _ = (page, version, files);
        None
    }

    /// The files inside the mods' packed files (archives) that differ between mods, and which the game takes: told by
    /// what it knows of their format and order, with the user's choices ([`ModCopy::over`]) in. `game` is the game's
    /// folder, `files` as [`make`](Self::make) gets them, `plugins` the game's plugins that are on, in their order
    /// ([`plugin_files`](Self::plugin_files)). None by default.
    fn packed(&self, game: &Path, files: &[ModFile], plugins: &[String]) -> Vec<packed::Contest> {
        let _ = (game, files, plugins);
        Vec::new()
    }

    /// The file that says in which order the game loads the mods' packed files (its path in the game's folder), when
    /// it has one: a tool may write it. None by default.
    fn packed_order(&self) -> Option<String> {
        None
    }

    /// The list of the game's own paths that names the packed files whose archive keeps no list of them
    /// ([`packed::NameList`]): Stroma fetches it once. None by default.
    fn packed_names(&self) -> Option<&packed::NameList> {
        None
    }

    /// Whether the game finds the file at `path` by its name alone, whatever folder it lies in: two mods' files of one name
    /// are the same file to it then, and it gets the one of the mod further down the list. The default: never.
    fn by_name(&self, _path: &str) -> bool {
        false
    }

    /// Whether other mods build on the mod that brings the file at `path`, whether they say so or not: a library, or a program
    /// that loads what they bring. The default: a DLL beside the game's exe, where loaders lie.
    fn is_foundation(&self, path: &str) -> bool {
        is_dll_beside(path, self.game().exe)
    }

    /// Whether the plugin has a place for files named `name`, wherever they lie: a mod with one the game doesn't look for
    /// where it is may have been installed before the plugin learned that. The default: none.
    fn knows(&self, _name: &str) -> bool {
        false
    }

    /// What the game does with a mod's file at `path`: `file` is the file (look into it only when its name says too
    /// little), `game` the game's folder when it is known. A mod none of whose files is [`Used`](Use::Used) is broken:
    /// installing it asks the user to sort its files, the mod list marks it and a launch leaves it out. So when in
    /// doubt, a file is used; the default, for every file.
    fn uses(&self, path: &str, file: &Path, game: Option<&Path>) -> Use {
        let _ = (path, file, game);
        Use::Used
    }

    /// Whether the game in the folder `game` has the DLC that a mod can say it needs ([`Prepared::needs_dlc`]); without it,
    /// such a mod or part is left out. The default: yes.
    fn has_dlc(&self, _game: &Path) -> bool {
        true
    }

    /// How Stroma starts it with its mods. Through its store by default, which needs a [`folder_dll`](Self::folder_dll)
    /// for the mods to reach it.
    fn start(&self) -> Start<'_> {
        Start::Store
    }

    /// Folders the game and its mods make anew when they are missing (caches): what `Game Output\` has of them is
    /// dropped once the game was updated, as it would take the place of the update's own files. None by default.
    fn rebuilt(&self) -> &[&'static str] {
        &[]
    }

    /// Where the game takes Stroma's folder DLL (docs/VFS.md, "The folder DLL"), so its mods reach it however it is
    /// started. None by default: the game can't have one (an anti-cheat checks its folder), and a launch puts the
    /// mods' files into its folder for the session instead ([`deploys`](Self::deploys)).
    fn folder_dll(&self) -> Option<FolderDll> {
        None
    }

    /// What its store has to start it with for a start that needs arguments ([`Making::arguments`]) to reach the game itself:
    /// past the store's own launcher. None by default.
    fn store_arguments(&self) -> &[&'static str] {
        &[]
    }

    /// What has to be made from the mods' files before the game gets them: merged or patched files, files rewritten to
    /// the form the game takes, files of the game's changed to fit them. `files` are the enabled mods' files, each
    /// path with every mod's copy; `game` is the game's folder, `into` the folder the made files go to, `progress` is
    /// told how far it is and what it does (say what takes long by name: a merged file, an edited table). Each made file wins its path over every mod. Nothing by default.
    ///
    /// # Errors
    /// A file that can't be read, or one of the game's that isn't as the plugin knows it ([`Error::Refused`]): the
    /// launch stops and says so.
    fn make(&self, game: &Path, files: &[ModFile], into: &Path, progress: Progress) -> Result<Making> {
        let _ = (game, files, into, progress);
        Ok(Making::default())
    }

    /// Where the game keeps its saves and its settings on this PC, so a profile can have its own (#74). None by
    /// default: its profiles share them.
    fn profile_folders(&self) -> ProfileFolders {
        ProfileFolders::default()
    }

    /// The mods that lie in the `game`'s own folder, whoever put them there: the game's own mod browser, or the user. The mod
    /// list shows them, and can move them into Stroma. In the order the game takes them: of two with the same file the later
    /// one wins. None by default.
    fn mods_there(&self, game: &Path) -> Vec<ModThere> {
        let _ = game;
        Vec::new()
    }

    /// What is official in the game's folder though Steam's record of the game doesn't have it, or not as it is. None by
    /// default: a game's folder holds what Steam installed.
    fn official(&self) -> Option<&Official> {
        None
    }

    /// The game's own plugin files, loaded in an order of their own (Skyrim's `.esp`). None by default.
    fn plugin_files(&self) -> Option<&PluginFiles> {
        None
    }

    /// The mods that the game itself says the save `save` was made with, each by a folder of the game that is the mod's
    /// (`Mods\modA`). None when it doesn't say, as by default.
    fn mods_in_save(&self, _save: &Path) -> Option<Vec<String>> {
        None
    }

    /// Where a mod writes down a crash of the game. None by default.
    fn crash_logs(&self) -> Option<CrashLogs> {
        None
    }

    /// The game's own list of its mods, whose order counts for it whatever a mod manager's list says. None by default.
    fn mod_order(&self) -> Option<ModOrder> {
        None
    }

    /// Programs people run for the game, set up by themselves where they turn up. None by default.
    fn known_tools(&self) -> &[KnownTool] {
        &[]
    }

    /// What is known of the mods other mods' pages list as required. Nothing by default.
    fn needs(&self) -> Option<&Needs> {
        None
    }

    /// For those of `paths` that the game has in its packs, by the path as given: a text that is another one once an update
    /// changes the game's own file. The packs' own files say nothing of that. Nothing by default.
    ///
    /// # Errors
    /// The packs can't be read.
    fn packed_marks(&self, _game: &Path, _paths: &[String]) -> Result<HashMap<String, String>> {
        Ok(HashMap::new())
    }

    /// Files in the game's folder that its updates write anew (one changed: the game was updated). Its exe by default.
    fn version_files(&self) -> Vec<&'static str> {
        vec![self.game().exe]
    }
}

/// A mod in the game's own folder ([`GamePlugin::mods_there`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModThere {
    /// What it is called.
    pub name: String,
    /// Who made it.
    pub author: Option<String>,
    /// What it does, in its author's words.
    pub about: Option<String>,
    /// Its page (`https://`).
    pub page: Option<String>,
    /// When it was installed (`2025-07-26T02:42:51`).
    pub installed: Option<String>,
    /// Where the game got it, when its own mod browser installed it (`CurseForge`). None: it was put there by hand.
    pub from: Option<&'static str>,
    /// The game uses it.
    pub enabled: bool,
    /// The game knows of a newer version.
    pub update: bool,
    /// Its files, and folders with all in them, in the game's folder (never empty).
    pub paths: Vec<String>,
}

/// Official files that Steam's record of a game doesn't have ([`GamePlugin::official`]), so the vanilla check neither calls
/// them foreign nor moves them out. Paths are in the game's folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Official {
    /// What the game downloads itself (Skyrim's Creations).
    pub listed: Option<Listed>,
    /// Steam apps that put their files into this folder (the Creation Kit), by their id.
    pub tools: Vec<u32>,
    /// Zip archives of those, each with the folder they are unpacked to.
    pub unpacked: Vec<(String, String)>,
    /// What the game or its tools write: files, and folders with all in them (ending in `\*`).
    pub written: Vec<String>,
}

/// What is known of the mods other mods' pages list as required ([`GamePlugin::needs`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Needs {
    /// The Nexus pages of programs whose work Stroma does itself (another mod manager): nothing is missing without them.
    pub by_stroma: Vec<u64>,
    /// Mods that pages often name by an address of their own (`skse.silverlock.org`), each with its Nexus page.
    pub elsewhere: Vec<(String, u64)>,
    /// Mods known by a file at their game path (`skse64_loader.exe`), each with its Nexus page: one that didn't come
    /// from Nexus Mods is recognised all the same.
    pub by_file: Vec<(String, u64)>,
}

/// Plugin files a game loads by a list of its own ([`GamePlugin::plugin_files`]): Bethesda's `Plugins.txt`, a name in each
/// line, `*` before one that is on. Their first record is a `TES4`, naming the ones each needs.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginFiles {
    /// The folder they are in, in the game's.
    pub folder: String,
    /// Their endings, lower case (`.esp`).
    pub endings: Vec<String>,
    /// Those the game loads itself, always and first, in its order.
    pub always: Vec<String>,
    /// Its list of more of those (`Skyrim.ccc`), a file in its folder.
    pub always_listed: Option<String>,
    /// The game's list on this PC, by a path as [`ProfileFolders`] has them.
    pub list: &'static str,
    /// The version of the forms in plugins made for this game: a lower one is of the game before it (Skyrim's 43). None: it
    /// says nothing.
    pub form: Option<u16>,
    /// A header only newer versions of the game read.
    pub newer_header: Option<NewerHeader>,
    /// Where LOOT's list of what is known of them is: which don't go together, need cleaning or a patch.
    pub masterlist: Option<String>,
    /// How its saves say which of them were loaded. None: Stroma doesn't read them.
    pub saves: Option<PluginSaves>,
}

/// The form of a game's saves, for the plugins they name ([`PluginFiles::saves`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginSaves {
    /// Skyrim Special Edition's `.ess`.
    Skyrim,
}

/// The logs of a game's crashes ([`GamePlugin::crash_logs`]), in the form of Skyrim's Crash Logger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrashLogs {
    /// Their folder on this PC, by a path as [`ProfileFolders`] has them.
    pub folder: &'static str,
    /// Where the program files are that they name, in the game's folder.
    pub plugins: &'static str,
}

/// A header of [`PluginFiles`] that came with an update of the game.
#[derive(Debug, Clone, PartialEq)]
pub struct NewerHeader {
    /// Its version, as the header has it (1.71).
    pub version: f32,
    /// The game's version that reads it first (`1.6.1130`).
    pub since: String,
    /// A mod's file (a game path) that has older ones read it too.
    pub with: String,
}

/// A game's own list of its mods, by their folders ([`GamePlugin::mod_order`]).
#[derive(Debug, Clone, Copy)]
pub struct ModOrder {
    /// The list on this PC, by a path as [`ProfileFolders`] has them.
    pub list: &'static str,
    /// The place the list (what is in it) gives the mod whose file is at this game path, the one that wins first. None: it
    /// isn't in it.
    pub place: fn(&[u8], &str) -> Option<usize>,
    /// The mods' folders (game paths) that the list has switched off: after a run, those the game wouldn't use.
    pub off: fn(&[u8]) -> Vec<String>,
    /// The list Stroma made (the first) with what the user's own (the second) says of the mods in the game's folder (the
    /// path) itself, which aren't Stroma's.
    pub with: fn(&[u8], &[u8], &Path) -> Vec<u8>,
}

/// Files a game downloads itself, by a list of its own that Steam installs with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The list: a file's name in each line (`Skyrim.ccc`).
    pub list: String,
    /// The folder they are in.
    pub folder: String,
    /// The endings of the files that belong to a listed one, its own included (`.bsa` beside `.esl`).
    pub endings: Vec<String>,
}

/// How Stroma starts a game with its mods ([`GamePlugin::start`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start<'a> {
    /// Its store is asked to (a game that has its store start it again otherwise, as Crimson Desert does).
    Store,
    /// Its exe is started by Stroma itself, with the virtual file system in it from the start. Nothing is put into the
    /// game's folder; started outside Stroma it runs without mods.
    Exe {
        /// What the exe is given.
        arguments: &'a [&'static str],
        /// Loaders that start the exe themselves, by their paths in the game's folder (a script extender's,
        /// `skse64_loader.exe`): the first one the mods bring is started in the exe's place.
        through: &'a [&'static str],
    },
}

/// Whether a file of this name is for people, not for a game: a readme, a picture. Where a game has such files of its
/// own (in its folders), it is the game's all the same.
#[must_use]
pub fn is_document(path: &str) -> bool {
    const KINDS: &[&str] = &[
        "txt", "md", "rtf", "pdf", "doc", "docx", "odt", "xlsx", "html", "htm", "url", "png", "jpg", "jpeg", "gif",
        "webp", "bmp", "psd", "xcf",
    ];
    path.rsplit_once('.').is_some_and(|(_, end)| KINDS.iter().any(|kind| end.eq_ignore_ascii_case(kind)))
}

/// Whether the file is a preset for `ReShade`, whatever its name: an `.ini` that lists the effects it turns on.
/// `ReShade` looks for its presets beside the game's exe.
#[must_use]
pub fn is_reshade_preset(file: &Path) -> bool {
    use std::io::Read;
    let ini = file.extension().is_some_and(|end| end.eq_ignore_ascii_case("ini"));
    // (the list is in the first lines, before the effects' settings)
    let mut start = Vec::new();
    ini && std::fs::File::open(file).is_ok_and(|f| f.take(256 * 1024).read_to_end(&mut start).is_ok())
        && String::from_utf8_lossy(&start)
            .lines()
            .any(|line| line.trim_start_matches('\u{feff}').to_ascii_lowercase().starts_with("techniques="))
}

/// Whether folders of an archive replace each other, one of them to be used: each has a file another one has too. `each`
/// is a folder's name and its files' paths in it, lower case (without readmes). A file named after its folder counts as
/// the same one as the others' (`Red\coat_red.dds` and `Blue\coat_blue.dds`).
#[must_use]
pub fn are_variants(each: &[(String, BTreeSet<String>)]) -> bool {
    let plain = |text: &str| text.chars().filter(|c| c.is_alphanumeric() || r"\/.".contains(*c)).collect::<String>();
    let files: Vec<BTreeSet<String>> = each
        .iter()
        .map(|(folder, paths)| {
            let name = plain(&folder.to_lowercase()).replace('.', "");
            // (one letter is in names by chance)
            paths.iter().map(|p| if name.len() < 2 { plain(p) } else { plain(p).replace(&name, "") }).collect()
        })
        .collect();
    files.len() > 1 && (0..files.len()).all(|i| (0..files.len()).any(|j| i != j && !files[i].is_disjoint(&files[j])))
}

/// Whether the file at `path` in a mod is a mod manager's or a computer's, which no game reads: the installer's folder,
/// Mod Organizer's and Vortex's notes, what macOS and git leave behind. Mods share these names without a conflict.
#[must_use]
pub fn is_leftover(path: &str) -> bool {
    const FILES: &[&str] = &["meta.ini", "vortex_override_instructions.json", ".gitignore"];
    const FOLDERS: &[&str] = &["fomod", "__macosx", ".git", ".github", ".vscode"];
    // (Windows' and macOS's own, in every folder that was looked at there)
    const ANYWHERE: &[&str] = &["thumbs.db", "desktop.ini", ".ds_store"];
    let last = path.rsplit('\\').next().unwrap_or(path);
    if ANYWHERE.iter().any(|known| known.eq_ignore_ascii_case(last)) {
        return true;
    }
    let (among, name) = path.split_once('\\').map_or((FILES, path), |(top, _)| (FOLDERS, top));
    among.iter().any(|known| known.eq_ignore_ascii_case(name))
}

/// What a game does with a mod's file ([`GamePlugin::uses`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Use {
    /// The game gets it, or something made from it.
    Used,
    /// It is nothing to the game wherever it is: a readme, a picture.
    Nothing,
    /// The game has no use for it where it is; in another folder it may.
    Elsewhere,
    /// It can't be used, and why, to follow its name ("isn't written as JSON").
    Broken(String),
}

/// The system DLLs Stroma's folder DLL is built as (one build each, Stroma's `build.rs`): a [`FolderDll`]'s file name
/// is one of them. Not a DLL Windows always loads from System32 (its `KnownDLLs`), and none a mod loader goes by
/// (`winmm.dll`, `version.dll`, `dxgi.dll`, `winhttp.dll`, `xinput*.dll`...). Nor one behind an API set that other DLLs
/// use (`powrprof.dll`: `dxgi.dll` asks for `api-ms-win-power-setting-l1-1-0.dll`, which is always the one in System32;
/// loaded before the game's own import is looked up, it has the name already, and the one in the folder is passed over).
pub const FOLDER_DLLS: [&str; 4] = ["pdh.dll", "hid.dll", "dbghelp.dll", "wtsapi32.dll"];

/// Where a game takes Stroma's folder DLL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderDll {
    /// Its game path: a system DLL the exe beside it imports (`bin64\pdh.dll`), one of [`FOLDER_DLLS`].
    pub path: &'static str,
    /// The exe that loads the ASI mods in its folder, if the game has them (`bin64\CrimsonDesert.exe`).
    pub asi_exe: Option<&'static str>,
    /// The plugin's loader, loaded into that exe before the ASI mods: it serves what
    /// [`serves`](GamePlugin::serves) says, from the index the virtual file system reads. Stroma shows what it does as
    /// the game starts: it says so in the session log (`stroma_vfs::access`: `part`, `mounted`, `loader`).
    pub loader: Option<Loader>,
}

/// Where a game keeps its saves and its settings ([`GamePlugin::profile_folders`]): folders or single files, each a
/// path that starts at one of the user's folders ([`PROFILE_ROOTS`]: `%SAVEDGAMES%\CD Projekt Red\Cyberpunk 2077`),
/// with `*` for a part that is any one folder there (an account's), and `One|Other` for a folder that is called either on
/// different PCs ([`either`]). A profile with its own saves or settings has its own copy of each, which the game gets in
/// their place while it runs from Stroma.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProfileFolders {
    /// Where its saves are.
    pub saves: &'static [&'static str],
    /// Where its settings are: what it keeps of the player's choices (graphics, controls) apart from the saves.
    pub settings: &'static [&'static str],
    /// Those of the settings files the game runs without, and only reads: a profile with its own settings that has none of
    /// one plays with the shared one.
    pub optional: &'static [&'static str],
    /// What one save looks like, to know a downloaded one by; None: archives with saves aren't recognised.
    pub save: Option<SaveForm>,
}

/// What a game's save is on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveForm {
    /// A file with the first of these endings (lower case, `.ess`); those of its name with the others go along with it.
    Files(&'static [&'static str]),
    /// A folder with the file `with` in it, called `unnamed` when an archive has its files without the folder.
    Folder {
        /// The file that makes it one.
        with: &'static str,
        /// Its name when it has none.
        unnamed: &'static str,
    },
}

/// The user's folders a [`ProfileFolders`] path starts at, as `%NAME%`: Windows' known folders of the same names.
pub const PROFILE_ROOTS: [&str; 5] = ["%SAVEDGAMES%", "%DOCUMENTS%", "%LOCALAPPDATA%", "%APPDATA%", "%USERPROFILE%"];

/// What is wrong with `path` as a [`ProfileFolders`] path, if anything.
///
/// # Errors
/// It doesn't start at one of [`PROFILE_ROOTS`], has an empty, `.` or `..` part, a `/` or `:`, or a part with a `*`
/// besides one that is only `*`.
pub fn check_profile_path(path: &str) -> std::result::Result<(), String> {
    let wrong = || {
        format!(
            "\"{path}\" isn't a path in one of the user's folders, like %SAVEDGAMES%\\Game (one of {})",
            PROFILE_ROOTS.join(", ")
        )
    };
    let (root, rest) = path.split_once('\\').ok_or_else(wrong)?;
    let fine = PROFILE_ROOTS.iter().any(|r| r.eq_ignore_ascii_case(root))
        && !path.contains([':', '/', '|'])
        && rest.split('\\').all(|p| !["", ".", ".."].contains(&p) && (p == "*" || !p.contains('*')));
    fine.then_some(()).ok_or_else(wrong)
}

/// The [`ProfileFolders`] paths `path` stands for: itself, or one for each name of its `One|Other` part, in that order. The
/// last part is the same in all of them, so a profile has one copy for them.
pub fn either(path: &str) -> Vec<String> {
    let Some(part) = path.split('\\').find(|part| part.contains('|')) else { return vec![path.to_owned()] };
    part.split('|').map(|name| path.replacen(part, name, 1)).collect()
}

/// The game's install folder in a [`KnownTool`]'s paths and arguments.
pub const GAME_ROOT: &str = "%GAME%";
/// Where programs are installed for every user.
pub const PROGRAMS_ROOT: &str = "%PROGRAMFILES%";

/// Where a [`KnownTool`]'s files go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolPlace {
    /// They stay in a folder of its own as its archive has them, whatever their folders are called.
    #[default]
    Own,
    /// Into the game as any mod's: they lie in folders of the game's (Skyrim's `CalienteTools`).
    Game,
    /// All into the folder most mods' files start in, its program too (Skyrim's `Data`).
    Inside,
}

/// A program many people run for a game (Skyrim's LOOT and xEdit): known by its file, it gets its name and arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownTool {
    /// Its name in the Tools view.
    pub name: String,
    /// Its file's names; of several that are there the first is meant.
    pub programs: Vec<String>,
    /// What it is given, as on a command line; [`GAME_ROOT`] stands for the game's folder.
    pub arguments: String,
    /// Where its files go when it is installed as a mod.
    pub place: ToolPlace,
    /// Where its installer puts it, each path starting at [`GAME_ROOT`], [`PROGRAMS_ROOT`] or one of [`PROFILE_ROOTS`].
    pub installed: Vec<String>,
    /// The folder beside its program that it fills with a finished mod, for the user to install.
    pub makes: Option<String>,
    /// The file in that folder that only a finished run leaves.
    pub last: Option<String>,
    /// It makes that mod from the start: the one of its last run is left out while it runs.
    pub anew: bool,
    /// The files of the mods that what it makes comes from, in lower case, `*` for any part: with others, that is outdated.
    /// Empty: nobody can tell.
    pub reads: Vec<String>,
}

impl KnownTool {
    /// Whether what it makes is outdated once the mods are others.
    pub const fn notes_mods(&self) -> bool {
        !self.reads.is_empty()
    }

    /// Whether what it makes comes from the file at the game path `path`, among others.
    pub fn reads(&self, path: &str) -> bool {
        let path = path.to_lowercase();
        self.reads.iter().any(|pattern| is_like(&path, pattern))
    }
}

/// Whether the file at `path` is a DLL in the folder of the program at `exe`.
fn is_dll_beside(path: &str, exe: &str) -> bool {
    let folder = |path: &str| path.rsplit_once('\\').map_or_default(|(folder, _)| folder.to_lowercase());
    path.to_lowercase().ends_with(".dll") && folder(path) == folder(exe)
}

/// Whether `text` is as `pattern` says, where `*` is any part of it.
fn is_like(text: &str, pattern: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else { return text == pattern };
    let Some(mut text) = text.strip_prefix(start) else { return false };
    let mut parts: Vec<&str> = rest.split('*').collect();
    let end = parts.pop().unwrap_or_default();
    for part in parts {
        let Some(at) = text.find(part) else { return false };
        text = &text[at + part.len()..];
    }
    text.ends_with(end)
}

/// A plugin's in-game loader.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Loader {
    /// Its file name.
    pub name: &'static str,
    /// The DLL.
    pub dll: &'static [u8],
}

impl std::fmt::Debug for Loader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({} bytes)", self.name, self.dll.len())
    }
}

/// A game path the enabled mods have a file for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModFile<'a> {
    /// The game path.
    pub path: &'a str,
    /// Each mod's file there, the lowest in the load order first, with the user's rules in it (never empty): the last
    /// wins.
    pub copies: Vec<ModCopy<'a>>,
}

impl ModFile<'_> {
    /// The winning mod's file.
    #[must_use]
    pub fn source(&self) -> &Path {
        &self.copies[self.copies.len() - 1].source
    }
}

/// Between a mod's name and that of one of its parts, in [`ModCopy::from`] (`Mod > Part`); `>` can't be in a folder name.
pub const PART: &str = " > ";

/// The mod that `from` ([`ModCopy::from`]) is, or is a part of.
pub fn mod_of(from: &str) -> &str {
    from.split(PART).next().unwrap_or_default()
}

/// One mod's file at a game path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModCopy<'a> {
    /// The mod's place in the load order (a later mod's is higher), to put files of different paths in order.
    pub order: usize,
    /// The mod's name; a part of it has its own after that ([`mod_of`]).
    pub from: &'a str,
    /// The file.
    pub source: PathBuf,
    /// The mods (their [`order`](Self::order)s) the user's rules let this one win over with all their files, or inside
    /// packed files. For copies at one path the rules are in [`ModFile::copies`]' order already.
    pub over: &'a [usize],
}

/// A file of a mod's page on Nexus Mods, as [`GamePlugin::file_for`] gets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageFile<'a> {
    /// Its name there.
    pub name: &'a str,
    /// What its author wrote about it.
    pub about: &'a str,
    /// It is a main file of the page now, not an old version.
    pub main: bool,
}

/// Something of the mods that doesn't work with the installed version of the game ([`GamePlugin::unfit`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unfit {
    /// The mod it is of ([`ModCopy::order`]). None: of none of them (it is missing, or lies in the game's folder).
    pub order: Option<usize>,
    /// The file's name, or what it is.
    pub file: String,
    /// What is wrong with it, in words for the user that go on from `file` ("is made for 1.6.1170").
    pub why: String,
    /// What of the other mods it concerns, going on from `why`: it changes with them, while the fault stays the same one.
    pub needed: String,
    /// The page on Nexus Mods that has the right one ([`GamePlugin::pages_by_version`]).
    pub page: Option<u64>,
}

/// What [`GamePlugin::clashes`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clashes {
    /// The clashes, by file.
    pub found: Vec<Clash>,
    /// The game's scripts that several mods change and that one is made of, whether or not the mods clash in it.
    pub together: Vec<Together>,
    /// What couldn't be read, and why, in words for the user: there may be more in it.
    pub unread: Vec<String>,
}

/// A script of the game that several mods change, put together from theirs ([`GamePlugin::merges_scripts`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Together {
    /// Its name, with its folders among the game's scripts.
    pub file: String,
    /// The mods whose changes are in it ([`ModCopy::order`]).
    pub orders: Vec<usize>,
}

/// What one mod's file says and the game doesn't get, as another's says otherwise ([`GamePlugin::clashes`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    /// The game's file it is about.
    pub file: String,
    /// The place in it, in words for the user. None: the whole file. Then every mod's copy of that file is told, also
    /// those at one path.
    pub at: Option<String>,
    /// What the game gets there, in words for the user.
    pub gets: String,
    /// What the losing mod's file says.
    pub instead: String,
    /// The mod's file that loses.
    pub lost: ClashSide,
    /// The one the game gets it from.
    pub won: ClashSide,
    /// Why that one.
    pub settled: Settled,
    /// How many other changes of the losing mod to this file the game gets, where the plugin knows.
    pub used: Option<usize>,
}

/// What makes one mod win over another where their files are put together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    /// It is further down the mod list.
    Later,
    /// It is further up: what it changes first stays.
    First,
    /// Neither: it wins wherever the two are (a partial file goes over whole copies, what one removes stays away).
    Always,
}

/// A mod's file in a [`Clash`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClashSide {
    /// The mod's place in the load order, as in [`ModCopy::order`].
    pub order: usize,
    /// The file's path ([`ModFile::path`]).
    pub path: String,
}

/// What a plugin made of the mods' files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Making {
    /// The files.
    pub made: Vec<Made>,
    /// The mods' files the plugin has no way to bring into the game yet (game paths): the launch stops and names them.
    pub unready: Vec<String>,
    /// The mods' files (where they really are) the game is not to get, as [`Self::notes`] say.
    pub unused: Vec<PathBuf>,
    /// What of the mods couldn't be used, in words for the user (`<mod>: <file>: <what>`): the game starts without it.
    pub notes: Vec<String>,
    /// What else the user should know about them, though all is used: each is told once.
    pub told: Vec<String>,
    /// Where the mods contradict each other, as far as the plugin sees it while it puts them together ([`GamePlugin::clashes`]
    /// has them all): those that are new are told at a launch.
    pub clashes: Vec<Clash>,
    /// What the game has to be started with to load them, besides its usual arguments ([`Start::Exe`]).
    pub arguments: Vec<&'static str>,
    /// Files in the user's own folders that the game gets otherwise for this run (its list of mods): each by a path as
    /// [`ProfileFolders`] has them, with what is in it. The user's own files stay as they are.
    pub outside: Vec<(&'static str, Vec<u8>)>,
    /// Folders the game looks for in the user's own, that it is to find in its own folder, where the mods have them: each by
    /// a path as [`ProfileFolders`] has them, with the game path.
    pub folders: Vec<(String, String)>,
    /// Lines the mods want in the game's settings files: put in at a launch, where they aren't yet.
    pub settings: Vec<Setting>,
}

/// A line a mod wants in one of the game's settings files, which have sections (`[Name]`) of such lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    /// The file, by its path in [`ProfileFolders::settings`].
    pub file: &'static str,
    /// The section, without its brackets.
    pub section: String,
    /// The line.
    pub line: String,
    /// The part of it that says what it is for: a line of the section that has this already is the user's, and stays.
    pub known_by: String,
    /// The mod's name.
    pub from: String,
}

/// What is in a made file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// These bytes.
    Bytes(Vec<u8>),
    /// The same as this mod's file: it goes to another game path than it has in the mod.
    Same(PathBuf),
    /// A copy of this mod's file: what a program writes into it doesn't reach the mod.
    Copy(PathBuf),
    /// The made file at this other game path (made before this one): the game gets that very file, with what a program
    /// writes into it.
    Made(String),
}

/// A file a plugin made for the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// Its game path.
    pub path: String,
    /// What is in it.
    pub content: Content,
    /// The game's files it was made from (game paths): once one changed (a game update), it has to be made again.
    pub from: Vec<String>,
}

/// Whether game path `path` is inside the folder `folder` (`bin64`), letters' case aside.
#[must_use]
pub fn is_under(path: &str, folder: &str) -> bool {
    path.len() > folder.len()
        && path.as_bytes()[folder.len()] == b'\\'
        && path.get(..folder.len()).is_some_and(|start| start.eq_ignore_ascii_case(folder))
}

/// What preparing a mod's archive learnt about the mod (its own metadata file, which is then removed).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prepared {
    /// Its title: the mod's name.
    pub title: Option<String>,
    /// Its version.
    pub version: Option<String>,
    /// Its author.
    pub author: Option<String>,
    /// What it does.
    pub description: Option<String>,
    /// Its version, author and description are less sure than what is known otherwise (its page's, say).
    pub unsure: bool,
    /// Whether it needs a DLC of the game ([`GamePlugin::has_dlc`]).
    pub needs_dlc: bool,
    /// What it says about other mods.
    pub relations: Relations,
    /// Its modules or variants, when the archive has them.
    pub parts: Option<Parts>,
}

/// What a mod's author says about other mods, each by its title.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Relations {
    /// What the mod itself is called in its files: others name it so.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub titles: Vec<String>,
    /// The mods it is an add-on of: it is of no use without them, and goes below them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    /// Those it goes below when they are on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    /// Those it goes above.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
    /// Those it doesn't work with.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
}

impl Relations {
    /// Whether it says nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// How a mod's parts relate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PartsKind {
    /// Each is switched on and off by itself (a DMM pack's modules).
    Modules,
    /// They replace each other: one is used.
    Variants,
}

/// One module or variant of a mod.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Part {
    /// Its folder, next to `Mod.toml`; also its name.
    pub folder: String,
    /// What it does, in its author's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// A module that is always on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    /// Of a module: the set it is in, of which only one can be on (`spirit_cost`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_of: Option<String>,
    /// Whether it needs a DLC of the game: a launch leaves it out without it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_dlc: bool,
}

/// A mod's parts and what they are, as an archive brings them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    /// Modules or variants.
    pub kind: PartsKind,
    /// Each part, in the archive's order.
    pub list: Vec<Part>,
}

/// Why a plugin couldn't do what it was asked.
#[derive(Debug)]
pub enum Error {
    /// Reading, moving or removing a file failed.
    Io {
        /// What was being done ("read", "move").
        action: &'static str,
        /// The file or folder.
        path: PathBuf,
        /// Windows' reason.
        source: std::io::Error,
    },
    /// The archive can't be laid out (two of its folders hold the same file).
    Refused {
        /// What kind of thing ("File").
        what: &'static str,
        /// Which.
        name: String,
        /// Why.
        reason: String,
    },
    /// The user stopped it ([`Progress`] says so): nothing failed.
    Stopped,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { action, path, source } => write!(f, "couldn't {action} {}: {source}", path.display()),
            Self::Refused { what, name, reason } => write!(f, "{what} \"{name}\": {reason}"),
            Self::Stopped => f.write_str("stopped"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Refused { .. } | Self::Stopped => None,
        }
    }
}

/// A plugin's result.
pub type Result<T> = std::result::Result<T, Error>;

/// Told how far something is, from 0 to 1, and what is being done from now on, in a few words for the user ("Merging
/// ui\\menu.xml"); from any thread. The launch's card and the notice's pill show both.
///
/// It answers [`Error::Stopped`] once the user wants the work stopped: pass that on with `?`.
pub type Progress<'a> = &'a (dyn Fn(f32, &str) -> Result<()> + Sync);

/// Tells `progress` of a step that takes it `from` somewhere `to` somewhere, when `done` of the step's `all` parts are,
/// and what it is `doing`.
///
/// # Errors
/// [`Error::Stopped`], as [`Progress`].
#[allow(clippy::cast_precision_loss)] // (for a bar on a screen)
pub fn step(progress: Progress, [from, to]: [f32; 2], done: usize, all: usize, doing: &str) -> Result<()> {
    progress(from + (to - from) * if all == 0 { 1.0 } else { done as f32 / all as f32 }, doing)
}

/// For `.map_err`: an I/O error while doing `action` to `path`.
pub fn io(action: &'static str, path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.into();
    move |source| Error::Io { action, path, source }
}

/// The folders in `dir`, sorted as Windows' Explorer lists them (letter case aside); none when `dir` is missing.
///
/// # Errors
/// `dir` can't be read.
pub fn subfolders(dir: &Path) -> Result<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io("read", dir)(e)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(io("read", dir))?;
        if entry.file_type().map_err(io("read", entry.path()))?.is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    Ok(names)
}
