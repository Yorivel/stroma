//! Official files that Steam's record of a game doesn't have ([`stroma_game_api::Official`]): what the game downloads
//! itself, a tool that is a Steam app of its own, and what these write. [`leave_out`] takes them out of what the vanilla
//! check found, so they aren't called foreign, moved out, or in the way of a launch.
//!
//! Only what can be told apart by the game's own lists: a file beside them is still an extra one.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use stroma_game_api::{Listed, Official};

use super::steam::SteamApp;
use super::vanilla::{self, Report};
use crate::files::name_key;

/// Takes the official files of the game in `folder` out of `report`; how many there were. `apps` are the installed Steam
/// apps, `steam` Steam's folder.
pub fn leave_out(report: &mut Report, folder: &Path, official: &Official, steam: &Path, apps: &[SteamApp]) -> usize {
    let before = report.extra.len() + report.changed.len();
    if before == 0 {
        return 0;
    }
    let listed = official.listed.as_ref().map(|l| (l, listed(folder, l, report)));
    let is_listed = |path: &str| listed.as_ref().is_some_and(|(l, stems)| belongs(path, l, stems));
    // (the game replaces its own downloads, also those Steam brought first)
    report.changed.retain(|path| !is_listed(path));

    let tools: HashSet<String> = official.tools.iter().flat_map(|id| tool_files(steam, apps, *id)).collect();
    let unpacked: HashMap<String, u64> =
        official.unpacked.iter().flat_map(|(zip, to)| unpacked(&folder.join(zip), to)).collect();
    report.extra.retain(|path| {
        let key = name_key(path);
        let from_zip = || {
            let size = unpacked.get(&key)?;
            Some(std::fs::metadata(crate::files::literal(&folder.join(path))).ok()?.len() == *size)
        };
        !(is_listed(path) || tools.contains(&key) || is_written(&key, official) || from_zip() == Some(true))
    });
    before - report.extra.len() - report.changed.len()
}

/// The names without ending in the game's list, as [`name_key`]; none when the list itself isn't as Steam installed it.
fn listed(folder: &Path, listed: &Listed, report: &Report) -> HashSet<String> {
    let list = name_key(&listed.list);
    if report.changed.iter().chain(&report.extra).any(|path| name_key(path) == list) {
        return HashSet::new();
    }
    let text = std::fs::read(folder.join(&listed.list)).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let names = text.lines().map(str::trim).filter(|line| !line.is_empty());
    names.map(|name| name_key(name.rsplit_once('.').map_or(name, |(stem, _)| stem))).collect()
}

/// Whether `path` is a listed file, or one that goes with it (`Data\X.bsa` with `X.esl`).
fn belongs(path: &str, listed: &Listed, stems: &HashSet<String>) -> bool {
    let Some((folder, name)) = path.rsplit_once('\\') else { return false };
    let Some((stem, ending)) = name.rsplit_once('.') else { return false };
    name_key(folder) == name_key(&listed.folder)
        && listed.endings.iter().any(|e| e[1..].eq_ignore_ascii_case(ending))
        && stems.contains(&name_key(stem))
}

/// The files of the Steam app `id`, as Steam's record has them: by name only, as the game's folder may hold an older
/// build of it. None when it isn't installed, or Steam has no record.
fn tool_files(steam: &Path, apps: &[SteamApp], id: u32) -> Vec<String> {
    let Some(app) = apps.iter().find(|app| app.app_id == id) else { return Vec::new() };
    match vanilla::expected(steam, app) {
        Ok(files) => files.into_keys().collect(),
        Err(e) => {
            log::warn!("official files of {}: {e}", app.name);
            Vec::new()
        }
    }
}

/// The files the archive `zip` has, at their paths once unpacked to `to`, with their sizes.
fn unpacked(zip: &Path, to: &str) -> Vec<(String, u64)> {
    let Ok(file) = std::fs::File::open(zip) else { return Vec::new() };
    let mut archive = match zip::ZipArchive::new(std::io::BufReader::new(file)) {
        Ok(archive) => archive,
        Err(e) => {
            log::warn!("official files in {}: {e}", zip.display());
            return Vec::new();
        }
    };
    let count = archive.len();
    let entry = |i| {
        let entry = archive.by_index_raw(i).ok()?;
        let name = entry.name().ok()?.replace('/', "\\");
        (!entry.is_dir()).then(|| (name_key(&format!("{to}\\{name}")), entry.size()))
    };
    (0..count).filter_map(entry).collect()
}

/// Whether the game or its tools write the file at `key`.
fn is_written(key: &str, official: &Official) -> bool {
    official.written.iter().any(|path| match path.strip_suffix('*') {
        Some(folder) => key.starts_with(&name_key(folder)),
        None => key == name_key(path),
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    /// A game with a list of downloads, a tool's files, its unpacked archive and logs, and foreign files beside each.
    #[test]
    fn official_files_are_left_out_and_the_ones_beside_them_stay() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, steam) = (tmp.path().join("Game"), tmp.path().join("Steam"));
        crate::testing::files(
            &game,
            &[
                ("Game.ccc", b"ccA-Fish.esm\r\nccB-Bow.esl\r\n".as_slice()),
                (r"Data\Source\a.psc", b"aaa"),
                (r"Data\Source\b.psc", b"longer than the tool's"),
            ],
        );
        let mut zip = zip::ZipWriter::new(std::fs::File::create(game.join(r"Data\Scripts.zip")).unwrap());
        for (name, text) in [("Source/a.psc", "aaa"), ("Source/b.psc", "bbb")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        crate::testing::files(
            &steam,
            &[(
                r"depotcache\8_9.manifest",
                &vanilla::tests::manifest(&[("Kit.exe", b"kit", 0), ("Data/Scripts.zip", b"z", 0)]),
            )],
        );
        let app = SteamApp {
            app_id: 7,
            name: "Kit".into(),
            folder: tmp.path().join("Kit"),
            build_id: None,
            depots: vec![(8, 9)],
            last_played: None,
        };
        let official = Official {
            listed: Some(Listed {
                list: "Game.ccc".into(),
                folder: "Data".into(),
                endings: vec![".esm".into(), ".esl".into(), ".bsa".into()],
            }),
            tools: vec![7, 404],
            unpacked: vec![(r"Data\Scripts.zip".into(), "Data".into())],
            written: vec![r"Logs\*".into(), "Debug.log".into()],
        };
        let paths = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
        let found = Report {
            changed: paths(&[r"Data\ccb-bow.esl", r"Data\Game.esm"]),
            missing: paths(&["x.dll"]),
            extra: paths(&[
                r"Data\ccA-Fish.bsa",
                r"Data\ccA-Fish.ini",
                r"Data\ccC-Other.esl",
                r"Data\Scripts.zip",
                r"Data\Source\a.psc",
                r"Data\Source\b.psc",
                r"Data\sub\ccA-Fish.esm",
                "Debug.log",
                "debug.log.dll",
                "kit.exe",
                r"Logs\Script\0.log",
                "winmm.dll",
            ]),
            checked: 3,
            ..Report::default()
        };
        let mut report = found.clone();
        assert_eq!(leave_out(&mut report, &game, &official, &steam, std::slice::from_ref(&app)), 7);
        assert_eq!(report.changed, [r"Data\Game.esm"]);
        assert_eq!(report.missing, ["x.dll"]);
        let left = [
            r"Data\ccA-Fish.ini",
            r"Data\ccC-Other.esl",
            r"Data\Source\b.psc",
            r"Data\sub\ccA-Fish.esm",
            "debug.log.dll",
            "winmm.dll",
        ];
        assert_eq!(report.extra, left);

        // (a list that isn't Steam's own vouches for nothing; without the tool its files are foreign)
        let mut report = found;
        report.changed.push("game.ccc".into());
        leave_out(&mut report, &game, &official, &steam, &[]);
        assert!([r"Data\ccA-Fish.bsa", "kit.exe"].iter().all(|p| report.extra.iter().any(|e| e == p)));
        assert_eq!(report.changed.len(), 3);
    }
}
