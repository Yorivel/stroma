//! A game's folder DLL (#44; docs/VFS.md, "The folder DLL"): Stroma's `StromaFolder.dll`, put into the game's folder
//! under the name of a system DLL the game imports (the plugin's [`FolderDll`]), with a note beside it
//! ([`stroma_vfs::folder::Note`]). The game loads it however it is started (Stroma, Steam, a shortcut), and it
//! starts `StromaVFS.dll` with the default profile's mods.
//!
//! - Stroma.exe carries both DLLs (`build.rs`), a game's plugin its loader. [`install`] writes `StromaVFS.dll` and the
//!   loader into the user data's `VFS\<hash>\` (a running game keeps the one it loaded; each build has its own folder), and the folder DLL and its note into the
//!   game's folder, recorded in `Generated\Folder DLL.toml` first.
//! - [`keep_current`]: the default profile's index (`Generated\Index.bin`, the note's) compiled again after each
//!   change to the game's mods or profiles, so a start from Steam runs what Stroma shows.
//! - [`remove`]: both files taken out again, when the game leaves Stroma or Stroma is uninstalled. A file there that
//!   Stroma didn't write is left alone.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use stroma_game_api::{FolderDll, GamePlugin, FOLDER_DLLS};
use stroma_vfs::folder::Note;
use stroma_vfs::launch::{Machine, Process, Vfs};
use stroma_vfs::made;

use crate::error::{io, Error, Result};
use crate::files::{self, Document};
use crate::libraries::same_dir;
use crate::library::GameSetup;
use crate::user_data::UserData;

/// The virtual file system's files, as this build of Stroma carries them, by the names they have in their folder: the DLL
/// and its loader, for 64-bit and for 32-bit programs.
const VFS_FILES: [(&str, &[u8]); 4] = [
    (Machine::X64.dll(), include_bytes!(concat!(env!("OUT_DIR"), "/StromaVFS.dll"))),
    (Machine::X86.dll(), include_bytes!(concat!(env!("OUT_DIR"), "/StromaVFS.x86.dll"))),
    (Machine::X64.loader(), include_bytes!(concat!(env!("OUT_DIR"), "/StromaLoad.exe"))),
    (Machine::X86.loader(), include_bytes!(concat!(env!("OUT_DIR"), "/StromaLoad.x86.exe"))),
];
/// The folder DLL (`StromaFolder.dll`), as this build of Stroma carries it: one build per system DLL it is put in as,
/// in [`FOLDER_DLLS`]' order (`build.rs`), each for 64-bit and for 32-bit games.
const FOLDER_DLL: [[&[u8]; 2]; FOLDER_DLLS.len()] = [
    [
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaFolder.pdh.dll")),
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaFolder.pdh.x86.dll")),
    ],
    [
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaFolder.hid.dll")),
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaFolder.hid.x86.dll")),
    ],
    [
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaFolder.dbghelp.dll")),
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaFolder.dbghelp.x86.dll")),
    ],
    [
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaFolder.wtsapi32.dll")),
        include_bytes!(concat!(env!("OUT_DIR"), "/StromaFolder.wtsapi32.x86.dll")),
    ],
];
/// The record in `Generated\`.
pub(crate) const RECORD: &str = "Folder DLL.toml";
/// Beside it: what the default profile's mods need the game to be started with ([`arguments`]).
const ARGUMENTS: &str = "Start Arguments.txt";
/// The index in `Generated\` of a launch of a profile that isn't the default one (the launch points the VFS at it).
pub const LAUNCH_INDEX: &str = "Launch Index.bin";
/// The VFS's log in `Generated\`: what the game opened from the mods, and the ASI mods loaded.
pub const LOG: &str = "Session.log";
/// The run before's session log, kept when the next run starts.
pub const PREVIOUS_LOG: &str = "Session.previous.log";

/// What the game's next start plays, as the note says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plays {
    /// The default profile's mods: the game started outside Stroma, with its notice (`notice.rs`).
    Default,
    /// The mods of the profile launched from Stroma ([`LAUNCH_INDEX`]).
    Launched,
    /// No mods (Play Vanilla).
    Vanilla,
}

/// Where the folder DLL went: `Generated\Folder DLL.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Record {
    /// The game's folder.
    game: PathBuf,
    /// The DLL's path in it (`bin64\pdh.dll`); the note is beside it.
    dll: String,
    /// The DLL's SHA-256 as Stroma wrote it: another file there (put back by hand) is left alone.
    sha256: String,
}

impl Document for Record {
    const HEADER: &'static str =
        "Where Stroma put its folder DLL into the game's folder (docs/VFS.md, \"The folder DLL\"),
to take it out again when the game leaves Stroma. Don't edit it.";
}

impl Document for Note {
    const HEADER: &'static str = "Stroma's folder DLL beside this note (a system DLL's name, as pdh.dll, which the game loads) starts the game with
the mods of its default profile in Stroma, however the game is started, by reading this. Stroma writes it at each
launch. For a run without mods: Play Without Mods in Stroma, or remove both files.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("game", "The game's folder."),
        ("index", "The mods, compiled: the default profile's, or a launch's while that runs."),
        ("vanilla", "Whether the next start runs without mods (Play Without Mods); Stroma puts it back after it."),
        ("notice", "Stroma's exe, which shows its notice when the game is started outside Stroma."),
        ("output", "Game Output: what the game writes goes there."),
        ("log", "What the game opened from the mods, started afresh at each run."),
        ("vfs", "Stroma's virtual file system, as this version of Stroma wrote it."),
        ("asi-exe", "The exe that loads the ASI mods in its folder."),
        ("loader", "The game plugin's loader, which that exe loads first: it serves the game its packed files."),
        (
            "folders",
            "The profile's own saves and settings: the file saying which folders the game gets in their place.",
        ),
    ];
}

/// Puts the folder DLL and its note into the game's `folder`, or brings them up to date. Refused when a file that
/// isn't Stroma's is at the DLL's place (the vanilla check finds it first, and its Clean Up moves it out). One an earlier
/// library left there (it has no record here, but Stroma's note is beside it) is taken over, and a launch takes over one
/// that another Stroma put there.
pub fn install(data: &UserData, setup: &GameSetup, folder: &Path, dll: FolderDll, plays: Plays) -> Result<Note> {
    let at = folder.join(dll.path);
    let machine = machine_of(folder, dll);
    let bytes = built_as(dll, machine).ok_or_else(|| {
        Error::refused("Game folder", at.display().to_string(), "Stroma has no folder DLL by that name")
    })?;
    let record_path = setup.generated_dir().join(RECORD);
    let record = Record::read(&record_path)?;
    let there = std::fs::read(&at).ok();
    let current = there.as_deref() == Some(bytes);
    let beside = Note::read(&at);
    let kept = |there: &[u8]| is_a_build(there) && beside.as_ref().is_some_and(kept_by_another);
    let ours = |there: &[u8]| match &record {
        Some(record) if record.sha256 == sha256(there) => true,
        Some(_) if !is_a_build(there) => false,
        _ => beside.as_ref().is_some_and(|note| !kept_by_another(note) || plays != Plays::Default && kept(there)),
    };
    if let Some(there) = there.as_deref().filter(|there| !current && !ours(there)) {
        let why = if kept(there) {
            "another copy of Stroma on this PC has its own there: play the game from this one once, and it takes over"
        } else {
            "Stroma's folder DLL goes there, but a file that isn't Stroma's is in the way: Check Game Files \
             offers to move it out"
        };
        return Err(Error::refused("Game folder", at.display().to_string(), why));
    }
    if record.as_ref().is_some_and(|r| !r.dll.eq_ignore_ascii_case(dll.path)) {
        remove(setup)?; // (an earlier version's, under another name)
    }
    if let Some(old) = record.as_ref().filter(|r| !same_dir(&r.game, folder)) {
        // (the game moved, and Steam leaves what isn't the game's in the old folder; a note of another Stroma's stays with it)
        let note = Note::read(&old.game.join(&old.dll));
        let out = if note.as_ref().is_some_and(kept_by_another) { Ok(()) } else { take_out(setup) };
        if let Err(e) = out {
            log::warn!("folder DLL: it stays in the game's old folder: {e}");
        }
    }
    let new = Record { game: folder.to_owned(), dll: dll.path.to_owned(), sha256: sha256(bytes) };
    if record.as_ref() != Some(&new) {
        new.write(&record_path)?; // (first: what follows is taken out again from it)
    }
    if !current {
        files::write_atomic(&at, bytes)?;
        log::info!("folder DLL: written to {}", at.display());
    }
    let index = setup.generated_dir().join(if plays == Plays::Launched { LAUNCH_INDEX } else { crate::session::INDEX });
    let note = Note {
        game: folder.to_owned(),
        folders: Some(crate::profile_folders::file_for(&index)),
        index,
        vanilla: plays == Plays::Vanilla,
        notice: (plays == Plays::Default).then(std::env::current_exe).and_then(std::result::Result::ok),
        output: setup.output_dir(),
        log: setup.generated_dir().join(LOG),
        vfs: vfs_dir(data)?.join(machine.dll()),
        asi_exe: dll.asi_exe.map(str::to_owned),
        loader: dll.loader.map(|l| carried(data, l.name, l.dll)).transpose()?,
    };
    note.write(&Note::path(&at))?;
    remove_file(&Note::earlier_path(&at))?; // (0.66.0's, after this one is there)
    Ok(note)
}

/// The folder DLL and its note written again, if the game has them: for what the next start `plays`, or for the new
/// paths after the game's library folder moved (`setup` is the new one).
pub fn refresh(data: &UserData, setup: &GameSetup, dll: FolderDll, plays: Plays) -> Result<()> {
    if let Some(record) = Record::read(&setup.generated_dir().join(RECORD))? {
        install(data, setup, &record.game, dll, plays)?;
    }
    Ok(())
}

/// Vulkan's own switch that keeps Steam's overlay layer out of a program. Steam's library in the game turns the layer on
/// also where the user has the overlay off, and the layer brings the overlay in (The Witcher with DXVK).
const NO_VULKAN_OVERLAY: (&str, &str) = ("DISABLE_VK_LAYER_VALVE_steam_overlay_1", "1");

/// Starts the game's own exe (`plugin`'s) in its `folder` with the mods of [`LAUNCH_INDEX`]. A game with a folder DLL
/// gets them through it (the launch put it in, with the note naming that index): the exe starts as it is, which a DRM
/// wrapper wants (The Witcher's). Any other has the virtual file system put into it from the start, nothing in its
/// folder. It knows its `app_id`, so Steam counts it as the game, and gets Steam's overlay before the mods' DLLs, as
/// when Steam starts it, unless the user has the overlay off for it in Steam (#106). `loader`: the mods' program that
/// starts the exe itself ([`mods_loader`]), run in its place.
pub fn start_exe(
    data: &UserData,
    setup: &GameSetup,
    folder: &Path,
    plugin: &dyn GamePlugin,
    arguments: &[&str],
    loader: Option<&ModsLoader>,
) -> Result<Process> {
    let game = plugin.game();
    let game_exe = folder.join(game.exe);
    let dir = game_exe.parent().unwrap_or(folder);
    let exe = loader.map_or_else(|| game_exe.clone(), |l| l.source.clone());
    let app_id = game.steam_app_id.to_string();
    let dll_dir = vfs_dir(data)?;
    let vfs = Vfs {
        dll_dir: &dll_dir,
        index: &setup.generated_dir().join(LAUNCH_INDEX),
        game: folder,
        log: &setup.generated_dir().join(LOG),
        output: &setup.output_dir(),
        asi_exe: Some(game.exe.as_ref()),
    };
    let arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
    let wanted = crate::steam_options::Steam::locate().is_none_or(|steam| steam.overlay_on(game.steam_app_id));
    let overlay = crate::games::steam::overlay().filter(|_| wanted).map(|dll| dll.to_string_lossy().into_owned());
    let mut vars = vec![("SteamAppId", app_id.as_str()), ("SteamGameId", app_id.as_str())];
    vars.push(if wanted { ("SteamOverlayGameId", app_id.as_str()) } else { NO_VULKAN_OVERLAY });
    vars.extend(overlay.as_deref().map(|dll| (stroma_vfs::launch::OVERLAY_VAR, dll)));
    // (it lies in its mod's folder, but looks for the game beside itself)
    let place = loader.map(|l| folder.join(&l.path).to_string_lossy().into_owned());
    vars.extend(place.as_deref().map(|place| (stroma_vfs::launch::SELF_VAR, place)));
    if plugin.folder_dll().is_some() {
        // (its note has the profile's folders)
        return stroma_vfs::launch::start(&exe, &arguments, dir, &vars).map_err(io("start", &exe));
    }
    let folders = launch_folders(setup);
    vars.extend(folders.as_deref().map(|f| (stroma_vfs::launch::FOLDERS_VAR, f)));
    stroma_vfs::launch::launch_game(&exe, &arguments, dir, &vars, &vfs).map_err(io("start", &exe))
}

/// Starts the game's own exe (`plugin`'s) in its `folder` without mods, as Steam would.
pub fn start_plain(folder: &Path, plugin: &dyn GamePlugin) -> Result<Process> {
    let game = plugin.game();
    let exe = folder.join(game.exe);
    let app_id = game.steam_app_id.to_string();
    let vars = [("SteamAppId", app_id.as_str()), ("SteamGameId", app_id.as_str()), NO_VULKAN_OVERLAY];
    stroma_vfs::launch::start(&exe, &[], exe.parent().unwrap_or(folder), &vars).map_err(io("start", &exe))
}

/// A loader the mods bring, which starts the game itself (SKSE's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModsLoader {
    /// Its place in the game's folder.
    pub path: String,
    /// The mod's file.
    pub source: PathBuf,
}

/// The first of the loaders `through` (paths in the game's folder) that the mods in `index` bring.
pub fn mods_loader(through: &[&str], index: &stroma_vfs::Index) -> Option<ModsLoader> {
    let brought = |path: &&str| index.files().find(|f| f.path.eq_ignore_ascii_case(path));
    through.iter().find_map(brought).map(|f| ModsLoader { path: f.path.clone(), source: f.source.clone() })
}

/// A tool to start ([`start_tool`]).
#[derive(Debug, Clone, Copy)]
pub struct ToolRun<'a> {
    /// Its program, where it really is.
    pub exe: &'a Path,
    pub arguments: &'a [String],
    /// The folder it starts in.
    pub start_in: &'a Path,
    /// Where what it writes goes: Game Output, or a mod's folder (#56).
    pub output: &'a Path,
    /// Its place in the game's folder, when its program is a mod's file the mods put there (#56): it is started from
    /// the mod's folder but sees itself, and starts, there.
    pub place: Option<&'a Path>,
}

/// Starts a tool (#65) the way [`start_exe`] starts the game: through the virtual file system with the mods of
/// [`LAUNCH_INDEX`]; it loads no ASI mods and isn't counted as the game by Steam.
pub fn start_tool(data: &UserData, setup: &GameSetup, folder: &Path, tool: ToolRun) -> Result<Process> {
    let ToolRun { exe, arguments, start_in, output, place } = tool;
    let dll_dir = vfs_dir(data)?;
    let vfs = Vfs {
        dll_dir: &dll_dir,
        index: &setup.generated_dir().join(LAUNCH_INDEX),
        game: folder,
        log: &setup.generated_dir().join(LOG),
        output,
        asi_exe: None,
    };
    let arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
    let (place, dir) = (place.map(Path::to_string_lossy), start_in.to_string_lossy());
    let (created_in, mut vars) = match &place {
        Some(place) => (
            created_in(exe, start_in),
            vec![(stroma_vfs::launch::SELF_VAR, place.as_ref()), (stroma_vfs::launch::DIR_VAR, dir.as_ref())],
        ),
        None => (start_in, Vec::new()),
    };
    let folders = launch_folders(setup);
    vars.extend(folders.as_deref().map(|f| (stroma_vfs::launch::FOLDERS_VAR, f)));
    stroma_vfs::launch::launch(exe, &arguments, created_in, &vars, &vfs).map_err(io("start", exe))
}

/// The real folder that a mod's program `exe` is created in, to start in `start_in`. That one itself, if it is real:
/// Windows looks there too for the DLLs the program imports, which can be the game's own (the Creation Kit). One there
/// only through the mods: the program's folder, and the DLL moves it.
fn created_in<'a>(exe: &'a Path, start_in: &'a Path) -> &'a Path {
    if start_in.is_dir() {
        return start_in;
    }
    exe.parent().unwrap_or(start_in)
}

/// The folders the launched profile maps (its own saves and settings, #74), written beside [`LAUNCH_INDEX`].
fn launch_folders(setup: &GameSetup) -> Option<String> {
    std::fs::read_to_string(crate::profile_folders::file_for(&setup.generated_dir().join(LAUNCH_INDEX))).ok()
}

/// What a start of the game outside Stroma plays now; None when it has no folder DLL in place.
pub fn plays(setup: &GameSetup, plugin: Option<&dyn GamePlugin>) -> Option<Plays> {
    let dll = plugin?.folder_dll()?;
    let record = Record::read(&setup.generated_dir().join(RECORD)).ok()??;
    let note = Note::read(&record.game.join(dll.path))?;
    Some(match note.index.file_name() {
        _ if note.vanilla => Plays::Vanilla,
        Some(name) if name == LAUNCH_INDEX => Plays::Launched,
        _ => Plays::Default,
    })
}

/// Whether the folder DLL is still where it was put (a virus scanner takes such files away): without it the game starts
/// without its mods.
pub fn in_place(setup: &GameSetup) -> bool {
    let record = Record::read(&setup.generated_dir().join(RECORD));
    record.is_ok_and(|record| record.is_some_and(|r| r.game.join(&r.dll).is_file()))
}

/// Brings what an earlier version of Stroma left up to date: the folder DLL under another name (`winmm.dll` until 0.3.6)
/// goes where the plugin says now, and the note names this version's DLLs. What can't be yet (the game runs, a file is
/// in the way) stays as it is, and so does a note another Stroma still there wrote (see [`kept_by_another`]).
pub fn bring_up_to_date(data: &UserData, setup: &GameSetup, dll: FolderDll) {
    let Ok(Some(record)) = Record::read(&setup.generated_dir().join(RECORD)) else { return };
    if record.dll.eq_ignore_ascii_case(dll.path) {
        let note = Note::read(&record.game.join(dll.path));
        if note.as_ref().is_some_and(kept_by_another) {
            return;
        }
        let in_folder = |path: &Path, name: &str| path.parent().and_then(Path::file_name) == Some(name.as_ref());
        let machine = machine_of(&record.game, dll);
        let current = built_as(dll, machine).is_some_and(|bytes| record.sha256 == sha256(bytes))
            && note.as_ref().is_none_or(|n| {
                in_folder(&n.vfs, &vfs_folder())
                    && n.loader.is_some() == dll.loader.is_some()
                    && n.loader.iter().zip(dll.loader).all(|(path, l)| in_folder(path, &folder_of(l.dll)))
            });
        // (a launch's note, or Play Vanilla's, is of this version, or ends with that run)
        let default = note.is_some_and(|n| !n.vanilla && n.index.file_name() != Some(LAUNCH_INDEX.as_ref()));
        if current || !default {
            return;
        }
    }
    if let Err(e) = install(data, setup, &record.game, dll, Plays::Default) {
        log::warn!("folder DLL: {} stays for now: {e}", record.dll);
    }
}

/// Whether the note names another Stroma's exe that is still there (the installed one, while a build from elsewhere
/// runs on the same data): a start-up leaves that one's note alone. A launch still takes it over; a
/// Stroma gone from its place (moved, uninstalled) loses it to the next one that starts.
fn kept_by_another(note: &Note) -> bool {
    let (Some(named), Ok(me)) = (note.notice.as_deref(), std::env::current_exe()) else { return false };
    let same = |a: &Path, b: &Path| match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a.as_os_str().eq_ignore_ascii_case(b.as_os_str()),
    };
    named.is_file() && !same(named, &me)
}

/// Forgets the record a backup brought along (#77): it names the folder DLL as the backed-up copy had it, which the
/// imported one puts in again for the game as it is now ([`follow`]).
pub fn forget_record(setup: &GameSetup) {
    let _ = std::fs::remove_file(setup.generated_dir().join(RECORD));
}

/// Whether `bytes` are a folder DLL of Stroma's, of any version: it has the name it was built with in it.
fn is_a_build(bytes: &[u8]) -> bool {
    const NAME: &[u8] = b"StromaFolder.dll\0";
    bytes.windows(NAME.len()).any(|part| part == NAME)
}

/// Whether the file at `path` is a folder DLL of Stroma's: its note is beside it (any version of Stroma).
pub fn is_ours(path: &Path) -> bool {
    Note::read(path).is_some()
}

/// Whether another program's file is where the folder DLL goes ([`install`] refuses to replace it): another loader, put
/// there before Stroma or over its DLL. Not when another Stroma keeps the game.
pub fn in_the_way(setup: &GameSetup, folder: &Path, dll: FolderDll) -> Result<bool> {
    let at = folder.join(dll.path);
    let Ok(there) = std::fs::read(&at) else { return Ok(false) };
    let note = Note::read(&at);
    let ours = match Record::read(&setup.generated_dir().join(RECORD))? {
        Some(record) => record.sha256 == sha256(&there) || note.is_some() && is_a_build(&there),
        None => note.is_some(),
    };
    let current = built_as(dll, machine_of(folder, dll)) == Some(there.as_slice());
    Ok(!ours && !current && !note.is_some_and(|note| kept_by_another(&note)))
}

/// The folder DLL's and its note's game paths, when they are Stroma's: the vanilla check leaves them out.
pub fn game_paths(folder: &Path, dll: FolderDll) -> Vec<String> {
    let at = folder.join(dll.path);
    if !is_ours(&at) {
        return Vec::new();
    }
    let dll = Path::new(dll.path);
    let notes = [Note::path(dll), Note::earlier_path(dll)].into_iter().filter(|note| folder.join(note).exists());
    std::iter::once(dll.to_owned()).chain(notes).map(|path| path.display().to_string()).collect()
}

/// Notes what a start outside Stroma has to give the game for its mods, one a line (`steam_options.rs` puts it into Steam).
fn keep_arguments(setup: &GameSetup, arguments: &[&str]) {
    let file = setup.generated_dir().join(ARGUMENTS);
    let kept = if arguments.is_empty() {
        crate::files::missing_ok(std::fs::remove_file(&file)).map(drop).map_err(crate::error::io("remove", &file))
    } else {
        crate::files::write_atomic(&file, arguments.join("\n").as_bytes())
    };
    if let Err(e) = kept {
        log::warn!("folder DLL: what the game has to be started with isn't noted: {e}");
    }
}

/// What a start outside Stroma has to give the game for the default profile's mods; none without a folder DLL.
pub fn arguments(setup: &GameSetup) -> Vec<String> {
    if !is_set_up(setup) {
        return Vec::new();
    }
    let kept = std::fs::read_to_string(setup.generated_dir().join(ARGUMENTS)).unwrap_or_default();
    kept.lines().map(str::to_owned).collect()
}

/// [`make_ready`] when the game has a folder DLL.
pub fn keep_current(
    setup: &GameSetup,
    order: &crate::library::load_order::LoadOrder,
    profile: &Path,
    plugin: Option<&dyn GamePlugin>,
    progress: stroma_game_api::Progress,
) {
    if let Ok(Some(record)) = Record::read(&setup.generated_dir().join(RECORD)) {
        make_ready(setup, order, profile, &record.game, plugin, progress);
        if let Err(e) = tell_output(setup, &record) {
            log::warn!("folder DLL: what the game writes still goes where it did: {e}");
        }
    }
}

/// Has the folder DLL's note name the default profile's Game Output (`setup` is worked on with it): another profile may
/// have become the default one, or this one got its own (#147). Not the note of a launch or of another Stroma.
fn tell_output(setup: &GameSetup, record: &Record) -> Result<()> {
    let dll = record.game.join(&record.dll);
    let Some(mut note) = Note::read(&dll) else { return Ok(()) };
    let is_default = same_dir(&note.index, &setup.generated_dir().join(crate::session::INDEX)) && !note.vanilla;
    let output = setup.output_dir();
    if is_default && note.output != output && !kept_by_another(&note) {
        note.output = output;
        note.write(&Note::path(&dll))?;
        remove_file(&Note::earlier_path(&dll))?;
    }
    Ok(())
}

/// Gets the default profile's mods (`order`) ready in the note's index for the game in `folder`; a mod list that can't
/// be (a clash) removes it, so a start from Steam runs without mods rather than with a stale list. `progress` may stop
/// it: the index stays as it was then.
pub fn make_ready(
    setup: &GameSetup,
    order: &crate::library::load_order::LoadOrder,
    profile: &Path,
    folder: &Path,
    plugin: Option<&dyn GamePlugin>,
    progress: stroma_game_api::Progress,
) {
    let index = crate::session::INDEX;
    let ready = crate::session::prepare(setup, order, profile, folder, plugin, index, progress);
    if let Ok(ready) = &ready {
        keep_arguments(setup, &ready.arguments);
    }
    // (stopped: asked for again meanwhile, or by who waits for it, and they make it ready)
    if let Err(e) = ready.map(drop).or_else(|e| if matches!(e, Error::Stopped) { Ok(()) } else { Err(e) }) {
        log::warn!("folder DLL: the default profile's mods can't be made ready ({e}); none until they can");
        let _ = std::fs::remove_file(setup.generated_dir().join(crate::session::INDEX));
        keep_arguments(setup, &[]);
    }
}

/// Whether a game update left the default profile's mods behind: one of the game's files they were made from changed.
pub fn outdated(setup: &GameSetup) -> bool {
    let Ok(Some(record)) = Record::read(&setup.generated_dir().join(RECORD)) else { return false };
    made::changed(&setup.generated_dir().join(crate::session::INDEX), &record.game).is_some()
}

/// Whether the game has the folder DLL set up (its record kept: in its folder, or taken out for a Play Vanilla run).
pub fn is_set_up(setup: &GameSetup) -> bool {
    setup.generated_dir().join(RECORD).is_file()
}

/// Puts the folder DLL in or takes it out as the player wants it (#75, `ManagedGame::outside`): on, it goes in for a
/// start outside Stroma to play the default profile (into `folder`, the game's, when it isn't set up yet); off, it
/// comes out. After a run (a launch, Play Vanilla) and when the player switches it. A game that moved has it in `folder` then.
pub fn follow(data: &UserData, game: &crate::games::ManagedGame, folder: Option<&Path>) -> Result<()> {
    use crate::games::Outside;
    let Some(dll) = game.plugin().and_then(GamePlugin::folder_dll) else { return Ok(()) };
    match (game.outside(), Record::read(&game.setup.generated_dir().join(RECORD))?) {
        (Outside::On, Some(record)) => {
            install(data, &game.default_setup()?, folder.unwrap_or(&record.game), dll, Plays::Default).map(drop)
        }
        (Outside::On, None) => match folder {
            Some(folder) => install(data, &game.default_setup()?, folder, dll, Plays::Default).map(drop),
            None => Ok(()),
        },
        (Outside::Off | Outside::Unasked | Outside::Unsupported, _) => remove(&game.setup).map(drop),
    }
}

/// [`follow`] at Stroma's start: unless another Stroma still there wrote the note (see [`kept_by_another`]), which
/// keeps it until a launch here (the player's switch takes it over too when both are of the same version).
pub fn follow_at_start(data: &UserData, game: &crate::games::ManagedGame, folder: Option<&Path>) -> Result<()> {
    let note = game
        .plugin()
        .and_then(GamePlugin::folder_dll)
        .zip(Record::read(&game.setup.generated_dir().join(RECORD)).ok().flatten())
        .and_then(|(dll, record)| Note::read(&record.game.join(dll.path)));
    if note.as_ref().is_some_and(kept_by_another) {
        log::info!("{}: the folder DLL's note is another Stroma's, which is still there: left as it is", game.name);
        return Ok(());
    }
    follow(data, game, folder)
}

/// Takes the notes of the folder DLL `dll` away, an earlier version's too.
fn remove_notes(dll: &Path) -> Result<()> {
    remove_file(&Note::path(dll))?;
    remove_file(&Note::earlier_path(dll))
}

/// Whether a file that is no folder DLL of Stroma's is where that one goes in the game's `folder`: [`take_out`] leaves it.
///
/// # Errors
/// It can't be read, so nobody can tell.
pub fn is_anothers(folder: &Path, dll: FolderDll) -> Result<bool> {
    let at = folder.join(dll.path);
    Ok(read_if_there(&at)?.is_some_and(|bytes| !is_a_build(&bytes)))
}

/// The file at `path`; None: there is none.
fn read_if_there(path: &Path) -> Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(crate::error::io("read", path)(e)),
    }
}

/// [`take_out`], and a folder DLL in the game's `folder` that this Stroma has no record of: another Stroma's, which would
/// start its mods. That one puts it back at its own next start.
pub fn take_out_all(setup: &GameSetup, folder: &Path, dll: FolderDll) -> Result<()> {
    take_out(setup)?;
    let at = folder.join(dll.path);
    if read_if_there(&at)?.is_some_and(|bytes| is_a_build(&bytes)) {
        remove_file(&at)?;
        remove_notes(&at)?;
        log::info!("folder DLL: another Stroma's is out of {} for a run without mods", folder.display());
    }
    Ok(())
}

/// Takes the folder DLL and its note out of the game's folder for a run without mods (Play Vanilla, #75), keeping the
/// record: [`follow`] puts them back when the game has closed (or at Stroma's next start).
///
/// # Errors
/// It is there and can't be read or removed: the game would start with it.
pub fn take_out(setup: &GameSetup) -> Result<()> {
    let Some(record) = Record::read(&setup.generated_dir().join(RECORD))? else { return Ok(()) };
    let at = record.game.join(&record.dll);
    match read_if_there(&at)? {
        // (another version of Stroma may have written it anew)
        Some(bytes) if sha256(&bytes) == record.sha256 || is_a_build(&bytes) => remove_file(&at)?,
        Some(_) => log::warn!("folder DLL: {} isn't Stroma's; left there", at.display()),
        None => {}
    }
    remove_notes(&at)?;
    log::info!("folder DLL: out of {} for a run without mods", record.game.display());
    Ok(())
}

/// Takes the folder DLL and its note out of the game's folder, if Stroma put them there. Whether it did.
pub fn remove(setup: &GameSetup) -> Result<bool> {
    let record_path = setup.generated_dir().join(RECORD);
    let Some(record) = Record::read(&record_path)? else { return Ok(false) };
    take_out(setup)?;
    remove_file(&record_path)?;
    log::info!("folder DLL: taken out of {} for good", record.game.display());
    Ok(true)
}

/// The DLL `name` this build carries (`bytes`), in the user data's `VFS\<hash>\` (written when missing).
fn carried(data: &UserData, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    let path = data.dir.join("VFS").join(folder_of(bytes)).join(name);
    write_out(&path, bytes)?;
    Ok(path)
}

/// Writes `bytes` to `path` unless they are there.
fn write_out(path: &Path, bytes: &[u8]) -> Result<()> {
    if std::fs::read(path).ok().as_deref() != Some(bytes) {
        files::write_atomic(path, bytes)?;
    }
    Ok(())
}

/// Clears the DLLs earlier versions of Stroma left in the user data's `VFS\` (each version writes its own, [`carried`]).
/// What this version carries stays, and what a game's note names: that game would start without its mods, and say so.
/// `installs` are the installed games' folders, for a note no known library has a record of. When a note can't be read
/// or looked for (a drive that isn't connected), nothing is cleared. How many folders were.
pub fn clear_old(data: &UserData, installs: &[PathBuf]) -> usize {
    let dir = data.dir.join("VFS");
    let Ok(folders) = files::subfolders(&dir) else { return 0 };
    let Some(mut kept) = named_by_notes(data, installs) else {
        log::debug!("folder DLL: a game or library can't be looked at now, earlier versions' DLLs stay");
        return 0;
    };
    let loaders = crate::plugins::installed().filter_map(|plugin| Some(plugin.folder_dll()?.loader?.dll));
    kept.extend(loaders.map(folder_of).chain([vfs_folder()]));
    let is_carried = |name: &str| name.len() == 16 && name.bytes().all(|b| b.is_ascii_hexdigit());
    // (one a program still runs from is locked, and goes another time)
    let old = folders.iter().filter(|name| is_carried(name) && !kept.contains(&name.to_ascii_lowercase()));
    let cleared = old.filter(|name| std::fs::remove_dir_all(dir.join(name)).is_ok()).count();
    if cleared > 0 {
        log::info!("folder DLL: cleared {cleared} folder(s) of earlier versions' DLLs");
    }
    cleared
}

/// The folders in `VFS\` the games' notes name; None when that can't be told for each of them.
fn named_by_notes(data: &UserData, installs: &[PathBuf]) -> Option<BTreeSet<String>> {
    let mut beside: BTreeSet<PathBuf> = BTreeSet::new();
    let known = crate::libraries::known(data);
    // (none known: a first start, or a list that can't be read)
    if known.is_empty() {
        return None;
    }
    for found in known {
        let library = found.library?;
        for game in library.games().ok()? {
            let setup = GameSetup::at(library.dir.join(&game));
            if let Some(record) = Record::read(&setup.generated_dir().join(RECORD)).ok()? {
                beside.insert(record.game.join(&record.dll));
            }
        }
    }
    let places = crate::plugins::installed().filter_map(|plugin| Some(plugin.folder_dll()?.path));
    for place in places {
        beside.extend(installs.iter().map(|install| install.join(place)));
    }
    let mut named = BTreeSet::new();
    for dll in beside {
        // (its drive isn't connected)
        if !dll.ancestors().last().is_some_and(Path::exists) {
            return None;
        }
        let is_gone = |note: PathBuf| matches!(note.try_exists(), Ok(false));
        if let Some(note) = Note::read(&dll) {
            let dlls = std::iter::once(note.vfs).chain(note.loader);
            named.extend(dlls.filter_map(|dll| Some(dll.parent()?.file_name()?.to_str()?.to_ascii_lowercase())));
        } else if !is_gone(Note::path(&dll)) || !is_gone(Note::earlier_path(&dll)) {
            return None;
        }
    }
    Some(named)
}

/// The folder with [`VFS_FILES`], written out.
fn vfs_dir(data: &UserData) -> Result<PathBuf> {
    let dir = data.dir.join("VFS").join(vfs_folder());
    for (name, bytes) in VFS_FILES {
        write_out(&dir.join(name), bytes)?;
    }
    Ok(dir)
}

/// Its name in `VFS\`: by what all of them hold, as they belong together.
fn vfs_folder() -> String {
    folder_of(&VFS_FILES.map(|(_, bytes)| Sha256::digest(bytes)).concat())
}

/// The folder in `VFS\` a carried DLL is in: by its contents.
fn folder_of(bytes: &[u8]) -> String {
    sha256(bytes)[..16].to_owned()
}

/// The folder DLL built as `dll`'s system DLL (its file name), for a game of kind `machine`; None for a name Stroma has
/// no build for.
fn built_as(dll: FolderDll, machine: Machine) -> Option<&'static [u8]> {
    let name = dll.path.rsplit('\\').next()?;
    let i = FOLDER_DLLS.iter().position(|known| known.eq_ignore_ascii_case(name))?;
    Some(FOLDER_DLL[i][usize::from(machine == Machine::X86)])
}

/// The kind of game the folder DLL goes into: its exe's (64-bit when it can't be read, as in a folder without it).
fn machine_of(folder: &Path, dll: FolderDll) -> Machine {
    dll.asi_exe.and_then(|exe| Machine::of_exe(&folder.join(exe)).ok()).unwrap_or(Machine::X64)
}

fn sha256(bytes: &[u8]) -> String {
    files::hex(&Sha256::digest(bytes))
}

/// Removes a file; one already gone is fine.
fn remove_file(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io("remove", path)(e)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use stroma_game_api::Loader;

    use super::*;

    const LOADER: Loader = Loader { name: "Loader.dll", dll: b"loader" };
    const DLL_AT: FolderDll =
        FolderDll { path: r"bin64\pdh.dll", asi_exe: Some(r"bin64\game.exe"), loader: Some(LOADER) };

    #[test]
    fn a_mods_program_is_created_in_its_start_folder_when_that_is_real() {
        let tmp = tempfile::tempdir().expect("(a temp folder)");
        let exe = tmp.path().join("mod").join("Tool.exe");
        assert_eq!(created_in(&exe, tmp.path()), tmp.path());
        assert_eq!(created_in(&exe, &tmp.path().join("only through the mods")), tmp.path().join("mod"));
    }

    fn setup() -> (tempfile::TempDir, UserData, GameSetup, PathBuf) {
        let dir = tempfile::tempdir().expect("(a temp folder)");
        let data = UserData { dir: dir.path().join("data") };
        let setup = GameSetup::at(dir.path().join("library").join("Game"));
        let game = dir.path().join("game");
        std::fs::create_dir_all(game.join("bin64")).expect("(made)");
        (dir, data, setup, game)
    }

    #[test]
    fn the_first_loader_the_mods_bring_starts_the_game() {
        let (dir, _data, _setup, game) = setup();
        let folder = dir.path().join("SKSE");
        std::fs::create_dir_all(&folder).expect("(made)");
        std::fs::write(folder.join("SKSE_Loader.exe"), "").expect("(written)");
        let layer =
            stroma_vfs::Layer { name: "SKSE".into(), dir: folder.clone(), target: String::new(), skip: Vec::new() };
        let index = stroma_vfs::Index::compile(&game, &[layer]).expect("(it compiles)");
        let found = mods_loader(&["other.exe", "skse_loader.exe"], &index).expect("(the mod's)");
        assert_eq!(found.source, folder.join("SKSE_Loader.exe"));
        assert_eq!(mods_loader(&["other.exe"], &index), None, "(the exe itself is started)");
    }

    #[test]
    fn each_folder_dll_passes_on_its_own_system_dlls_functions() {
        let has = |bytes: &[u8], name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
        let functions = [b"PdhCloseQuery\0".as_slice(), b"HidD_GetHidGuid\0", b"SymInitialize\0"];
        for (i, function) in functions.into_iter().enumerate() {
            for (kind, build) in FOLDER_DLL[i].iter().enumerate() {
                assert!(has(build, function), "{} ({kind})", FOLDER_DLLS[i]);
                assert!(!has(FOLDER_DLL[(i + 1) % FOLDER_DLLS.len()][kind], function), "{}", FOLDER_DLLS[i]);
            }
            // (each kind is the one its games run: 64-bit and 32-bit code)
            let machine = |bytes: &[u8]| {
                let nt = u32::from_le_bytes(bytes[0x3C..0x40].try_into().expect("(4 bytes)")) as usize;
                u16::from_le_bytes([bytes[nt + 4], bytes[nt + 5]])
            };
            assert_eq!([machine(FOLDER_DLL[i][0]), machine(FOLDER_DLL[i][1])], [0x8664, 0x14C], "{}", FOLDER_DLLS[i]);
        }
        let as_hid = FolderDll { path: r"bin\x64\Hid.dll", ..DLL_AT };
        assert_eq!(built_as(as_hid, Machine::X64), Some(FOLDER_DLL[1][0]));
        assert_eq!(built_as(as_hid, Machine::X86), Some(FOLDER_DLL[1][1]));
        assert_eq!(built_as(FolderDll { path: r"bin\x64\winmm.dll", ..DLL_AT }, Machine::X64), None);
    }

    #[test]
    fn the_folder_dll_goes_in_with_its_note_and_comes_out_again() {
        let (_dir, data, setup, game) = setup();
        let note = install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        assert_eq!(std::fs::read(game.join(DLL_AT.path)).expect("(there)"), FOLDER_DLL[0][0]);
        assert_eq!(Note::read(&game.join(DLL_AT.path)), Some(note.clone()));
        assert_eq!(std::fs::read(&note.vfs).expect("(written)"), VFS_FILES[0].1);
        for (name, bytes) in VFS_FILES {
            assert_eq!(std::fs::read(note.vfs.with_file_name(name)).expect("(beside it)"), bytes, "{name}");
        }
        assert_eq!(std::fs::read(note.loader.as_ref().expect("(named)")).expect("(written)"), LOADER.dll);
        // (the next version of Stroma brings another loader: the note follows)
        let newer = FolderDll { loader: Some(Loader { dll: b"newer", ..LOADER }), ..DLL_AT };
        bring_up_to_date(&data, &setup, newer);
        let now = Note::read(&game.join(DLL_AT.path)).expect("(there)").loader.expect("(named)");
        assert_eq!(std::fs::read(now).expect("(written)"), b"newer");
        bring_up_to_date(&data, &setup, DLL_AT);
        assert_eq!(game_paths(&game, DLL_AT), [r"bin64\pdh.dll", r"bin64\pdh.stroma-vfs.toml"]);
        install(&data, &setup, &game, DLL_AT, Plays::Default).expect("again: up to date");
        assert!(remove(&setup).expect("removes"));
        assert!(!game.join(DLL_AT.path).exists() && !game.join(r"bin64\pdh.stroma-vfs.toml").exists());
        assert!(!remove(&setup).expect("nothing left"));
    }

    #[test]
    fn a_note_of_an_earlier_version_gets_its_new_name() {
        let (_dir, data, setup, game) = setup();
        let at = game.join(DLL_AT.path);
        let earlier = game.join(r"bin64\StromaVFS.toml");
        install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        std::fs::rename(Note::path(&at), &earlier).expect("(as it was)");
        assert_eq!(game_paths(&game, DLL_AT), [DLL_AT.path, r"bin64\StromaVFS.toml"]);
        install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        assert!(!earlier.exists() && Note::path(&at).is_file());
        std::fs::copy(Note::path(&at), &earlier).expect("(both)");
        take_out(&setup).expect("takes out");
        assert!(!earlier.exists() && !Note::path(&at).exists() && !at.exists());
    }

    #[test]
    fn a_folder_dll_an_earlier_library_left_is_taken_over() {
        let (dir, data, setup, game) = setup();
        install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        let at = game.join(DLL_AT.path);
        // (that library is gone; the same version's DLL, then another's)
        for (left, name) in [(FOLDER_DLL[0][0], "Second"), (b"an older one".as_slice(), "Third")] {
            std::fs::write(&at, left).expect("(written)");
            let new = GameSetup::at(dir.path().join(name).join("Game"));
            install(&data, &new, &game, DLL_AT, Plays::Default).expect("installs");
            assert_eq!(std::fs::read(&at).expect("(there)"), FOLDER_DLL[0][0]);
            assert!(new.generated_dir().join(RECORD).is_file(), "{name}: so that it can be taken out again");
        }
        // (a file without Stroma's note isn't Stroma's)
        std::fs::remove_file(Note::path(&game.join(DLL_AT.path))).expect("(there)");
        std::fs::write(&at, b"the game's own").expect("(written)");
        let fourth = GameSetup::at(dir.path().join("Fourth").join("Game"));
        assert!(install(&data, &fourth, &game, DLL_AT, Plays::Default).is_err());
        assert_eq!(std::fs::read(&at).expect("(there)"), b"the game's own");
    }

    #[test]
    fn a_note_another_stroma_still_there_wrote_is_left_alone_at_start_up() {
        let (dir, data, setup, game) = setup();
        let mut note = install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        let other = dir.path().join("Other Stroma.exe");
        std::fs::write(&other, b"an exe").expect("(written)");
        note.notice = Some(other.clone());
        note.write(&Note::path(&game.join(DLL_AT.path))).expect("(written)");
        let newer = FolderDll { loader: Some(Loader { dll: b"newer", ..LOADER }), ..DLL_AT };
        bring_up_to_date(&data, &setup, newer);
        assert_eq!(Note::read(&game.join(DLL_AT.path)).expect("(there)").notice, Some(other.clone()), "the other's");
        std::fs::remove_file(&other).expect("(gone)");
        bring_up_to_date(&data, &setup, newer);
        let now = Note::read(&game.join(DLL_AT.path)).expect("(there)");
        assert_eq!(now.notice, std::env::current_exe().ok(), "taken over once the other is gone");
        assert_eq!(std::fs::read(now.loader.expect("(named)")).expect("(written)"), b"newer");
    }

    #[test]
    fn earlier_versions_dlls_are_cleared_but_not_those_a_games_note_names() {
        let (dir, data, _setup, game) = setup();
        let library = crate::libraries::add(&data, &dir.path().join("library")).expect("(a library)");
        let setup = GameSetup::at(library.dir.join("Game"));
        std::fs::create_dir_all(&setup.dir).expect("(made)");
        std::fs::write(setup.dir.join(crate::games::GAME_FILE), "").expect("(written)");
        let mut note = install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        let at = Note::path(&game.join(DLL_AT.path));
        let old = |bytes: &[u8]| carried(&data, "StromaVFS.dll", bytes).expect("(written)");
        note.vfs = old(b"the note's");
        note.write(&at).expect("(written)");
        // (a game of a library Stroma no longer knows)
        let other = dir.path().join("other game");
        let forgotten = Note { vfs: old(b"the forgotten one's"), ..note.clone() };
        let place =
            crate::plugins::installed().find_map(stroma_game_api::GamePlugin::folder_dll).expect("(a plugin has one)");
        let there = Note::path(&other.join(place.path));
        std::fs::create_dir_all(there.parent().expect("(in a folder)")).expect("(made)");
        forgotten.write(&there).expect("(written)");
        let (mine, gone) = (vfs_dir(&data).expect("(written)").join(Machine::X86.dll()), old(b"an old one"));
        let not_a_copy = data.dir.join("VFS").join("Notes");
        std::fs::create_dir_all(&not_a_copy).expect("(made)");
        let installs = [other];

        // (a note that can't be read: nothing goes)
        let text = std::fs::read(&at).expect("(there)");
        std::fs::write(&at, "vfs = ").expect("(written)");
        assert_eq!(clear_old(&data, &installs), 0);
        std::fs::write(&at, text).expect("(written)");
        // (nor while a library isn't there)
        let away = dir.path().join("away");
        let second = crate::libraries::add(&data, &dir.path().join("second")).expect("(a library)");
        std::fs::rename(&second.dir, &away).expect("(moved)");
        assert_eq!(clear_old(&data, &installs), 0);
        std::fs::rename(&away, &second.dir).expect("(back)");
        assert!(gone.is_file());

        assert_eq!(clear_old(&data, &installs), 1);
        assert!(!gone.exists() && not_a_copy.is_dir());
        for kept in [&note.vfs, &forgotten.vfs, &mine, note.loader.as_ref().expect("(named)")] {
            assert!(kept.is_file(), "{}", kept.display());
        }
        assert_eq!(clear_old(&data, &installs), 0, "nothing left to clear");
    }

    #[test]
    fn play_vanilla_takes_it_out_but_keeps_it_set_up() {
        let (_dir, data, setup, game) = setup();
        install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        take_out(&setup).expect("takes out");
        assert!(game_paths(&game, DLL_AT).is_empty() && is_set_up(&setup));
        assert!(remove(&setup).expect("set up: removes its record"));
        assert!(!is_set_up(&setup));
    }

    #[test]
    fn a_run_without_mods_leaves_only_what_isnt_stromas() {
        let (_dir, data, setup, game) = setup();
        let at = game.join(DLL_AT.path);
        install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        // (another version's: not what the record says)
        let mut other = std::fs::read(&at).expect("(there)");
        other.extend(b"another version");
        std::fs::write(&at, &other).expect("(written)");
        assert!(!is_anothers(&game, DLL_AT).expect("reads"));
        take_out(&setup).expect("takes out");
        assert!(!at.exists());

        // (another Stroma's, without a record here)
        forget_record(&setup);
        std::fs::write(&at, &other).expect("(written)");
        take_out(&setup).expect("nothing of its own");
        assert!(at.exists());
        take_out_all(&setup, &game, DLL_AT).expect("takes out");
        assert!(!at.exists());

        std::fs::write(&at, b"another program's").expect("(written)");
        assert!(is_anothers(&game, DLL_AT).expect("reads"));
        take_out_all(&setup, &game, DLL_AT).expect("leaves it");
        assert!(at.exists());
        std::fs::remove_file(&at).expect("(removed)");
        assert!(!is_anothers(&game, DLL_AT).expect("none there"));
        // (what can't be read isn't taken for none)
        std::fs::create_dir(&at).expect("(made)");
        assert!(is_anothers(&game, DLL_AT).is_err() && take_out_all(&setup, &game, DLL_AT).is_err());
    }

    #[test]
    fn the_note_says_what_the_next_start_plays() {
        struct Game;
        impl GamePlugin for Game {
            fn game(&self) -> &stroma_game_api::Game {
                unimplemented!("(not asked)")
            }
            fn folder_dll(&self) -> Option<FolderDll> {
                Some(DLL_AT)
            }
        }
        let (_dir, data, setup, game) = setup();
        refresh(&data, &setup, DLL_AT, Plays::Vanilla).expect("nothing to do");
        assert_eq!(plays(&setup, Some(&Game)), None, "no DLL in place");
        for next in [Plays::Launched, Plays::Vanilla, Plays::Default] {
            install(&data, &setup, &game, DLL_AT, next).expect("installs");
            assert_eq!(plays(&setup, Some(&Game)), Some(next));
        }
        refresh(&data, &setup, DLL_AT, Plays::Vanilla).expect("refreshes");
        assert_eq!(plays(&setup, Some(&Game)), Some(Plays::Vanilla));
    }

    #[test]
    fn one_under_an_earlier_name_is_replaced() {
        let (_dir, data, setup, game) = setup();
        let old = FolderDll { path: r"bin64\hid.dll", ..DLL_AT }; // (under another name)
        bring_up_to_date(&data, &setup, DLL_AT);
        assert!(!game.join(DLL_AT.path).exists(), "a game without one gets none");
        install(&data, &setup, &game, old, Plays::Default).expect("installs");
        bring_up_to_date(&data, &setup, DLL_AT);
        assert!(!game.join(old.path).exists());
        assert!(game.join(DLL_AT.path).is_file());
        assert_eq!(game_paths(&game, DLL_AT).len(), 2, "with its note");
        assert!(remove(&setup).expect("removes"));
    }

    #[test]
    fn it_moves_along_with_the_game() {
        let (dir, data, setup, old) = setup();
        let new = dir.path().join("moved");
        std::fs::create_dir_all(new.join("bin64")).expect("(made)");
        install(&data, &setup, &old, DLL_AT, Plays::Default).expect("installs");
        install(&data, &setup, &new, DLL_AT, Plays::Default).expect("installs");
        assert!(game_paths(&old, DLL_AT).is_empty(), "nothing of Stroma's stays in the old folder");
        let shouted = PathBuf::from(new.to_string_lossy().to_uppercase());
        install(&data, &setup, &shouted, DLL_AT, Plays::Default).expect("installs");
        assert_eq!(
            game_paths(&new, DLL_AT).len(),
            2,
            "with its note, also when Steam writes the same folder in another way"
        );
        assert!(remove(&setup).expect("removes") && game_paths(&new, DLL_AT).is_empty());
        // (the old folder's is another Stroma's by now)
        install(&data, &setup, &old, DLL_AT, Plays::Default).expect("installs");
        let at = Note::path(&old.join(DLL_AT.path));
        let mut note = Note::read(&old.join(DLL_AT.path)).expect("(there)");
        note.notice = Some(dir.path().join("Stroma.exe"));
        std::fs::write(dir.path().join("Stroma.exe"), "").expect("(written)");
        note.write(&at).expect("(written)");
        install(&data, &setup, &new, DLL_AT, Plays::Default).expect("installs");
        assert_eq!((game_paths(&old, DLL_AT).len(), game_paths(&new, DLL_AT).len()), (2, 2));
    }

    #[test]
    fn a_launch_takes_over_what_another_stroma_put_there() {
        let (dir, data, setup, game) = setup();
        let mut note = install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        // (another Stroma with a library of its own, of another version)
        let other = dir.path().join("Other Stroma.exe");
        std::fs::write(&other, b"an exe").expect("(written)");
        note.notice = Some(other);
        note.write(&Note::path(&game.join(DLL_AT.path))).expect("(written)");
        let theirs = [FOLDER_DLL[0][0], b"of another version".as_slice()].concat();
        let at = game.join(DLL_AT.path);
        let second = GameSetup::at(dir.path().join("Second").join("Game"));
        for setup in [&setup, &second] {
            std::fs::write(&at, &theirs).expect("(written)");
            assert!(!in_the_way(setup, &game, DLL_AT).expect("reads"));
            let refused = install(&data, setup, &game, DLL_AT, Plays::Default).expect_err("not without a launch");
            assert!(refused.to_string().contains("another copy of Stroma"), "{refused}");
            install(&data, setup, &game, DLL_AT, Plays::Launched).expect("a launch");
            assert_eq!(std::fs::read(&at).expect("(there)"), FOLDER_DLL[0][0]);
            note.write(&Note::path(&game.join(DLL_AT.path))).expect("(written)");
        }
    }

    #[test]
    fn a_dll_that_isnt_stromas_is_never_replaced_or_removed() {
        let (_dir, data, setup, game) = setup();
        std::fs::write(game.join(DLL_AT.path), b"an ASI loader").expect("(written)");
        let refused = install(&data, &setup, &game, DLL_AT, Plays::Default).expect_err("in the way");
        assert!(refused.to_string().contains("a file that isn't Stroma's"), "{refused}");
        assert!(game_paths(&game, DLL_AT).is_empty(), "the vanilla check still sees it");
        assert!(in_the_way(&setup, &game, DLL_AT).expect("reads"));
        std::fs::remove_file(game.join(DLL_AT.path)).expect("(removed)");
        assert!(!in_the_way(&setup, &game, DLL_AT).expect("reads"), "nothing there");
        install(&data, &setup, &game, DLL_AT, Plays::Default).expect("installs");
        assert!(!in_the_way(&setup, &game, DLL_AT).expect("reads"), "Stroma's own");
        std::fs::write(game.join(DLL_AT.path), b"put back by hand").expect("(written)");
        assert!(in_the_way(&setup, &game, DLL_AT).expect("reads"), "over Stroma's, its note still beside it");
        assert!(remove(&setup).expect("removes the note"));
        assert_eq!(std::fs::read(game.join(DLL_AT.path)).expect("(kept)"), b"put back by hand");
    }
}
