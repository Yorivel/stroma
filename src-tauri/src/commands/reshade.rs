//! `ReShade` (reshade/): installing and updating it, a profile's presets, and the effects they need.

use super::game_check::open_at;
use super::launch::reveal_all;
use super::mod_list::{alone, change_files, change_mods, GameView};
use super::*;
use crate::files;
use crate::library::load_order::EntryRef;
use crate::reshade::{self, ini::Ini, place, presets, shaders, site, Build, InMod};
use crate::tools::Tools;
use tauri::Manager as _;

/// A game's `ReShade`, for its page and for installing it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReShadeView {
    /// The one Stroma installed.
    installed: Option<Installed>,
    /// The newest version, as far as it is known, and why it couldn't be asked for.
    newest: Option<String>,
    failed: Option<String>,
    /// Why Stroma can't install it for this game.
    problem: Option<String>,
    /// The game's anti-cheat, which may ban for it.
    anti_cheat: Option<String>,
    /// A mod that is on has an add-on, which only that build loads.
    needs_addon: bool,
    /// Other mods that are on and have a `ReShade` too.
    others: Vec<String>,
    /// The one in the game's own folder that gets in the way of Stroma's.
    in_game: Option<reshade::InGame>,
    /// The profile's presets, and those of its mods.
    presets: Vec<presets::Preset>,
    /// What opens it in the game: a key's Windows code, then whether Ctrl, Shift and Alt go with it.
    key: Vec<u32>,
}

/// The `ReShade` Stroma installed.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    name: String,
    version: String,
    build: Build,
    /// There is a newer version.
    behind: bool,
    /// Its banner is hidden.
    banner_hidden: bool,
}

/// Where a game's `ReShade` goes: the one installed, else where the setup's list `games` puts it.
fn placed(managed: &ManagedGame, folder: &std::path::Path, games: &Ini) -> Result<std::result::Result<InMod, String>> {
    if let Some((_, its)) = reshade::of(&managed.setup)? {
        return Ok(Ok(its));
    }
    let Some(plugin) = managed.plugin() else { return Ok(Err("Stroma doesn't know this game.".to_owned())) };
    let place = place::find(folder, plugin.game().exe, games);
    Ok(place.map(|place| InMod { file: place.file, build: Build::Standard }))
}

/// How `game`'s `ReShade` stands in a profile; `again`: reshade.me is asked now, not once a day.
#[tauri::command]
pub async fn reshade_view(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    again: bool,
) -> Answer<ReShadeView> {
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    let tools = app.state::<Tools>();
    let (newest, failed) = match tools.reshade_newest(again).await {
        Ok(newest) => (Some(newest), None),
        Err(e) => (tools.reshade_known(), Some(e.to_string())),
    };
    let (games, unread) = match tools.reshade_games().await {
        Ok(games) => (games, None),
        Err(e) => (Ini::default(), Some(e.to_string())),
    };
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || -> Result<ReShadeView> {
        let _turn = alone(&managed.id.to_string());
        let (order, _) = managed.load_order()?;
        let (index, layers) = crate::session::compile(&managed.setup, &order, &folder, managed.plugin())?;
        let ours = reshade::of(&managed.setup)?;
        let (place, problem) = match placed(&managed, &folder, &games)? {
            Ok(place) => (Some(place), None),
            Err(why) => (None, Some(why)),
        };
        let beside = place.as_ref().map_or_default(InMod::beside).to_owned();
        let profile_dir = managed.setup.profile_dir(managed.profile());
        let its = presets::Presets { profile: &profile_dir, beside: &beside, mods: (&index, &layers) };
        // (what the profile starts with shows already before the first launch)
        let is_on = |name: &FolderName| layers.iter().any(|layer| crate::session::owner(layer) == name.as_str());
        if let Some((name, _)) = ours.as_ref().filter(|(name, _)| is_on(name)) {
            if !crate::running::is_running(&managed.id.to_string()) {
                its.settle(name.as_str())?;
            }
        }
        let addon = |file: &stroma_vfs::Provided| {
            let (folder, name) = file.path.rsplit_once('\\').unwrap_or(("", &file.path));
            let end = name.rsplit_once('.').map_or("", |(_, end)| end).to_lowercase();
            files::same_name(folder, &beside) && matches!(end.as_str(), "addon" | "addon32" | "addon64")
        };
        let needs_addon = index.files().any(addon);
        let installed = ours.as_ref().map(|(name, its)| {
            let version = managed.setup.mod_info(name).version.unwrap_or_default();
            Installed {
                behind: newest.as_deref().is_some_and(|new| site::numbers(new) > site::numbers(&version)),
                banner_hidden: managed.setup.mods_dir().join(name).join(its.with(reshade::BANNER_OFF)).is_file(),
                name: name.to_string(),
                build: its.build,
                version,
            }
        });
        let name = ours.as_ref().map(|(name, _)| name.as_str());
        let risk = apps.iter().find(|app| app.folder == folder);
        Ok(ReShadeView {
            needs_addon,
            others: reshade::others(&layers, name, &beside),
            in_game: place.zip(managed.plugin()).and_then(|(place, plugin)| {
                let dll = ours.as_ref().map(|(name, its)| managed.setup.mods_dir().join(name).join(&its.file));
                reshade::in_game(&folder, plugin.game().exe, &place, dll.as_deref())
            }),
            // (without the list no exe can be judged: that is no problem of the game's)
            problem: if installed.is_some() { None } else { unread.or(problem) },
            anti_cheat: risk.and_then(|app| crate::anticheat::risk(app.app_id, &folder)).map(|risk| risk.what),
            presets: its.list()?,
            key: its.key(),
            installed,
            newest,
            failed,
        })
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// The newest version, and the games whose `ReShade` is older, by their ids. Asks reshade.me only when a game has one.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outdated {
    newest: String,
    games: Vec<String>,
}

/// Which of `games` (ids) have a `ReShade` older than the newest one ([`Outdated`]); None: none of them has one.
/// `again`: reshade.me is asked now, not once a day.
#[tauri::command]
pub async fn outdated_reshades(
    app: tauri::AppHandle,
    state: State<'_>,
    games: Vec<String>,
    again: bool,
) -> Answer<Option<Outdated>> {
    let data = answer(state.user_data())?.clone();
    let have = tauri::async_runtime::spawn_blocking(move || -> Vec<(String, String)> {
        let version = |game: &String| -> Option<String> {
            let setup = ManagedGame::open(&data, game).ok()?.setup;
            let (name, _) = reshade::of(&setup).ok()??;
            setup.mod_info(&name).version
        };
        games.into_iter().filter_map(|game| Some((version(&game)?, game))).collect()
    });
    let have = have.await.map_err(|e| e.to_string())?;
    if have.is_empty() {
        return Ok(None);
    }
    let newest = answer(app.state::<Tools>().reshade_newest(again).await)?;
    let old = have.into_iter().filter(|(version, _)| site::numbers(version) < site::numbers(&newest));
    Ok(Some(Outdated { games: old.map(|(_, game)| game).collect(), newest }))
}

/// Installs the newest `ReShade` as a mod, on in the profile and above an entry of its list (none: at the end).
#[tauri::command]
pub async fn install_reshade(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    build: Build,
    hide_banner: bool,
    above: Option<EntryRef>,
) -> Answer<GameView> {
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    answer(managed.setup.may_change_list(managed.profile()))?;
    let tools = app.state::<Tools>();
    let games = answer(tools.reshade_games().await)?;
    let exe = answer(
        managed
            .plugin()
            .map(|plugin| plugin.game().exe)
            .ok_or_else(|| Error::refused("game", managed.name.as_str(), "Stroma doesn't know it")),
    )?;
    let place =
        answer(place::find(&folder, exe, &games).map_err(|why| Error::refused("ReShade", managed.name.as_str(), why)))?;
    let version = answer(tools.reshade_newest(false).await)?;
    let dll = answer(tools.reshade_dll(&app, &version, build, place.is_64).await)?;
    let made = crate::desktop::exe_copyright(&folder.join(exe)).and_then(|text| place::newest_year(&text));
    let settings = place::first_settings(&place::known(&games, exe), made);
    in_background(app.clone(), move |state| {
        change_files(state, &game, profile.as_deref(), |g| {
            g.setup.may_change_list(g.profile())?;
            if let Some((name, _)) = reshade::of(&g.setup)? {
                return Err(Error::exists("mod", name));
            }
            let new = reshade::New {
                its: InMod { file: place.file.clone(), build },
                version: &version,
                dll: &dll,
                settings: &settings,
                banner_off: hide_banner.then(|| reshade::banner_off(place.is_64)),
            };
            let name = reshade::install(&g.setup, &new)?;
            let (mut order, _) = g.load_order()?;
            order.set_enabled(name.as_str(), true)?;
            if above.is_some() {
                order.move_entries(&[EntryRef { name: name.to_string(), separator: false }], above.as_ref())?;
            }
            g.save_load_order(&order)
        })
    })
    .await
}

/// Runs `change`, which waits for files, away from the threads that serve the network.
async fn in_background(
    app: tauri::AppHandle,
    change: impl FnOnce(&AppState) -> Answer<GameView> + Send + 'static,
) -> Answer<GameView> {
    tauri::async_runtime::spawn_blocking(move || change(&app.state::<AppState>())).await.map_err(|e| e.to_string())?
}

/// Puts the newest `ReShade` in the place of the one the game has; `build`: the other one from now on.
#[tauri::command]
pub async fn update_reshade(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    build: Option<Build>,
) -> Answer<GameView> {
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    let (name, its) = answer(its_mod(&managed))?;
    let is_64 = answer(is_64(&managed, &folder, &name, &its))?;
    let tools = app.state::<Tools>();
    let build = build.unwrap_or(its.build);
    let version = answer(tools.reshade_newest(false).await)?;
    let dll = answer(tools.reshade_dll(&app, &version, build, is_64).await)?;
    in_background(app.clone(), move |state| {
        change_mods(state, &game, profile.as_deref(), &[name.as_str()], |g| {
            reshade::replace(&g.setup, &name, &dll, &version, build)?;
            // (a newer ReShade may need the newer add-on, which this Stroma has)
            if g.setup.mods_dir().join(&name).join(its.with(reshade::BANNER_OFF)).is_file() {
                reshade::hide_banner(&g.setup, &name, &its, Some(reshade::banner_off(is_64)))?;
            }
            Ok(())
        })
    })
    .await
}

/// The mod with the game's `ReShade`.
fn its_mod(managed: &ManagedGame) -> Result<(FolderName, InMod)> {
    reshade::of(&managed.setup)?.ok_or_else(|| Error::not_found("mod", "ReShade"))
}

/// Whether the DLL in its mod is the 64-bit one.
fn is_64(managed: &ManagedGame, folder: &std::path::Path, name: &FolderName, its: &InMod) -> Result<bool> {
    use stroma_vfs::launch::Machine;
    let dll = managed.setup.mods_dir().join(name).join(&its.file);
    // (it is gone: the game's exe says the same)
    let exe = || Machine::of_exe(&folder.join(managed.plugin()?.game().exe)).ok();
    let machine = Machine::of_exe(&dll).ok().or_else(exe);
    machine.map(|machine| machine == Machine::X64).ok_or_else(|| {
        Error::refused("ReShade", managed.name.as_str(), "its DLL is gone, and the game's program can't be read")
    })
}

/// Hides what `ReShade` shows at the game's start, or shows it again.
#[tauri::command(async)]
pub fn hide_reshade_banner(state: State, game: String, profile: Option<String>, hide: bool) -> Answer<GameView> {
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    let (name, its) = answer(its_mod(&managed))?;
    change_mods(&state, &game, profile.as_deref(), &[name.as_str()], |g| {
        let is_64 = is_64(g, &folder, &name, &its)?;
        reshade::hide_banner(&g.setup, &name, &its, hide.then(|| reshade::banner_off(is_64)))
    })
}

/// What can be done with a preset.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresetAction {
    /// `ReShade` uses it.
    Use,
    /// The one its mod has now takes its place.
    TakeNewer,
    /// It gets this name.
    Rename(String),
    /// Explorer shows its file.
    Reveal,
}

/// Does `work` with the presets of the profile of `managed`, whose game is in `folder`.
fn with_presets<T>(
    managed: &ManagedGame,
    folder: &std::path::Path,
    its: &InMod,
    work: impl FnOnce(&presets::Presets<'_>) -> Result<T>,
) -> Result<T> {
    let (order, _) = managed.load_order()?;
    let (index, layers) = crate::session::compile(&managed.setup, &order, folder, managed.plugin())?;
    let profile = managed.setup.profile_dir(managed.profile());
    work(&presets::Presets { profile: &profile, beside: its.beside(), mods: (&index, &layers) })
}

/// Changes the presets of the profile, which the game must not be using: `ReShade` writes its settings as the game ends.
async fn change_presets<T: Send + 'static>(
    state: &AppState,
    game: &str,
    profile: Option<&str>,
    work: impl FnOnce(&presets::Presets<'_>, &str) -> Result<T> + Send + 'static,
) -> Answer<T> {
    let (managed, folder) = answer(open_at(state, game, profile))?;
    let done = tauri::async_runtime::spawn_blocking(move || {
        let id = managed.id.to_string();
        let _turn = alone(&id);
        if crate::running::is_running(&id) {
            return Err(Error::refused("presets", managed.name.as_str(), "it is running: use ReShade in the game"));
        }
        let (name, its) = its_mod(&managed)?;
        with_presets(&managed, &folder, &its, |presets| work(presets, name.as_str()))
    });
    answer(done.await.map_err(|e| e.to_string())?)
}

/// Does `action` with the profile's preset at `path`; answers with its path then.
#[tauri::command]
pub async fn reshade_preset(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    path: String,
    action: PresetAction,
) -> Answer<String> {
    if action == PresetAction::Reveal {
        let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
        let (_, its) = answer(its_mod(&managed))?;
        let file = answer(with_presets(&managed, &folder, &its, |presets| presets.file(&path)))?;
        return reveal_all(vec![file]).await.map(|()| path);
    }
    change_presets(&state, &game, profile.as_deref(), move |presets, reshade| match &action {
        PresetAction::Use => presets.pick(&path, reshade),
        PresetAction::TakeNewer => presets.take_newer(&path).map(|()| path),
        PresetAction::Rename(to) => presets.rename(&path, &FolderName::new(to)?, reshade),
        PresetAction::Reveal => Ok(path),
    })
    .await
}

/// What came of something done to several: those it was done to, and those it couldn't be, each with why.
#[derive(Debug, Serialize)]
pub struct Several {
    done: Vec<String>,
    failed: Vec<(String, String)>,
}

fn each(all: Vec<String>, mut work: impl FnMut(&str) -> Result<String>) -> Several {
    let mut several = Several { done: Vec::new(), failed: Vec::new() };
    for one in all {
        match work(&one) {
            Ok(path) => several.done.push(path),
            Err(e) => several.failed.push((one, e.to_string())),
        }
    }
    several
}

/// Deletes the profile's own presets at `paths`, to the Recycle Bin. Where that refuses one, the user is asked and this is called again:
/// those that are gone by then count as deleted.
#[tauri::command]
pub async fn delete_reshade_presets(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    paths: Vec<String>,
) -> Answer<()> {
    change_presets(&state, &game, profile.as_deref(), move |presets, _| {
        paths.iter().try_for_each(|path| presets.delete(path))
    })
    .await
}

/// "Add Preset...": Windows' file picker for presets.
#[tauri::command]
pub async fn pick_reshade_presets(window: tauri::WebviewWindow) -> Answer<Vec<std::path::PathBuf>> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let types = ("ReShade Presets", ["ini"].as_slice());
    tauri::async_runtime::spawn_blocking(move || crate::desktop::pick_files(hwnd, "Add Presets", types, "&Add"))
        .await
        .map_err(|e| e.to_string())
}

/// Copies the presets at `paths` on the PC into the profile.
#[tauri::command]
pub async fn add_reshade_presets(
    state: State<'_>,
    game: String,
    profile: Option<String>,
    paths: Vec<String>,
) -> Answer<Several> {
    change_presets(&state, &game, profile.as_deref(), move |presets, _| {
        Ok(each(paths, |path| presets.add(std::path::Path::new(path))))
    })
    .await
}

/// A collection of effects on offer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    name: String,
    about: String,
    /// The game has it.
    is_in: bool,
}

/// The collections of effects there are for `ReShade`, and which of them the game has.
#[tauri::command]
pub async fn reshade_collections(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
) -> Answer<Vec<Collection>> {
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    let (name, its) = answer(its_mod(&managed))?;
    let all = answer(app.state::<Tools>().reshade_effects().await)?;
    let there = tauri::async_runtime::spawn_blocking(move || effect_files(&managed, &folder, &name, &its));
    let there = answer(there.await.map_err(|e| e.to_string())?)?;
    let one = |one: shaders::Package| Collection { is_in: one.is_in(&there), name: one.name, about: one.about };
    Ok(all.into_iter().map(one).collect())
}

/// The files for effects that the game has or that the mod `name` holds, which may be off ([`shaders::in_shaders`]).
fn effect_files(
    managed: &ManagedGame,
    folder: &std::path::Path,
    name: &FolderName,
    its: &InMod,
) -> Result<std::collections::BTreeSet<String>> {
    let (order, _) = managed.load_order()?;
    let (index, _) = crate::session::compile(&managed.setup, &order, folder, managed.plugin())?;
    let dir = managed.setup.mods_dir().join(name);
    let own = files::files_in(&dir)?;
    let own = own
        .iter()
        .filter_map(|(file, _)| shaders::in_shaders(its.beside(), &file.strip_prefix(&dir).ok()?.to_string_lossy()));
    Ok(index.files().filter_map(|file| shaders::in_shaders(its.beside(), &file.path)).chain(own).collect())
}

/// Which effects to get.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Wanted {
    /// What the setup would: its usual collections.
    Usual,
    /// These collections.
    Collections(Vec<String>),
    /// The collections that have these effects.
    Effects(Vec<String>),
}

/// What came of getting effects.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Got {
    /// The collections that are in now.
    put_in: Vec<String>,
    /// Those that couldn't be got, each with why.
    failed: Vec<(String, String)>,
    /// The effects that no collection has.
    unknown: Vec<String>,
}

/// Gets the `wanted` collections that the game doesn't have, and puts them into `ReShade`'s mod.
#[tauri::command]
pub async fn get_reshade_effects(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    wanted: Wanted,
) -> Answer<Got> {
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    let (name, its) = answer(its_mod(&managed))?;
    let (setup, again, again_in) = (managed.setup.clone(), managed.clone(), folder.clone());
    let (its_name, place) = (name.clone(), its.clone());
    let tools = app.state::<Tools>();
    let all = answer(tools.reshade_effects().await)?;
    let there = tauri::async_runtime::spawn_blocking(move || effect_files(&managed, &folder, &name, &place));
    let mut there = answer(there.await.map_err(|e| e.to_string())?)?;
    let (chosen, effects) = match wanted {
        Wanted::Usual => (all.iter().filter(|one| one.is_usual && !one.is_in(&there)).collect(), Vec::new()),
        Wanted::Collections(names) => (all.iter().filter(|one| names.contains(&one.name)).collect(), Vec::new()),
        Wanted::Effects(effects) => (Vec::new(), effects),
    };
    let (get, unknown) = shaders::for_effects(&all, chosen, &effects, &there);
    let mut done = Got { unknown, ..Got::default() };
    for package in get {
        let name = package.name.clone();
        let put = match tools.reshade_package(&app, package).await {
            Ok(bytes) => {
                let (app, game, profile, package) = (app.clone(), game.clone(), profile.clone(), package.clone());
                let (into, mut had) = (setup.clone(), std::mem::take(&mut there));
                let put = tauri::async_runtime::spawn_blocking(move || {
                    let mut put = Ok(0);
                    let state = app.state::<AppState>();
                    let changed = change_files(&state, &game, profile.as_deref(), |_| {
                        let (name, its) = its_mod(&state.game_on(&game, profile.as_deref())?)?;
                        let dir = into.mods_dir().join(&name).join(its.beside());
                        put = shaders::unpack(&bytes, &package, &dir, &mut had);
                        Ok(())
                    });
                    (changed.and(put.map_err(|e| e.to_string())), had)
                });
                let (put, had) = put.await.map_err(|e| e.to_string())?;
                there = had;
                put
            }
            Err(e) => answer(Err(e)),
        };
        match put {
            Ok(files) => {
                log::info!("ReShade: {files} file(s) of {name} are in");
                done.put_in.push(name);
            }
            Err(why) => done.failed.push((name, why)),
        }
    }
    if !done.put_in.is_empty() && !crate::running::is_running(&again.id.to_string()) {
        let looked = tauri::async_runtime::spawn_blocking(move || {
            let _turn = alone(&again.id.to_string());
            with_presets(&again, &again_in, &its, |presets| presets.find_all_effects(&its_name))
        });
        answer(looked.await.map_err(|e| e.to_string())?)?;
    }
    Ok(done)
}
