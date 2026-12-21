//! Games installed through Steam: where Steam is, its library folders, and each installed game's manifest.
//!
//! - Steam's folder: the registry (`HKEY_CURRENT_USER\Software\Valve\Steam`, `SteamPath`), else its default place.
//! - Libraries: `<Steam>\steamapps\libraryfolders.vdf`.
//! - Games: `<library>\steamapps\appmanifest_<id>.acf` (name, folder under `steamapps\common`, build id).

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

/// Steam's folder on this PC, if Steam is installed.
pub fn steam_folder() -> Option<PathBuf> {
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

/// Steam's overlay, the DLL Steam puts into a 64-bit game it starts.
pub fn overlay() -> Option<PathBuf> {
    steam_folder().map(|steam| steam.join("GameOverlayRenderer64.dll")).filter(|dll| dll.is_file())
}

/// The library folders Steam lists (its own folder among them), those that exist.
pub fn library_folders(steam: &Path) -> Vec<PathBuf> {
    let list = steam.join("steamapps").join("libraryfolders.vdf");
    let mut folders = Vec::new();
    match std::fs::read_to_string(&list).ok().as_deref().and_then(vdf::parse) {
        Some(root) => {
            for (_, library) in root.get("libraryfolders").map_or_default(vdf::Value::pairs) {
                if let Some(path) = library.str("path") {
                    folders.push(PathBuf::from(path));
                }
            }
        }
        None => log::warn!("steam: libraryfolders.vdf missing or unreadable; using Steam's own folder only"),
    }
    if !folders.iter().any(|f| same_folder(f, steam)) {
        folders.insert(0, steam.to_path_buf());
    }
    folders.retain(|f| f.is_dir());
    folders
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

/// Every installed Steam game on this PC, sorted by name.
pub fn installed_apps() -> Vec<SteamApp> {
    let Some(steam) = steam_folder() else {
        log::info!("steam: not installed");
        return Vec::new();
    };
    let mut apps: Vec<SteamApp> = library_folders(&steam).iter().flat_map(|l| apps_in(l)).collect();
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
