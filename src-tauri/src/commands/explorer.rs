//! Where things are (`locations.rs`: the breadcrumb's pickers, the games' Open Folder), the Explorer view's game
//! folder (#78, `virtual_folder.rs`), and the files Stroma's editor opens besides mods' texts: its own TOML files, the
//! game's own files, its settings files and what a clean-up took out.

use super::*;

/// Every library, its games and their folders, and Stroma's own.
#[tauri::command]
pub async fn locations(state: State<'_>) -> Answer<Vec<crate::locations::Location>> {
    let data = answer(state.user_data())?.clone();
    let apps = state.steam_apps(false);
    tauri::async_runtime::spawn_blocking(move || crate::locations::all(&data, &apps)).await.map_err(|e| e.to_string())
}

/// Shows a folder in Explorer, selected.
#[tauri::command]
pub async fn reveal_location(state: State<'_>, place: crate::locations::Place) -> Answer<()> {
    let path = answer(state.user_data().and_then(|data| place.path(data, &state.steam_apps(false))))?;
    reveal_in_windows(path).await
}

/// Opens a terminal in a folder (VS Code's Open in External Terminal).
#[tauri::command]
pub fn open_terminal(state: State, place: crate::locations::Place) -> Answer<()> {
    let path = answer(state.user_data().and_then(|data| place.path(data, &state.steam_apps(false))))?;
    answer(crate::desktop::open_terminal(&path).map_err(crate::error::io("open a terminal in", path)))
}

/// The entries of folder `path` ('' for the game's folder) of a game's profile (`profile`, else the one in use) as the
/// game sees it, the mods merged in (#78, `virtual_folder.rs`). `fresh`: the profile or its mods changed since the
/// last listing, so its index is compiled again.
#[tauri::command]
pub async fn game_folder(
    state: State<'_>,
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    game: String,
    profile: Option<String>,
    path: String,
    fresh: bool,
) -> Answer<Vec<crate::virtual_folder::Entry>> {
    compiled(&state, folders.inner(), game, profile, fresh, move |c| c.list(&path)).await
}

/// Every folder [`game_folder`] lists, by path, with its entries (the Explorer's Expand Folders).
#[tauri::command]
pub async fn game_folders(
    state: State<'_>,
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    game: String,
    profile: Option<String>,
) -> Answer<Vec<(String, Vec<crate::virtual_folder::Entry>)>> {
    compiled(&state, folders.inner(), game, profile, false, crate::virtual_folder::Compiled::list_all).await
}

/// How many files [`find_game_files`] gives.
const FOUND: usize = 50;

/// The files of the game's folder, as [`game_folder`] has it, whose path has the words of `typed` (Ctrl+P): which mod
/// each comes from.
#[tauri::command]
pub async fn find_game_files(
    state: State<'_>,
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    game: String,
    profile: Option<String>,
    typed: String,
    fresh: bool,
) -> Answer<Vec<crate::virtual_folder::Found>> {
    compiled(&state, folders.inner(), game, profile, fresh, move |c| Ok(c.find(&typed, FOUND))).await
}

/// What `read` reads of a profile's compiled index (`fresh`: compiled again).
async fn compiled<T: Send + 'static>(
    state: &AppState,
    folders: &crate::virtual_folder::Folders,
    game: String,
    profile: Option<String>,
    fresh: bool,
    read: impl FnOnce(&crate::virtual_folder::Compiled) -> Result<T> + Send + 'static,
) -> Answer<T> {
    let (managed, folder) = answer(super::game_check::open_at(state, &game, profile.as_deref()))?;
    let folders = folders.clone();
    let answered = tauri::async_runtime::spawn_blocking(move || {
        let profile = managed.profile().to_owned();
        let plugin = managed.plugin();
        let compiled = folders.get(&game, &profile, fresh, || {
            let (order, _) = managed.load_order()?;
            crate::virtual_folder::Compiled::new(&game, &profile, &managed.setup, &order, &folder, plugin)
        })?;
        read(&compiled)
    })
    .await
    .map_err(|e| e.to_string())?;
    answer(answered)
}

/// Shows the real files behind `paths` of the game's folder (ones [`game_folder`] listed for the profile last listed)
/// in File Explorer: the winning mod's copy, or the game's own.
#[tauri::command]
pub async fn reveal_game_files(
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    game: String,
    paths: Vec<String>,
) -> Answer<()> {
    let real = |path: &String| folders.listed(&game, path)?.real.ok_or_else(|| Error::not_found("file", path.as_str()));
    let files = answer(paths.iter().map(real).collect::<Result<_>>())?;
    super::launch::reveal_all(files).await
}

/// A file Stroma's editor opens that isn't a mod's text: Settings.toml, Keybindings.toml, a game's Game.toml (as VS
/// Code's user, keybindings and workspace settings files), or one of the game's own files (read only).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EditorFile {
    Settings,
    Keybindings,
    Game {
        game: String,
    },
    /// A file of the game's folder the Explorer listed (`path` in it).
    InGame {
        game: String,
        path: String,
    },
    /// A mod's text file (`path` in its folder).
    Mod {
        game: String,
        #[serde(rename = "mod")]
        name: String,
        path: String,
    },
    /// The settings file `name` the Saves view lists for `profile`: its own, or the shared one.
    OwnSettings {
        game: String,
        profile: String,
        name: String,
    },
    /// A file of `Game Output` (`path` in it), the one `profile` has of its own (none: the shared one).
    Output {
        game: String,
        #[serde(default)]
        profile: Option<String>,
        path: String,
    },
    /// A file of Found Files (`path` in the clean-up `folder`).
    Found {
        game: String,
        folder: String,
        path: String,
    },
}

impl EditorFile {
    /// Where it is; Settings.toml and Keybindings.toml written first when missing, as their Open (TOML) commands do.
    fn path(&self, state: &AppState, folders: &crate::virtual_folder::Folders) -> Result<std::path::PathBuf> {
        match self {
            Self::Settings => super::shortcuts::settings_file_written(state),
            Self::Keybindings => super::shortcuts::keybindings_file_written(state),
            Self::Game { game } => {
                Ok(ManagedGame::open(state.user_data()?, game)?.setup.dir.join(crate::games::GAME_FILE))
            }
            Self::InGame { game, path } => {
                folders.listed(game, path)?.real.ok_or_else(|| Error::not_found("file", path.as_str()))
            }
            Self::Mod { game, name, path } => {
                let setup = ManagedGame::open(state.user_data()?, game)?.setup;
                let inside = crate::library::mod_files::inside(path)?;
                Ok(setup.mods_dir().join(setup.existing_mod(name)?).join(inside))
            }
            Self::OwnSettings { game, profile, name } => {
                let game = ManagedGame::open(state.user_data()?, game)?;
                let plugin = super::mod_list::own_folders_plugin(&game)?;
                let dir = game.setup.profile_dir(&game.setup.existing_profile(profile)?);
                crate::profile_folders::settings_file(plugin, &dir, name)
            }
            Self::Output { game, profile, path } => {
                let setup = state.game(game)?.setup;
                let dir = match profile {
                    // (never the shared one in its place: another file)
                    Some(name) => setup
                        .profile_dir(&setup.existing_profile(name)?)
                        .join(crate::profile_folders::Kind::Output.dir()),
                    None => setup.shared_output_dir(),
                };
                Ok(dir.join(crate::library::mod_files::inside(path)?))
            }
            Self::Found { game, folder, path } => {
                ManagedGame::open(state.user_data()?, game)?.setup.found_file(folder, Some(path))
            }
        }
    }
}

/// Where a file of Stroma's editor is (Copy Path in its tab's menu).
#[tauri::command]
pub fn editor_file_path(
    state: State,
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    file: EditorFile,
) -> Answer<String> {
    Ok(answer(file.path(&state, &folders))?.to_string_lossy().into_owned())
}

/// Shows a file of Stroma's editor in File Explorer, selected.
#[tauri::command]
pub async fn reveal_editor_file(
    state: State<'_>,
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    file: EditorFile,
) -> Answer<()> {
    let path = answer(file.path(&state, &folders))?;
    reveal_in_windows(path).await
}

/// Reads a file for Stroma's editor.
#[tauri::command]
pub async fn editor_file(
    state: State<'_>,
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    file: EditorFile,
) -> Answer<crate::library::mod_texts::TextView> {
    let path = answer(file.path(&state, &folders))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let read = move || crate::library::mod_texts::read_text(&path, &name);
    answer(tauri::async_runtime::spawn_blocking(read).await.map_err(|e| e.to_string())?)
}

/// Saves a file of Stroma's editor, read with `stamp`: its new stamp; none: it changed on the disk since, and wasn't
/// saved. Settings.toml and Keybindings.toml apply as they are watched; a Game.toml that wouldn't read is refused (the
/// game would be lost to Stroma), and one the game can't open with is put back. A settings file and one of `Game
/// Output` aren't saved while the game runs, which writes them too. The game's own files and found ones are only read.
#[tauri::command]
pub fn save_editor_file(
    state: State,
    folders: tauri::State<'_, crate::virtual_folder::Folders>,
    file: EditorFile,
    text: String,
    encoding: crate::library::mod_texts::Encoding,
    stamp: Option<String>,
) -> Answer<Option<String>> {
    answer((|| {
        let path = file.path(&state, &folders)?;
        match &file {
            EditorFile::InGame { path: shown, .. } => {
                Err(Error::refused("File", shown.as_str(), "the game's own files are only read"))
            }
            EditorFile::Found { path: shown, .. } => Err(Error::refused(
                "File",
                shown.as_str(),
                "a found file is only read: put it back, or make a mod of it",
            )),
            EditorFile::OwnSettings { game, .. } | EditorFile::Output { game, .. } => {
                let data = state.user_data()?;
                let managed = ManagedGame::open(data, game)?;
                state.hold(data, &managed)?;
                if let Some(busy) = crate::running::busy(&managed.id.to_string(), managed.name.as_str()) {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    return Err(Error::refused(
                        "File",
                        name,
                        format!("{busy} and may write it too: save it after that"),
                    ));
                }
                let saved = crate::library::mod_texts::save_text(&path, &text, encoding, stamp.as_deref())?;
                Ok(saved.map(|(_, after)| after))
            }
            // (its own command keeps what was changed: save_mod_text)
            EditorFile::Mod { path: shown, .. } => {
                Err(Error::refused("File", shown.as_str(), "it is saved with its mod"))
            }
            EditorFile::Game { game } => {
                toml::from_str::<crate::games::GameFile>(&text)
                    .map_err(|e| Error::Parse { path: path.clone(), message: e.message().to_owned() })?;
                let data = state.user_data()?;
                state.hold(data, &ManagedGame::open(data, game)?)?;
                let before = std::fs::read(&path).map_err(crate::error::io("read", &path))?;
                let saved = crate::library::mod_texts::save_text(&path, &text, encoding, stamp.as_deref())?;
                if let Err(e) = ManagedGame::open(data, game) {
                    crate::files::write_atomic(&path, &before)?;
                    return Err(e);
                }
                Ok(saved.map(|(_, after)| after))
            }
            EditorFile::Settings | EditorFile::Keybindings => {
                let saved = crate::library::mod_texts::save_text(&path, &text, encoding, stamp.as_deref())?;
                Ok(saved.map(|(_, after)| after))
            }
        }
    })())
}
