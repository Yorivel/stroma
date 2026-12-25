//! Tools (#65, core: `library::tools`).

use super::*;

/// A game's tools for the Tools view: its own program first (the plugin's; None without one), then `Tools.toml`'s.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsView {
    /// The game's own program, as the tools file writes one (`%GAME%\\...`).
    game_exe: Option<String>,
    tools: Vec<crate::library::tools::Tool>,
}

/// The game's tools.
#[tauri::command]
pub async fn tools(state: State<'_>, game: String) -> Answer<ToolsView> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<ToolsView> {
        let managed = ManagedGame::open(&data, &game)?;
        let game_exe = managed
            .plugin()
            .map(|p| format!("{}\\{}", crate::library::tools::GAME_PREFIX, p.game().exe.replace('/', "\\")));
        Ok(ToolsView { game_exe, tools: crate::library::tools::tools(&managed.setup)? })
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

/// Windows' file picker for a tool's program; the program as the tools file writes it (`%GAME%\\...`, a path in the
/// game's library folder, or in full), None if cancelled.
#[tauri::command]
pub async fn pick_tool(window: tauri::WebviewWindow, state: State<'_>, game: String) -> Answer<Option<String>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let folder = installed(&state, &managed, false).map_or_else(|_| std::path::PathBuf::new(), |app| app.folder);
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    tauri::async_runtime::spawn_blocking(move || {
        let title = format!("Add a Tool for {}", managed.name.as_str());
        let picked = crate::desktop::pick_files(hwnd, &title, ("Programs", &["exe", "bat", "cmd"]), "&Add");
        picked.first().map(|exe| crate::library::tools::written(&managed.setup, &folder, exe))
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

/// A program among a mod's files as a tool (named after it, seeing the mods): what its Run and Add to Tools use. A tool
/// mod whose files go into the game starts in its folder there (a mod's files sit as the game sees them), and its
/// program at its place there too ([`run_program`]: it exists there only through the VFS).
#[tauri::command]
pub fn mod_program(state: State, game: String, name: String, path: String) -> Answer<crate::library::tools::Tool> {
    answer(state.user_data().and_then(|data| {
        let setup = ManagedGame::open(data, &game)?.setup;
        let folder = setup.existing_mod(&name)?;
        let exe = setup.mods_dir().join(&folder).join(crate::library::mod_files::inside(&path)?);
        let stem = exe.file_stem().map_or_else(|| path.clone(), |s| s.to_string_lossy().into_owned());
        let game = crate::library::tools::GAME_PREFIX;
        let start_in = if setup.mod_info(&folder).tool == Some(crate::library::mod_info::ToolFiles::Game) {
            path.rsplit_once('\\').map_or_else(|| game.to_owned(), |(place, _)| format!("{game}\\{place}"))
        } else {
            String::new()
        };
        Ok(crate::library::tools::Tool {
            name: stem,
            // (in the library, never in the game's folder: no game folder needed)
            exe: crate::library::tools::written(&setup, std::path::Path::new(""), &exe),
            arguments: String::new(),
            start_in,
            sees_mods: true,
            output: String::new(),
        })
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
    let arguments = crate::library::tools::split_arguments(&tool.arguments);
    let name = managed.name.to_string();
    if !tool.sees_mods {
        answer(
            std::process::Command::new(&exe)
                .args(&arguments)
                .current_dir(&start_in)
                .spawn()
                .map_err(crate::error::io("start", &exe)),
        )?;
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
    let mut output_mod = None;
    let output = if tool.output.is_empty() {
        managed.setup.output_dir()
    } else {
        let folder = answer(managed.setup.existing_mod(&tool.output).map_err(|_| {
            Error::refused("Tool", &tool.name, format!("its output mod {} isn't there any more", tool.output))
        }))?;
        output_mod = Some(folder.clone());
        managed.setup.mods_dir().join(folder)
    };
    answer(state.hold(&data, &managed))?;
    let launching = answer(Launching::new(&managed, steam_app.app_id))?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>> {
        // (no edit at work: the order as the last one left it, and its files stay until they are listed)
        let turn = alone(&managed.id.to_string());
        managed.save_mod_list()?;
        let (order, _) = managed.load_order()?;
        let profile_dir = managed.setup.profiles_dir().join(managed.profile());
        let ready = prepare_mods(&app, &name, &managed.setup, &order, &profile_dir, &steam_app.folder, plugin)?;
        drop(turn);
        let profile = managed.profile().to_owned();
        // (a program the mods put into the game, a tool mod's "Into the Game", starts at its place there)
        let place = ready
            .index
            .files()
            .find(|p| p.source.as_os_str().eq_ignore_ascii_case(exe.as_os_str()))
            .map(|p| steam_app.folder.join(&p.path));
        if let Some(place) = &place {
            log::info!("{name}: tool {} runs at its place in the game, {}", tool.name, place.display());
        }
        // (no start folder: its own, there)
        let start_in = match place.as_deref().and_then(std::path::Path::parent) {
            Some(own) if tool.start_in.trim().is_empty() => own.to_owned(),
            _ => start_in,
        };
        let order_file = crate::tool_order::Before::note(plugin, &output)?;
        let followed =
            crate::running::Tool { name: tool.name, folder: steam_app.folder.clone(), output: output_mod, order_file };
        launching.start_exe(&app, data.clone(), &profile, Some(followed), || {
            let run = crate::folder_dll::ToolRun {
                exe: &exe,
                arguments: &arguments,
                start_in: &start_in,
                output: &output,
                place: place.as_deref(),
            };
            crate::folder_dll::start_tool(&data, &managed.setup, &steam_app.folder, run)
        })?;
        Ok(ready.notes)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(answer)
}
