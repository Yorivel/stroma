//! Where `Strata.exe` was put, and why some places are a bad idea.
//!
//! [`check`] is a pure function of the workspace folder and the [`Places`] around it (Windows' known folders, cloud
//! folders), so every rule is tested with made-up paths; [`Places::of_this_pc`] gathers the real ones. Each finding
//! is a [`Notice`]: what's wrong and what to do, shown once in the interface until dismissed.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;

/// A place `Strata.exe` shouldn't be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// At the root of a drive (`D:\`): Strata would create its folder right there.
    DriveRoot,
    /// Under Program Files: writing there needs admin rights.
    ProgramFiles,
    /// Under the Windows folder.
    WindowsFolder,
    /// In a folder a cloud service syncs (OneDrive, Dropbox): every mod would be uploaded.
    CloudSync,
    /// On the Desktop: often synced or tidied up.
    Desktop,
    /// In Downloads: often cleaned out.
    Downloads,
    /// In a temporary folder: cleaned out by Windows.
    Temp,
    /// On a network drive: slow, and not always there.
    NetworkDrive,
    /// Inside a game's folder, which Strata keeps vanilla.
    InsideGame,
}

/// A finding, ready for the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// Stable id, kept in Settings.toml when the user dismisses it.
    pub id: &'static str,
    /// What's wrong.
    pub message: String,
    /// What to do.
    pub suggestion: String,
}

impl Placement {
    /// The stable id ("drive-root", ...).
    pub fn id(self) -> &'static str {
        match self {
            Self::DriveRoot => "drive-root",
            Self::ProgramFiles => "program-files",
            Self::WindowsFolder => "windows-folder",
            Self::CloudSync => "cloud-sync",
            Self::Desktop => "desktop",
            Self::Downloads => "downloads",
            Self::Temp => "temp",
            Self::NetworkDrive => "network-drive",
            Self::InsideGame => "inside-game",
        }
    }

    /// The notice for this placement of `root`; `cloud` names the service for [`Placement::CloudSync`].
    pub fn notice(self, root: &Path, cloud: &str) -> Notice {
        let drive = drive_of(root);
        let elsewhere = format!("Move Strata.exe into a folder of its own, like {drive}Games\\Strata.");
        let (message, suggestion) = match self {
            Self::DriveRoot => (
                format!("Strata is at the root of {drive}, so it would put its folder right there."),
                format!("Put Strata.exe in a folder of its own, like {drive}Games\\Strata, so everything stays together."),
            ),
            Self::ProgramFiles => {
                ("Strata is in Program Files, where Windows only lets programs write with admin rights.".into(), elsewhere)
            }
            Self::WindowsFolder => ("Strata is inside the Windows folder.".into(), elsewhere),
            Self::CloudSync => (format!("Strata is in a {cloud} folder, which would upload every mod you install."), elsewhere),
            Self::Desktop => ("Strata is on the Desktop, which is often synced or tidied up.".into(), elsewhere),
            Self::Downloads => ("Strata is in Downloads, which often gets cleaned out.".into(), elsewhere),
            Self::Temp => ("Strata is in a temporary folder, which Windows cleans out.".into(), elsewhere),
            Self::NetworkDrive => (
                "Strata is on a network drive: games load mods slowly from there, and it may not be there when the PC starts."
                    .into(),
                "Move Strata.exe to a folder on the same drive as your games.".into(),
            ),
            Self::InsideGame => (
                "Strata is inside a game's folder, which it keeps untouched.".into(),
                "Move Strata.exe next to your games instead, for example into the Steam library folder as Strata.".into(),
            ),
        };
        Notice { id: self.id(), message, suggestion }
    }
}

/// The folders around the workspace that matter for [`check`].
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// Program Files folders (64- and 32-bit).
    pub program_files: Vec<PathBuf>,
    /// The Windows folder.
    pub windows: Option<PathBuf>,
    /// Cloud-synced folders and their service's name.
    pub cloud: Vec<(PathBuf, &'static str)>,
    /// The Desktop.
    pub desktop: Option<PathBuf>,
    /// Downloads.
    pub downloads: Option<PathBuf>,
    /// Temporary folders.
    pub temp: Vec<PathBuf>,
    /// Whether the workspace is on a network drive.
    pub network: bool,
}

impl Places {
    /// The real places on this PC, for the workspace at `root`.
    pub fn of_this_pc(root: &Path) -> Self {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let mut cloud = Vec::new();
        for name in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Some(dir) = var(name) {
                cloud.push((dir, "OneDrive"));
            }
        }
        cloud.extend(dropbox_folders().into_iter().map(|dir| (dir, "Dropbox")));
        Self {
            program_files: ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
                .iter()
                .filter_map(|n| var(n))
                .collect(),
            windows: var("SystemRoot"),
            cloud,
            desktop: dirs::desktop_dir(),
            downloads: dirs::download_dir(),
            temp: ["TEMP", "TMP"].iter().filter_map(|n| var(n)).collect(),
            network: crate::desktop::is_network_path(root),
        }
    }
}

/// Dropbox's folders, from the `info.json` it keeps in the user's AppData.
fn dropbox_folders() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for base in [dirs::data_local_dir(), dirs::data_dir()].into_iter().flatten() {
        let Ok(text) = std::fs::read_to_string(base.join("Dropbox").join("info.json")) else { continue };
        let Ok(info) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        if let Some(accounts) = info.as_object() {
            out.extend(accounts.values().filter_map(|a| a.get("path")?.as_str()).map(PathBuf::from));
        }
    }
    out
}

/// What's wrong with the workspace at `root`, given the places around it. Empty when it's fine.
pub fn check(root: &Path, places: &Places) -> Vec<(Placement, &'static str)> {
    let mut found = Vec::new();
    let within = |base: &Option<PathBuf>| base.as_deref().is_some_and(|b| is_within(root, b));
    if root.parent().is_none() || root.components().filter(|c| matches!(c, Component::Normal(_))).count() == 0 {
        found.push((Placement::DriveRoot, ""));
    }
    if places.program_files.iter().any(|p| is_within(root, p)) {
        found.push((Placement::ProgramFiles, ""));
    } else if within(&places.windows) {
        found.push((Placement::WindowsFolder, ""));
    }
    if let Some((_, service)) = places.cloud.iter().find(|(p, _)| is_within(root, p)) {
        found.push((Placement::CloudSync, service));
    }
    if within(&places.desktop) {
        found.push((Placement::Desktop, ""));
    }
    if within(&places.downloads) {
        found.push((Placement::Downloads, ""));
    }
    if places.temp.iter().any(|p| is_within(root, p)) {
        found.push((Placement::Temp, ""));
    }
    if places.network {
        found.push((Placement::NetworkDrive, ""));
    }
    if is_in_steam_game(root) {
        found.push((Placement::InsideGame, ""));
    }
    found
}

/// The notices for the workspace at `root` on this PC, leaving out the ones the user dismissed.
pub fn notices(root: &Path, dismissed: &[String]) -> Vec<Notice> {
    check(root, &Places::of_this_pc(root))
        .into_iter()
        .filter(|(p, _)| !dismissed.iter().any(|d| d == p.id()))
        .map(|(p, cloud)| p.notice(root, cloud))
        .collect()
}

/// Whether `path` is `base` or inside it; Windows paths compare without regard to case.
fn is_within(path: &Path, base: &Path) -> bool {
    let mut path = path.components();
    base.components().all(|b| path.next().is_some_and(|p| same(p, b)))
}

fn same(a: Component, b: Component) -> bool {
    a.as_os_str().to_string_lossy().eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
}

/// Whether `path` is inside a Steam game's folder (`...\steamapps\common\<Game>\...`). Games from other stores join
/// with game detection (issue #2).
fn is_in_steam_game(path: &Path) -> bool {
    let names: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    names.windows(3).any(|w| w[0] == "steamapps" && w[1] == "common" && !w[2].is_empty())
}

/// `D:\` for a path on drive D (or the path's first part for other kinds of paths).
fn drive_of(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(p)) => format!("{}\\", p.as_os_str().to_string_lossy()),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places {
            program_files: vec![r"C:\Program Files".into(), r"C:\Program Files (x86)".into()],
            windows: Some(r"C:\Windows".into()),
            cloud: vec![(r"C:\Users\me\OneDrive".into(), "OneDrive"), (r"D:\Dropbox".into(), "Dropbox")],
            desktop: Some(r"C:\Users\me\Desktop".into()),
            downloads: Some(r"C:\Users\me\Downloads".into()),
            temp: vec![r"C:\Users\me\AppData\Local\Temp".into()],
            network: false,
        }
    }

    fn found(root: &str) -> Vec<Placement> {
        check(Path::new(root), &places()).into_iter().map(|(p, _)| p).collect()
    }

    #[test]
    fn good_places_are_fine() {
        assert!(found(r"D:\Games\Strata").is_empty());
        assert!(found(r"F:\SteamLibrary\Strata").is_empty());
        assert!(found(r"C:\Users\me\Games\Strata").is_empty());
    }

    #[test]
    fn each_bad_place_is_found() {
        assert_eq!(found(r"D:\"), [Placement::DriveRoot]);
        assert_eq!(found(r"c:\program files\Strata"), [Placement::ProgramFiles]);
        assert_eq!(found(r"C:\Program Files (x86)\Strata"), [Placement::ProgramFiles]);
        assert_eq!(found(r"C:\Windows\Strata"), [Placement::WindowsFolder]);
        assert_eq!(found(r"C:\Users\me\OneDrive\Games\Strata"), [Placement::CloudSync]);
        assert_eq!(found(r"D:\Dropbox\Strata"), [Placement::CloudSync]);
        assert_eq!(found(r"C:\Users\me\Desktop\Strata"), [Placement::Desktop]);
        assert_eq!(found(r"C:\Users\me\Downloads\Strata"), [Placement::Downloads]);
        assert_eq!(found(r"C:\Users\me\AppData\Local\Temp\x"), [Placement::Temp]);
        assert_eq!(found(r"D:\SteamLibrary\steamapps\common\Crimson Desert\Strata"), [Placement::InsideGame]);
        let net = Places { network: true, ..places() };
        assert_eq!(check(Path::new(r"\\server\share\Strata"), &net).len(), 1);
    }

    #[test]
    fn a_folder_merely_named_like_a_known_one_is_fine() {
        assert!(found(r"D:\Downloads2\Strata").is_empty());
        assert!(found(r"D:\Games\Desktop Mods\Strata").is_empty());
    }

    #[test]
    fn notices_name_the_drive_and_the_service() {
        let n = Placement::DriveRoot.notice(Path::new(r"D:\"), "");
        assert!(n.message.contains(r"D:\") && n.suggestion.contains(r"D:\Games\Strata"), "{n:?}");
        let n = Placement::CloudSync.notice(Path::new(r"C:\Users\me\OneDrive\S"), "OneDrive");
        assert!(n.message.contains("OneDrive"));
    }
}
