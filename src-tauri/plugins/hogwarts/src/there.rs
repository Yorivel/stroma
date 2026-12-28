//! The mods that are in the game's own folder: those its mod browser installed (from `CurseForge`, into `Phoenix\Mods`, with a list
//! of them beside the saves), and those put there by hand: packed mods, script mods, and UE4SS itself.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use stroma_game_api::{subfolders, ModThere};

use crate::lua::{self, LAST, NEW, OLD, OLD_SCRIPTS};
use crate::packs::{self, split};
use crate::place::{file_ending, is_script_mod, EXE, PLUGINS, SCRIPTS};

/// Where the game's list of what it installed is, below `%LOCALAPPDATA%`: in a folder with the game's number at `CurseForge`.
const LISTS: &str = r"Hogwarts Legacy\Mods\UserData";
const FROM: &str = "CurseForge";

/// What the game's list says, as far as it is of use here.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Library {
    installed_mods: Vec<Installed>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Installed {
    #[serde(rename = "dateInstalled")]
    date: String,
    enabled: bool,
    details: Details,
    #[serde(rename = "installedFile")]
    file: Version,
    #[serde(rename = "latestUpdatedFile")]
    latest: Version,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Details {
    #[serde(rename = "iD")]
    id: u64,
    name: String,
    summary: String,
    links: Links,
    authors: Vec<Author>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Links {
    website_url: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Author {
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Version {
    #[serde(rename = "iD")]
    id: u64,
}

/// What a mod's own file (`.uplugin`) says.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Plugin {
    friendly_name: String,
    /// Its text, and `&cf_ugcID=` with its number at `CurseForge`.
    description: String,
    created_by: String,
    #[serde(rename = "MarketplaceURL")]
    marketplace_url: String,
}

fn json<T: for<'a> Deserialize<'a> + Default>(path: &Path) -> T {
    let text = std::fs::read(path).unwrap_or_default();
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
    serde_json::from_slice(text).unwrap_or_default()
}

/// The text, when there is one.
fn some(text: &str) -> Option<String> {
    Some(text.trim()).filter(|text| !text.is_empty()).map(str::to_owned)
}

/// The mods in the `game`'s folder; `data`: the PC's folder for programs' data.
fn mods_in(game: &Path, data: &Path) -> Vec<ModThere> {
    let mut all = installed(game, data);
    all.extend(scripts(game));
    all.extend(packed(game));
    all
}

/// The mods in the `game`'s folder.
pub fn mods(game: &Path) -> Vec<ModThere> {
    mods_in(game, &std::env::var_os("LOCALAPPDATA").map_or_default(PathBuf::from))
}

/// What the game's own mod browser installed.
fn installed(game: &Path, data: &Path) -> Vec<ModThere> {
    let dir = game.join(PLUGINS);
    let mut folders = subfolders(&dir).unwrap_or_default();
    if folders.is_empty() {
        return Vec::new();
    }
    // (the last one's name wins)
    folders.sort_by_key(|name| name.to_lowercase());
    let lists = data.join(LISTS);
    let known: HashMap<u64, Installed> = subfolders(&lists)
        .unwrap_or_default()
        .into_iter()
        .flat_map(|of| json::<Library>(&lists.join(of).join("library.json")).installed_mods)
        .map(|one| (one.details.id, one))
        .collect();
    let of = |folder: String| {
        let own = dir.join(&folder);
        let plugin: Plugin = json(&own.join(file_ending(&own, ".uplugin")?));
        let (about, id) = plugin.description.rsplit_once("&cf_ugcID=").unwrap_or((&plugin.description, ""));
        let listed = id.trim().parse().ok().and_then(|id: u64| known.get(&id));
        let mut one = ModThere {
            name: some(&plugin.friendly_name).unwrap_or_else(|| folder.clone()),
            author: some(&plugin.created_by),
            about: some(about),
            page: some(&plugin.marketplace_url),
            from: Some(FROM),
            enabled: true,
            paths: vec![format!(r"{PLUGINS}\{folder}")],
            ..ModThere::default()
        };
        if let Some(listed) = listed {
            let details = &listed.details;
            one.name = some(&details.name).unwrap_or(one.name);
            one.author = details.authors.first().and_then(|author| some(&author.name)).or(one.author);
            one.about = some(&details.summary).or(one.about);
            one.page = some(&details.links.website_url).or(one.page);
            one.installed = date(&listed.date);
            one.enabled = listed.enabled;
            one.update = ![0, listed.file.id].contains(&listed.latest.id);
        }
        one.page = one.page.filter(|page| page.starts_with("https://"));
        Some(one)
    };
    folders.into_iter().filter_map(of).collect()
}

/// `2025.07.26-02.42.51` as others write it.
fn date(text: &str) -> Option<String> {
    let (day, time) = text.split_once('-')?;
    let is_date = text.len() == 19 && text.bytes().all(|b| b.is_ascii_digit() || b".-".contains(&b));
    is_date.then(|| format!("{}T{}", day.replace('.', "-"), time.replace('.', ":")))
}

/// The packed mods that were put there by hand, in the order the game takes them.
fn packed(game: &Path) -> Vec<ModThere> {
    let found = packs::there(game);
    let of = |path: &String| {
        let (stem, _) = split(path);
        let beside = ["pak", "ucas", "utoc"].map(|end| format!("{stem}.{end}"));
        let mut paths: Vec<String> = beside.into_iter().filter(|path| game.join(path).is_file()).collect();
        // (a blueprint mod's own files, beside it in a folder of its name)
        let holds_others = found.iter().any(|other| stroma_game_api::is_under(other, stem));
        if game.join(stem).is_dir() && !holds_others {
            paths.push(stem.to_owned());
        }
        let name = packs::number(stem.rsplit('\\').next().unwrap_or(stem)).1;
        ModThere { name: name.to_owned(), enabled: true, paths, ..ModThere::default() }
    };
    found.iter().filter(|path| !stroma_game_api::is_under(path, PLUGINS)).map(of).collect()
}

/// UE4SS, and the script mods that didn't come with it.
fn scripts(game: &Path) -> Vec<ModThere> {
    /// What it brings itself.
    const ITS: [&str; 13] = [
        "ActorDumperMod",
        "BPML_GenericFunctions",
        "BPModLoaderMod",
        "CheatManagerEnablerMod",
        "ConsoleCommandsMod",
        "ConsoleEnablerMod",
        "jsbLuaProfilerMod",
        LAST,
        "LineTraceMod",
        "shared",
        "SplitScreenMod",
        "mods.txt",
        "mods.json",
    ];
    let Some((dll, folder)) =
        [(NEW, SCRIPTS), (OLD, OLD_SCRIPTS)].into_iter().find(|(dll, _)| game.join(dll).is_file())
    else {
        return Vec::new();
    };
    let beside = dll.rsplit_once('\\').map_or(EXE, |(folder, _)| folder);
    let settings = ["UE4SS-settings.ini", "LICENSE"].map(|name| format!(r"{beside}\{name}"));
    // (what the exe loads it by)
    let loaders = ["dwmapi.dll", "xinput1_3.dll"].map(|name| format!(r"{EXE}\{name}"));
    let mut paths = vec![dll.to_owned()];
    paths.extend(settings.into_iter().chain(loaders).chain(ITS.map(|name| format!(r"{folder}\{name}"))));
    paths.retain(|path| game.join(path).exists());
    let mut all = vec![ModThere { name: "UE4SS".to_owned(), enabled: true, paths, ..ModThere::default() }];

    let list = std::fs::read(game.join(folder).join("mods.txt")).unwrap_or_default();
    let on: BTreeMap<String, bool> =
        lua::listed(&list).into_iter().map(|(name, is_on)| (name.to_lowercase(), is_on)).collect();
    let mut names = subfolders(&game.join(folder)).unwrap_or_default();
    names.retain(|name| !ITS.iter().any(|its| its.eq_ignore_ascii_case(name)));
    names.sort_by_key(|name| name.to_lowercase());
    for name in names {
        let path = format!(r"{folder}\{name}");
        if is_script_mod(&game.join(&path)) {
            let is_on = game.join(&path).join("enabled.txt").is_file();
            let enabled = is_on || on.get(&name.to_lowercase()).is_some_and(|is_on| *is_on);
            all.push(ModThere { name, enabled, paths: vec![path], ..ModThere::default() });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containers::tests::{container, pak};

    fn put(root: &Path, files: &[(&str, &[u8])]) {
        for (path, bytes) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
    }

    #[test]
    fn what_the_games_browser_installed_is_known_by_its_list() {
        let (game, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        assert_eq!(mods_in(game.path(), data.path()), []);
        put(
            game.path(),
            &[
                (r"Phoenix\Mods\Robe\Robe.uplugin", br#"{"FriendlyName": "robe", "Description": "A robe&cf_ugcID=7"}"#),
                (
                    r"Phoenix\Mods\Broom\Broom.uplugin",
                    br#"{"FriendlyName": "Broom", "CreatedBy": "Ann", "MarketplaceURL": "file:x"}"#,
                ),
                (r"Phoenix\Mods\Empty\readme.txt", b""),
            ],
        );
        let list = br#"{"installedMods": [{"dateInstalled": "2025.07.26-02.42.51", "enabled": false,
            "details": {"iD": 7, "name": "The Robe", "summary": "", "links": {"websiteUrl": "https://robe"},
            "authors": [{"name": "Bob"}]}, "installedFile": {"iD": 1}, "latestUpdatedFile": {"iD": 2}}]}"#;
        put(
            data.path(),
            &[(r"Hogwarts Legacy\Mods\UserData\87986\library.json", &[b"\xEF\xBB\xBF", &list[..]].concat())],
        );
        let [broom, robe] = &mods_in(game.path(), data.path())[..] else { panic!() };
        assert_eq!((broom.name.as_str(), broom.author.as_deref(), broom.enabled), ("Broom", Some("Ann"), true));
        assert_eq!((broom.page.as_deref(), broom.update), (None, false), "no address of a page");
        let known = ModThere {
            name: "The Robe".into(),
            author: Some("Bob".into()),
            about: Some("A robe".into()),
            page: Some("https://robe".into()),
            installed: Some("2025-07-26T02:42:51".into()),
            from: Some("CurseForge"),
            enabled: false,
            update: true,
            paths: vec![r"Phoenix\Mods\Robe".into()],
        };
        assert_eq!(robe, &known);
    }

    #[test]
    fn mods_put_there_by_hand_are_one_each() {
        let game = tempfile::tempdir().unwrap();
        let robe = container(1, &[("phoenix/content/robe.uasset", 1)]);
        put(
            game.path(),
            &[
                (r"Phoenix\Content\Paks\pakchunk0-WindowsNoEditor.pak", b"the game's"),
                (r"Phoenix\Content\Paks\mods\UI\a_P.utoc", &robe),
                (r"Phoenix\Content\Paks\mods\UI\a_P.ucas", b""),
                (r"Phoenix\Content\Paks\mods\UI\a_P.pak", b""),
                (r"Phoenix\Content\Paks\mods\notes.txt", b""),
                (r"Phoenix\Content\Paks\mods\b.pak", &pak(&[("x.wem", 1)])),
                (r"Phoenix\Content\Paks\LogicMods\Clock.pak", &pak(&[("y", 1)])),
                (r"Phoenix\Content\Paks\LogicMods\Clock\config.lua", b""),
                (r"Phoenix\Binaries\Win64\dwmapi.dll", b""),
                (r"Phoenix\Binaries\Win64\ue4ss\UE4SS.dll", b""),
                (r"Phoenix\Binaries\Win64\ue4ss\UE4SS.log", b""),
                (r"Phoenix\Binaries\Win64\ue4ss\Mods\mods.txt", b"Keybinds : 1\nMine : 1\n"),
                (r"Phoenix\Binaries\Win64\ue4ss\Mods\Keybinds\Scripts\main.lua", b""),
                (r"Phoenix\Binaries\Win64\ue4ss\Mods\Mine\Scripts\main.lua", b""),
                (r"Phoenix\Binaries\Win64\ue4ss\Mods\Off\Scripts\main.lua", b""),
                (r"Phoenix\Binaries\Win64\ue4ss\Mods\Off\readme.txt", b""),
            ],
        );
        let all = mods_in(game.path(), Path::new("nowhere"));
        let names: Vec<_> = all.iter().map(|one| (one.name.as_str(), one.enabled, one.paths.len())).collect();
        assert_eq!(
            names,
            [
                ("UE4SS", true, 4),
                ("Mine", true, 1),
                ("Off", false, 1),
                ("Clock", true, 2),
                ("b", true, 1),
                ("a", true, 3)
            ]
        );
        assert!(all.iter().all(|one| one.from.is_none()));
    }

    /// `STROMA_GAME`: the folder of a real one. Only reads.
    #[test]
    #[ignore = "needs the game"]
    fn real_game() {
        let began = std::time::Instant::now();
        let all = mods(Path::new(&std::env::var("STROMA_GAME").unwrap()));
        println!("{} in {:?}", all.len(), began.elapsed());
        for one in &all {
            println!("{one:?}");
        }
    }
}
