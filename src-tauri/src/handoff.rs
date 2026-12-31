//! Handing the screen from one Stroma to the next without a gap: Restart to Update. The running Stroma starts the
//! next one with [`ARG`] naming its window and stays on screen; the next one builds its window hidden (where it was
//! left, else centred on the old one), and once its page has drawn ([`finish`], from the `window_ready` command) shows
//! it and closes the old one.
//!
//! Every start works this way, taking over or not: the window is built hidden and shows once its page has drawn, so
//! the page is never seen half-built (a flash of the empty frame and the workbench filling in).
//!
//! If the next one quits before taking over, the old one says so (`handoff-failed`) and stays usable; if it never
//! takes over (a Stroma from before handoffs), the old one closes after [`GIVE_UP`].

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::desktop;
use crate::error::{io, Result};

/// `--handoff=<window>`: the window of the Stroma this run takes over from.
pub const ARG: &str = "--handoff";

/// How long a Stroma waits for the next one to take over before it closes anyway.
const GIVE_UP: Duration = Duration::from_secs(30);

/// How long the window stays hidden at most: it shows by then even if its page never said it has drawn.
const SHOW_ANYWAY: Duration = Duration::from_secs(10);

/// The window this run takes over from, until it is closed, and whether this run's window shows yet (managed state).
#[derive(Debug, Default)]
pub struct Incoming {
    from: Mutex<Option<isize>>,
    shown: AtomicBool,
}

impl Incoming {
    /// From this run's command line.
    pub fn from_args() -> Self {
        Self { from: Mutex::new(parse(std::env::args())), shown: AtomicBool::new(false) }
    }

    /// The window taken over from, if any (it stays until [`finish`]).
    pub fn window(&self) -> Option<isize> {
        *self.from.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn take(&self) -> Option<isize> {
        self.from.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
    }
}

/// The window handle in `--handoff=<n>`, if the arguments have one.
fn parse(args: impl IntoIterator<Item = String>) -> Option<isize> {
    args.into_iter().find_map(|a| a.strip_prefix(ARG)?.strip_prefix('=')?.parse().ok())
}

/// Starts `exe` (in its folder, with `args`) to take over from `window`, which stays until it does. Without
/// `takes_over` (a Stroma from before handoffs) this one simply quits once it has started.
pub fn start(app: &AppHandle, window: &WebviewWindow, exe: &Path, args: &[&str], takes_over: bool) -> Result<()> {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    take_over(app, window, hwnd, exe, args, takes_over)
}

/// Starts this Stroma again, for a window whose page is gone: it can't be asked to close, so this one just ends.
pub fn start_again(window: &WebviewWindow) -> Result<()> {
    let app = window.app_handle();
    let exe = std::env::current_exe().map_err(io("find", Path::new("Stroma.exe")))?;
    // (the games' locks go first, as in [`start`]; with [`ARG`] the next one starts beside this one for the moment)
    if let Some(state) = app.try_state::<crate::commands::AppState>() {
        state.hand_over(true);
    }
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let child = std::process::Command::new(&exe).arg(format!("{ARG}={hwnd}")).spawn().map_err(io("start", &exe))?;
    desktop::allow_foreground(child.id());
    log::info!("starting again");
    app.exit(0);
    Ok(())
}

/// [`start`], the new Stroma taking over from the window `from`.
fn take_over(
    app: &AppHandle,
    window: &WebviewWindow,
    from: isize,
    exe: &Path,
    args: &[&str],
    takes_over: bool,
) -> Result<()> {
    let own = window.hwnd().map_or(0, |h| h.0 as isize);
    let dir = exe.parent().unwrap_or(exe);
    let mut command = std::process::Command::new(exe);
    command.args(args).current_dir(dir);
    if takes_over {
        command.arg(format!("{ARG}={from}"));
    }
    // (the games' locks go first: the next Stroma opens them while this window still shows)
    let state = app.try_state::<crate::commands::AppState>();
    if let Some(state) = state.as_deref().filter(|_| takes_over) {
        state.hand_over(true);
    }
    let mut child = match command.spawn().map_err(io("start", exe)) {
        Ok(child) => child,
        Err(e) => {
            if let Some(state) = state.as_deref() {
                state.hand_over(false);
            }
            return Err(e);
        }
    };
    desktop::allow_foreground(child.id());
    if !takes_over {
        app.exit(0);
        return Ok(());
    }
    log::info!("handing over to {}", crate::error::shown(exe));
    let (app, window) = (app.clone(), window.clone());
    std::thread::spawn(move || {
        let started = Instant::now();
        loop {
            // (taken over: this process closes, and this thread with it)
            if let Ok(Some(status)) = child.try_wait() {
                log::warn!("the next Stroma quit before taking over ({status})");
                if let Some(state) = app.try_state::<crate::commands::AppState>() {
                    state.hand_over(false);
                }
                let _ = app.emit("handoff-failed", "The new Stroma closed before its window opened.".to_owned());
                return;
            }
            if from != own && desktop::window_centre(from).is_none() {
                log::info!("the updated Stroma took over its window");
                app.exit(0);
                return;
            }
            if started.elapsed() > GIVE_UP {
                log::info!("the next Stroma didn't take over: closing anyway");
                let _ = window.close();
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });
    Ok(())
}

/// The window (built hidden) shows after [`SHOW_ANYWAY`] whatever its page does, so a page that never reports it has
/// drawn can't leave nothing on screen.
pub fn show_by_then(app: &AppHandle, window: &WebviewWindow) {
    let (app, window) = (app.clone(), window.clone());
    std::thread::spawn(move || {
        std::thread::sleep(SHOW_ANYWAY);
        let incoming = app.state::<Incoming>();
        if !incoming.shown.load(Ordering::Acquire) {
            log::warn!("the page didn't say it had drawn: showing the window anyway");
            finish(&window, &incoming);
        }
    });
}

/// This run's page has drawn: the window shows and takes the focus (once), and the one taken over from closes.
pub fn finish(window: &WebviewWindow, incoming: &Incoming) {
    if incoming.shown.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Err(e) = window.show().and_then(|()| window.set_focus()) {
        log::warn!("the window didn't show: {e}");
    }
    if let Some(from) = incoming.take() {
        // (once it has quit, its games' locks are free: a Stroma from before 0.25.5 held them until then, so the
        // games opened before this window showed were refused; the page reads them again)
        let previous = desktop::window_process(from);
        desktop::close_window(from);
        log::info!("took over from the previous Stroma");
        let window = window.clone();
        std::thread::spawn(move || {
            if previous.is_some_and(|p| p.wait(GIVE_UP + Duration::from_secs(5))) {
                // (a move the previous one was at when it quit)
                crate::commands::settle_moves_again(window.app_handle());
                let _ = window.emit("handed-over", ());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_comes_from_its_argument() {
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(parse(args(&["Stroma.exe", "--set-up", "--handoff=1234"])), Some(1234));
        assert_eq!(parse(args(&["Stroma.exe"])), None);
        assert_eq!(parse(args(&["Stroma.exe", "--handoff"])), None);
        assert_eq!(parse(args(&["Stroma.exe", "--handoffx=5"])), None);
    }
}
