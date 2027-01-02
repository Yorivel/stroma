//! Tools (#65, core: `library::tools`).

use super::*;
use crate::library::made_with::MadeWith;

/// A game's tools for the Tools view: its own program first (the plugin's; None without one), then `Tools.toml`'s.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsView {
    /// The game's own program, as the tools file writes one (`%GAME%\\...`).
    game_exe: Option<String>,
    tools: Vec<crate::library::tools::Tool>,
    /// The names of those whose program isn't there.
    missing: Vec<String>,
    /// The names of those with a finished mod in their own folder, which isn't among the mods yet.
    made: Vec<String>,
    /// The mod each tool's finished mod becomes, by the tool's name ([`crate::library::tools::made_into`]).
    made_into: HashMap<String, String>,
}

/// The game's tools.
#[tauri::command]
pub async fn tools(state: State<'_>, game: String) -> Answer<ToolsView> {
    use crate::library::tools as core;
    let data = answer(state.user_data())?.clone();
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || -> Result<ToolsView> {
        let managed = ManagedGame::open(&data, &game)?;
        let folder = managed.steam_app_id().and_then(|id| apps.iter().find(|a| a.app_id == id)).map(|a| &a.folder);
        let game_exe = managed
            .plugin()
            .map(|p| format!("{}\\{}", crate::library::tools::GAME_PREFIX, p.game().exe.replace('/', "\\")));
        let tools = core::tools(&managed.setup)?;
        // (one in the folder of a game that isn't installed: nothing to say of it)
        let gone = |t: &&core::Tool| {
            let base =
                if t.exe.starts_with(core::GAME_PREFIX) { folder.cloned() } else { Some(std::path::PathBuf::new()) };
            base.is_some_and(|base| !core::resolve(&managed.setup, &base, &t.exe).is_file())
        };
        let missing = tools.iter().filter(gone).map(|t| t.name.clone()).collect();
        let known = managed.plugin().map_or(&[][..], stroma_game_api::GamePlugin::known_tools);
        let base = folder.cloned().unwrap_or_default();
        let has_made = |t: &&core::Tool| {
            core::makes(known, &core::resolve(&managed.setup, &base, &t.exe))
                .is_some_and(|made| crate::library::mod_files::has_files(&made.folder))
        };
        let made = tools.iter().filter(has_made).map(|t| t.name.clone()).collect();
        let made_into = tools.iter().map(|t| (t.name.clone(), core::made_into(&tools, t))).collect();
        Ok(ToolsView { game_exe, tools, missing, made, made_into })
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Puts the finished mod that `tool` made in its own folder among the mods as `name`: a new one, on, or in the place of
/// the one of that name.
#[tauri::command(async)]
pub fn take_tool_mod(
    state: State,
    game: String,
    profile: Option<String>,
    tool: String,
    name: String,
) -> Answer<GameView> {
    use crate::library::tools as core;
    let apps = state.steam_apps(false);
    change_files(&state, &game, profile.as_deref(), |g| {
        let judge = judge(&apps, g);
        let nothing = || Error::refused("Tool", &tool, "there is no finished mod in its folder any more");
        let found = core::tools(&g.setup)?.into_iter().find(|t| t.name == tool).ok_or_else(nothing)?;
        let exe = core::resolve(&g.setup, judge.game.unwrap_or(std::path::Path::new("")), &found.exe);
        let known = g.plugin().map_or(&[][..], stroma_game_api::GamePlugin::known_tools);
        let made = core::makes(known, &exe)
            .map(|made| made.folder)
            .filter(|made| crate::library::mod_files::has_files(made))
            .ok_or_else(nothing)?;
        let name = FolderName::new(&name)?;
        if g.setup.has_mod(&name) {
            g.setup.may_change_mods(&[name.as_str()])?;
        } else {
            g.setup.may_change_list(g.profile())?;
        }
        if core::take_made(&g.setup, &tool, &made, &name, judge)? {
            let (mut order, _) = g.load_order()?;
            order.set_enabled(name.as_str(), true)?;
            g.save_load_order(&order)?;
        }
        Ok(())
    })
}

/// The user says that what a tool made still does, though it was made with other mods: the note on the mod `name` goes.
#[tauri::command]
pub async fn dismiss_outdated(state: State<'_>, game: String, profile: Option<String>, name: String) -> Answer<bool> {
    let (managed, folder) = answer(super::game_check::open_at(&state, &game, profile.as_deref()))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<bool> {
        let _turn = alone(&managed.id.to_string());
        let (order, _) = managed.load_order()?;
        let (index, layers) = crate::session::compile(&managed.setup, &order, &folder, managed.plugin())?;
        let known = managed.plugin().map_or(&[][..], stroma_game_api::GamePlugin::known_tools);
        crate::library::made_with::dismiss(&managed.setup, known, (&index, &layers), &name)?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// Writes the game's tools (the Tools view's edits, in their order).
#[tauri::command]
pub async fn save_tools(state: State<'_>, game: String, tools: Vec<crate::library::tools::Tool>) -> Answer<bool> {
    let data = answer(state.user_data())?.clone();
    // (true, not nothing: the interface reads a reply of nothing as a failure and puts the list back)
    tauri::async_runtime::spawn_blocking(move || -> Result<bool> {
        let managed = ManagedGame::open(&data, &game)?;
        crate::library::tools::save(&managed.setup, &tools)?;
        log::info!("{game}: {} tool(s) saved", tools.len());
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

/// A program picked to be a tool.
#[derive(Debug, Serialize)]
pub struct PickedTool {
    tool: crate::library::tools::Tool,
    /// Its name and arguments are known.
    known: bool,
}

/// The tools known for the game that are installed on this PC and aren't among its tools yet.
#[tauri::command]
pub async fn installed_tools(state: State<'_>, game: String) -> Answer<Vec<crate::library::tools::Tool>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let Some(plugin) = managed.plugin().filter(|p| !p.known_tools().is_empty()) else { return Ok(Vec::new()) };
    let folder = answer(installed(&state, &managed, false))?.folder;
    tauri::async_runtime::spawn_blocking(move || {
        answer(crate::library::tools::installed(&managed.setup, plugin.known_tools(), &folder))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Windows' file picker for a tool's program; the tool it is, its program as the tools file writes it (`%GAME%\\...`, a
/// path in the game's library folder, or in full). None if cancelled.
#[tauri::command]
pub async fn pick_tool(window: tauri::WebviewWindow, state: State<'_>, game: String) -> Answer<Option<PickedTool>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let folder = installed(&state, &managed, false).map_or_else(|_| std::path::PathBuf::new(), |app| app.folder);
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || {
        let title = format!("Add a Tool for {}", managed.name.as_str());
        let picked = crate::desktop::pick_files(hwnd, &title, ("Programs", &["exe", "bat", "cmd"]), "&Add");
        let known = managed.plugin().map_or(&[][..], stroma_game_api::GamePlugin::known_tools);
        picked.first().map(|exe| {
            let exe = crate::library::tools::written(&managed.setup, &folder, exe);
            let (tool, known) = crate::library::tools::of_program(known, exe);
            PickedTool { tool, known }
        })
    })
    .await
    .map_err(|e| e.to_string())
}

/// Shows the program of tool `index` (None: the game's own) in Explorer.
#[tauri::command]
pub async fn reveal_tool(state: State<'_>, game: String, index: Option<usize>) -> Answer<()> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let folder = answer(installed(&state, &managed, false))?.folder;
    let exe = match index {
        None => managed.plugin().map(|p| folder.join(p.game().exe)),
        Some(i) => answer(crate::library::tools::tools(&managed.setup))?
            .get(i)
            .map(|t| crate::library::tools::resolve(&managed.setup, &folder, &t.exe)),
    };
    let exe = answer(exe.ok_or_else(|| Error::not_found("tool", &game)))?;
    reveal_in_windows(exe).await
}

/// Runs tool `index` of the game's tools file (the game's own program is Launch, not this).
#[tauri::command]
pub async fn run_tool(app: tauri::AppHandle, state: State<'_>, game: String, index: usize) -> Answer<Vec<String>> {
    let managed = answer(state.game(&game))?;
    let tools = answer(crate::library::tools::tools(&managed.setup))?;
    let tool = answer(tools.get(index).cloned().ok_or_else(|| Error::not_found("tool", index.to_string())))?;
    run_program(app, state, game, tool).await
}

/// The folder that what `tool` writes into the game goes into, and which mod's that is (none: Game Output). The tool sees
/// it as part of the game: so it isn't the mod of its last run when it makes that `anew`.
fn output_of(
    setup: &crate::library::GameSetup,
    tool: &crate::library::tools::Tool,
    anew: bool,
) -> Result<(std::path::PathBuf, Option<FolderName>)> {
    if tool.output.is_empty() || anew {
        return Ok((setup.output_dir(), None));
    }
    let folder = setup.existing_mod(&tool.output).map_err(|_| {
        Error::refused("Tool", &tool.name, format!("its output mod {} isn't there any more", tool.output))
    })?;
    Ok((setup.mods_dir().join(&folder), Some(folder)))
}

/// Where in the game the mods put the program `exe` (a tool mod's "Into the Game"): it starts there.
fn place_in_game(index: &stroma_vfs::Index, exe: &std::path::Path) -> Option<String> {
    index.files().find(|p| p.source.as_os_str().eq_ignore_ascii_case(exe.as_os_str())).map(|p| p.path.clone())
}

/// The folder of its own that the tool at the game path `program` has. None: it lies at the top, or right in one of the
/// game's folders (Pandora in `Data`), where what it writes is its work.
fn own_folder(program: &str) -> Option<&str> {
    program.rsplit_once('\\').map(|(folder, _)| folder).filter(|folder| folder.contains('\\'))
}

/// Starts the program `exe` as it is, without the mods.
fn start_alone(exe: &std::path::Path, arguments: &[String], start_in: &std::path::Path) -> Result<()> {
    let started = std::process::Command::new(exe).args(arguments).current_dir(start_in).spawn();
    started.map(drop).map_err(crate::error::io("start", exe))
}

/// What of the `mods` `tool` works with, for one whose work can be outdated. (One that fills a folder of its own
/// left the mod of its last run out.)
fn works_with(
    setup: &crate::library::GameSetup,
    plugin: &dyn stroma_game_api::GamePlugin,
    tool: &crate::library::tools::Tool,
    mods: crate::library::made_with::Mods,
    output: Option<&FolderName>,
) -> Option<MadeWith> {
    let known = crate::library::tools::known_as(plugin.known_tools(), &tool.exe).filter(|known| known.notes_mods())?;
    Some(MadeWith::now(setup, known, mods, output.map_or("", FolderName::as_str)))
}

/// Turns off the mod `last`, which a tool made in its last run and makes from the start now, for this run only.
fn leave_out(order: &mut LoadOrder, last: &str) {
    for entry in &mut order.entries {
        if let Entry::Mod { name, enabled: enabled @ true, .. } = entry {
            if crate::files::same_name(name, last) {
                *enabled = false;
                log::info!("{last} is left out while its tool makes it anew");
            }
        }
    }
}

/// A program among a mod's files as a tool (named after it, seeing the mods): what its Run and Add to Tools use. A tool
/// mod whose files go into the game starts in its folder there (a mod's files sit as the game sees them), and its
/// program at its place there too ([`run_program`]: it exists there only through the VFS).
#[tauri::command]
pub fn mod_program(state: State, game: String, name: String, path: String) -> Answer<crate::library::tools::Tool> {
    answer(state.user_data().and_then(|data| {
        let managed = ManagedGame::open(data, &game)?;
        let known = managed.plugin().map_or(&[][..], stroma_game_api::GamePlugin::known_tools);
        let setup = managed.setup;
        let folder = setup.existing_mod(&name)?;
        let exe = setup.mods_dir().join(&folder).join(crate::library::mod_files::inside(&path)?);
        let game = crate::library::tools::GAME_PREFIX;
        let start_in = if setup.mod_info(&folder).tool == Some(crate::library::mod_info::ToolFiles::Game) {
            path.rsplit_once('\\').map_or_else(|| game.to_owned(), |(place, _)| format!("{game}\\{place}"))
        } else {
            String::new()
        };
        // (in the library, never in the game's folder: no game folder needed)
        let exe = crate::library::tools::written(&setup, std::path::Path::new(""), &exe);
        let (tool, _) = crate::library::tools::of_program(known, exe);
        Ok(crate::library::tools::Tool { start_in, ..tool })
    }))
}

/// Runs a tool, listed or not (a mod's program). One that sees the mods gets the profile's mods prepared as for a
/// launch and runs through Stroma's file system; the notes of preparing them are answered. It takes the game's place
/// while it runs (#56, `running.rs`): the window locks, the game can't start under it, and its process is followed
/// until it has ended (`game-ended`, with the tool's name, says what it wrote to Game Output). One that doesn't see the
/// mods just starts, beside anything.
#[tauri::command]
pub async fn run_program(
    app: tauri::AppHandle,
    state: State<'_>,
    game: String,
    tool: crate::library::tools::Tool,
) -> Answer<Vec<String>> {
    use stroma_game_api::Start;
    let (data, managed, steam_app, _) = answer(vanilla_target(&state, &game))?;
    let resolve = |path: &str| crate::library::tools::resolve(&managed.setup, &steam_app.folder, path);
    let exe = resolve(&tool.exe);
    if !exe.is_file() {
        return Err(
            Error::refused("Tool", &tool.name, format!("its program isn't there ({})", exe.display())).to_string()
        );
    }
    let start_in =
        if tool.start_in.trim().is_empty() { exe.parent().map(Into::into) } else { Some(resolve(&tool.start_in)) };
    let start_in = start_in.unwrap_or_else(|| steam_app.folder.clone());
    let arguments = crate::library::tools::arguments(&managed.setup, &tool, &steam_app.folder);
    let name = managed.name.to_string();
    if !tool.sees_mods {
        answer(start_alone(&exe, &arguments, &start_in))?;
        log::info!("{name}: tool {} started without the mods ({})", tool.name, exe.display());
        return Ok(Vec::new());
    }
    let plugin = answer(managed.plugin().ok_or_else(|| {
        Error::refused("Tool", &tool.name, format!("Stroma has no plugin for {name} yet, so its mods can't be served"))
    }))?;
    if plugin.folder_dll().is_none() && !matches!(plugin.start(), Start::Exe { .. }) {
        return Err(Error::refused(
            "Tool",
            &tool.name,
            format!("{name}'s mods are put into its folder rather than served, so a tool can't see them yet; turn off Sees the Mods to run it as it is"),
        )
        .to_string());
    }
    // (its mods are prepared again for the tool: not under the game playing them)
    if let Some(busy) = crate::running::busy(&game, &name) {
        let reason = format!("{busy}: a tool that sees the mods starts once it has ended (or turn off Sees the Mods)");
        return Err(Error::refused("Tool", &tool.name, reason).to_string());
    }
    let makes = crate::library::tools::makes(plugin.known_tools(), &exe);
    let anew = makes.as_ref().is_some_and(|made| made.anew);
    let (output, output_mod) = answer(output_of(&managed.setup, &tool, anew))?;
    answer(state.hold(&data, &managed))?;
    let launching = answer(Launching::new(&managed, steam_app.app_id))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>> {
        // (no edit at work: the order as the last one left it, and its files stay until they are listed)
        let turn = alone(&managed.id.to_string());
        managed.save_mod_list()?;
        let (mut order, _) = managed.load_order()?;
        if anew {
            let list = crate::library::tools::tools(&managed.setup)?;
            leave_out(&mut order, &crate::library::tools::made_into(&list, &tool));
        }
        let profile_dir = managed.setup.profiles_dir().join(managed.profile());
        let ready = prepare_mods(&app, &name, &managed.setup, (&order, None), &profile_dir, &steam_app.folder, plugin)?;
        drop(turn);
        let profile = managed.profile().to_owned();
        let in_game = place_in_game(&ready.index, &exe);
        let own = in_game.as_deref().and_then(own_folder).map(str::to_owned);
        let made_with = works_with(&managed.setup, plugin, &tool, (&ready.index, &ready.layers), output_mod.as_ref());
        let place = in_game.map(|path| steam_app.folder.join(path));
        if let Some(place) = &place {
            log::info!("{name}: tool {} runs at its place in the game, {}", tool.name, place.display());
        }
        let start_in = match place.as_deref().and_then(std::path::Path::parent) {
            Some(own) if tool.start_in.trim().is_empty() => own.to_owned(),
            _ => start_in,
        };
        let order_file = crate::tool_order::Before::note(plugin, &output)?;
        let followed = crate::running::Tool {
            name: tool.name,
            folder: steam_app.folder.clone(),
            output: output_mod,
            makes,
            order_file,
            made_with,
            own,
        };
        // (what is left of an earlier run would be taken for this one's)
        let made_before = followed.makes.clone().filter(|made| made.anew);
        if let Some(made) = &made_before {
            made.set_aside()?;
        }
        let started = launching.start_exe(&app, data.clone(), Some(&profile), Some(followed), || {
            let run = crate::folder_dll::ToolRun {
                exe: &exe,
                arguments: &arguments,
                start_in: &start_in,
                output: &output,
                place: place.as_deref(),
            };
            crate::folder_dll::start_tool(&data, &managed.setup, &steam_app.folder, run)
        });
        if let (Err(_), Some(made)) = (&started, &made_before) {
            made.run_ended(false);
        }
        started?;
        Ok(ready.notes)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_right_in_one_of_the_games_folders_has_none_of_its_own() {
        assert_eq!(own_folder(r"Data\CalienteTools\BodySlide\BodySlide.exe"), Some(r"Data\CalienteTools\BodySlide"));
        assert_eq!(own_folder(r"Data\Pandora Behaviour Engine+.exe"), None);
        assert_eq!(own_folder("Tool.exe"), None);
    }
}
