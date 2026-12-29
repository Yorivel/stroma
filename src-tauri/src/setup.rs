//! Before Stroma starts: without the WebView2 runtime the window can't open, so Stroma says so and offers Microsoft's
//! download; and when Windows doesn't give the window although it is there, Stroma says that and ends. (Installing is StromaSetup.exe's work, as VS Code's setup does it.)

use std::fmt::Display;
use std::time::Duration;

use crate::desktop::{self, DialogKind};
use crate::question::{Asker, Question};

/// Microsoft's WebView2 runtime download (the Evergreen bootstrapper's page).
const WEBVIEW2_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Whether start-up goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Start Stroma.
    Run,
    /// Quit at once.
    Quit,
}

/// Whether the WebView2 runtime is there; if not, says so (offering the download) and answers Quit.
pub fn check_webview2() -> Outcome {
    if desktop::webview2_version().is_some() {
        return Outcome::Run;
    }
    let chosen = Asker::WINDOWS.ask(
        DialogKind::Warning,
        "Stroma needs the Microsoft Edge WebView2 Runtime",
        "Stroma's window is drawn by WebView2, which Windows 11 includes but this PC is missing. Install it from \
         Microsoft, then start Stroma again.",
        &["&Download WebView2"],
        Some(0),
    );
    if chosen == Some(0) {
        desktop::open_url(WEBVIEW2_URL);
    }
    Outcome::Quit
}

/// How often the window is asked for, and the wait between: WebView2's folder may be held for a moment by a Stroma that
/// is just closing (#138).
const WINDOW_TRIES: u32 = 10;
const WINDOW_WAIT: Duration = Duration::from_millis(500);

/// Stroma's window, as `open` makes it. When Windows doesn't give it, that is said and Stroma ends: without a window
/// it would run on unseen.
pub fn open_window<T, E: Display>(open: impl FnMut() -> Result<T, E>) -> T {
    match tried(open, WINDOW_TRIES, WINDOW_WAIT) {
        Ok(window) => window,
        Err(e) => {
            log::error!("no main window: {e}");
            let detail = format!(
                "Windows didn't start WebView2, which draws it. Start Stroma again. If that doesn't help, restart \
                 Windows, then repair the Microsoft Edge WebView2 Runtime in Windows' Settings, under Installed \
                 Apps.\n\n{e}"
            );
            Asker::WINDOWS.show(&Question {
                kind: DialogKind::Warning,
                message: "Stroma couldn't open its window",
                detail: &detail,
                buttons: &[],
                default: None,
                cancel: false,
                checkbox: None,
            });
            log::logger().flush();
            std::process::exit(1)
        }
    }
}

/// `open`'s answer, asked up to `tries` times with `wait` between; the last error when it never works.
fn tried<T, E: Display>(mut open: impl FnMut() -> Result<T, E>, tries: u32, wait: Duration) -> Result<T, E> {
    let mut asked = 1;
    loop {
        match open() {
            Err(e) if asked < tries => {
                log::warn!("the window didn't open, trying again: {e}");
                asked += 1;
                std::thread::sleep(wait);
            }
            answer => return answer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_refused_is_asked_for_again() {
        let after = |refused: u32| {
            let mut asked = 0;
            let answer = tried(
                || {
                    asked += 1;
                    if asked > refused {
                        Ok(asked)
                    } else {
                        Err(format!("in use {asked}"))
                    }
                },
                3,
                Duration::ZERO,
            );
            (answer, asked)
        };
        assert_eq!(after(0), (Ok(1), 1));
        assert_eq!(after(2), (Ok(3), 3));
        assert_eq!(after(9), (Err("in use 3".to_owned()), 3));
    }
}
