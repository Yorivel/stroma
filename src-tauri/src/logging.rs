//! Logging for the whole app.
//!
//! The core logs through the [`log`] crate macros (`log::info!`, `log::warn!`, ...); the interface logs through
//! `src/lib/log.ts`, which forwards to the same plugin. Everything ends up in one place:
//!
//! - the console (`npm run tauri dev`),
//! - `stroma.log` in the workspace's `Stroma\System\Logs\` (the app's own log folder if the workspace couldn't be
//!   made), rotated at
//!   [`MAX_FILE_BYTES`], keeping [`KEEP_FILES`] old files.
//!
//! Rules (also in `CONTRIBUTING.md`): log what happened and with what, not that a function ran; never log the user's
//! name, account details or sign-in tokens; log paths relative to the folder they belong to where possible.

use std::path::PathBuf;

use log::LevelFilter;
use tauri::Runtime;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

/// The log file's name (without `.log`).
const FILE_NAME: &str = "stroma";

/// A log file is rotated once it reaches this size.
const MAX_FILE_BYTES: u128 = 5 * 1024 * 1024;

/// Rotated log files kept next to the current one.
const KEEP_FILES: usize = 5;

/// Debug builds log everything from our own code; release builds keep to `Info` and up.
const LEVEL: LevelFilter = if cfg!(debug_assertions) { LevelFilter::Debug } else { LevelFilter::Info };

/// The log plugin with Stroma's targets, levels and rotation.
pub fn plugin<R: Runtime>(folder: Option<PathBuf>) -> tauri::plugin::TauriPlugin<R> {
    let file_name = Some(FILE_NAME.to_owned());
    let file = match folder {
        Some(path) => TargetKind::Folder { path, file_name },
        None => TargetKind::LogDir { file_name },
    };
    tauri_plugin_log::Builder::new()
        .targets([Target::new(TargetKind::Stdout), Target::new(file)])
        .level(LEVEL)
        // Other crates (WebView, HTTP, ...) are noisy at Debug; keep them to warnings.
        .level_for("tao", LevelFilter::Warn)
        .level_for("wry", LevelFilter::Warn)
        .level_for("tauri", LevelFilter::Warn)
        .max_file_size(MAX_FILE_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(KEEP_FILES))
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .build()
}

/// The first line of every log: which build is running, so a log someone sends us says what it came from.
///
/// (No folder paths here: they contain the Windows user name. The log folder is documented instead.)
pub fn log_startup<R: Runtime>(app: &tauri::App<R>) {
    let info = app.package_info();
    log::info!(
        "Stroma {} starting ({} build, {} {})",
        info.version,
        if cfg!(debug_assertions) { "debug" } else { "release" },
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
}
