//! Vortex's games. Its state is one tree of values in a `LevelDB`, `%APPDATA%\Vortex\state.v2` (`%PROGRAMDATA%\Vortex`
//! when it is shared by the PC's users): a key is the path to a value, its names joined by `###`, and the value is JSON.
//! The database is read from a copy, as opening it writes to it.
//!
//! - `persistent.mods.<game>.<mod>`: `installationPath` (its folder in the game's staging folder), `state`, `type`,
//!   `attributes` (names, page, version, `installerChoices`), `archiveId` (its download) and `rules` (`before` / `after`
//!   another mod: the later one wins).
//! - `persistent.downloads.files.<id>`: `localPath` (its file in the game's downloads folder) and `game` (whose folder).
//! - `settings.downloads.path`: the downloads folder, when it isn't `<Vortex>\downloads`.
//! - `persistent.profiles.<id>`: `gameId`, `name`, `modState.<mod>.enabled`.
//! - `settings.mods.installPath.<game>`: the staging folder, when it isn't `<Vortex>\<game>\mods`.
//! - `settings.gameMode.discovered.<game>.path`: the game's folder.
//! - `settings.profiles.lastActiveProfile.<game>`: the profile in use.
//!
//! `<Vortex>\<game>\profiles\<id>\plugins.txt` is a profile's order of the game's plugin files, put there when another
//! profile is switched to; the one in use has its order in the game's own list.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Value};

use super::{Line, Manager, OtherMod, OtherProfile, OtherPrograms, Setup, SetupRef};
use crate::error::{io, Error, Result};
use crate::library::install::mod_name;
use crate::library::mod_info::ModInfo;
use crate::nexus::collections::Choices;

const STATE: &str = "state.v2";

/// Vortex's folders that are there: the user's, and the one the PC's users share.
pub fn folders() -> Vec<PathBuf> {
    let shared = std::env::var_os("ProgramData").map(PathBuf::from);
    let bases = [dirs::config_dir(), shared].into_iter().flatten().map(|dir| dir.join("Vortex"));
    bases.filter(|dir| dir.join(STATE).is_dir()).collect()
}

/// The games Vortex has mods for, from its folder `base`.
pub fn read_all(base: &Path) -> Result<Vec<Setup>> {
    let state = state(&base.join(STATE))?;
    let Some(games) = at(&state, &["persistent", "mods"]).and_then(Value::as_object) else { return Ok(Vec::new()) };
    Ok(games.iter().filter_map(|(game, mods)| setup(&state, base, game, mods.as_object()?)).collect())
}

/// The state, read from a copy of its database.
fn state(dir: &Path) -> Result<Value> {
    // (one at a time, always in the same place: Vortex's sign-in is in it, so a crash leaves nothing that isn't cleared)
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let copy = std::env::temp_dir().join("Stroma-Vortex-state");
    crate::files::missing_ok(std::fs::remove_dir_all(&copy)).map_err(io("clear", &copy))?;
    let read = copy_database(dir, &copy).and_then(|()| read_database(&copy, dir));
    if let Err(e) = crate::files::missing_ok(std::fs::remove_dir_all(&copy)) {
        log::warn!("{} couldn't be removed: {e}", copy.display());
    }
    read
}

fn copy_database(dir: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).map_err(io("create", to))?;
    for file in std::fs::read_dir(dir).map_err(io("read", dir))? {
        let file = file.map_err(io("read", dir))?;
        // (its lock, which a running Vortex holds, and its own log are of no use here)
        if file.file_name() != "LOCK" && !file.file_name().to_string_lossy().starts_with("LOG") {
            std::fs::copy(file.path(), to.join(file.file_name())).map_err(io("read", &file.path()))?;
        }
    }
    Ok(())
}

fn read_database(copy: &Path, dir: &Path) -> Result<Value> {
    use rusty_leveldb::{LdbIterator as _, Options, DB};
    let broken = |e: rusty_leveldb::Status| Error::Parse { path: dir.to_owned(), message: e.to_string() };
    let options = Options { create_if_missing: false, ..Options::default() };
    let mut db = DB::open(copy, options).map_err(broken)?;
    let mut entries = db.new_iter().map_err(broken)?;
    let mut state = Value::Object(Map::new());
    while let Some((key, value)) = entries.next() {
        let key = String::from_utf8_lossy(&key);
        // (only what is needed: the state also holds every page Vortex ever saw, and all about every download)
        let of_download = key.starts_with("persistent###downloads###files###")
            && ["###localPath", "###game"].iter().any(|k| key.ends_with(k));
        if of_download
            || ["persistent###mods###", "persistent###profiles###", "settings###"].iter().any(|k| key.starts_with(k))
        {
            if let Ok(value) = serde_json::from_slice(&value) {
                put(&mut state, key.split("###"), value);
            }
        }
    }
    Ok(state)
}

/// Puts `value` where `path` leads.
fn put<'a>(mut at: &mut Value, path: impl Iterator<Item = &'a str>, value: Value) {
    for name in path {
        if !at.is_object() {
            *at = Value::Object(Map::new());
        }
        let Some(inside) = at.as_object_mut() else { return };
        at = inside.entry(name.to_owned()).or_insert(Value::Null);
    }
    *at = value;
}

/// The value at `path`.
fn at<'a>(state: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(state, |at, name| at.get(name))
}

/// The text at `path`, when it isn't empty.
fn text(state: &Value, path: &[&str]) -> Option<String> {
    at(state, path)?.as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned)
}

/// A number, which Vortex keeps as text as often.
fn number(state: &Value, path: &[&str]) -> Option<u64> {
    let value = at(state, path)?;
    value.as_u64().or_else(|| value.as_str()?.trim().parse().ok()).filter(|&n| n > 0)
}

/// The archive the mod `m` of `game` was installed from, when it is still in Vortex's downloads.
fn archive(state: &Value, base: &Path, game: &str, m: &Value) -> Option<PathBuf> {
    let download = at(state, &["persistent", "downloads", "files", &text(m, &["archiveId"])?])?;
    // (a file of the downloads folder's, never a way out of it)
    let file = crate::files::FolderName::new(&text(download, &["localPath"])?).ok()?;
    let user = base.display().to_string();
    let all = text(state, &["settings", "downloads", "path"]).map_or_else(
        || base.join("downloads"),
        |path| base.join(path.replace("{USERDATA}", &user).replace("{userdata}", &user)),
    );
    // (one that fits several games lies in the first one's folder)
    let of = at(download, &["game"]).and_then(|g| g.as_str().or_else(|| g.get(0)?.as_str())).unwrap_or(game);
    let folder = crate::files::FolderName::new(of).ok()?;
    Some(all.join(folder).join(file)).filter(|f| f.is_absolute() && f.is_file())
}

/// The setup of `game`; none without a mod or a profile.
fn setup(state: &Value, base: &Path, game: &str, listed: &Map<String, Value>) -> Option<Setup> {
    let staging = text(state, &["settings", "mods", "installPath", game]).map_or_else(
        || base.join(game).join("mods"),
        |path| {
            let path = path
                .replace("{USERDATA}", &base.display().to_string())
                .replace("{userdata}", &base.display().to_string());
            PathBuf::from(path.replace("{GAME}", game).replace("{game}", game))
        },
    );
    let is_there = |(_, m): &(&String, &Value)| {
        // (a collection's own entry is a list, not files)
        text(m, &["state"]).is_none_or(|s| s == "installed") && text(m, &["type"]).is_none_or(|t| t != "collection")
    };
    let mut found: Vec<(&String, &Value)> = listed.iter().filter(is_there).collect();
    found.sort_by_key(|(id, m)| (text(m, &["attributes", "installTime"]).unwrap_or_default(), id.to_lowercase()));
    let mods: Vec<OtherMod> = found
        .iter()
        .filter_map(|(id, m)| {
            let folder = text(m, &["installationPath"]).unwrap_or_else(|| (*id).clone());
            // (a folder of the staging folder's, never a way out of it)
            let dir = staging.join(crate::files::FolderName::new(&folder).ok()?);
            dir.is_dir().then(|| other_mod(id, m, &folder, dir, archive(state, base, game, m)))
        })
        .collect();
    let there: HashSet<&str> = mods.iter().map(|m| m.id.as_str()).collect();
    let (found, gone): (Vec<_>, Vec<_>) = found.into_iter().partition(|(id, _)| there.contains(id.as_str()));
    let order = in_order(&found);
    let all = at(state, &["persistent", "profiles"]).and_then(Value::as_object);
    let of_game = all.into_iter().flatten().filter(|(_, p)| text(p, &["gameId"]).as_deref() == Some(game));
    let active = text(state, &["settings", "profiles", "lastActiveProfile", game]);
    let (mut profiles, mut main): (Vec<OtherProfile>, _) = (Vec::new(), None);
    for (id, profile) in of_game {
        let named = text(profile, &["name"]).unwrap_or_else(|| "Default".into());
        // (they are told apart by id there: two may have one name)
        let (mut name, mut n) = (named.clone(), 2);
        while profiles.iter().any(|p| crate::files::same_name(&p.name, &name)) {
            name = format!("{named} ({n})");
            n += 1;
        }
        let on = |m: &str| at(profile, &["modState", m, "enabled"]).and_then(Value::as_bool).unwrap_or(false);
        let gone = gone.iter().filter(|(id, _)| on(id)).map(|(id, _)| (*id).clone()).collect();
        let lines = order.iter().map(|m| Line::Mod((*m).to_owned(), on(m))).collect();
        if active.as_ref() == Some(id) {
            main = Some(name.clone());
        }
        // (a folder's name, never a way out of it)
        let own = crate::files::FolderName::new(id).ok();
        let plugin_list = own.map(|id| base.join(game).join("profiles").join(id).join("plugins.txt"));
        profiles.push(OtherProfile {
            name,
            lines,
            gone,
            plugin_list,
            dir: None,
            own_settings: false,
            own_saves: false,
        });
    }
    (!mods.is_empty() && !profiles.is_empty()).then(|| Setup {
        at: SetupRef { manager: Manager::Vortex, dir: base.to_owned(), game: game.to_owned() },
        name: "Vortex".into(),
        game_folder: text(state, &["settings", "gameMode", "discovered", game, "path"]).map(PathBuf::from),
        mods,
        profiles,
        programs: OtherPrograms::default(),
        main,
    })
}

/// A mod, by the name Vortex shows, or its page's; else its folder's without what Nexus Mods adds.
fn other_mod(id: &str, m: &Value, folder: &str, dir: PathBuf, archive: Option<PathBuf>) -> OtherMod {
    let attribute = |name: &str| text(m, &["attributes", name]);
    let from_folder =
        || mod_name(Path::new(&format!("{folder}.zip")), None).map_or_else(|_| folder.into(), |n| n.to_string());
    let from_nexus = attribute("source").is_none_or(|s| s == "nexus");
    let choices = at(m, &["attributes", "installerChoices"]).cloned();
    let choices = choices.and_then(|c| serde_json::from_value::<Choices>(c).ok()).and_then(|c| c.answers());
    let info = ModInfo {
        source: archive.map(|a| a.display().to_string()),
        fomod: choices.unwrap_or_default(),
        version: attribute("version"),
        author: attribute("author"),
        description: attribute("shortDescription"),
        nexus_id: number(m, &["attributes", "modId"]).filter(|_| from_nexus),
        nexus_file_id: number(m, &["attributes", "fileId"]).filter(|_| from_nexus),
        notes: attribute("notes"),
        ..ModInfo::default()
    };
    let name = attribute("customFileName").or_else(|| attribute("modName")).unwrap_or_else(from_folder);
    OtherMod { id: id.to_owned(), name, dir, info }
}

/// The mods' ids in the order that has the winner last: as installed, but for what their rules say. Rules that go round
/// in a circle can't all hold: the mod installed first of those left goes first then.
fn in_order<'a>(mods: &[(&'a String, &Value)]) -> Vec<&'a str> {
    // (each mod's place, and the places of those that go before it)
    let mut before: BTreeMap<usize, HashSet<usize>> = (0..mods.len()).map(|n| (n, HashSet::new())).collect();
    for (n, (_, m)) in mods.iter().enumerate() {
        for rule in at(m, &["rules"]).and_then(Value::as_array).into_iter().flatten() {
            let Some(reference) = rule.get("reference") else { continue };
            for other in (0..mods.len()).filter(|&o| o != n && is_meant(reference, mods[o])) {
                let pair = match text(rule, &["type"]).as_deref() {
                    Some("after") => (n, other),
                    Some("before") => (other, n),
                    _ => continue,
                };
                before.entry(pair.0).or_default().insert(pair.1);
            }
        }
    }
    let mut order = Vec::with_capacity(mods.len());
    while let Some(next) =
        before.iter().find(|(_, b)| b.is_empty()).or_else(|| before.first_key_value()).map(|(n, _)| *n)
    {
        before.remove(&next);
        for others in before.values_mut() {
            others.remove(&next);
        }
        order.push(mods[next].0.as_str());
    }
    order
}

/// Whether a rule's `reference` means the mod: by its id, its archive's MD5, or its file's name.
fn is_meant(reference: &Value, (id, m): (&String, &Value)) -> bool {
    let by = |key: &str| text(reference, &[key]);
    let is = |wanted: Option<String>, names: &[&str]| {
        wanted.is_some_and(|w| names.iter().any(|n| text(m, &["attributes", n]).as_ref() == Some(&w)))
    };
    match by("id").or_else(|| by("idHint")) {
        Some(wanted) if wanted == *id => true,
        Some(_) if by("id").is_some() => false,
        _ => {
            is(by("fileMD5"), &["fileMD5"])
                || is(by("logicalFileName"), &["logicalFileName"])
                || is(by("fileExpression"), &["fileName", "logicalFileName", "name"])
        }
    }
}

/// The files Vortex put into the game's `folder` ([`crate::files::name_key`] of each path in it), with the lists it keeps
/// of them there (`vortex.deployment.*.json`); none after its Purge Mods, which leaves its lists empty.
pub fn deployed(folder: &Path) -> HashSet<String> {
    let mut all = HashSet::new();
    let inside = crate::files::subfolders(folder).unwrap_or_default();
    for place in std::iter::once("").chain(inside.iter().map(String::as_str)) {
        for file in std::fs::read_dir(folder.join(place)).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().to_lowercase();
            if !(name.starts_with("vortex.deployment.") && name.ends_with("json")) {
                continue;
            }
            let list: Value =
                serde_json::from_slice(&std::fs::read(file.path()).unwrap_or_default()).unwrap_or_default();
            let files = at(&list, &["files"]).and_then(Value::as_array).cloned().unwrap_or_default();
            if files.is_empty() {
                continue;
            }
            let key = |path: PathBuf| crate::files::name_key(&path.display().to_string().replace('/', "\\"));
            all.insert(key(Path::new(place).join(&name)));
            for f in files {
                let Some(path) = text(&f, &["relPath"]) else { continue };
                all.insert(key(Path::new(place).join(text(&f, &["target"]).unwrap_or_default()).join(path)));
            }
        }
    }
    all
}

/// Whether Vortex's mods are in the game's `folder`.
pub fn is_deployed(folder: &Path) -> bool {
    !deployed(folder).is_empty()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A Vortex folder `base` with three mods of Cyberpunk 2077 in `staging`, and a game without any.
    pub(crate) fn write_state(base: &Path, staging: &Path) {
        let files = [
            ("Rain-9-1/archive/pc/mod/rain.archive", ""),
            ("Roads-107-1-2-1600000000/archive/pc/mod/roads.archive", ""),
            ("Roads-107-1-2-1600000000/__folder_managed_by_vortex", "{}"),
            ("Patch-12-1-0-1600000001/r6/tweaks/a.yaml", ""),
        ];
        crate::testing::files(staging, &files);
        crate::testing::files(base, &[("downloads/cyberpunk2077/Rain-9-1.zip", "")]);
        std::fs::create_dir_all(base).unwrap();
        let options = rusty_leveldb::Options { create_if_missing: true, ..rusty_leveldb::Options::default() };
        let mut db = rusty_leveldb::DB::open(base.join(STATE), options).unwrap();
        let mods = "persistent###mods###cyberpunk2077";
        let staging = serde_json::to_string(&staging.display().to_string()).unwrap();
        let state = [
            ("settings###mods###installPath###cyberpunk2077".to_owned(), staging.as_str()),
            ("settings###gameMode###discovered###cyberpunk2077###path".into(), r#""C:\\Games\\Night City""#),
            ("settings###profiles###lastActiveProfile###cyberpunk2077".into(), r#""bbb""#),
            ("persistent###mods###skyrimse".into(), "{}"),
            (format!("{mods}###Roads-107-1-2-1600000000###attributes###customFileName"), r#""My Roads""#),
            (format!("{mods}###Roads-107-1-2-1600000000###attributes###modId"), "107"),
            (format!("{mods}###Roads-107-1-2-1600000000###attributes###version"), r#""1.2""#),
            (format!("{mods}###Roads-107-1-2-1600000000###attributes###installTime"), r#""2025-01-01T00:00:00Z""#),
            (format!("{mods}###Rain-9-1###attributes###modName"), r#""Cool Rain""#),
            (format!("{mods}###Rain-9-1###attributes###fileMD5"), r#""abc""#),
            (format!("{mods}###Rain-9-1###attributes###installTime"), r#""2025-02-01T00:00:00Z""#),
            (format!("{mods}###Rain-9-1###state"), r#""installed""#),
            (format!("{mods}###Rain-9-1###archiveId"), r#""dl1""#),
            ("persistent###downloads###files###dl1###localPath".into(), r#""Rain-9-1.zip""#),
            ("persistent###downloads###files###dl1###game".into(), r#"["cyberpunk2077"]"#),
            (format!("{mods}###Patch-12-1-0-1600000001###archiveId"), r#""dl2""#),
            ("persistent###downloads###files###dl2###localPath".into(), r#""..\\..\\state.v2""#),
            (
                // (each value on its own, as Vortex splits a tree of them; a list stays whole)
                format!("{mods}###Rain-9-1###attributes###installerChoices###options"),
                r#"[{"name":"Main","groups":[{"name":"Look","choices":[{"name":"Dark","idx":1}]}]}]"#,
            ),
            (format!("{mods}###Rain-9-1###attributes###installerChoices###type"), r#""fomod""#),
            (
                format!("{mods}###Roads-107-1-2-1600000000###rules"),
                r#"[{"type":"after","reference":{"fileMD5":"abc"}}]"#,
            ),
            (format!("{mods}###Patch-12-1-0-1600000001###installationPath"), r#""Patch-12-1-0-1600000001""#),
            (format!("{mods}###Patch-12-1-0-1600000001###attributes###installTime"), r#""2025-03-01T00:00:00Z""#),
            (format!("{mods}###Lost-5###state"), r#""installed""#),
            (format!("{mods}###List###type"), r#""collection""#),
            (format!("{mods}###Outside###installationPath"), r#""..\\Vortex""#),
            ("persistent###profiles###aaa###gameId".into(), r#""cyberpunk2077""#),
            ("persistent###profiles###aaa###name".into(), r#""Default""#),
            ("persistent###profiles###aaa###modState###Roads-107-1-2-1600000000###enabled".into(), "true"),
            ("persistent###profiles###aaa###modState###Patch-12-1-0-1600000001###enabled".into(), "true"),
            ("persistent###profiles###aaa###modState###Lost-5###enabled".into(), "true"),
            ("persistent###profiles###bbb###gameId".into(), r#""cyberpunk2077""#),
            ("persistent###profiles###bbb###name".into(), r#""Default""#),
            ("persistent###profiles###bbb###modState###Rain-9-1###enabled".into(), "true"),
            ("persistent###profiles###ccc###gameId".into(), r#""skyrimse""#),
        ];
        for (key, value) in state {
            db.put(key.as_bytes(), value.as_bytes()).unwrap();
        }
        db.flush().unwrap();
    }

    #[test]
    fn rules_in_a_circle_still_give_an_order() {
        let mods = serde_json::json!({
            "a": { "rules": [{ "type": "after", "reference": { "id": "b" } }] },
            "b": { "rules": [{ "type": "after", "reference": { "id": "a" } }] },
            "c": { "rules": [{ "type": "before", "reference": { "id": "a" } }, { "type": "requires", "reference": { "id": "b" } }] },
        });
        let mods: Vec<_> = mods.as_object().unwrap().iter().collect();
        assert_eq!(in_order(&mods), ["c", "a", "b"]);
    }

    #[test]
    fn vortexs_mods_in_the_games_folder_are_seen_until_they_are_purged() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!is_deployed(tmp.path()));
        let list = "Data/vortex.deployment.json";
        crate::testing::files(tmp.path(), &[(list, r#"{"files":[{"relPath":"a.esp","source":"A"}]}"#)]);
        assert!(is_deployed(tmp.path()));
        crate::testing::files(tmp.path(), &[(list, r#"{"files":[]}"#)]);
        assert!(!is_deployed(tmp.path()));
    }
}
