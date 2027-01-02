//! The Plugins view: the game's own plugin files and their order (core: `plugin_files.rs`).

use super::*;
use crate::library::take_over::Taken;
use crate::plugin_files::{self as core, Plugin, Trouble};

/// A plugin of the view.
#[allow(clippy::struct_excessive_bools)] // (what the row shows, each on its own)
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginView {
    name: String,
    /// The mod it is of; None: it is the game's own.
    owner: Option<String>,
    enabled: bool,
    /// The game always loads it itself, first.
    fixed: bool,
    master: bool,
    light: bool,
    /// The plugins it needs.
    masters: Vec<String>,
    author: String,
    description: String,
    /// Its place as the game counts (`0A`, `FE 01C`).
    number: Option<String>,
    troubles: Vec<TroubleView>,
}

/// What is wrong with it, with its words.
#[derive(Debug, Serialize)]
struct TroubleView {
    #[serde(flatten)]
    trouble: Trouble,
    text: String,
}

/// The game's plugins in the order it loads them.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginsView {
    /// The folder they are in, in the game's.
    folder: String,
    plugins: Vec<PluginView>,
    /// How many full and light ones are on, and how many the game takes.
    full: usize,
    light: usize,
    max_full: usize,
    max_light: usize,
    /// Which mod that is off has each plugin that is needed and missing.
    offered: std::collections::BTreeMap<String, String>,
    /// LOOT has a list of messages for the game's plugins.
    advised: bool,
}

/// The plugins of `managed` with the mods of `order`, the game installed in `folder`; None when it has none.
fn plugins_of(
    managed: &ManagedGame,
    order: &LoadOrder,
    folder: &std::path::Path,
) -> Result<Option<(Vec<Plugin>, core::Reads)>> {
    let Some((plugin, files)) = managed.plugin().and_then(|p| Some((p, p.plugin_files()?))) else { return Ok(None) };
    let (index, layers) = crate::session::compile(&managed.setup, order, folder, managed.plugin())?;
    let found = core::found(files, folder, &index, &layers)?;
    let reads = core::Reads::of(files, folder, plugin.game().exe, &index);
    Ok(Some((core::arrange(files, folder, &order.plugins, found), reads)))
}

/// The same for a report: each one's number, whose it is and what is wrong with it. None: the game has none.
pub(super) fn plugins_told(
    managed: &ManagedGame,
    order: &LoadOrder,
    folder: &std::path::Path,
) -> Option<Result<String>> {
    use std::fmt::Write as _;
    let told = |(plugins, reads): (Vec<Plugin>, core::Reads)| {
        let (numbers, full, light) = core::numbers(&plugins);
        let troubles = core::troubles(&plugins, reads);
        let mut text = format!("{full} full and {light} light plugins are on.\n\n");
        for (plugin, number) in plugins.iter().zip(numbers) {
            let name = &plugin.found.name;
            let _ = write!(
                text,
                "{} {:>6}  {name}",
                if plugin.enabled { "[x]" } else { "[ ]" },
                number.unwrap_or_default()
            );
            if let Some(owner) = &plugin.found.owner {
                let _ = write!(text, " | {owner}");
            }
            for (_, trouble) in troubles.iter().filter(|(of, _)| of == name) {
                let _ = write!(text, " | {}", trouble.told(name));
            }
            text.push('\n');
        }
        text
    };
    plugins_of(managed, order, folder).map(|found| found.map(told)).transpose()
}

/// The game's plugins with the mods of a profile (`profile`, else the one in use); None: the game has none.
#[tauri::command]
pub async fn plugin_files(state: State<'_>, game: String, profile: Option<String>) -> Answer<Option<PluginsView>> {
    let opened = state.user_data().and_then(|data| ManagedGame::open(data, &game));
    if answer(opened)?.plugin().and_then(stroma_game_api::GamePlugin::plugin_files).is_none() {
        return Ok(None); // (it needn't be installed to know that)
    }
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<PluginsView>> {
        let (order, _) = managed.load_order()?;
        let Some((plugins, reads)) = plugins_of(&managed, &order, &folder)? else { return Ok(None) };
        let (numbers, full, light) = core::numbers(&plugins);
        let mut troubles: HashMap<String, Vec<TroubleView>> = HashMap::new();
        let mut offered = std::collections::BTreeMap::new();
        for (name, trouble) in core::troubles(&plugins, reads) {
            if let Trouble::Missing { masters } = &trouble {
                offered.extend(masters.iter().filter_map(|m| Some((m.clone(), mod_with(&managed, &order, m)?))));
            }
            let text = trouble.told(&name);
            troubles.entry(name).or_default().push(TroubleView { trouble, text });
        }
        let view = |(p, number): (Plugin, Option<String>)| PluginView {
            troubles: troubles.remove(&p.found.name).unwrap_or_default(),
            name: p.found.name,
            owner: p.found.owner,
            enabled: p.enabled,
            fixed: p.fixed,
            master: p.header.master,
            light: p.header.light,
            masters: p.header.masters,
            author: p.header.author,
            description: p.header.description,
            number,
        };
        let files = managed.plugin().and_then(stroma_game_api::GamePlugin::plugin_files);
        Ok(Some(PluginsView {
            folder: files.map_or_default(|f| f.folder.clone()),
            plugins: plugins.into_iter().zip(numbers).map(view).collect(),
            full,
            light,
            max_full: core::MAX_FULL,
            max_light: core::MAX_LIGHT,
            offered,
            advised: files.is_some_and(|f| f.masterlist.is_some()),
        }))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// What LOOT's list says of the plugins that are on.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdviceView {
    #[serde(flatten)]
    advice: crate::loot::Advice,
    /// When the list last changed here, in seconds since 1970.
    since: Option<u64>,
    /// Why it couldn't be asked for again: this is the last one that came.
    failed: Option<String>,
}

/// What LOOT's masterlist says of the plugins of a profile (`profile`, else the one in use) that are on; None: the game has
/// none. `again`: the list is asked for now, though it was today.
#[tauri::command]
pub async fn plugin_advice(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    profile: Option<String>,
    again: bool,
) -> Answer<Option<AdviceView>> {
    use tauri::Manager;
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    let plugin = managed.plugin();
    let Some((url, id)) = plugin.and_then(|p| Some((p.plugin_files()?.masterlist.clone()?, p.game().steam_app_id)))
    else {
        return Ok(None);
    };
    let (file, failed) = answer(app.state::<crate::tools::Tools>().masterlist(&url, id, again).await)?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Option<AdviceView>> {
        let list = crate::loot::open(&file)?;
        let (order, _) = managed.load_order()?;
        let Some(files) = plugin.and_then(stroma_game_api::GamePlugin::plugin_files) else { return Ok(None) };
        let (index, layers) = crate::session::compile(&managed.setup, &order, &folder, plugin)?;
        let plugins = core::arrange(files, &folder, &order.plugins, core::found(files, &folder, &index, &layers)?);
        let advice = list.advice(&crate::loot::Game::new(&folder, &files.folder, &index, &plugins), &plugins);
        let since = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        let since = since.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map(|at| at.as_secs());
        Ok(Some(AdviceView { advice, since, failed }))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// What each save of a profile (`profile`, else the one in use) was written with that the game wouldn't load now, by its
/// path; one that needs nothing, or can't be read, isn't among them. None: the game's saves say nothing of it.
#[tauri::command]
pub async fn save_needs(
    state: State<'_>,
    game: String,
    profile: Option<String>,
) -> Answer<Option<HashMap<std::path::PathBuf, Vec<crate::plugin_saves::Needed>>>> {
    use crate::profile_folders::{items, Kind};
    let opened = answer(state.user_data().and_then(|data| ManagedGame::open(data, &game)))?;
    let Some((plugin, form)) = opened.plugin().and_then(|p| Some((p, p.plugin_files()?.saves?))) else {
        return Ok(None); // (it needn't be installed to know that)
    };
    // (without the game its own plugins aren't known; the saves are listed all the same)
    let Some(app_id) = opened.steam_app_id() else { return Ok(None) };
    if !state.steam_apps(false).iter().any(|app| app.app_id == app_id) {
        return Ok(None);
    }
    let (managed, folder) = answer(open_at(&state, &game, profile.as_deref()))?;
    tauri::async_runtime::spawn_blocking(move || {
        let (order, _) = managed.load_order()?;
        let Some((plugins, _)) = plugins_of(&managed, &order, &folder)? else { return Ok(None) };
        let name = managed.setup.existing_profile(profile.as_deref().unwrap_or(managed.profile()))?;
        // (many saves need the same ones: each is looked for once)
        let mut mods: HashMap<String, Option<String>> = HashMap::new();
        let mut needs = HashMap::new();
        let mut saves = items(plugin, &managed.setup.profile_dir(&name), Kind::Saves)?;
        saves.extend(crate::library::save_copies::listed(&managed.setup, plugin)?);
        for save in saves {
            let of_save = match crate::plugin_saves::read(form, &save.path) {
                Ok(of_save) => of_save,
                Err(e) => {
                    log::debug!("{}: {}: {e}", managed.name, save.name);
                    continue;
                }
            };
            let needed = crate::plugin_saves::needed(&of_save, &plugins, |name| {
                mods.entry(name.to_owned()).or_insert_with(|| mod_with(&managed, &order, name)).clone()
            });
            if !needed.is_empty() {
                needs.insert(save.path, needed);
            }
        }
        Ok(Some(needs))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// The mod that is off and has the plugin `name`.
fn mod_with(managed: &ManagedGame, order: &LoadOrder, name: &str) -> Option<String> {
    let files = managed.plugin()?.plugin_files()?;
    order.entries.iter().find_map(|entry| match entry {
        Entry::Mod { name: of, enabled: false, .. } => {
            let file = managed.setup.mods_dir().join(of).join(&files.folder).join(name);
            file.is_file().then(|| of.to_string())
        }
        _ => None,
    })
}

/// Lets `change` change the plugins of a profile and saves their order; it can be undone.
fn edit_plugins(
    state: &AppState,
    (game, profile): (&str, Option<&str>),
    what: &str,
    change: impl FnOnce(&mut Vec<Plugin>) -> Result<()>,
) -> Answer<GameView> {
    let (_, folder) = answer(open_at(state, game, profile))?;
    edit_order(state, game, profile, what, |managed, order| {
        let (mut plugins, _) =
            plugins_of(managed, order, &folder)?.ok_or_else(|| Error::not_found("plugins", managed.name.as_str()))?;
        change(&mut plugins)?;
        order.plugins = core::entries(&order.plugins, &plugins);
        Ok(())
    })
}

/// Takes differences over from the profile `from` into another of the game (#166), all as one change.
#[tauri::command(async)]
pub fn take_over(state: State, game: String, profile: Option<String>, from: String, taken: Taken) -> Answer<GameView> {
    let folder = if taken.has_plugins() { Some(answer(open_at(&state, &game, profile.as_deref()))?.1) } else { None };
    let what = format!("{} difference(s) taken over from {from}", taken.count());
    edit_order(&state, &game, profile.as_deref(), &what, |managed, order| {
        let (theirs, _) = managed.setup.load_order(&managed.setup.existing_profile(&from)?)?;
        taken.apply_to_list(order, &theirs)?;
        let Some(folder) = &folder else { return Ok(()) };
        // (the plugins as the changed mods bring them)
        let (mut plugins, _) =
            plugins_of(managed, order, folder)?.ok_or_else(|| Error::not_found("plugins", managed.name.as_str()))?;
        taken.apply_to_plugins(&mut plugins)?;
        order.plugins = core::entries(&order.plugins, &plugins);
        Ok(())
    })
}

/// Turns plugins on or off.
#[tauri::command(async)]
pub fn set_plugins_enabled(
    state: State,
    game: String,
    profile: Option<String>,
    names: Vec<String>,
    enabled: bool,
) -> Answer<GameView> {
    let what = format!("plugins {} {}", names.join(", "), if enabled { "on" } else { "off" });
    edit_plugins(&state, (&game, profile.as_deref()), &what, |plugins| core::set_enabled(plugins, &names, enabled))
}

/// Moves a plugin right behind the plugin `below`, so that what its archives have wins over that one's.
#[tauri::command(async)]
pub fn move_plugin_below(
    state: State,
    game: String,
    profile: Option<String>,
    name: String,
    below: String,
) -> Answer<GameView> {
    let what = format!("plugin {name} moved below {below}");
    edit_plugins(&state, (&game, profile.as_deref()), &what, |plugins| core::move_below(plugins, &name, &below))
}

/// What games and tools changed in their plugin lists while Stroma was closed, by the game's id: asked once, at its start.
#[tauri::command(async)]
pub fn plugins_left(state: State) -> Answer<Vec<(String, crate::running::RunPlugins)>> {
    Ok(crate::running::plugins_left(answer(state.user_data())?))
}

/// Does to the profile's plugins what a tool, or the game, changed in the list it was given.
#[tauri::command(async)]
pub fn take_over_plugins(
    state: State,
    game: String,
    profile: Option<String>,
    changed: core::Rewritten,
) -> Answer<GameView> {
    let (on, off) = (changed.on.join(", "), changed.off.join(", "));
    let what = format!("plugin list changed during a run: {} moved; on: {on}; off: {off}", changed.moved);
    let view = edit_plugins(&state, (&game, profile.as_deref()), &what, |plugins| {
        core::take_over(plugins, &changed);
        Ok(())
    })?;
    let managed = answer(state.game(&game))?;
    let profile = profile.unwrap_or_else(|| managed.profile().to_string());
    crate::running::plugins_taken_over(&managed, &profile, &changed);
    Ok(view)
}

/// Moves plugins right before the plugin `above` (none: to the end). Master files stay before the others.
#[tauri::command(async)]
pub fn move_plugins(
    state: State,
    game: String,
    profile: Option<String>,
    names: Vec<String>,
    above: Option<String>,
) -> Answer<GameView> {
    let what = format!("plugins {} moved", names.join(", "));
    edit_plugins(&state, (&game, profile.as_deref()), &what, |plugins| core::move_to(plugins, &names, above.as_deref()))
}
