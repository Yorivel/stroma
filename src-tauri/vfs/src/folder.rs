//! A game's folder DLL (docs/VFS.md, "The folder DLL"): Stroma's small DLL in the game's folder, under the name of a
//! system DLL the game imports (Crimson Desert: `bin64\pdh.dll`), so the game loads it however it is started (from
//! Stroma, Steam, a shortcut, or Steam starting the exe again). It passes every call to the real system DLL and, as
//! it loads, starts `StromaVFS.dll` for the game as this note beside it says. The note is Stroma's; it keeps it
//! current.
//!
//! The DLL does nothing when the note says so ([`Note::vanilla`]: Play Vanilla), or without a note.
//!
//! When the game was updated since its mods were last played ([`Known`]), the DLL holds the game before its own code
//! runs and has Stroma ask ([`UPDATED_ARG`]): its exit code ([`Answer`]) says how the game goes on.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// What the note's file name ends in, after the folder DLL's (`pdh.stroma-vfs.toml`): so it says whose it is.
const NOTE: &str = "stroma-vfs.toml";
/// The note's name until 0.66.0, whichever DLL it was for: read still, until that version's files are replaced.
const EARLIER_NOTE: &str = "StromaVFS.toml";
/// What [`Note::notice`] is started with, the game's process id after it.
pub const NOTICE_ARG: &str = "--game-notice";

/// What [`Note::notice`] is started with to ask about a game update, the held game's process id after it.
pub const UPDATED_ARG: &str = "--game-updated";
/// The [`Known`] game's file, beside the index.
pub const KNOWN: &str = "Game Version.toml";

/// How a game held for the question about its update goes on: the exit code of the Stroma that asked. Any other code
/// (Stroma couldn't ask) is [`Play`](Self::Play): what no longer fits the game isn't served anyway ([`crate::made`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// With its mods.
    Play = 0,
    /// Without them, this time.
    WithoutMods = 10,
    /// Not at all.
    DontPlay = 11,
}

impl Answer {
    /// What the exit code `code` says.
    pub fn of(code: Option<i32>) -> Self {
        [Self::WithoutMods, Self::DontPlay].into_iter().find(|a| code == Some(*a as i32)).unwrap_or(Self::Play)
    }
}

/// The version of a game its mods were last played with, or the user was told of.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Known {
    /// Its exe's version ("1.0.0.3732").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The store's build id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// The files its updates write anew, as they were.
    pub files: Vec<KnownFile>,
}

/// One of the [`Known`] game's files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownFile {
    /// Its path in the game's folder.
    pub path: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its last write (a FILETIME).
    pub written: u64,
}

impl Known {
    /// The record beside `index`, if there is a readable one.
    pub fn read(index: &Path) -> Option<Self> {
        toml::from_str(&std::fs::read_to_string(index.with_file_name(KNOWN)).ok()?).ok()
    }

    /// `files` of the game in `game` as they are now (those that are there).
    #[cfg(windows)]
    pub fn files_now(game: &Path, files: &[&str]) -> Vec<KnownFile> {
        let now = |path: &&str| {
            let (size, written) = crate::made::stamp(&game.join(path)).ok()?;
            Some(KnownFile { path: (*path).to_owned(), size, written })
        };
        files.iter().filter_map(now).collect()
    }

    /// Whether one of its files changed since.
    #[cfg(windows)]
    pub fn changed(&self, game: &Path) -> bool {
        let files: Vec<&str> = self.files.iter().map(|f| f.path.as_str()).collect();
        Self::files_now(game, &files) != self.files
    }
}

/// What the folder DLL is told: every path the VFS needs, spelt out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Note {
    /// The game's folder (its install).
    pub game: PathBuf,
    /// The compiled index the next start plays: the default profile's, which Stroma keeps current as the mod list
    /// changes, or another's for a launch of that profile.
    pub index: PathBuf,
    /// The next start runs without mods (Stroma's Play Vanilla): the DLL starts nothing.
    #[serde(default)]
    pub vanilla: bool,
    /// Stroma's exe, started with the game ([`NOTICE_ARG`]) to say that it plays its mods. None for a launch from
    /// Stroma, whose window says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<PathBuf>,
    /// `Game Output\`: what the game makes goes there.
    pub output: PathBuf,
    /// The session log, started afresh at each run.
    pub log: PathBuf,
    /// `StromaVFS.dll`, as this version of Stroma wrote it.
    pub vfs: PathBuf,
    /// The exe that loads the ASI mods in its folder (a path in the game's folder), if the game has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asi_exe: Option<String>,
    /// The game plugin's loader, which that exe loads first (`launch::LOADER_VAR`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader: Option<PathBuf>,
    /// The file with the folders the index's profile maps (`launch::FOLDERS_VAR`'s value: its own saves and
    /// settings, #74), when it has some: read as the game starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folders: Option<PathBuf>,
}

impl Note {
    /// The note's file for the folder DLL `dll`.
    pub fn path(dll: &Path) -> PathBuf {
        dll.with_extension(NOTE)
    }

    /// The note's file as versions until 0.66.0 named it.
    pub fn earlier_path(dll: &Path) -> PathBuf {
        dll.with_file_name(EARLIER_NOTE)
    }

    /// The note of the folder DLL `dll`, if there is a readable one. An earlier version's counts while there is none of
    /// this one's.
    pub fn read(dll: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(Self::path(dll)).or_else(|e| match e.kind() {
            std::io::ErrorKind::NotFound => std::fs::read_to_string(Self::earlier_path(dll)),
            _ => Err(e),
        });
        toml::from_str(&text.ok()?).ok()
    }

    /// The note of the folder DLL beside the game's `exe`, whatever that DLL is called.
    pub fn beside(exe: &Path) -> Option<Self> {
        let folder = exe.parent()?;
        let of_a_dll = |file: std::fs::DirEntry| {
            let name = file.file_name().into_string().ok()?.to_ascii_lowercase();
            let dll = folder.join(format!("{}.dll", name.strip_suffix(NOTE)?.strip_suffix('.')?));
            dll.is_file().then(|| Self::read(&dll)).flatten()
        };
        let mut files = std::fs::read_dir(folder).ok()?.filter_map(Result::ok);
        // (none of a name of its own: an earlier version's)
        files.find_map(of_a_dll).or_else(|| Self::read(&folder.join("none.dll")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn an_updated_game_is_noticed() {
        let dir = tempfile::tempdir().expect("(a temp folder)");
        let (game, index) = (dir.path(), dir.path().join("Index.bin"));
        std::fs::write(game.join("game.exe"), "1").expect("(written)");
        let known = Known {
            version: Some("1.0.0.3732".into()),
            build: None,
            files: Known::files_now(game, &["game.exe", "none"]),
        };
        assert_eq!(Known::read(&index), None);
        std::fs::write(game.join(KNOWN), toml::to_string(&known).expect("(it serializes)")).expect("(written)");
        assert_eq!(Known::read(&index), Some(known.clone()));
        assert!(!known.changed(game));
        std::fs::write(game.join("game.exe"), "22").expect("(written)");
        assert!(known.changed(game));
        std::fs::remove_file(game.join("game.exe")).expect("(removed)");
        assert!(known.changed(game));
    }

    #[test]
    fn an_exit_code_is_an_answer() {
        for answer in [Answer::Play, Answer::WithoutMods, Answer::DontPlay] {
            assert_eq!(Answer::of(Some(answer as i32)), answer);
        }
        assert_eq!(Answer::of(Some(1)), Answer::Play);
        assert_eq!(Answer::of(None), Answer::Play);
    }

    #[test]
    fn a_note_reads_back() {
        let dir = tempfile::tempdir().expect("(a temp folder)");
        let note = Note {
            game: r"D:\Games\Crimson Desert".into(),
            index: r"D:\StromaLibrary\Crimson Desert\Generated\Index.bin".into(),
            vanilla: false,
            notice: Some(r"C:\Programs\Stroma\Stroma.exe".into()),
            output: r"D:\StromaLibrary\Crimson Desert\Game Output".into(),
            log: r"D:\StromaLibrary\Crimson Desert\Generated\Session.log".into(),
            vfs: r"C:\Users\x\AppData\Roaming\Stroma\VFS\StromaVFS.dll".into(),
            asi_exe: Some(r"bin64\CrimsonDesert.exe".into()),
            loader: Some(r"C:\Users\x\AppData\Roaming\Stroma\VFS\Loader.dll".into()),
            folders: None,
        };
        let (dll, exe) = (dir.path().join("pdh.dll"), dir.path().join("Game.exe"));
        let text = |note: &Note| toml::to_string(note).expect("(it serializes)");
        assert_eq!((Note::read(&dll), Note::beside(&exe)), (None, None));
        // (0.66.0's, then one of its own)
        std::fs::write(dir.path().join("StromaVFS.toml"), text(&note)).expect("(written)");
        assert_eq!((Note::read(&dll), Note::beside(&exe)), (Some(note.clone()), Some(note.clone())));
        let now = Note { vanilla: true, ..note.clone() };
        std::fs::write(dir.path().join("pdh.stroma-vfs.toml"), text(&now)).expect("(written)");
        assert_eq!(Note::read(&dll), Some(now.clone()));
        assert_eq!(Note::beside(&exe), Some(note), "a note whose DLL is gone counts for nothing");
        std::fs::write(&dll, "").expect("(written)");
        assert_eq!(Note::beside(&exe), Some(now));
        std::fs::write(Note::path(&dll), "game = ").expect("(written)");
        assert_eq!(Note::read(&dll), None, "damaged: not an earlier one's instead");
    }
}
