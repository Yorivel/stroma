//! The commands the interface calls (`invoke("name", args)` in TypeScript), and the state they share. Each command
//! is thin: it checks its input, calls the module that does the work, and turns errors into messages the interface
//! can show.

use std::sync::Mutex;

use crate::workspace::placement::{self, Notice};
use crate::workspace::settings::Settings;
use crate::workspace::Workspace;

/// What the commands share, kept by Tauri for the app's lifetime.
pub struct State {
    /// The workspace of this run.
    pub workspace: Workspace,
    /// Strata's settings, written back whenever a command changes them.
    pub settings: Mutex<Settings>,
}

/// Turns a core error into the message the interface shows (and logs it).
fn message(e: &crate::error::Error) -> String {
    log::warn!("{e}");
    e.to_string()
}

/// The notices about where Strata.exe was put that the user hasn't dismissed.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)] // Tauri hands commands their state and arguments by value
pub fn workspace_notices(state: tauri::State<'_, State>) -> Vec<Notice> {
    let settings = state.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let notices = placement::notices(&state.workspace.root, &settings.dismissed_notices);
    for n in &notices {
        log::info!("placement notice: {}", n.id);
    }
    notices
}

/// "Don't show again" on a notice: remembered in Settings.toml.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)] // Tauri hands commands their state and arguments by value
pub fn dismiss_notice(state: tauri::State<'_, State>, id: String) -> Result<(), String> {
    let mut settings = state.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !settings.dismissed_notices.contains(&id) {
        settings.dismissed_notices.push(id.clone());
        settings.save(&state.workspace.settings_file()).map_err(|e| message(&e))?;
        log::info!("notice dismissed: {id}");
    }
    Ok(())
}
