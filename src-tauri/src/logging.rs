//! Logging for the whole app.
//!
//! The core logs through the [`log`] crate macros (`log::info!`, `log::warn!`, ...); the interface logs through
//! `src/lib/log.ts`, which forwards to the same plugin. Everything ends up in one place:
//!
//! - the console (`npm run tauri dev`),
//! - `stroma.log` in the user data's `Logs\` (`%APPDATA%\Stroma\Logs`; the app's own log folder if that couldn't
//!   be made), rotated at [`MAX_FILE_BYTES`], keeping [`KEEP_FILES`] old files,
//! - this run's lines, kept for the Output view ([`lines`], the last [`KEEP_LINES`]) and handed to it as they come
//!   ([`on_line`]).
//!
//! The level is the `log-level` setting at start ([`START`] until it is read) and the Output view's gear changes it
//! while Stroma runs ([`set_level`]), for the core and the interface alike.
//!
//! Rules (also in `CONTRIBUTING.md`): log what happened and with what, not that a function ran; never log the user's
//! name, account details or sign-in tokens; log paths relative to the folder they belong to where possible.

use std::cell::Cell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use log::LevelFilter;
use serde::Serialize;
use tauri::Runtime;
use tauri_plugin_log::{fern, RotationStrategy, Target, TargetKind, TimezoneStrategy};

/// The log file's name (without `.log`).
const FILE_NAME: &str = "stroma";

/// The log file in its folder.
pub const FILE: &str = "stroma.log";

/// How many of this run's lines the Output view can show (the file keeps them all).
pub const KEEP_LINES: usize = 10_000;

/// A log file is rotated once it reaches this size.
const MAX_FILE_BYTES: u128 = 5 * 1024 * 1024;

/// Rotated log files kept next to the current one.
const KEEP_FILES: usize = 5;

/// The level until the `log-level` setting is read (also its default): VS Code's `Info`, `Debug` in debug builds.
pub const START: LevelFilter = if cfg!(debug_assertions) { LevelFilter::Debug } else { LevelFilter::Info };

/// The level logged now (a `LevelFilter` as its number). The interface's lines reach the logger without the `log`
/// macros' check against [`log::max_level`], so the plugin filters by this too.
static LEVEL: AtomicUsize = AtomicUsize::new(START as usize);

/// The level logged now.
pub fn level() -> LevelFilter {
    LevelFilter::iter().nth(LEVEL.load(Ordering::Relaxed)).unwrap_or(START)
}

/// Logs at `level` from now on.
pub fn set_level(level: LevelFilter) {
    LEVEL.store(level as usize, Ordering::Relaxed);
    log::set_max_level(level);
}

/// Has a crash of the core leave what went wrong and where in the log, as nothing else does in a build without a console.
/// What the runtime does with it stays (a development build's console).
pub fn log_panics() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        log::error!("crash in {}: {info}", thread.name().unwrap_or("a thread"));
        log::logger().flush();
        before(info);
    }));
}

/// The log plugin with Stroma's targets, levels and rotation.
pub fn plugin<R: Runtime>(folder: Option<PathBuf>) -> tauri::plugin::TauriPlugin<R> {
    let file_name = Some(FILE_NAME.to_owned());
    let file = match folder {
        Some(path) => TargetKind::Folder { path, file_name },
        None => TargetKind::LogDir { file_name },
    };
    tauri_plugin_log::Builder::new()
        .targets([Target::new(TargetKind::Stdout), Target::new(file), Target::new(TargetKind::Dispatch(session()))])
        .level(LevelFilter::Trace)
        .filter(|line| line.level() <= level())
        // Other crates (WebView, HTTP, ...) are noisy at Debug; keep them to warnings.
        .level_for("tao", LevelFilter::Warn)
        .level_for("wry", LevelFilter::Warn)
        .level_for("tauri", LevelFilter::Warn)
        .max_file_size(MAX_FILE_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(KEEP_FILES))
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .build()
}

/// One line of this run's log, as the Output view shows it.
#[derive(Debug, Clone, Serialize)]
pub struct LogLine {
    /// When, in milliseconds since 1970 (the interface shows it in local time).
    pub time: u64,
    /// "error", "warning", "info", "debug" or "trace" (VS Code's words in its log lines).
    pub level: &'static str,
    /// What was logged.
    pub message: String,
}

/// This run's last [`KEEP_LINES`] lines.
static LINES: Mutex<VecDeque<LogLine>> = Mutex::new(VecDeque::new());

/// What is done with each new line.
type LineSink = Box<dyn Fn(&LogLine) + Send + Sync>;

/// Who gets each new line (the window, once it is up).
static ON_LINE: OnceLock<LineSink> = OnceLock::new();

thread_local! {
    /// Set while a line is handed on: handing it on may log (an event that can't be sent), which mustn't loop.
    static HANDING_ON: Cell<bool> = const { Cell::new(false) };
}

/// This run's lines so far, oldest first.
pub fn lines() -> Vec<LogLine> {
    LINES.lock().unwrap_or_else(PoisonError::into_inner).iter().cloned().collect()
}

/// Hands every new line to `f` from now on (once: the window's event).
pub fn on_line(f: impl Fn(&LogLine) + Send + Sync + 'static) {
    let _ = ON_LINE.set(Box::new(f));
}

/// The target that keeps this run's lines. The plugin's own format put "[date][time][LEVEL][target] " in front of
/// the message; the Output view writes its own date and level, so that part goes. Other crates' lines keep their
/// name in brackets, as VS Code's lines keep their source's ("[info] [keyring] ...").
fn session() -> fern::Dispatch {
    fern::Dispatch::new().chain(fern::Output::call(|record| {
        let message = shown_message(&record.args().to_string(), record.level(), record.target());
        let line = LogLine {
            time: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0)),
            level: match record.level() {
                log::Level::Error => "error",
                log::Level::Warn => "warning",
                log::Level::Info => "info",
                log::Level::Debug => "debug",
                log::Level::Trace => "trace",
            },
            message,
        };
        {
            let mut lines = LINES.lock().unwrap_or_else(PoisonError::into_inner);
            if lines.len() == KEEP_LINES {
                lines.pop_front();
            }
            lines.push_back(line.clone());
        }
        if let Some(f) = ON_LINE.get() {
            if !HANDING_ON.replace(true) {
                f(&line);
                HANDING_ON.set(false);
            }
        }
    }))
}

/// A line's message for the Output view: `text` without the plugin's "[date][time][LEVEL][target] ", and other
/// crates' lines with their name in front ("[keyring] ...").
fn shown_message(text: &str, level: log::Level, target: &str) -> String {
    let prefix = format!("[{level}][{target}] ");
    let message = text.find(&prefix).map_or(text, |at| &text[at + prefix.len()..]);
    if target.starts_with("stroma") || target.starts_with("webview") {
        message.to_owned()
    } else {
        format!("[{}] {message}", target.split("::").next().unwrap_or(target))
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_lines_lose_the_file_prefix_and_keep_other_crates_names() {
        let ours = "[2026-12-12][04:28:36][INFO][stroma_lib::games] 4 games";
        assert_eq!(shown_message(ours, log::Level::Info, "stroma_lib::games"), "4 games");
        let theirs = "[2026-12-12][04:28:36][DEBUG][keyring::windows] created entry";
        assert_eq!(shown_message(theirs, log::Level::Debug, "keyring::windows"), "[keyring] created entry");
        assert_eq!(shown_message("plain", log::Level::Warn, "stroma_lib"), "plain");
    }
}
