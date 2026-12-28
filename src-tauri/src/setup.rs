//! Before Stroma starts: without the WebView2 runtime the window can't open, so Stroma says so and offers Microsoft's
//! download. (Installing is StromaSetup.exe's work, as VS Code's setup does it.)

use crate::desktop::{self, DialogKind};
use crate::question::Asker;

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
