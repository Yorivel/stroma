//! Where a library was put, and why some places are a bad idea.
//!
//! [`check`] is a pure function of a library's folder and the [`Places`] around it (Windows' known folders, cloud
//! folders), so every rule is tested with made-up paths; [`Places::of_this_pc`] gathers the real ones. Each finding
//! is a [`Notice`]: what's wrong and what to do, shown once in the interface until dismissed.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::files::{name_key, same_name};

/// A place a library shouldn't be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// At the root of a drive (`D:\`): Stroma would create its folder right there.
    DriveRoot,
    /// Loose in a personal folder (Downloads, the Desktop, Documents, Pictures, Music, Videos, the user's own folder): as at a drive's root,
    /// Stroma would put its folder among the user's files. Names the folder.
    UserFolder(&'static str),
    /// Under Program Files: writing there needs admin rights.
    ProgramFiles,
    /// Under the Windows folder.
    WindowsFolder,
    /// In a folder a cloud service syncs: every mod would be uploaded. Names the service ("OneDrive", "Dropbox").
    CloudSync(&'static str),
    /// On the Desktop: often synced or tidied up.
    Desktop,
    /// In Downloads: often cleaned out.
    Downloads,
    /// In a temporary folder: cleaned out by Windows.
    Temp,
    /// On a network drive: slow, and not always there.
    NetworkDrive,
    /// Inside a game's folder, which Stroma keeps vanilla.
    InsideGame,
    /// A folder of the user's own, not a drive's `StromaLibrary`: Stroma doesn't look there, so another PC (or a
    /// reinstall) has to add it by hand.
    OwnFolder,
}

/// Every notice "Don't Show Again" (or a dialog's "Don't ask again") can hide: the libraries' places in the order
/// [`check`] reports them, then the dialogs'. Its id, and its title where the Settings page lists dismissed notices
/// (Settings.toml's note lists the ids too).
pub const NOTICES: [NoticeInfo; 15] = [
    NoticeInfo { id: "drive-root", title: "A library that is a whole drive" },
    NoticeInfo { id: "user-folder", title: "A library that is a personal folder" },
    NoticeInfo { id: "program-files", title: "A library in Program Files" },
    NoticeInfo { id: "windows-folder", title: "A library in the Windows folder" },
    NoticeInfo { id: "cloud-sync", title: "A library in a cloud-synced folder" },
    NoticeInfo { id: "desktop", title: "A library on the Desktop" },
    NoticeInfo { id: "downloads", title: "A library in Downloads" },
    NoticeInfo { id: "temp", title: "A library in a temporary folder" },
    NoticeInfo { id: "network-drive", title: "A library on a network drive" },
    NoticeInfo { id: "inside-game", title: "A library inside a game's folder" },
    NoticeInfo { id: "own-folder", title: "A library in a folder of your own" },
    // (the dialogs')
    NoticeInfo { id: MODS_OUTSIDE_NOTICE, title: "Loading mods when started outside Stroma" },
    NoticeInfo { id: "steam-options", title: "A game whose Launch Options in Steam need setting up" },
    NoticeInfo { id: BLOCKED_DROPS_NOTICE, title: "Stroma running as administrator" },
    // (an offer: links.svelte.ts)
    NoticeInfo { id: "nexus-links", title: "Opening Nexus Mods links with Stroma" },
];

/// The warning turning that on shows (#75): online games.
pub const MODS_OUTSIDE_NOTICE: &str = "mods-outside-stroma";

/// Windows keeps files from being dragged in (#156).
const BLOCKED_DROPS_NOTICE: &str = "administrator";

/// The notice that Windows blocks files dragged into Stroma ([`crate::desktop::drops_are_blocked`]), as it does so without a word.
pub fn blocked_drops(blocked: bool, dismissed: &[String]) -> Option<Notice> {
    (blocked && !dismissed.iter().any(|d| d == BLOCKED_DROPS_NOTICE)).then(|| Notice {
        id: BLOCKED_DROPS_NOTICE,
        message: "Stroma runs as administrator, so Windows blocks files that you drag in from File Explorer.".into(),
        suggestion:
            "Close Stroma and start it normally. If it always starts this way, turn off \"Run this program as an \
                     administrator\" in the Compatibility tab of Stroma.exe's properties."
                .into(),
    })
}

/// A kind of notice: its stable id and a title naming it in a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct NoticeInfo {
    /// The id kept in Settings.toml when dismissed.
    pub id: &'static str,
    /// Its name in the Settings page's list of dismissed notices.
    pub title: &'static str,
}

/// Whether `id` is one of the notices' ids.
pub fn is_id(id: &str) -> bool {
    NOTICES.iter().any(|n| n.id == id)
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
    /// The stable id ("drive-root", ...), one of [`NOTICES`].
    pub fn id(self) -> &'static str {
        match self {
            Self::DriveRoot => "drive-root",
            Self::UserFolder(_) => "user-folder",
            Self::ProgramFiles => "program-files",
            Self::WindowsFolder => "windows-folder",
            Self::CloudSync(_) => "cloud-sync",
            Self::Desktop => "desktop",
            Self::Downloads => "downloads",
            Self::Temp => "temp",
            Self::NetworkDrive => "network-drive",
            Self::InsideGame => "inside-game",
            Self::OwnFolder => "own-folder",
        }
    }

    /// The notice for a library at `dir` placed so.
    pub fn notice(self, dir: &Path) -> Notice {
        // (the example: this drive's own library folder, Windows' drive too: one library per drive)
        let example = format!("like {}", default_library(dir).display());
        let shown = dir.display();
        let elsewhere = format!("Move it to a folder of its own, {example}.");
        let (message, suggestion) = match self {
            Self::DriveRoot => (
                format!("The library {shown} is a whole drive, so Stroma puts its games among everything else there."),
                format!("Use a folder of its own instead, {example}."),
            ),
            Self::UserFolder(name) => (
                format!("The library {shown} is {name} itself, so Stroma puts its games among your files."),
                elsewhere,
            ),
            Self::ProgramFiles => {
                (format!("The library {shown} is in Program Files, where Windows only lets programs write with admin rights."), elsewhere)
            }
            Self::WindowsFolder => (format!("The library {shown} is inside the Windows folder."), elsewhere),
            Self::CloudSync(service) => {
                (format!("The library {shown} is in a {service} folder, which would upload every mod you install."), elsewhere)
            }
            Self::Desktop => (format!("The library {shown} is on the Desktop, which is often synced or tidied up."), elsewhere),
            Self::Downloads => (format!("The library {shown} is in Downloads, which often gets cleaned out."), elsewhere),
            Self::Temp => (format!("The library {shown} is in a temporary folder, which Windows cleans out."), elsewhere),
            Self::NetworkDrive => (
                format!("The library {shown} is on a network drive: games load mods slowly from there, it may not be there when the PC starts, and it has no Recycle Bin: what you delete is gone for good."),
                "Move it to a local drive, ideally the one your games are on.".into(),
            ),
            Self::InsideGame => (
                format!("The library {shown} is inside a game's folder, which Stroma never changes."),
                elsewhere,
            ),
            Self::OwnFolder => (
                format!("The library {shown} is a folder of your own, where Stroma doesn't look for libraries."),
                format!(
                    "On another PC, or after reinstalling Windows, add it by hand: Add Library..., or open its {}.",
                    crate::libraries::MARKER
                ),
            ),
        };
        Notice { id: self.id(), message, suggestion }
    }
}

/// The folders around a library that matter for [`check`].
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// Program Files folders (64- and 32-bit).
    pub program_files: Vec<PathBuf>,
    /// The Windows folder.
    pub windows: Option<PathBuf>,
    /// Cloud-synced folders and their service's name.
    pub cloud: Vec<(PathBuf, &'static str)>,
    /// Personal folders, named as a notice names them ("your Documents folder").
    pub personal: Vec<(PathBuf, &'static str)>,
    /// The Desktop.
    pub desktop: Option<PathBuf>,
    /// Downloads.
    pub downloads: Option<PathBuf>,
    /// Temporary folders.
    pub temp: Vec<PathBuf>,
    /// Whether the library is on a network drive.
    pub network: bool,
}

impl Places {
    /// The real places on this PC, for a library at `root`.
    pub fn of_this_pc(root: &Path) -> Self {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let vars = |names: &[&str]| names.iter().filter_map(|n| var(n)).collect::<Vec<_>>();
        let mut cloud: Vec<_> = vars(&["OneDrive", "OneDriveConsumer", "OneDriveCommercial"])
            .into_iter()
            .map(|dir| (dir, "OneDrive"))
            .collect();
        cloud.extend(dropbox_folders().into_iter().map(|dir| (dir, "Dropbox")));
        Self {
            program_files: vars(&["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]),
            windows: var("SystemRoot"),
            cloud,
            personal: [
                (dirs::download_dir(), "your Downloads folder"),
                (dirs::desktop_dir(), "your Desktop"),
                (dirs::document_dir(), "your Documents folder"),
                (dirs::picture_dir(), "your Pictures folder"),
                (dirs::audio_dir(), "your Music folder"),
                (dirs::video_dir(), "your Videos folder"),
                (dirs::home_dir(), "your user folder"),
            ]
            .into_iter()
            .filter_map(|(dir, name)| Some((dir?, name)))
            .collect(),
            desktop: dirs::desktop_dir(),
            downloads: dirs::download_dir(),
            temp: vars(&["TEMP", "TMP"]),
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

/// What's wrong with a library at `root`, given the places around it, in the order of [`NOTICES`]. Empty when it's
/// fine.
pub fn check(root: &Path, places: &Places) -> Vec<Placement> {
    let mut found = Vec::new();
    if root.parent().is_none() || !root.components().any(|c| matches!(c, Component::Normal(_))) {
        found.push(Placement::DriveRoot);
    }
    if let Some((_, name)) = places.personal.iter().find(|(p, _)| same_folder(root, p)) {
        found.push(Placement::UserFolder(name));
    }
    if within_any(root, &places.program_files) {
        found.push(Placement::ProgramFiles);
    } else if within_any(root, &places.windows) {
        found.push(Placement::WindowsFolder);
    }
    if let Some((_, service)) = places.cloud.iter().find(|(p, _)| is_within(root, p)) {
        found.push(Placement::CloudSync(service));
    }
    if within_any(root, &places.desktop) {
        found.push(Placement::Desktop);
    }
    if within_any(root, &places.downloads) {
        found.push(Placement::Downloads);
    }
    if within_any(root, &places.temp) {
        found.push(Placement::Temp);
    }
    if places.network {
        found.push(Placement::NetworkDrive);
    }
    if is_in_steam_game(root) {
        found.push(Placement::InsideGame);
    }
    if !found.contains(&Placement::DriveRoot) && !same_folder(root, &default_library(root)) {
        found.push(Placement::OwnFolder);
    }
    found
}

/// The library folder Stroma makes and looks for on `path`'s drive: `D:\StromaLibrary`.
pub fn default_library(path: &Path) -> PathBuf {
    Path::new(&drive_of(path)).join(crate::libraries::FOLDER)
}

/// The notices for a library at `root` on this PC, leaving out the ones the user dismissed.
pub fn notices(root: &Path, dismissed: &[String]) -> Vec<Notice> {
    check(root, &Places::of_this_pc(root))
        .into_iter()
        .filter(|p| !dismissed.iter().any(|d| d == p.id()))
        .map(|p| p.notice(root))
        .collect()
}

/// Whether `path` is inside any of `bases` (a list, or an `Option`).
fn within_any<'a>(path: &Path, bases: impl IntoIterator<Item = &'a PathBuf>) -> bool {
    bases.into_iter().any(|base| is_within(path, base))
}

/// Whether `a` and `b` are the same folder (Windows: letter case doesn't matter).
fn same_folder(a: &Path, b: &Path) -> bool {
    is_within(a, b) && a.components().count() == b.components().count()
}

/// Whether `path` is `base` or inside it; Windows paths compare without regard to case.
pub fn is_within(path: &Path, base: &Path) -> bool {
    let mut path = path.components();
    base.components().all(|b| path.next().is_some_and(|p| same_name(&part(p), &part(b))))
}

/// A path part as text.
fn part(c: Component) -> String {
    c.as_os_str().to_string_lossy().into_owned()
}

/// Whether `path` is inside a Steam game's folder (`...\steamapps\common\<Game>\...`). Games from other stores join
/// with game detection (issue #2).
fn is_in_steam_game(path: &Path) -> bool {
    let names: Vec<String> = path.components().map(|c| name_key(&part(c))).collect();
    // (Three parts: `steamapps`, `common`, and a game's folder after them.)
    names.windows(3).any(|w| w[0] == "steamapps" && w[1] == "common")
}

/// `D:\` for a path on drive D (or the path's first part for other kinds of paths).
pub fn drive_of(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(p)) => format!("{}\\", p.as_os_str().to_string_lossy()),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn blocked_drops_are_told_until_the_user_has_read_it() {
        let told = super::blocked_drops(true, &[]).unwrap();
        assert!(super::is_id(told.id), "it can be dismissed");
        assert_eq!(super::blocked_drops(true, &[told.id.to_owned()]), None);
        assert_eq!(super::blocked_drops(false, &[]), None);
    }

    use super::*;

    fn places() -> Places {
        Places {
            program_files: vec![r"C:\Program Files".into(), r"C:\Program Files (x86)".into()],
            windows: Some(r"C:\Windows".into()),
            cloud: vec![(r"C:\Users\me\OneDrive".into(), "OneDrive"), (r"D:\Dropbox".into(), "Dropbox")],
            personal: vec![
                (r"C:\Users\me\Downloads".into(), "your Downloads folder"),
                (r"C:\Users\me\Documents".into(), "your Documents folder"),
                (r"C:\Users\me".into(), "your user folder"),
            ],
            desktop: Some(r"C:\Users\me\Desktop".into()),
            downloads: Some(r"C:\Users\me\Downloads".into()),
            temp: vec![r"C:\Users\me\AppData\Local\Temp".into()],
            network: false,
        }
    }

    /// What [`check`] finds besides [`Placement::OwnFolder`] (tested on its own).
    fn found(root: &str) -> Vec<Placement> {
        check(Path::new(root), &places()).into_iter().filter(|p| *p != Placement::OwnFolder).collect()
    }

    #[test]
    fn good_places_are_fine() {
        assert_eq!(found(r"D:\Games\Stroma"), Vec::<Placement>::new());
        assert_eq!(found(r"F:\SteamLibrary\Stroma"), Vec::<Placement>::new());
        assert_eq!(found(r"C:\Users\me\Games\Stroma"), Vec::<Placement>::new());
        assert_eq!(found(r"C:\Users\me\Documents\Stroma"), Vec::<Placement>::new(), "a folder of its own in Documents");
    }

    #[test]
    fn each_bad_place_is_found() {
        assert_eq!(found(r"D:\"), [Placement::DriveRoot]);
        assert_eq!(found(r"C:\Users\me\Documents"), [Placement::UserFolder("your Documents folder")]);
        assert_eq!(found(r"c:\users\me"), [Placement::UserFolder("your user folder")]);
        let loose = [Placement::UserFolder("your Downloads folder"), Placement::Downloads];
        assert_eq!(found(r"C:\Users\me\Downloads"), loose, "loose in Downloads: both");
        assert_eq!(found(r"c:\program files\Stroma"), [Placement::ProgramFiles]);
        assert_eq!(found(r"C:\Program Files (x86)\Stroma"), [Placement::ProgramFiles]);
        assert_eq!(found(r"C:\Windows\Stroma"), [Placement::WindowsFolder]);
        assert_eq!(found(r"C:\Users\me\OneDrive\Games\Stroma"), [Placement::CloudSync("OneDrive")]);
        assert_eq!(found(r"D:\Dropbox\Stroma"), [Placement::CloudSync("Dropbox")]);
        assert_eq!(found(r"C:\Users\me\Desktop\Stroma"), [Placement::Desktop]);
        assert_eq!(found(r"C:\Users\me\Downloads\Stroma"), [Placement::Downloads]);
        assert_eq!(found(r"C:\Users\me\AppData\Local\Temp\x"), [Placement::Temp]);
        assert_eq!(found(r"D:\SteamLibrary\steamapps\common\Crimson Desert\Stroma"), [Placement::InsideGame]);
        assert_eq!(found(r"D:\SteamLibrary\SteamApps\Common\Crimson Desert"), [Placement::InsideGame]);
        let net = Places { network: true, ..places() };
        assert_eq!(check(Path::new(r"\\server\share\StromaLibrary"), &net), [Placement::NetworkDrive]);
    }

    #[test]
    fn a_library_other_than_its_drives_stroma_library_is_an_own_folder() {
        let all = |root: &str| check(Path::new(root), &places());
        assert_eq!(all(r"D:\StromaLibrary"), Vec::<Placement>::new());
        assert_eq!(all(r"c:\stromalibrary"), Vec::<Placement>::new(), "Windows' drive too");
        assert_eq!(all(r"D:\Games\Stroma"), [Placement::OwnFolder]);
        assert_eq!(all(r"D:\Games\StromaLibrary"), [Placement::OwnFolder], "only at the drive's root");
        assert_eq!(all(r"D:\"), [Placement::DriveRoot], "a drive root is told as such");
    }

    #[test]
    fn a_folder_merely_named_like_a_known_one_is_fine() {
        assert_eq!(found(r"D:\Downloads2\Stroma"), Vec::<Placement>::new());
        assert_eq!(found(r"D:\Games\Desktop Mods\Stroma"), Vec::<Placement>::new());
        assert!(found(r"D:\SteamLibrary\steamapps\common").is_empty(), "the games' folder itself isn't a game");
    }

    #[test]
    fn ids_are_listed_in_order() {
        let all = [
            Placement::DriveRoot,
            Placement::UserFolder("your Documents folder"),
            Placement::ProgramFiles,
            Placement::WindowsFolder,
            Placement::CloudSync("OneDrive"),
            Placement::Desktop,
            Placement::Downloads,
            Placement::Temp,
            Placement::NetworkDrive,
            Placement::InsideGame,
            Placement::OwnFolder,
        ];
        assert_eq!(all.map(Placement::id)[..], NOTICES.map(|n| n.id)[..all.len()]);
    }

    #[test]
    fn notices_name_the_drive_and_the_service() {
        let n = Placement::DriveRoot.notice(Path::new(r"D:\"));
        assert!(n.message.contains(r"D:\") && n.suggestion.contains(r"D:\StromaLibrary"), "{n:?}");
        let n = Placement::CloudSync("OneDrive").notice(Path::new(r"C:\Users\me\OneDrive\S"));
        assert!(n.message.contains("OneDrive"));
        // (Windows' drive gets its own library too)
        let n = Placement::Downloads.notice(Path::new(r"C:\Users\me\Downloads"));
        assert!(n.suggestion.contains(r"C:\StromaLibrary"), "{n:?}");
        let n = Placement::OwnFolder.notice(Path::new(r"E:\MyMods"));
        assert!(n.message.contains(r"E:\MyMods") && n.suggestion.contains("Add Library..."), "{n:?}");
    }
}
