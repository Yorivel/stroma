//! A game's folder DLL (docs/VFS.md, "The folder DLL"): Stroma's small DLL in the game's folder, under the name of a
//! system DLL the game imports (Crimson Desert: `bin64\winmm.dll`), so the game loads it however it is started (from
//! Stroma, Steam, a shortcut, or Steam starting the exe again). It passes every call to the real system DLL and, as
//! it loads, starts `StromaVFS.dll` for the game as this note beside it says. The note is Stroma's; it keeps it
//! current.
//!
//! The DLL does nothing when the game was started by Stroma with the VFS's variables set already (a launch of another
//! profile), when [`OFF_VAR`] is set (Play Vanilla), or without a note.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The note's file name, beside the folder DLL.
pub const NOTE: &str = "StromaVFS.toml";
/// Set (to anything) for a run without mods: the folder DLL starts nothing (Stroma's Play Vanilla).
pub const OFF_VAR: &str = "STROMA_VFS_OFF";

/// What the folder DLL is told: every path the VFS needs, spelt out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Note {
    /// The game's folder (its install).
    pub game: PathBuf,
    /// The default profile's compiled index, which Stroma keeps current as the mod list changes.
    pub index: PathBuf,
    /// `Game Output\`: what the game makes goes there.
    pub output: PathBuf,
    /// The session log, started afresh at each run.
    pub log: PathBuf,
    /// `StromaVFS.dll`, as this version of Stroma wrote it.
    pub vfs: PathBuf,
    /// The exe that loads the ASI mods in its folder (a path in the game's folder), if the game has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asi_exe: Option<String>,
}

impl Note {
    /// The note in `folder` (the folder DLL's), if there is a readable one.
    pub fn read(folder: &Path) -> Option<Self> {
        toml::from_str(&std::fs::read_to_string(folder.join(NOTE)).ok()?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_reads_back() {
        let dir = tempfile::tempdir().expect("(a temp folder)");
        let note = Note {
            game: r"D:\Games\Crimson Desert".into(),
            index: r"D:\StromaLibrary\Crimson Desert\Generated\Index.bin".into(),
            output: r"D:\StromaLibrary\Crimson Desert\Game Output".into(),
            log: r"D:\StromaLibrary\Crimson Desert\Generated\Session.log".into(),
            vfs: r"C:\Users\x\AppData\Roaming\Stroma\VFS\StromaVFS.dll".into(),
            asi_exe: Some(r"bin64\CrimsonDesert.exe".into()),
        };
        std::fs::write(dir.path().join(NOTE), toml::to_string(&note).expect("(it serializes)")).expect("(written)");
        assert_eq!(Note::read(dir.path()), Some(note));
        assert_eq!(Note::read(&dir.path().join("none")), None);
    }
}
