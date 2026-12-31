//! Downloads (#10).

use super::*;
use crate::games::fits::ByVersion;
use crate::library::install::Unpacker;
use crate::library::load_order::Place;
use crate::library::relations;
use std::collections::BTreeMap;

/// The Downloads view's contents: the game's downloads folder and the downloads in it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsView {
    /// The folder.
    pub folder: String,
    /// Whether the user chose it (else the game's own `Downloads\`).
    pub chosen: bool,
    pub downloads: Vec<crate::library::downloads::Download>,
}

fn downloads_view(data: &UserData, game: &ManagedGame) -> Result<DownloadsView> {
    let (dir, chosen) = game.downloads_dir(data);
    let downloads = crate::library::downloads::list(&dir, &game.setup)?;
    Ok(DownloadsView { folder: dir.display().to_string(), chosen, downloads })
}

/// The game's downloads.
#[tauri::command]
pub async fn downloads(state: State<'_>, game: String) -> Answer<DownloadsView> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        answer(ManagedGame::open(&data, &game).and_then(|g| downloads_view(&data, &g)))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Finds a game without a plugin on Nexus Mods by its store's name and keeps the answer in its `Game.toml`; answers its
/// name there (none: Nexus has no such game). A game that has one already isn't asked about.
#[tauri::command]
pub async fn nexus_find_game(state: State<'_>, nexus: NexusState<'_>, game: String) -> Answer<Option<String>> {
    let data = answer(state.user_data())?;
    let managed = answer(ManagedGame::open(data, &game))?;
    if let Some(domain) = managed.nexus_domain() {
        return Ok(Some(domain.to_owned()));
    }
    let apps = state.steam_apps(false);
    let app = apps.iter().find(|a| Some(a.app_id) == managed.steam_app_id());
    let name = app.map_or(managed.name.as_str(), |a| a.name.as_str());
    let Some(found) = answer(crate::nexus::games::find(nexus.client(), name).await)? else {
        log::info!("{}: Nexus Mods has no game named like {name}", managed.name);
        return Ok(None);
    };
    let domain = found.domain.clone();
    answer(state.held_for(data, &game, |g| g.set_nexus_game(found)))?;
    Ok(Some(domain))
}

/// The Nexus Mods pages of the game's downloads (`ids`): kept from earlier this run, or all asked again (`fresh`).
#[tauri::command]
pub async fn nexus_pages(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    ids: Vec<u64>,
    fresh: bool,
) -> Answer<Vec<crate::nexus::pages::Page>> {
    let managed = answer(state.game(&game))?;
    let Some(domain) = managed.nexus_domain() else { return Ok(Vec::new()) };
    answer(nexus.pages(domain, &ids, fresh).await)
}

/// The small picture of a mod's Nexus Mods page, kept once it was loaded (empty: it has none, or an adult one, which show
/// only with `adult`).
#[tauri::command]
pub async fn page_picture(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    id: u64,
    adult: bool,
) -> Answer<tauri::ipc::Response> {
    let managed = answer(state.game(&game))?;
    let Some(domain) = managed.nexus_domain() else { return Ok(tauri::ipc::Response::new(Vec::new())) };
    let folder = answer(state.user_data())?.cache().join("Nexus Mods").join("Pictures").join(domain);
    answer(nexus.page_picture(&folder, domain, id, adult).await).map(tauri::ipc::Response::new)
}

/// Copies what each installed mod's Nexus page lists as required into its `Mod.toml` (the pages read this run, else
/// asked of Nexus), for the mod list's warnings. Answers whether any changed (the mod list is then read again); a
/// page Nexus doesn't answer leaves what the mod had.
#[tauri::command]
pub async fn note_requirements(state: State<'_>, nexus: NexusState<'_>, game: String) -> Answer<bool> {
    let data = answer(state.user_data())?.clone();
    let name = game.clone();
    let (domain, mods) = answer(
        tauri::async_runtime::spawn_blocking(move || -> Result<_> {
            let g = ManagedGame::open(&data, &name)?;
            let mods: Vec<(String, u64, Vec<crate::library::mod_info::Requirement>)> = g
                .setup
                .mod_names()?
                .into_iter()
                .filter_map(|n| {
                    let info = g.setup.mod_info(&n);
                    Some((n.to_string(), info.nexus_id?, info.requirement))
                })
                .collect();
            Ok((g.nexus_domain().map(str::to_owned), mods))
        })
        .await
        .map_err(|e| e.to_string())?,
    )?;
    let Some(domain) = domain.filter(|_| !mods.is_empty()) else { return Ok(false) };
    let mut ids: Vec<u64> = mods.iter().map(|m| m.1).collect();
    ids.sort_unstable();
    ids.dedup();
    let pages = answer(nexus.pages(&domain, &ids, false).await)?;
    let changed: Vec<_> = mods
        .into_iter()
        .filter_map(|(name, id, had)| {
            let page = pages.iter().find(|p| p.mod_id == id)?;
            (page.requirements != had).then(|| (name, page.requirements.clone()))
        })
        .collect();
    if changed.is_empty() {
        return Ok(false);
    }
    log::info!("{game}: requirements changed for {} mod(s)", changed.len());
    let data = answer(state.user_data())?.clone();
    answer(
        tauri::async_runtime::spawn_blocking(move || -> Result<bool> {
            let g = ManagedGame::open(&data, &game)?;
            for (name, requirements) in changed {
                g.setup.edit_mod_info(&name, |info| info.requirement = requirements)?;
            }
            Ok(true)
        })
        .await
        .map_err(|e| e.to_string())?,
    )
}

/// The installed mods Stroma named after their files, each with the name its Nexus page gives it (its page's name,
/// and its file's when the page has more installed): for the rename list. Names the user gave are left out.
#[tauri::command]
pub async fn page_renames(state: State<'_>, nexus: NexusState<'_>, game: String) -> Answer<Vec<(String, String)>> {
    let data = answer(state.user_data())?.clone();
    let name = game.clone();
    let (domain, mut ids) = answer(
        tauri::async_runtime::spawn_blocking(move || -> Result<_> {
            let g = ManagedGame::open(&data, &name)?;
            let ids: Vec<u64> = g.setup.mod_names()?.iter().filter_map(|n| g.setup.mod_info(n).nexus_id).collect();
            Ok((g.nexus_domain().map(str::to_owned), ids))
        })
        .await
        .map_err(|e| e.to_string())?,
    )?;
    let Some(domain) = domain.filter(|_| !ids.is_empty()) else { return Ok(Vec::new()) };
    ids.sort_unstable();
    ids.dedup();
    let pages: BTreeMap<u64, String> =
        answer(nexus.pages(&domain, &ids, false).await)?.into_iter().map(|p| (p.mod_id, p.name)).collect();
    let data = answer(state.user_data())?.clone();
    answer(
        tauri::async_runtime::spawn_blocking(move || -> Result<_> {
            let g = ManagedGame::open(&data, &game)?;
            Ok(g.setup.page_renames(&pages)?.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect())
        })
        .await
        .map_err(|e| e.to_string())?,
    )
}

/// Ignores a requirement of a mod's (or warns about it again): its Nexus page goes into, or out of, the mod's
/// `ignored-requirements`.
#[tauri::command(async)]
pub fn ignore_requirement(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    nexus_id: u64,
    ignore: bool,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.setup.edit_mod_info(&name, |info| {
            info.ignored_requirements.retain(|&id| id != nexus_id);
            if ignore {
                info.ignored_requirements.push(nexus_id);
            }
        })
    })
}

/// Leaves out of a mod's warnings what its author says about the mod they call `other` (or warns about it again).
#[tauri::command(async)]
pub fn ignore_relation(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    other: String,
    ignore: bool,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.setup.edit_mod_info(&name, |info| {
            info.ignored_relations.retain(|one| !crate::files::same_name(one, &other));
            if ignore {
                info.ignored_relations.push(other);
            }
        })
    })
}

/// Choose Nexus Page...: which page of Nexus Mods a mod is from, and the file of it that is installed, when known.
#[tauri::command(async)]
pub fn set_nexus_page(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    nexus_id: u64,
    file_id: Option<u64>,
    version: Option<String>,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.setup.set_nexus_page(&name, nexus_id, file_id.map(|id| (id, version)))?;
        log::info!("{}: {name} is from page {nexus_id} on Nexus Mods, file {file_id:?}", g.name);
        Ok(())
    })
}

/// The whole description of a Nexus Mods page of the game (`BBCode`), for the mod window; the interface keeps it.
#[tauri::command]
pub async fn nexus_description(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_id: u64,
) -> Answer<Option<String>> {
    let managed = answer(state.game(&game))?;
    let Some(domain) = managed.nexus_domain() else { return Ok(None) };
    answer(crate::nexus::pages::description(nexus.client(), domain, mod_id).await)
}

/// A mod the signed-in account tracks on Nexus Mods (#47), and the installed mods from its page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedMod {
    mod_id: u64,
    /// The installed mods whose `Mod.toml` names this page (their folder names).
    installed: Vec<String>,
}

/// The game's mods the account tracks on Nexus Mods (the Downloads view's Tracked section, #47): read once a run, or
/// again when `fresh`. None: no one is signed in, or the game isn't on Nexus Mods.
#[tauri::command]
pub async fn nexus_tracked(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    fresh: bool,
) -> Answer<Option<Vec<TrackedMod>>> {
    let managed = answer(state.game(&game))?;
    let (Some(domain), setup) = (managed.nexus_domain(), &managed.setup) else { return Ok(None) };
    if nexus.view().account.is_none() {
        return Ok(None);
    }
    let tracked = answer(nexus.tracked(fresh).await)?;
    let pages: Vec<(String, Option<u64>)> =
        answer(setup.mod_names())?.into_iter().map(|n| (n.to_string(), setup.mod_info(&n).nexus_id)).collect();
    Ok(Some(
        tracked
            .into_iter()
            .filter(|t| t.domain_name == domain)
            .map(|t| TrackedMod {
                mod_id: t.mod_id,
                installed: pages.iter().filter(|(_, id)| *id == Some(t.mod_id)).map(|(n, _)| n.clone()).collect(),
            })
            .collect(),
    ))
}

/// The game's mods the account endorsed on Nexus Mods (their page ids; the mod list's marks, #47). None: no one is
/// signed in, or the game isn't on Nexus Mods.
#[tauri::command]
pub async fn nexus_endorsed(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    fresh: bool,
) -> Answer<Option<Vec<u64>>> {
    let managed = answer(state.game(&game))?;
    let Some(domain) = managed.nexus_domain() else { return Ok(None) };
    if nexus.view().account.is_none() {
        return Ok(None);
    }
    let found = answer(nexus.endorsements(fresh).await)?;
    Ok(Some(found.into_iter().filter(|e| e.domain_name == domain && e.endorsed()).map(|e| e.mod_id).collect()))
}

/// Endorses (`endorse`) a mod page of the game on Nexus Mods, or abstains; `version`: the installed mod's.
#[tauri::command]
pub async fn nexus_endorse(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_id: u64,
    version: Option<String>,
    endorse: bool,
) -> Answer<()> {
    let managed = answer(state.game(&game))?;
    let domain = answer(managed.nexus_domain().ok_or(Error::NotFound { what: "Nexus Mods game", name: game }))?;
    answer(nexus.endorse(domain, mod_id, version.as_deref(), endorse).await)
}

/// Tracks (`track`) or untracks a mod page of the game on Nexus Mods (#47).
#[tauri::command]
pub async fn nexus_track(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_id: u64,
    track: bool,
) -> Answer<()> {
    let managed = answer(state.game(&game))?;
    let domain = answer(managed.nexus_domain().ok_or(Error::NotFound { what: "Nexus Mods game", name: game }))?;
    answer(nexus.track(domain, mod_id, track).await)
}

/// Nexus Mods pages' files, by page, each newest first (a mod page's Changelog, the Nexus Mods tab's cards: one
/// request for many).
#[tauri::command]
pub async fn nexus_files(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_ids: Vec<u64>,
) -> Answer<HashMap<u64, Vec<crate::nexus::files::ModFile>>> {
    let Some(game_id) = answer(state.game(&game))?.nexus_game_id() else {
        return Ok(HashMap::new());
    };
    let mut found = answer(nexus.files(game_id, &mod_ids, false).await)?;
    for files in found.values_mut() {
        files.sort_by_key(|f| std::cmp::Reverse(f.date));
    }
    Ok(found)
}

/// Of the pages `mod_ids`, those whose files go by the game's version (SKSE, #116), each with its file for the installed
/// one. None: the page has none (yet).
#[tauri::command]
pub async fn fitting_files(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    mod_ids: Vec<u64>,
) -> Answer<BTreeMap<u64, Option<crate::nexus::files::ModFile>>> {
    let (managed, folder) = answer(super::game_check::open_at(&state, &game, None))?;
    let Some((by_version, game_id)) = ByVersion::of(managed.plugin(), &folder).zip(managed.nexus_game_id()) else {
        return Ok(BTreeMap::new());
    };
    let ids: Vec<u64> = mod_ids.into_iter().filter(|&id| by_version.covers(id)).collect();
    let fitting = |files: HashMap<u64, Vec<crate::nexus::files::ModFile>>| -> BTreeMap<_, _> {
        files.iter().map(|(&id, files)| (id, by_version.file(id, files).cloned())).collect()
    };
    let known = fitting(answer(nexus.files(game_id, &ids, false).await)?);
    if known.values().all(Option::is_some) {
        return Ok(known);
    }
    // (it may have come since the page was read)
    Ok(fitting(answer(nexus.files(game_id, &ids, true).await)?))
}

/// An installed file's update, by Nexus's files (`nexus/files.rs`): one for each of a page's files that is installed.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadUpdate {
    /// The download's key.
    pub key: String,
    /// The installed mod it was checked for, and what it does with its updates.
    pub mod_name: String,
    pub updates: Option<crate::library::mod_info::Updates>,
    /// The installed file it was checked for (none: it isn't known which one of the page it is).
    pub installed_file: Option<u64>,
    pub update: crate::nexus::files::Update,
    /// The update's file, or the one that could be it, when there is one.
    pub file: Option<crate::nexus::files::ModFile>,
    /// What the page says of the installed file.
    pub mine: Option<crate::nexus::files::ModFile>,
    /// The user answered about its files (its menu's Ask Again).
    pub answered: bool,
}

/// The updates of the installed mods with a Nexus Mods page (all asked of Nexus again when `fresh`). One whose file isn't
/// known is looked at by its version; `Unknown`: it can't be checked.
#[tauri::command]
pub async fn download_updates(
    state: State<'_>,
    nexus: NexusState<'_>,
    game: String,
    fresh: bool,
) -> Answer<Vec<DownloadUpdate>> {
    use crate::nexus::files::{file_of_version, update_by_version, update_of_merged, Update};
    if let Err(e) = identify_files(&state, &nexus, &game).await {
        log::warn!("{game}: mods' Nexus files not looked up: {e}");
    }
    let data = answer(state.user_data())?.clone();
    // (a game that isn't installed has no version to go by)
    let by_version = super::game_check::open_at(&state, &game, None).ok();
    let by_version = by_version.and_then(|(managed, folder)| ByVersion::of(managed.plugin(), &folder));
    let (game_id, list, choices) = tauri::async_runtime::spawn_blocking(move || {
        answer(ManagedGame::open(&data, &game).and_then(|g| {
            // (each mod's update choice and answers, from its Mod.toml)
            let choices: std::collections::HashMap<String, _> = g
                .setup
                .mod_names()?
                .into_iter()
                .map(|n| {
                    let info = g.setup.mod_info(&n);
                    (n.to_string(), (info.updates, info.update_answers, info.merged))
                })
                .collect();
            // (mods that only locked lists use: their updates come with the list's next revision)
            let held = g.setup.only_in_locked_lists().unwrap_or_else(|e| {
                log::warn!("{e}");
                Vec::new()
            });
            let mut list = downloads_view(&data, &g)?.downloads;
            for download in &mut list {
                download.installed.retain(|m| !held.iter().any(|name| crate::files::same_name(name, &m.name)));
            }
            Ok((g.nexus_game_id(), list, choices))
        }))
    })
    .await
    .map_err(|e| e.to_string())??;
    let Some(game_id) = game_id else { return Ok(Vec::new()) };
    // (the installed downloads with a page, and their mods)
    let checked: Vec<_> = list
        .into_iter()
        .filter_map(|d| {
            let mods: Vec<_> = d.installed.into_iter().map(|m| (m.file_id, m.name, m.version)).collect();
            Some((d.key, d.mod_id?, mods)).filter(|(_, _, mods)| !mods.is_empty())
        })
        .collect();
    let ids: Vec<u64> = checked.iter().map(|c| c.1).collect();
    let files = answer(nexus.files(game_id, &ids, fresh).await)?;
    let mut updates = Vec::new();
    for (key, mod_id, mods) in checked {
        let page = files.get(&mod_id).map_or(&[][..], Vec::as_slice);
        let by_id = |id: u64| page.iter().find(|f| f.file_id == id).cloned();
        let installed: Vec<u64> = mods.iter().filter_map(|m| m.0).collect();
        for (known, mod_name, version) in mods {
            let (choice, said, merged) = choices.get(&mod_name).cloned().unwrap_or_default();
            let merged: Vec<u64> = merged.iter().filter(|f| f.nexus_id == mod_id).map(|f| f.nexus_file_id).collect();
            let version = version.unwrap_or_default();
            let installed_file = known.or_else(|| file_of_version(page, &version, &installed));
            let update = match (installed_file, by_version.as_ref().filter(|by| by.covers(mod_id))) {
                (Some(file), Some(by_version)) => by_version.update(mod_id, page, file),
                (Some(file), None) => match update_of_merged(page, file, &merged, &installed, &said) {
                    // (its version says which file it is, nobody else: not for Auto Update)
                    Update::Available { file_id, .. } if known.is_none() => {
                        Update::Available { file_id, by_hand: true }
                    }
                    update => update,
                },
                (None, Some(_)) => Update::Unknown,
                (None, None) => update_by_version(page, &version, &installed, &said),
            };
            updates.push(DownloadUpdate {
                key: key.clone(),
                updates: choice,
                file: match update {
                    Update::Available { file_id, .. } | Update::Possible { file_id } => by_id(file_id),
                    _ => None,
                },
                mine: installed_file.and_then(by_id),
                answered: !said.is_empty(),
                mod_name,
                installed_file,
                update,
            });
        }
    }
    Ok(updates)
}

/// The archives looked up by [`identify_files`] that Nexus didn't know, this run of Stroma: (path, size, changed).
static ASKED: Mutex<std::collections::BTreeSet<(std::path::PathBuf, u64, u64)>> =
    Mutex::new(std::collections::BTreeSet::new());

/// A mod installed with its Nexus page but not its file (from an imported list, or an archive without notes) can't be
/// checked for updates, which follow files ([`crate::nexus::files`]): its archive, still in the downloads, is looked
/// up on Nexus by its MD5, and the file found (on the mod's own page) goes into its `Mod.toml`. Once: an archive
/// Nexus doesn't know is asked again only after Stroma restarts.
async fn identify_files(state: &State<'_>, nexus: &NexusState<'_>, game: &str) -> Result<()> {
    use crate::nexus::lookup;
    type Unknown = (String, u64, (std::path::PathBuf, u64, u64), String);
    let data = state.user_data()?.clone();
    let name = game.to_owned();
    let (domain, unknown) = tauri::async_runtime::spawn_blocking(move || -> Result<(Option<String>, Vec<Unknown>)> {
        let g = ManagedGame::open(&data, &name)?;
        let Some(domain) = g.nexus_domain().map(str::to_owned) else { return Ok((None, Vec::new())) };
        let mut unknown = Vec::new();
        for mod_name in g.setup.mod_names()? {
            let info = g.setup.mod_info(&mod_name);
            let (Some(page), None, Some(source)) = (info.nexus_id, info.nexus_file_id, info.source) else { continue };
            let path = std::path::PathBuf::from(source);
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            let key = (path, meta.len(), crate::clock::modified(&meta));
            if lock(&ASKED).contains(&key) {
                continue;
            }
            match lookup::md5_of(&key.0) {
                Ok(md5) => unknown.push((mod_name.to_string(), page, key, md5)),
                Err(e) => log::warn!("{e}"),
            }
        }
        Ok((Some(domain), unknown))
    })
    .await
    .map_err(|e| Error::nexus("looking up a file", e.to_string()))??;
    let Some(domain) = domain.filter(|_| !unknown.is_empty()) else { return Ok(()) };
    let md5s: Vec<String> = unknown.iter().map(|u| u.3.clone()).collect();
    let hits = lookup::all_by_hashes(nexus.client(), &md5s, &domain).await?;
    let mut found = Vec::new();
    for ((mod_name, page, key, _), hits) in unknown.into_iter().zip(hits) {
        match hits.iter().find(|f| f.mod_id == page).and_then(|f| f.file_id) {
            Some(file) => found.push((mod_name, file)),
            None => drop(lock(&ASKED).insert(key)),
        }
    }
    log::info!("{game}: {} mod(s) without their Nexus file; found by MD5: {}", md5s.len(), found.len());
    let data = state.user_data()?.clone();
    let name = game.to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let g = ManagedGame::open(&data, &name)?;
        for (mod_name, file) in found {
            g.setup.edit_mod_info(&mod_name, |info| info.nexus_file_id = Some(file))?;
        }
        Ok(())
    })
    .await
    .map_err(|e| Error::nexus("looking up a file", e.to_string()))?
}

/// "Change Downloads Folder...": Windows' folder picker, starting in the folder in use; the one picked becomes the
/// game's downloads folder on this PC (its own `Downloads\` picked: back to that). Cancelled: nothing changes.
#[tauri::command]
pub async fn choose_downloads_folder(
    window: tauri::WebviewWindow,
    state: State<'_>,
    game: String,
) -> Answer<DownloadsView> {
    let data = answer(state.user_data())?.clone();
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || {
        answer(ManagedGame::open(&data, &game).and_then(|g| {
            let (start, _) = g.downloads_dir(&data);
            if let Some(dir) = crate::desktop::pick_folder(hwnd, "Change Downloads Folder", &start) {
                g.set_downloads_dir(&data, Some(dir))?;
            }
            downloads_view(&data, &g)
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Reset Downloads Folder": back to the game's own `Downloads\` folder on this PC.
#[tauri::command]
pub fn reset_downloads_folder(state: State<'_>, game: String) -> Answer<DownloadsView> {
    answer(state.user_data().and_then(|data| {
        let g = ManagedGame::open(data, &game)?;
        g.set_downloads_dir(data, None)?;
        downloads_view(data, &g)
    }))
}

/// "Open Downloads Folder": the game's downloads folder in Explorer (made first when it isn't there yet).
#[tauri::command]
pub async fn open_downloads_folder(window: tauri::WebviewWindow, state: State<'_>, game: String) -> Answer<()> {
    let dir = answer(state.user_data().and_then(|data| {
        let (dir, _) = ManagedGame::open(data, &game)?.downloads_dir(data);
        crate::files::create_dirs([&dir])?;
        Ok(dir)
    }))?;
    open_in_windows(window, dir).await
}

/// Shows some of a game's downloads (`files`, in its downloads folder) in Explorer, selected.
#[tauri::command]
pub async fn reveal_downloads(state: State<'_>, game: String, files: Vec<String>) -> Answer<()> {
    let paths = answer(state.user_data().and_then(|data| {
        let (dir, _) = ManagedGame::open(data, &game)?.downloads_dir(data);
        files.iter().map(|file| Ok(dir.join(FolderName::new(file)?))).collect::<Result<_>>()
    }))?;
    reveal_all(paths).await
}

/// Deletes one download's archives (to the Recycle Bin, with their notes). The interface asks first.
#[tauri::command(async)]
pub fn delete_download(state: State, game: String, files: Vec<String>) -> Answer<()> {
    answer(state.user_data().and_then(|data| {
        let (dir, _) = ManagedGame::open(data, &game)?.downloads_dir(data);
        crate::library::downloads::delete(&dir, &files)
    }))
}

/// Which Nexus Mods file a waiting archive is (the install dialog asks as it opens): by its MD5 when Nexus can be
/// reached and knows it, else what the download's notes or file name say (`nexus/lookup.rs`). None: nothing says.
#[tauri::command]
pub async fn nexus_lookup(
    state: State<'_>,
    nexus: NexusState<'_>,
    pending: tauri::State<'_, PendingInstalls>,
    game: String,
    id: u64,
) -> Answer<Option<Found>> {
    use crate::nexus::lookup;
    let archive = pending.archive(id).ok_or_else(|| Error::not_found("install", id.to_string()).to_string())?;
    let managed = answer(state.game(&game))?;
    let domain = managed.nexus_domain();
    let mut found = None;
    if let Some(domain) = domain {
        let path = archive.clone();
        let md5 =
            tauri::async_runtime::spawn_blocking(move || lookup::md5_of(&path)).await.map_err(|e| e.to_string())?;
        match md5 {
            Ok(md5) => match lookup::by_hash(nexus.client(), &md5, domain).await {
                Ok(hit) => found = hit,
                Err(e) => log::warn!("{e}"),
            },
            Err(e) => log::warn!("{e}"),
        }
    }
    let found = found.or_else(|| lookup::offline(&archive));
    if let Some(f) = &found {
        lock(&pending.found).insert(id, f.clone());
    }
    Ok(found)
}

/// Installs mods (#5): archives dropped on the window (`files`), or, without `files`, those picked in Windows' file
/// picker (VS Code's Install from VSIX...: "Install Mod from File", several at once, "&Install"). An archive named as
/// an installed mod asks Replace or Keep Both; Cancel skips it. Answers none installed when the picker was closed.
/// rar archives take 7-Zip: fetched first when it isn't there yet (`tools.rs`).
/// `replace`: an update of that installed mod, which the archive replaces without asking (its parts as chosen).
/// `task` can be cancelled (`cancel_task`): what is in by then stays. New mods are turned on in the profile, unless the
/// `enable-new-mods` setting is off. `place`: where in the profile's list they go, the end unless given.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // (each is the command's own argument, as the interface sends it)
pub async fn install_mods(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    game: String,
    profile: Option<String>,
    files: Option<Vec<String>>,
    replace: Option<String>,
    answers: Option<HashMap<String, Vec<fomod::Answer>>>,
    place: Option<Place>,
    task: String,
    progress: tauri::ipc::Channel<InstallStep>,
) -> Answer<InstallReport> {
    use tauri::Manager;
    let (user, hwnd) = (Asker::of(&window), window.hwnd().map_or(0, |h| h.0 as isize));
    let archives: Vec<std::path::PathBuf> = match files {
        Some(files) => files.into_iter().map(Into::into).collect(),
        None => tauri::async_runtime::spawn_blocking(move || {
            crate::desktop::pick_files(
                hwnd,
                "Install Mod from File",
                ("Mod Archives", crate::library::install::ARCHIVES),
                "&Install",
            )
        })
        .await
        .map_err(|e| e.to_string())?,
    };
    let (data, managed) =
        (answer(app.state::<AppState>().user_data())?.clone(), answer(app.state::<AppState>().game(&game))?);
    let archives = tauri::async_runtime::spawn_blocking({
        let user = user.clone();
        move || ask_other_games(&user, &data, &managed, archives)
    })
    .await
    .map_err(|e| e.to_string())?;
    let task = Cancellable::start(task);
    // (without it only the archives that need it fail)
    let seven_zip = seven_zip_for(&app, archives.iter().map(std::path::PathBuf::as_path), Some(&task)).await;
    tauri::async_runtime::spawn_blocking(move || {
        let (mut pending, mut failed) = (Vec::new(), Vec::new());
        let mut changes = Changes::default();
        let waiting = app.state::<PendingInstalls>();
        let apps = app.state::<AppState>().steam_apps(false);
        let view = change_at_length(&app.state::<AppState>(), &game, profile.as_deref(), |g| {
            for (n, archive) in archives.iter().enumerate() {
                if task.stopped() {
                    break;
                }
                let steps = Steps::new(&progress, archive, (n + 1, archives.len()));
                let told = |done| steps.tell(done);
                let given = answers.as_ref().and_then(|a| a.get(&*archive.to_string_lossy())).map(Vec::as_slice);
                let seven_zip = match &seven_zip {
                    Ok(exe) => exe.as_deref(),
                    Err(reason) if crate::library::install::needs_seven_zip(archive) => {
                        failed.push(failure(archive, reason.clone(), replace.clone()));
                        continue;
                    }
                    Err(_) => None,
                };
                let unpacker = Unpacker { seven_zip, stop: Some(&task.1), told: Some(&told) };
                let outcome = (|| {
                    let mut old = replace.as_deref().map(|old| g.setup.existing_mod(old)).transpose()?;
                    let mut staged = stage_one(g, &apps, archive, unpacker, old.as_ref(), given)?;
                    let page = g.nexus_domain().zip(staged.info.nexus_id);
                    let known = page.and_then(|(domain, id)| app.state::<Nexus>().page_name(domain, id));
                    staged.page_name = known.or(staged.page_name.take());
                    let _held = crate::games::hold_index();
                    let tool = takes_as_tool(g, &mut staged, old.as_ref())?;
                    let saves = staged.saves(g.plugin().and_then(|p| p.profile_folders().save))?;
                    if old.is_none() && !tool && !saves.is_empty() {
                        put_saves(&user, g, &staged, &saves, &mut changes)?;
                    } else if left_out(g, &staged, old.as_ref(), &mut changes)? {
                        // (said once for all of them)
                    } else if staged.question().is_some() {
                        pending.push(waiting.add(&g.setup, staged, old, false)?);
                    } else if staged.look().trouble.is_some() && !tool {
                        pending.push(waiting.add(&g.setup, staged, old, true)?);
                    } else if let Some(name) =
                        old.take_if(|name| staged.info.parts().is_none() || g.setup.mod_info(name).parts().is_some())
                    {
                        // (an update: it takes the mod's place, its parts as each profile chose them)
                        put(&user, g, staged, &name, None, &mut changes)?;
                    } else if staged.info.parts().is_some() {
                        // (new, or the first version of an installed one that has any: nobody chose yet)
                        pending.push(waiting.add(&g.setup, staged, old, false)?);
                    } else {
                        put_new(&user, g, staged, None, &mut changes)?;
                    }
                    Ok(())
                })();
                if task.stopped() && outcome.is_err() {
                    log::info!("installing {} was cancelled", archive.display());
                } else if let Err(reason) = answer(outcome) {
                    failed.push(failure(archive, reason, replace.clone()));
                }
            }
            settle_in(&app.state::<AppState>(), g, &changes, place.as_ref())
        })?;
        Ok(InstallReport { view, pending, failed, changes })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Those of `archives` to install: when the notes beside some say that they are for another game than `game`, the user is
/// asked, once for all of them. None are left when it is cancelled.
fn ask_other_games(
    user: &Asker,
    data: &crate::user_data::UserData,
    game: &ManagedGame,
    archives: Vec<std::path::PathBuf>,
) -> Vec<std::path::PathBuf> {
    let Some(domain) = game.nexus_domain() else { return archives };
    let others: Vec<(usize, String)> = archives
        .iter()
        .enumerate()
        .filter_map(|(at, archive)| Some((at, crate::nexus::lookup::for_another_game(archive, domain)?)))
        .collect();
    let Some((first, theirs)) = others.first() else { return archives };
    let known = crate::games::all(data).into_iter().find(|g| g.nexus_domain() == Some(theirs));
    let theirs = known.map_or_else(|| format!("another game ({theirs} on Nexus Mods)"), |g| g.name.to_string());
    let file = archives[*first].file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let only = others.len() == archives.len();
    let message = if others.len() == 1 {
        format!("'{file}' is for {theirs}. Do you want to install it into {}?", game.name)
    } else {
        format!("{} of the archives are for other games. Do you want to install them into {}?", others.len(), game.name)
    };
    let detail = if others.len() == 1 {
        "The notes of its download say so.".to_owned()
    } else {
        format!("The notes of their downloads say so. The first is '{file}', for {theirs}.")
    };
    let skip = if others.len() == 1 { "&Skip It" } else { "&Skip Them" };
    let buttons: &[&str] = if only { &["&Install Anyway"] } else { &[skip, "&Install Anyway"] };
    match user.ask(DialogKind::Warning, &message, &detail, buttons, Some(0)) {
        None => Vec::new(),
        Some(0) if !only => {
            let skipped = |at: &usize| others.iter().any(|(other, _)| other == at);
            archives.into_iter().enumerate().filter(|(at, _)| !skipped(at)).map(|(_, archive)| archive).collect()
        }
        Some(_) => archives,
    }
}

/// What an install says of an `archive` that couldn't be installed.
fn failure(archive: &std::path::Path, reason: String, replaces: Option<String>) -> Failed {
    Failed { file: archive.display().to_string(), reason, replaces }
}

/// 7-Zip, fetched when it isn't there yet, if one of `archives` needs it, or one inside it does (then without an error
/// when it can't be had: the rest installs).
pub(super) async fn seven_zip_for(
    app: &tauri::AppHandle,
    archives: impl Iterator<Item = &std::path::Path>,
    task: Option<&Cancellable>,
) -> Answer<Option<std::path::PathBuf>> {
    use crate::library::install;
    use tauri::Manager;
    let archives: Vec<&std::path::Path> = archives.collect();
    let needed = archives.iter().any(|a| install::needs_seven_zip(a));
    if !needed && !archives.iter().any(|a| install::holds_one_for_seven_zip(a)) {
        return Ok(None);
    }
    match app.state::<crate::tools::Tools>().seven_zip(app, task.map(|t| &*t.1)).await {
        Ok(path) => Ok(Some(path)),
        Err(e) if !needed => {
            log::warn!("{e}");
            Ok(None)
        }
        Err(e) => answer(Err(e)),
    }
}

/// 7-Zip for many archives, one after the other: that it can't be had is found out once, and keeps only those that need
/// it from being unpacked.
pub(super) struct SevenZip<'a> {
    app: &'a tauri::AppHandle,
    task: &'a Cancellable,
    failed: Option<String>,
}

impl<'a> SevenZip<'a> {
    pub fn new(app: &'a tauri::AppHandle, task: &'a Cancellable) -> Self {
        Self { app, task, failed: None }
    }

    /// Its `7z.exe`.
    pub fn get(&mut self) -> Answer<std::path::PathBuf> {
        use tauri::Manager;
        if let Some(why) = &self.failed {
            return Err(why.clone());
        }
        let tools = self.app.state::<crate::tools::Tools>();
        let got = answer(tauri::async_runtime::block_on(tools.seven_zip(self.app, Some(&self.task.1))));
        got.inspect_err(|why| self.failed = Some(why.clone()))
    }

    /// The same if `archive` needs it, or has one inside that does (then without an error when it can't be had).
    pub fn for_archive(&mut self, archive: &std::path::Path) -> Answer<Option<std::path::PathBuf>> {
        use crate::library::install;
        if install::needs_seven_zip(archive) {
            return self.get().map(Some);
        }
        Ok(if install::holds_one_for_seven_zip(archive) { self.get().ok() } else { None })
    }
}

/// Gets a mod's files ready for the user to sort (#55): those of `archive` ("Choose Files..." on a download), or of the
/// installed mod `name` ("Fix Files...": its archive's, or its own when that is gone), which it then replaces. `as_tool`: they
/// aren't sorted but as a tool of its own folder has them; none when the mod's are so already.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // (each is the command's own argument, as the interface sends it)
pub async fn sort_files(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    archive: Option<String>,
    name: Option<String>,
    as_tool: Option<bool>,
    task: String,
    progress: tauri::ipc::Channel<InstallStep>,
) -> Answer<Option<PendingView>> {
    use tauri::Manager;
    let managed = answer(state.game(&game))?;
    let name = answer(name.map(|name| managed.setup.existing_mod(&name)).transpose())?;
    let source = archive.clone().or_else(|| managed.setup.mod_info(name.as_ref()?).source);
    let as_tool = as_tool == Some(true);
    if as_tool && !source.as_deref().is_some_and(|s| std::path::Path::new(s).is_file()) {
        return Ok(None);
    }
    let task = Cancellable::start(task);
    let seven_zip = seven_zip_for(&app, source.iter().map(std::path::Path::new), Some(&task)).await?;
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || {
        let waiting = app.state::<PendingInstalls>();
        let steps = Steps::new(&progress, std::path::Path::new(source.as_deref().unwrap_or_default()), (1, 1));
        let told = |done| steps.tell(done);
        let unpacker = Unpacker { seven_zip: seven_zip.as_deref(), stop: Some(&task.1), told: Some(&told) };
        answer((|| {
            let staged = if let (None, Some(name)) = (&archive, &name) {
                managed.setup.stage_again(name, judge(&apps, &managed), unpacker)?
            } else {
                let archive = std::path::PathBuf::from(archive.unwrap_or_default());
                stage_one(&managed, &apps, &archive, unpacker, None, None)?
            };
            let staged = match name.as_ref().filter(|_| as_tool) {
                Some(name) => {
                    let known = managed.plugin().map_or(&[][..], stroma_game_api::GamePlugin::known_tools);
                    let Some(staged) = staged.made_tool(&managed.setup, name, known)? else { return Ok(None) };
                    staged
                }
                None => staged,
            };
            waiting.add(&managed.setup, staged, name, !as_tool).map(Some)
        })())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Lays a waiting archive out as the user sorted it, and answers what the game gets from it so.
#[tauri::command]
pub async fn lay_out_install(app: tauri::AppHandle, game: String, id: u64, layout: Layout) -> Answer<Laid> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let apps = state.steam_apps(false);
        answer((|| {
            let managed = ManagedGame::open(state.user_data()?, &game)?;
            app.state::<PendingInstalls>().with(id, |staged| {
                staged.lay_out(&layout, judge(&apps, &managed))?;
                Ok(Laid { look: staged.look().clone(), parts: parts_of(staged) })
            })
        })())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Unpacks an archive among a waiting archive's files (a folder of its name takes its place), and answers the files.
#[tauri::command]
pub async fn unpack_in_install(
    app: tauri::AppHandle,
    id: u64,
    path: String,
) -> Answer<Vec<crate::library::mod_files::FileView>> {
    use tauri::Manager;
    let seven_zip = seven_zip_for(&app, [std::path::Path::new(&path)].into_iter(), None).await?;
    tauri::async_runtime::spawn_blocking(move || {
        answer(app.state::<PendingInstalls>().with(id, |staged| {
            staged.unpack_inside(&path, Unpacker { seven_zip: seven_zip.as_deref(), ..Unpacker::default() })?;
            staged.files()
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Installs an archive that waited for an answer, laid out as it is now (or by its installer's `answers`), with the
/// parts chosen (every profile starts with them; none: its profiles' own choice, or all). An installed mod of its name
/// asks Replace or Keep Both, as `install_mods`, unless it is known to replace one.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // (each is the command's own argument, as the interface sends it)
pub async fn finish_install(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    game: String,
    profile: Option<String>,
    id: u64,
    choice: Option<Choice>,
    answers: Option<Vec<fomod::Answer>>,
    place: Option<Place>,
    as_tool: Option<bool>,
) -> Answer<InstallReport> {
    use tauri::Manager;
    let user = Asker::of(&window);
    // (the mod page's picture, when Nexus named one: a failed download leaves the mod without it, logged)
    let picture = match app.state::<PendingInstalls>().picture_url(id) {
        Some(url) => match fetch_picture(&url).await {
            Ok(picture) => Some(picture),
            Err(e) => {
                log::warn!("the mod's picture couldn't be downloaded: {e}");
                None
            }
        },
        None => None,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let taken = app.state::<PendingInstalls>().take(id).ok_or_else(|| Error::not_found("install", id.to_string()));
        let ((mut staged, replaces), found) = answer(taken)?;
        let archive = staged.archive().to_owned();
        let old = replaces.as_ref().map(ToString::to_string);
        let mut placed = Ok(());
        let mut changes = Changes::default();
        let view = change_at_length(&app.state::<AppState>(), &game, profile.as_deref(), |g| {
            placed = answer((|| {
                if let Some(answers) = &answers {
                    staged.answer_fomod(answers, judge(&app.state::<AppState>().steam_apps(false), g))?;
                }
                let own = Some(crate::library::mod_info::ToolFiles::Own);
                let was = replaces.as_ref().and_then(|name| g.setup.mod_info(name).tool);
                if as_tool == Some(true) || (was == own && answers.is_none()) {
                    staged.keep_as_tool(None)?;
                } else if answers.is_some() {
                    takes_as_tool(g, &mut staged, replaces.as_ref())?;
                }
                if let Some(found) = found {
                    staged.info.nexus_id = Some(found.mod_id);
                    staged.info.nexus_file_id = found.file_id.or(staged.info.nexus_file_id);
                    staged.info.version = staged.info.version.take().or(found.file_version);
                    staged.page_name = found.mod_name.or(staged.page_name.take());
                }
                if let Some((name, bytes)) = picture {
                    staged.add_file(&name, &bytes)?;
                    staged.info.picture = Some(name);
                }
                if left_out(g, &staged, replaces.as_ref(), &mut changes)? {
                    return Ok(());
                }
                match replaces {
                    Some(name) if g.setup.has_mod(&name) => {
                        if crate::running::is_running(&game) {
                            return Err(Error::refused("Game", g.name.as_str(), "it is running: close it first"));
                        }
                        let _held = crate::games::hold_index();
                        put(&user, g, staged, &name, choice, &mut changes)
                    }
                    _ => put_new(&user, g, staged, choice, &mut changes),
                }
            })());
            settle_in(&app.state::<AppState>(), g, &changes, place.as_ref())
        })?;
        let failed = placed.err().map(|reason| failure(&archive, reason, old));
        let failed = failed.into_iter().collect();
        Ok(InstallReport { view, pending: Vec::new(), failed, changes })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Downloads a mod page's picture: its file name in the mod (`Mod picture.<ext>`, the extension the address has) and
/// its bytes.
async fn fetch_picture(url: &str) -> std::result::Result<(String, Vec<u8>), String> {
    let ext = url
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .filter(|e| ["png", "jpg", "jpeg", "webp", "gif"].contains(&e.as_str()))
        .unwrap_or_else(|| "png".into());
    let client = crate::net::client().map_err(|e| e.to_string())?;
    let bytes = crate::net::download(&client, url, |_| {}).await.map_err(|e| e.without_url().to_string())?;
    Ok((format!("Mod picture.{ext}"), bytes))
}

/// What a waiting archive's installer shows for `answers`, as the user answers (#61).
#[tauri::command]
pub fn fomod_state(
    pending: tauri::State<PendingInstalls>,
    id: u64,
    answers: Vec<fomod::Answer>,
) -> Answer<fomod::State> {
    answer(pending.with(id, |staged| staged.fomod_state(&answers)))
}

/// A picture of a waiting archive's installer (its path in the archive), as a `data:` address for the dialog; none
/// when it can't be read.
#[tauri::command]
pub fn fomod_image(pending: tauri::State<PendingInstalls>, id: u64, path: String) -> Option<String> {
    use base64::Engine as _;
    let bytes = pending.with(id, |staged| staged.fomod_image(&path)).ok()?;
    let ext = path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    let kind = match ext.as_str() {
        "jpg" | "jpeg" => "jpeg",
        "gif" | "webp" | "bmp" => ext.as_str(),
        _ => "png",
    };
    Some(format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Change Options... (#61): unpacks the archive the installed mod `name` came from again, for its installer to ask its
/// questions anew, starting from the answers it was given; the mod is replaced once they are answered.
#[tauri::command]
pub async fn change_options(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    name: String,
    task: String,
    progress: tauri::ipc::Channel<InstallStep>,
) -> Answer<PendingView> {
    use tauri::Manager;
    let managed = answer(state.game(&game))?;
    let name = answer(managed.setup.existing_mod(&name))?;
    let source = managed.setup.mod_info(&name).source.map(std::path::PathBuf::from).filter(|s| s.is_file());
    let Some(archive) = source else {
        let reason = "the archive it was installed from is gone: download it again to change its options";
        return Err(Error::refused("Mod", name.as_str(), reason).to_string());
    };
    let task = Cancellable::start(task);
    let seven_zip = seven_zip_for(&app, [archive.as_path()].into_iter(), Some(&task)).await?;
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || {
        let steps = Steps::new(&progress, &archive, (1, 1));
        let told = |done| steps.tell(done);
        let unpacker = Unpacker { seven_zip: seven_zip.as_deref(), stop: Some(&task.1), told: Some(&told) };
        answer((|| {
            let mut staged = stage_one(&managed, &apps, &archive, unpacker, Some(&name), None)?;
            if !staged.ask_again() {
                return Err(Error::refused("Mod", name.as_str(), "its archive has no installer that asks anything"));
            }
            app.state::<PendingInstalls>().add(&managed.setup, staged, Some(name), false)
        })())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Drops an archive that waited for the install dialog (Cancel): its unpacked files are removed.
#[tauri::command(async)]
pub fn cancel_install(pending: tauri::State<PendingInstalls>, id: u64) {
    drop(pending.take(id));
}

/// Sets which parts of a mod the active profile uses (the mod list's checkboxes and radios, the dialog's Save).
#[tauri::command(async)]
pub fn choose_parts(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    choice: Choice,
) -> Answer<GameView> {
    change_game(&state, &game, profile.as_deref(), |g| {
        g.setup.may_change_list(g.profile())?;
        let name = FolderName::new(&name)?;
        undoable(&state, g, |g| g.setup.choose_parts(&name, Some(g.profile()), choice))?;
        log::info!("{}, {}: parts of {name} chosen", g.name, g.profile());
        Ok(())
    })
}

/// How far an install is, for its running work in the interface.
#[derive(Debug, Clone, Serialize)]
pub struct InstallStep {
    /// The archive's file name.
    file: String,
    /// Which of how many.
    at: usize,
    of: usize,
    /// How much of it is unpacked, 0 to 1 (none: 7-Zip doesn't say, or it just began).
    done: Option<f32>,
}

/// Tells an archive's [`InstallStep`]s, each per mille once.
struct Steps<'a>(&'a tauri::ipc::Channel<InstallStep>, InstallStep, std::cell::Cell<u32>);

impl<'a> Steps<'a> {
    /// The archive that is `at` of `of`: told at once.
    fn new(to: &'a tauri::ipc::Channel<InstallStep>, archive: &std::path::Path, (at, of): (usize, usize)) -> Self {
        let file = archive.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
        let step = InstallStep { file, at, of, done: None };
        let _ = to.send(step.clone());
        Self(to, step, std::cell::Cell::new(0))
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // (0 to 1000)
    fn tell(&self, done: f32) {
        let mille = (done * 1000.0) as u32;
        if mille > self.2.replace(mille.max(self.2.get())) {
            let _ = self.0.send(InstallStep { done: Some(done), ..self.1.clone() });
        }
    }
}

/// Turns the mods an install put in on in the profile, those that took another's place left as they are (with the
/// `enable-new-mods` setting off none), and puts them all at `place` when one was given; else a further file of a page goes
/// below the others of it, unless it came with a collection, which has an order of its own.
fn settle_in(state: &AppState, game: &ManagedGame, changes: &Changes, place: Option<&Place>) -> Result<()> {
    for (old, new) in &changes.siblings {
        renamed_in_histories(state, game, old, new);
    }
    let enable = state.settings().enable_new_mods && changes.installed.iter().any(|m| m.new);
    if place.is_none() && !changes.installed.iter().any(|m| m.new) {
        return Ok(());
    }
    let _alone = alone(&game.id.to_string());
    let (mut order, _) = game.load_order()?;
    if enable {
        changes.installed.iter().filter(|m| m.new).try_for_each(|m| order.set_enabled(&m.name, true))?;
    }
    if let Some(place) = place {
        let names: Vec<&str> = changes.installed.iter().map(|m| &*m.name).collect();
        let page = |name: &str| game.setup.mod_info(&FolderName::new(name).ok()?).nexus_id;
        order.put_at(&names, place, page)?;
    } else {
        let info_of = |name: &FolderName| game.setup.mod_info(name);
        let collections = crate::library::collections::installed(&game.setup.profile_dir(game.profile()));
        let expected: Vec<u64> = collections.into_iter().filter_map(|c| c.installing).flat_map(|i| i.waiting).collect();
        for new in changes.installed.iter().filter(|m| m.new) {
            let page = |name: &str| FolderName::new(name).ok().and_then(|name| info_of(&name).nexus_id);
            let file = FolderName::new(&new.name).ok().and_then(|name| info_of(&name).nexus_file_id);
            if !file.is_some_and(|file| expected.contains(&file)) {
                order.put_below_page(&new.name, page)?;
            }
        }
        changes.installed.iter().filter(|m| m.new).try_for_each(|m| relations::settle(&mut order, &m.name, info_of))?;
    }
    game.save_load_order(&order)
}

/// Unpacks and prepares one archive for `game` (refused unless it is an archive Stroma installs).
/// `of`: the installed mod it is a version of, when that is known.
fn stage_one(
    game: &ManagedGame,
    apps: &[SteamApp],
    archive: &std::path::Path,
    unpacker: Unpacker,
    of: Option<&FolderName>,
    given: Option<&[fomod::Answer]>,
) -> Result<Staged> {
    use crate::library::install;
    let file = archive.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    if !install::is_archive(archive) {
        return Err(Error::NotAnArchive { name: file, archives: install::archives_named() });
    }
    let mut staged = game.setup.stage(archive, judge(apps, game), unpacker, of)?;
    // (a collection's choices for its installer, #64: unless the mod it replaces was given its own)
    if let Some(given) = given {
        staged.answer_with(given);
    }
    let order = game.load_order().map_or_else(|_| LoadOrder::default(), |(order, _)| order);
    let judge = judge(apps, game);
    staged.fomod_ready(fomod::file_state(judge, &order, &game.setup.mods_dir()), judge)?;
    Ok(staged)
}

/// Whether `staged` is a tool: the mod it replaces is one, or it has the program of a tool known for the game that stays in
/// a folder of its own. Its files are kept there as the archive has them, unless the user has them go into the game.
fn takes_as_tool(game: &ManagedGame, staged: &mut Staged, replaces: Option<&FolderName>) -> Result<bool> {
    use crate::library::mod_info::ToolFiles;
    let was = replaces.and_then(|old| game.setup.mod_info(old).tool);
    if staged.question().is_some() || was == Some(ToolFiles::Game) {
        return Ok(was.is_some());
    }
    let known = game.plugin().map_or(&[][..], stroma_game_api::GamePlugin::known_tools);
    let top = if known.is_empty() { None } else { crate::library::tools::own_folder(known, &staged.files()?) };
    let is_one = top.is_some() || was.is_some();
    if is_one {
        staged.keep_as_tool(top)?;
    }
    Ok(is_one)
}

/// Whether the shown profile's locked list waits for `staged`: it is of its collection's next revision.
fn is_awaited(game: &ManagedGame, staged: &Staged) -> bool {
    let collections = crate::library::collections::installed(&game.setup.profile_dir(game.profile()));
    // (a collection that isn't in the list yet is no next revision of it)
    let there = collections.into_iter().filter(|c| c.revision.is_some());
    let mut waiting = there.filter_map(|c| c.installing).flat_map(|i| i.waiting);
    staged.info.nexus_file_id.is_some_and(|file| waiting.any(|id| id == file))
}

/// Whether `staged` doesn't go in, as the shown profile's list is locked and isn't waiting for it: named in `changes` then.
/// What replaces the files of the installed mod `old` by the same version's (sorted anew, installed again, other options) is
/// a change to the mod, which [`put`] looks at.
fn left_out(game: &ManagedGame, staged: &Staged, old: Option<&FolderName>, changes: &mut Changes) -> Result<bool> {
    let again = old.is_some_and(|old| game.setup.has_mod(old) && staged.same_as(&game.setup.mod_info(old)));
    if again || staged.is_the_mod_itself() || is_awaited(game, staged) {
        return Ok(false);
    }
    match game.setup.may_change_list(game.profile()) {
        Ok(()) => Ok(false),
        Err(Error::Refused { .. }) => {
            log::info!(
                "{}, {}: {} left out, the list is locked",
                game.name,
                game.profile(),
                staged.archive().display()
            );
            changes.locked.push(staged.archive().display().to_string());
            Ok(true)
        }
        Err(e) => Err(e),
    }
}

/// Before `staged` replaces the installed mod `name`: whether it may, asked when that one was merged from several files, as
/// `staged` is only one of them.
/// `locked`: the lists that keep the merged one, which stays installed for them.
fn gives_up_merged(
    user: &Asker,
    game: &ManagedGame,
    staged: &Staged,
    name: &FolderName,
    locked: &[crate::library::list_lock::Locked],
) -> bool {
    if !game.setup.has_mod(name) || staged.is_the_mod_itself() {
        return true;
    }
    let others = game.setup.mod_info(name).merged.len();
    if others == 0 {
        return true;
    }
    let file = staged.archive().file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let (them, mods) = if others == 1 { ("the other file", "a mod") } else { ("the other files", "mods") };
    let stays = match locked {
        [] => format!("The mod's files go to the Recycle Bin.{}", user.past_bin()),
        lists => format!("The merged mod stays installed for {}.", locked_named(lists)),
    };
    let agreed = user.ask(
        DialogKind::Warning,
        &format!("'{name}' was merged from {} files. Do you want to replace it with '{file}' alone?", others + 1),
        &format!(
            "What came from {them} isn't in it. {stays} To have {them} again, install {} afterwards as {mods} of {} own.",
            if others == 1 { "it" } else { "them" },
            if others == 1 { "its" } else { "their" },
        ),
        &["&Replace"],
        None,
    );
    if agreed.is_none() {
        log::info!("{}: {name} stays as it is, merged from {} files", game.name, others + 1);
    }
    agreed.is_some()
}

/// Before `staged` replaces the installed mod `name`: whether it is to have what the user changed in that one's files,
/// asked when they did (none: cancelled).
/// `beside`: that one stays as it is.
fn keeps_changes(user: &Asker, game: &ManagedGame, staged: &Staged, name: &FolderName, beside: bool) -> Option<bool> {
    const SHOWN: usize = 10;
    if !game.setup.has_mod(name) || staged.is_the_mod_itself() {
        return Some(true);
    }
    let crate::library::mod_changes::Changes { all, doubtful, impossible } =
        game.setup.changes_in_question(name, &staged.root());
    if all.is_empty() && impossible.is_empty() {
        return Some(true);
    }
    let lines = |of: &[String]| {
        let more = if of.len() > SHOWN { format!("\nand {} more", of.len() - SHOWN) } else { String::new() };
        format!("{}{more}", of.iter().take(SHOWN).cloned().collect::<Vec<_>>().join("\n"))
    };
    let doubt = if doubtful.is_empty() {
        String::new()
    } else {
        format!("\n\nThe author changed something at these, so yours may not fit:\n{}", lines(&doubtful))
    };
    let lost = if impossible.is_empty() {
        String::new()
    } else {
        format!("\n\nThese can't be kept, as the new version has something else of that name:\n{}", lines(&impossible))
    };
    let made = if all.is_empty() {
        "None of them fits the new files.".to_owned()
    } else {
        format!("{}\n\nThey are made to the new files as well.", lines(&all))
    };
    let old = if beside {
        String::new()
    } else {
        format!("; the files it has now go to the Recycle Bin.{}", user.past_bin())
    };
    let end = if beside { "." } else { "" };
    let detail = format!("{made} Without them the mod is as its author made it{old}{end}{doubt}{lost}");
    let chosen = user.ask(
        DialogKind::Warning,
        &format!("You changed files of '{name}'. Do you want to keep your changes?"),
        &detail,
        &["&Keep My Changes", "&Use the Mod's Files"],
        Some(0),
    )?;
    Some(chosen == 0)
}

/// Puts a staged mod into `game` (named in `changes`, but for Cancel), asking first when its name is taken, or an installed
/// mod came from the same download under another name or looks like another version of it (as VS Code's explorer asks
/// before replacing a file); `choice`: the parts every profile starts with.
fn put_new(
    user: &Asker,
    game: &ManagedGame,
    staged: Staged,
    choice: Option<Choice>,
    changes: &mut Changes,
) -> Result<()> {
    let named = game.setup.name_for(&staged, None)?;
    let mut name = named.name;
    let taken = if game.setup.has_mod(&name) { Some(name.clone()) } else { game.setup.same_download(&staged)? };
    let just_in: Vec<&str> = changes.installed.iter().map(|m| &*m.name).collect();
    let alike = if taken.is_none() { game.setup.looks_like(&staged, &just_in)? } else { None };
    let is_alike = alike.is_some();
    let mut below = None;
    if let Some(old) = taken.or(alike) {
        let other = game.setup.free_mod_name(&name)?;
        let (message, why) = if is_alike {
            let version = |of: Option<&str>| of.map_or_else(String::new, |v| format!(" ({v})"));
            let had = version(game.setup.mod_info(&old).version.as_deref());
            let new = version(staged.info.version.as_deref());
            (
                format!("Do you want to replace '{old}'{had} with '{name}'{new}?"),
                "Both are from the same Nexus Mods page and have mostly the same files, so this looks like another \
                 version of it.\n\n",
            )
        } else {
            (format!("The mod '{old}' is already installed. Do you want to replace it?"), "")
        };
        // (the same version goes in the old one's place, for a locked list too: that one is changed then)
        let again = staged.same_as(&game.setup.mod_info(&old));
        let locked = game.setup.locked_lists_using(old.as_str())?;
        let files = match &locked[..] {
            [] => format!("its files go to the Recycle Bin.{}", user.past_bin()),
            lists if again => format!(
                "its files go to the Recycle Bin.{} This changes {} too, marked as edited then.",
                user.past_bin(),
                locked_named(lists)
            ),
            lists => format!("the old one stays installed for {}.", locked_named(lists)),
        };
        // (a revision's mods go in without a word, each where its old one is, which goes off once it is in)
        let chosen = if is_awaited(game, &staged) && game.setup.lock_of(game.profile()).locked {
            below = Some(old.clone());
            Some(1)
        } else {
            user.ask(
                DialogKind::Warning,
                &message,
                &format!(
                    "{why}Replace keeps its place in the load order and whether it is on; {files} \
                     Keep Both installs this one as '{other}'."
                ),
                &["&Replace", "&Keep Both"],
                Some(0),
            )
        };
        match chosen {
            Some(0) => {
                if again {
                    game.setup.allow_changes(&[old.to_string()])?;
                }
                name = old;
            }
            Some(_) => name = other,
            None => return Ok(()),
        }
    }
    let _held = crate::games::hold_index();
    let before = changes.installed.len();
    put(user, game, staged, &name, choice, changes)?;
    let placed = changes.installed.len() > before;
    let _alone = alone(&game.id.to_string());
    if let Some(old) = below.filter(|_| placed) {
        put_below(game, &name, &old)?;
    }
    // (the page's other file says which file it is now too: a failed rename keeps its name, logged)
    for (old, new) in named.siblings.iter().filter(|_| placed) {
        match game.setup.rename_mod(old.as_str(), new.as_str()) {
            Ok(new) => changes.siblings.push((old.to_string(), new)),
            Err(e) => log::warn!("{}: {old} couldn't be named {new}: {e}", game.name),
        }
    }
    Ok(())
}

/// Puts the saved games `found` in an archive into the own saves of the profile shown (#91): never into those the game reads
/// without Stroma. One that shares them is asked for its own first; Cancel changes nothing.
fn put_saves(
    user: &Asker,
    game: &ManagedGame,
    staged: &Staged,
    found: &[crate::library::downloaded_saves::Found],
    changes: &mut Changes,
) -> Result<()> {
    use crate::library::downloaded_saves::place;
    use crate::profile_folders::{has, kept, take_back, turn_on, Kind, Start};
    let Some(plugin) = game.plugin() else { return Ok(()) };
    if crate::running::is_running(&game.id.to_string()) {
        return Err(Error::refused("Game", game.name.to_string(), "it is running: close it first"));
    }
    let profile = game.setup.profile_dir(game.profile());
    let mut started = None;
    if !has(&profile, Kind::Saves) {
        if place(plugin, &profile).is_none() && !kept(&profile, Kind::Saves) {
            let reason = "it hasn't made the folder for its saves yet: start it once, up to its menu";
            return Err(Error::refused("Game", game.name.to_string(), reason));
        }
        let (it, holds) = if found.len() == 1 { ("it", "a saved game") } else { ("them", "saved games") };
        let mut starts = vec![(Start::Copy, "&Copy My Saves Too"), (Start::Empty, "&Start with Only the Downloaded")];
        if kept(&profile, Kind::Saves) {
            starts.insert(0, (Start::Kept, "&Use the Kept Saves"));
        }
        let chosen = user.ask(
            DialogKind::Info,
            &format!("Do you want to turn on Own Saves for '{}' and add {it} there?", game.profile()),
            &format!(
                "This download holds {holds}. Stroma adds {it} to a profile's own saves only, so the saves the game uses \
                 without Stroma stay as they are. The profile plays with its own from then on."
            ),
            &starts.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
            Some(0),
        );
        let Some((start, _)) = chosen.and_then(|i| starts.get(i)) else { return Ok(()) };
        let _alone = alone(&game.id.to_string());
        turn_on(plugin, &profile, Kind::Saves, *start)?;
        started = Some(*start);
    }
    let _alone = alone(&game.id.to_string());
    let added = staged.add_saves(plugin, &profile, found).inspect_err(|_| {
        // (they were turned on for these only)
        if let Some(Err(e)) = started.map(|start| take_back(&profile, Kind::Saves, start)) {
            log::warn!("{}, {}: own saves stay on: {e}", game.name, game.profile());
        }
    })?;
    log::info!("{}, {}: saves added: {:?}, there already: {:?}", game.name, game.profile(), added.new, added.there);
    changes.saves.extend(added.new);
    changes.saves_there.extend(added.there);
    Ok(())
}

/// "the locked mod list of 'Theirs'", or of several.
fn locked_named(lists: &[crate::library::list_lock::Locked]) -> String {
    let names: Vec<String> = lists.iter().map(|of| format!("'{}'", of.profile)).collect();
    format!("the locked mod {} of {}", if lists.len() == 1 { "list" } else { "lists" }, names.join(", "))
}

/// Puts a staged mod into `game` as `name`, in place of the one there, and names it in `changes`; Cancel, when asked about
/// what the user changed in that one, leaves it. A version of a mod that a locked list uses goes beside that one, and takes
/// its place in the lists that aren't locked.
fn put(
    user: &Asker,
    game: &ManagedGame,
    staged: Staged,
    name: &FolderName,
    choice: Option<Choice>,
    changes: &mut Changes,
) -> Result<()> {
    let archive = staged.archive().to_owned();
    let mut locked = Vec::new();
    if game.setup.has_mod(name) {
        if staged.is_the_mod_itself() || staged.same_as(&game.setup.mod_info(name)) {
            game.setup.may_change_mods(&[name.as_str()])?;
        } else {
            locked = game.setup.locked_lists_using(name.as_str())?;
        }
    }
    if !gives_up_merged(user, game, &staged, name, &locked) {
        return Ok(());
    }
    if !locked.is_empty() {
        return put_beside(user, game, staged, name, choice, locked, changes);
    }
    let Some(keep) = keeps_changes(user, game, &staged, name, false) else { return Ok(()) };
    let _alone = alone(&game.id.to_string());
    let new = !game.setup.has_mod(name);
    let renamed = game.setup.renamed_upstream(&staged, name);
    let gone = game.setup.finish(staged, name, keep)?;
    changes.unhidden.extend((!gone.is_empty()).then(|| (name.to_string(), gone)));
    changes.renames.extend(renamed.map(|new| (name.to_string(), new)));
    if let Some(choice) = choice {
        game.setup.choose_parts(name, None, choice)?;
    }
    log::info!("{}: installed {name} from {}", game.name, archive.display());
    if new {
        add_tools(game, name, changes);
    }
    changes.installed.push(InstalledMod { name: name.to_string(), new });
    Ok(())
}

/// The known programs of the new mod `name` join the tools. The mod is in, whatever becomes of them.
fn add_tools(game: &ManagedGame, name: &FolderName, changes: &mut Changes) {
    let known = game.plugin().map_or(&[][..], stroma_game_api::GamePlugin::known_tools);
    match crate::library::tools::add_known(&game.setup, known, name) {
        Ok(added) => changes.tools.extend(added),
        Err(e) => log::warn!("{}: {name}'s programs couldn't join the tools: {e}", game.name),
    }
}

/// The mod `name` goes right below `old` in the shown profile's list, locked or not.
fn put_below(game: &ManagedGame, name: &FolderName, old: &FolderName) -> Result<()> {
    let (mut order, _) = game.load_order()?;
    order.put_below(name.as_str(), old.as_str())?;
    game.save_load_order(&order)
}

/// [`put`] for a version of the mod `old` that the lists `locked` keep: as a mod of its own, with what that one has kept.
fn put_beside(
    user: &Asker,
    game: &ManagedGame,
    staged: Staged,
    old: &FolderName,
    choice: Option<Choice>,
    locked: Vec<crate::library::list_lock::Locked>,
    changes: &mut Changes,
) -> Result<()> {
    let Some(keep) = keeps_changes(user, game, &staged, old, true) else { return Ok(()) };
    let awaited = is_awaited(game, &staged) && game.setup.lock_of(game.profile()).locked;
    let _alone = alone(&game.id.to_string());
    let name = game.setup.free_mod_name(old)?;
    let gone = game.setup.finish_beside(staged, old, &name, keep)?;
    changes.unhidden.extend((!gone.is_empty()).then(|| (name.to_string(), gone)));
    game.setup.use_instead(old, &name)?;
    if awaited {
        // (its revision turns the old one off once all of it is in)
        put_below(game, &name, old)?;
    }
    if let Some(choice) = choice {
        game.setup.choose_parts(&name, None, choice)?;
    }
    log::info!("{}: installed {name} beside {old}, which {} keeps", game.name, locked_named(&locked));
    // (the old one's stay too: the locked lists run those)
    add_tools(game, &name, changes);
    let profiles = locked.into_iter().map(|of| of.profile).collect();
    changes.beside.push(Beside { name: name.to_string(), old: old.to_string(), profiles });
    changes.installed.push(InstalledMod { name: name.to_string(), new: false });
    Ok(())
}

/// The work going on in the background now, for the status bar (later changes come as `progress` events).
#[tauri::command]
pub fn progress_tasks(tasks: tauri::State<crate::progress::Tasks>) -> Vec<crate::progress::Task> {
    tasks.list()
}

/// The Nexus Mods state as Tauri hands it to a command.
pub(super) type NexusState<'a> = tauri::State<'a, Nexus>;

/// The Nexus Mods account: whether this build can sign in, who is signed in, a sign-in waiting.
#[tauri::command]
pub fn nexus_account(nexus: NexusState) -> AccountView {
    nexus.view()
}

/// "Sign in with Nexus Mods": opens Nexus's sign-in in the browser and answers once it sends the user back (or the
/// sign-in is cancelled, declined or times out).
#[tauri::command]
pub async fn nexus_sign_in(app: tauri::AppHandle, nexus: NexusState<'_>) -> Answer<AccountView> {
    use tauri_plugin_opener::OpenerExt as _;
    let open = |url: &str| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| Error::nexus("signing in", format!("the browser couldn't be opened: {e}")))
    };
    answer(nexus.sign_in(open).await)
}

/// "Use a Nexus Mods API Key...": checks the key with Nexus and keeps it (the fallback until Nexus registers Stroma).
#[tauri::command]
pub async fn nexus_use_api_key(key: String, nexus: NexusState<'_>) -> Answer<AccountView> {
    answer(nexus.use_api_key(&key).await)
}

/// Checks the kept sign-in with Nexus at start (the interface asks once, while signed in): the account as Nexus has it
/// now, and the API's limits with the answer. Nexus out of reach is only logged (starting offline says nothing).
#[tauri::command]
pub async fn nexus_refresh(nexus: NexusState<'_>) -> Answer<crate::nexus::AccountView> {
    match nexus.refresh().await {
        Ok(view) => return Ok(view),
        Err(Error::Nexus { reason, .. }) if reason == crate::nexus::client::REFUSED => {
            log::warn!("Nexus Mods refused the kept sign-in");
        }
        Err(e) => log::warn!("Nexus Mods: the sign-in wasn't checked: {e}"),
    }
    Ok(nexus.view()) // (a refused sign-in: `refused` in it)
}

/// The Nexus Mods API's limits as the last answer gave them (`nexus-limits` events follow each change).
#[tauri::command]
pub fn nexus_limits(nexus: NexusState) -> crate::nexus::client::Limits {
    nexus.limits()
}

/// Whether the account shows adult content on Nexus Mods (`nexus::adult`); hidden without a sign-in, or when Nexus
/// can't say.
#[tauri::command]
pub async fn nexus_adult(nexus: NexusState<'_>) -> Answer<crate::nexus::adult::Adult> {
    let Ok(credential) = nexus.credential().await else { return Ok(crate::nexus::adult::Adult::default()) };
    answer(crate::nexus::adult::fetch(nexus.client(), &credential).await)
}

/// Cancel on a waiting sign-in.
#[tauri::command]
pub fn nexus_cancel_sign_in(nexus: NexusState) {
    nexus.cancel_sign_in();
}

/// "Sign Out".
#[tauri::command]
pub async fn nexus_sign_out(nexus: NexusState<'_>) -> Answer<AccountView> {
    answer(nexus.sign_out().await)
}
