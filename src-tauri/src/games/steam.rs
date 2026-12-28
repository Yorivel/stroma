//! Games installed through Steam: where Steam is, its library folders, and each installed game's manifest.
//!
//! - Steam's folder: the registry (`HKEY_CURRENT_USER\Software\Valve\Steam`, `SteamPath`), else its default place.
//! - Libraries: `<Steam>\steamapps\libraryfolders.vdf`.
//! - Games: `<library>\steamapps\appmanifest_<id>.acf` (name, folder under `steamapps\common`, build id).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::vdf;
use crate::files::name_key;

/// An installed Steam game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamApp {
    /// Steam's id for it.
    pub app_id: u32,
    /// Its name in the Steam library.
    pub name: String,
    /// Its install folder.
    pub folder: PathBuf,
    /// The installed build (changes with every update).
    pub build_id: Option<String>,
    /// The installed depots (the game, its DLC, languages) and each one's manifest id: Steam's record of every file
    /// that build has (`depotcache\<depot>_<manifest>.manifest`, the vanilla check's).
    pub depots: Vec<(u32, u64)>,
    /// When it was last played, however it was started (seconds since 1970); None: never, as far as Steam says.
    pub last_played: Option<u64>,
}

/// Apps Steam installs that aren't games (they would only clutter a game list).
const NOT_GAMES: &[u32] = &[
    228_980,   // Steamworks Common Redistributables
    1_070_560, // Steam Linux Runtime
    1_391_110, // Steam Linux Runtime - Soldier
    1_628_350, // Steam Linux Runtime - Sniper
];

/// Names a folder to take for Steam's: a live test's made-up games.
const STEAM_VAR: &str = "STROMA_STEAM";

/// Steam's folder on this PC, if Steam is installed.
pub fn steam_folder() -> Option<PathBuf> {
    if let Some(tests) = std::env::var_os(STEAM_VAR) {
        return Some(PathBuf::from(tests)).filter(|path| path.is_dir());
    }
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        let key = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok();
        if let Some(path) = key.and_then(|k| k.get_value::<String, _>("SteamPath").ok()) {
            let path = PathBuf::from(path.replace('/', "\\"));
            if path.is_dir() {
                return Some(path);
            }
        }
    }
    let default = PathBuf::from(r"C:\Program Files (x86)\Steam");
    default.is_dir().then_some(default)
}

/// What the accounts on this PC have as Launch Options of the game `app_id`. Steam writes them there now and then: one just
/// changed may be missing.
pub fn launch_options(steam: &Path, app_id: u32) -> Vec<String> {
    let accounts = std::fs::read_dir(steam.join("userdata")).into_iter().flatten().flatten();
    let of = |account: std::fs::DirEntry| {
        let text = std::fs::read_to_string(account.path().join(r"config\localconfig.vdf")).ok()?;
        let apps = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"];
        let file = vdf::parse(&text)?;
        let apps = apps.iter().try_fold(&file, |at, key| at.get(key))?;
        apps.get(&app_id.to_string())?.str("LaunchOptions").map(str::to_owned)
    };
    accounts.filter_map(of).collect()
}

/// Steam's overlay, the DLL Steam puts into a 64-bit game it starts.
pub fn overlay() -> Option<PathBuf> {
    steam_folder().map(|steam| steam.join("GameOverlayRenderer64.dll")).filter(|dll| dll.is_file())
}

/// The library folders Steam lists (its own folder among them), those that exist.
pub fn library_folders(steam: &Path) -> Vec<PathBuf> {
    let mut folders = listed_folders(steam).unwrap_or_else(|| {
        log::warn!("steam: libraryfolders.vdf missing or unreadable; using Steam's own folder only");
        vec![steam.to_path_buf()]
    });
    folders.retain(|f| f.is_dir());
    folders
}

/// The library folders Steam lists, its own among them, there or not; None when its list can't be read.
fn listed_folders(steam: &Path) -> Option<Vec<PathBuf>> {
    let list = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).ok()?;
    let root = vdf::parse(&list)?;
    let libraries = root.get("libraryfolders").map_or_default(vdf::Value::pairs);
    let mut folders: Vec<PathBuf> =
        libraries.iter().filter_map(|(_, library)| library.str("path").map(PathBuf::from)).collect();
    if !folders.iter().any(|f| same_folder(f, steam)) {
        folders.insert(0, steam.to_path_buf());
    }
    Some(folders)
}

/// The folders of all installed games; None when some can't be known now: without Steam or its list, or with a library on
/// a drive that isn't connected.
pub fn all_installs() -> Option<Vec<PathBuf>> {
    let folders = listed_folders(&steam_folder()?)?;
    let connected = |folder: &PathBuf| folder.ancestors().last().is_some_and(Path::exists);
    let games = || folders.iter().flat_map(|folder| apps_in(folder)).map(|app| app.folder).collect();
    folders.iter().all(connected).then(games)
}

/// The games installed in one library folder, from their manifests (in no particular order).
pub fn apps_in(library: &Path) -> Vec<SteamApp> {
    let steamapps = library.join("steamapps");
    let mut apps = Vec::new();
    let Ok(entries) = std::fs::read_dir(&steamapps) else { return apps };
    for entry in entries.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let is_acf = entry.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("acf"));
        if !(file.starts_with("appmanifest_") && is_acf) {
            continue;
        }
        let Some(app) = std::fs::read_to_string(entry.path()).ok().and_then(|t| manifest(&t, &steamapps)) else {
            log::debug!("steam: {file} unreadable, skipped");
            continue;
        };
        if !NOT_GAMES.contains(&app.app_id) && app.folder.is_dir() {
            apps.push(app);
        }
    }
    apps
}

/// The library folder each game is in, as Steam lists it.
fn homes(steam: &Path) -> BTreeMap<u32, PathBuf> {
    let list = steam.join("steamapps").join("libraryfolders.vdf");
    let Some(root) = std::fs::read_to_string(list).ok().as_deref().and_then(vdf::parse) else { return BTreeMap::new() };
    let libraries = root.get("libraryfolders").map_or_default(vdf::Value::pairs);
    let games = libraries.iter().filter_map(|(_, library)| {
        let path = library.str("path")?;
        let apps = library.get("apps").map_or_default(vdf::Value::pairs);
        Some(apps.iter().filter_map(move |(id, _)| Some((id.parse().ok()?, PathBuf::from(path)))))
    });
    games.flatten().collect()
}

/// Each game once: a library copied to another drive with both kept, or an old one beside the new, has its games twice.
/// The one Steam uses stays (in its library of `homes`), else the first.
fn each_once(apps: Vec<SteamApp>, homes: &BTreeMap<u32, PathBuf>) -> Vec<SteamApp> {
    let mut kept: Vec<SteamApp> = Vec::new();
    for app in apps {
        match kept.iter_mut().find(|k| k.app_id == app.app_id) {
            Some(first) if homes.get(&app.app_id).is_some_and(|home| app.folder.starts_with(home)) => *first = app,
            Some(_) => {}
            None => kept.push(app),
        }
    }
    kept
}

/// Every installed Steam game on this PC, sorted by name.
pub fn installed_apps() -> Vec<SteamApp> {
    let Some(steam) = steam_folder() else {
        log::info!("steam: not installed");
        return Vec::new();
    };
    let found = library_folders(&steam).iter().flat_map(|l| apps_in(l)).collect();
    let mut apps = each_once(found, &homes(&steam));
    apps.sort_by_key(|a| name_key(&a.name));
    log::debug!("steam: {} installed game(s)", apps.len());
    apps
}

/// Reads one `appmanifest_<id>.acf`.
fn manifest(text: &str, steamapps: &Path) -> Option<SteamApp> {
    let root = vdf::parse(text)?;
    let state = root.get("AppState")?;
    Some(SteamApp {
        app_id: state.str("appid")?.parse().ok()?,
        name: state.str("name")?.to_owned(),
        folder: steamapps.join("common").join(state.str("installdir")?),
        build_id: state.str("buildid").map(str::to_owned),
        depots: state
            .get("InstalledDepots")
            .map_or_default(vdf::Value::pairs)
            .iter()
            .filter_map(|(depot, v)| Some((depot.parse().ok()?, v.str("manifest")?.parse().ok()?)))
            .collect(),
        last_played: state.str("LastPlayed").and_then(|t| t.parse().ok()).filter(|t| *t > 0),
    })
}

/// A game's pictures as Steam keeps them for its own library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Art {
    /// The wide one behind a game's page.
    Hero,
    /// The upright box.
    Cover,
    /// The small wide one of a list.
    Header,
}

impl Art {
    /// What Steam calls it, the newest name first.
    fn names(self) -> &'static [&'static str] {
        match self {
            Self::Hero => &["library_hero.jpg"],
            Self::Cover => &["library_capsule.jpg", "library_600x900.jpg"],
            Self::Header => &["library_header.jpg", "header.jpg"],
        }
    }
}

/// A game's picture in Steam's own cache (`appcache\librarycache\<id>\`, each in a folder named after its content
/// since 2025, beside each other before); None when Steam hasn't fetched it.
pub fn art(steam: &Path, app_id: u32, art: Art) -> Option<PathBuf> {
    let dir = steam.join("appcache").join("librarycache").join(app_id.to_string());
    let mut places = vec![dir.clone()];
    places.extend(std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    art.names().iter().find_map(|name| places.iter().map(|p| p.join(name)).find(|p| p.is_file()))
}

fn same_folder(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn app_manifest(dir: &Path, id: u32, name: &str, folder: &str) {
        let text = format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"installdir\"\t\t\"{folder}\"\n\t\"buildid\"\t\t\"26636972\"\n}}\n"
        );
        fs::write(dir.join("steamapps").join(format!("appmanifest_{id}.acf")), text).unwrap();
        fs::create_dir_all(dir.join("steamapps").join("common").join(folder)).unwrap();
    }

    #[test]
    fn a_games_launch_options() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("userdata").join("42").join("config");
        fs::create_dir_all(&config).unwrap();
        let text = r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "Apps" {
            "7" { "LaunchOptions" "\"C:\\Stroma\\Stroma.exe\" --launch %command%" } "8" { "LastPlayed" "1" } } } } } }"#;
        fs::write(config.join("localconfig.vdf"), text).unwrap();
        assert_eq!(launch_options(tmp.path(), 7), [r#""C:\Stroma\Stroma.exe" --launch %command%"#]);
        assert!(launch_options(tmp.path(), 8).is_empty() && launch_options(&tmp.path().join("no"), 7).is_empty());
    }

    #[test]
    fn libraries_and_their_games() {
        let tmp = tempfile::tempdir().unwrap();
        let (steam, lib) = (tmp.path().join("Steam"), tmp.path().join("SteamLibrary"));
        for d in [&steam, &lib] {
            fs::create_dir_all(d.join("steamapps")).unwrap();
        }
        let vdf_text = format!(
            "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} \"1\" {{ \"path\" \"{}\" }} \"2\" {{ \"path\" \"Z:\\\\gone\" }} }}",
            steam.display().to_string().replace('\\', "\\\\"),
            lib.display().to_string().replace('\\', "\\\\"),
        );
        fs::write(steam.join("steamapps").join("libraryfolders.vdf"), vdf_text).unwrap();
        app_manifest(&lib, 3_321_460, "Crimson Desert", "Crimson Desert");
        app_manifest(&lib, 228_980, "Steamworks Common Redistributables", "Steamworks Shared");
        app_manifest(&steam, 292_030, "The Witcher 3: Wild Hunt", "The Witcher 3");

        let libraries = library_folders(&steam);
        assert_eq!(libraries, [steam.clone(), lib.clone()]);
        let apps = apps_in(&lib);
        assert_eq!(apps.len(), 1, "redistributables are left out");
        assert_eq!(apps[0].app_id, 3_321_460);
        assert_eq!(apps[0].name, "Crimson Desert");
        assert_eq!(apps[0].folder, lib.join("steamapps").join("common").join("Crimson Desert"));
        assert_eq!(apps[0].build_id.as_deref(), Some("26636972"));
    }

    #[test]
    fn a_game_in_two_libraries_is_listed_once_where_steam_has_it() {
        let tmp = tempfile::tempdir().unwrap();
        let (steam, copy) = (tmp.path().join("Steam"), tmp.path().join("Copy"));
        for d in [&steam, &copy] {
            fs::create_dir_all(d.join("steamapps")).unwrap();
            app_manifest(d, 7, "A", "A");
            app_manifest(d, 8, "B", "B");
        }
        let path = |p: &Path| p.display().to_string().replace('\\', "\\\\");
        let vdf_text = format!(
            "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" \"apps\" {{ \"8\" \"1\" }} }} \
             \"1\" {{ \"path\" \"{}\" \"apps\" {{ \"7\" \"1\" }} }} }}",
            path(&steam),
            path(&copy),
        );
        fs::write(steam.join("steamapps").join("libraryfolders.vdf"), vdf_text).unwrap();
        let both = || library_folders(&steam).iter().flat_map(|l| apps_in(l)).collect::<Vec<_>>();
        assert_eq!(both().len(), 4);
        let of = |apps: Vec<SteamApp>, id| {
            let found: Vec<PathBuf> = apps.into_iter().filter(|a| a.app_id == id).map(|a| a.folder).collect();
            assert_eq!(found.len(), 1);
            found[0].clone()
        };
        let known = homes(&steam);
        assert!(of(each_once(both(), &known), 7).starts_with(&copy));
        assert!(of(each_once(both(), &known), 8).starts_with(&steam));
        assert!(of(each_once(both(), &BTreeMap::new()), 7).starts_with(&steam), "not listed: the first");
    }

    #[test]
    fn when_a_game_was_last_played_and_its_pictures() {
        let tmp = tempfile::tempdir().unwrap();
        let played = |time: &str| {
            let text = format!("\"AppState\" {{ \"appid\" \"7\" \"name\" \"A\" \"installdir\" \"A\" {time} }}");
            manifest(&text, tmp.path()).unwrap().last_played
        };
        assert_eq!(played("\"LastPlayed\" \"1797362161\""), Some(1_797_362_161));
        assert_eq!(played("\"LastPlayed\" \"0\""), None, "never");
        assert_eq!(played(""), None);

        assert_eq!(art(tmp.path(), 7, Art::Hero), None, "nothing fetched");
        let cache = tmp.path().join("appcache").join("librarycache").join("7");
        fs::create_dir_all(cache.join("ab12")).unwrap();
        fs::write(cache.join("ab12").join("library_hero.jpg"), "x").unwrap();
        fs::write(cache.join("library_600x900.jpg"), "x").unwrap();
        assert_eq!(art(tmp.path(), 7, Art::Hero), Some(cache.join("ab12").join("library_hero.jpg")));
        assert_eq!(art(tmp.path(), 7, Art::Cover), Some(cache.join("library_600x900.jpg")), "the older name");
        assert_eq!(art(tmp.path(), 7, Art::Header), None);
    }

    /// Reads this PC's real Steam install (run on request: `cargo test -- --ignored --nocapture`).
    #[test]
    #[ignore = "reads this PC's Steam install"]
    fn this_pcs_steam() {
        let apps = installed_apps();
        for app in &apps {
            println!(
                "{:>8}  {}  (build {})",
                app.app_id,
                crate::games::name_for(app),
                app.build_id.as_deref().unwrap_or("?")
            );
        }
        assert!(steam_folder().is_some());
    }

    #[test]
    fn a_missing_library_list_still_finds_steams_own_games() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("steamapps")).unwrap();
        assert_eq!(library_folders(tmp.path()), [tmp.path().to_path_buf()]);
    }
}
