//! The Storage page (#39, storage.rs).

use super::*;

/// The libraries this PC knows, with their drives and games counted.
#[tauri::command]
pub async fn storage(state: State<'_>) -> Answer<Vec<crate::storage::LibraryView>> {
    let data = answer(state.user_data())?.clone();
    tauri::async_runtime::spawn_blocking(move || crate::storage::libraries(&data)).await.map_err(|e| e.to_string())
}

/// The sizes of a game's mods in bytes, by name: the mod list's Size column (every file walked, off the main thread).
#[tauri::command]
pub async fn mod_sizes(state: State<'_>, game: String) -> Answer<std::collections::BTreeMap<String, u64>> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    let sizes = tauri::async_runtime::spawn_blocking(move || crate::storage::mod_sizes(&managed));
    answer(sizes.await.map_err(|e| e.to_string())?)
}

/// The room a game takes (every file walked, off the main thread).
#[tauri::command]
pub async fn storage_sizes(state: State<'_>, game: String) -> Answer<crate::storage::Sizes> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    tauri::async_runtime::spawn_blocking(move || crate::storage::sizes(&data, &managed))
        .await
        .map_err(|e| e.to_string())
}

/// "Forget Library...": asks first (Windows' dialog), then this PC no longer lists the library; its files stay.
/// Refused while one of its games is held by this Stroma (open in it). Whether it was forgotten.
#[tauri::command]
pub async fn forget_library(window: tauri::WebviewWindow, state: State<'_>, library: String) -> Answer<bool> {
    let data = answer(state.user_data())?.clone();
    let dir = crate::libraries::known(&data)
        .into_iter()
        .find(|f| f.id == library)
        .map(|f| f.library.map_or(f.was_at, |l| l.dir));
    let dir = answer(dir.ok_or_else(|| Error::not_found("library", library.as_str())))?;
    if lock(&state.locks).keys().any(|game| game.starts_with(&format!("{library}/"))) {
        return Err(Error::refused("library", dir.display().to_string(), "one of its games is open").to_string());
    }
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let message = format!("Forget the library {}?", dir.display());
    let detail = "Stroma stops listing it and its games. Nothing is deleted: Add Library... or opening its \
                  Library.stromalibrary brings it back."
        .to_owned();
    let asked = tauri::async_runtime::spawn_blocking(move || {
        crate::desktop::ask(hwnd, crate::desktop::DialogKind::Info, &message, &detail, &["&Forget"], 0)
    })
    .await
    .map_err(|e| e.to_string())?;
    if asked.is_none() {
        return Ok(false);
    }
    answer(crate::libraries::forget(&data, &library))?;
    Ok(true)
}

/// "Remove from Stroma...": asks first (the mods and profiles go, the downloads in the game's own folder go too or
/// stay), then takes the game out (`ManagedGame::remove`); the game itself stays installed. Whether it was removed.
#[tauri::command]
pub async fn remove_game(window: tauri::WebviewWindow, state: State<'_>, game: String) -> Answer<bool> {
    let data = answer(state.user_data())?.clone();
    let managed = answer(ManagedGame::open(&data, &game))?;
    answer(state.hold(&data, &managed))?;
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let downloads = managed.setup.downloads_dir();
    let has_downloads = crate::files::size_of(&downloads) > 0;
    let library = managed.setup.dir.parent().map_or_default(std::path::Path::to_path_buf);
    let (mods, profiles) =
        (crate::storage::count(&managed.setup.mods_dir()), crate::storage::count(&managed.setup.profiles_dir()));
    let name = managed.name.to_string();
    let message = format!("Remove {name} from Stroma?");
    let detail = format!(
        "Its {mods} {} and {profiles} {} in {} go to the Recycle Bin{}. The game itself stays installed.",
        if mods == 1 { "mod" } else { "mods" },
        if profiles == 1 { "profile" } else { "profiles" },
        library.display(),
        if has_downloads { ", and its downloads too unless you keep them" } else { "" },
    );
    let buttons: &[&str] =
        if has_downloads { &["&Remove Mods and Downloads", "Remove Mods, &Keep Downloads"] } else { &["&Remove"] };
    let asked = tauri::async_runtime::spawn_blocking({
        let buttons: Vec<String> = buttons.iter().map(|b| (*b).to_owned()).collect();
        move || {
            let buttons: Vec<&str> = buttons.iter().map(String::as_str).collect();
            crate::desktop::ask(hwnd, crate::desktop::DialogKind::Warning, &message, &detail, &buttons, 0)
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(choice) = asked else { return Ok(false) };
    // (its lock file is in the folder: given up first)
    lock(&state.locks).remove(&managed.id.to_string());
    let removed = tauri::async_runtime::spawn_blocking(move || managed.remove(&data, choice == 1))
        .await
        .map_err(|e| e.to_string())?;
    answer(removed)?;
    Ok(true)
}

/// Opens a library's folder (or the folder of its game `game`) in Explorer.
#[tauri::command]
pub async fn open_library_folder(
    window: tauri::WebviewWindow,
    state: State<'_>,
    library: String,
    game: Option<String>,
) -> Answer<()> {
    let data = answer(state.user_data())?.clone();
    let found = answer(crate::libraries::find(&data, &library))?;
    let dir = match game {
        Some(name) => found.dir.join(answer(FolderName::new(&name))?),
        None => found.dir,
    };
    open_in_windows(window, dir).await
}

/// Make Default for This Drive (#43), ticked: Add Game puts the games installed on the library's drive into it (`on`),
/// or into the drive's `StromaLibrary` again.
#[tauri::command]
pub fn set_drive_default(state: State, library: String, on: bool) -> Answer<()> {
    answer(state.user_data().and_then(|data| crate::libraries::set_drive_default(data, &library, on)))
}
