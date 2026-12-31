//! What happens when the web view that draws the window ends, for which its processes give reasons enough: a graphics
//! driver, security software, too little memory. The page is loaded again by itself; when that doesn't help, or all of
//! the web view is gone, Stroma starts again.
//! Without this a user is left with the browser's error page, or with an empty window that can't even be closed (the
//! page is asked first).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::{Manager, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
};
use webview2_com::ProcessFailedEventHandler;

/// The page's state (managed).
#[derive(Debug, Default)]
pub struct Page {
    /// It has drawn since it was loaded last.
    drawn: AtomicBool,
    /// It was loaded again, which it isn't told yet.
    again: AtomicBool,
    /// Work was stopped for that.
    stopped: AtomicBool,
}

/// How long the page waits, before it is loaded again, for the work that was told to stop: it is to find things as they
/// are then. Longer than a file takes to copy, as a rule; the user looks at an empty window meanwhile.
const STOPS_WITHIN: Duration = Duration::from_secs(10);

impl Page {
    /// It has drawn. One that was loaded again: whether work was stopped for that.
    pub fn has_drawn(&self) -> Option<bool> {
        self.drawn.store(true, Ordering::SeqCst);
        let stopped = self.stopped.swap(false, Ordering::SeqCst);
        self.again.swap(false, Ordering::SeqCst).then_some(stopped)
    }

    /// What to do when the web view's process of this `kind` ended.
    fn after(&self, kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> Next {
        match kind {
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => Next::Restart,
            // (one that ends before it has drawn would do so again and again)
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED if !self.drawn.swap(false, Ordering::SeqCst) => {
                Next::Restart
            }
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                self.again.store(true, Ordering::SeqCst);
                Next::Load
            }
            _ => Next::Nothing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    /// The web view helps itself (its graphics process starts again), or it only is slow.
    Nothing,
    /// Load the page again.
    Load,
    /// Start Stroma again.
    Restart,
}

/// Watches the web view of `window` from now on.
pub fn watch(window: &WebviewWindow) {
    let watched = window.clone();
    let result = window.with_webview(move |webview| {
        // SAFETY: Tauri calls this on the thread that owns the web view, with its live controller.
        #[allow(unsafe_code)]
        let done = unsafe { webview.controller().CoreWebView2().and_then(|view| on_failure(&view, watched)) };
        if let Err(e) = done {
            log::warn!("the web view isn't watched: {e}");
        }
    });
    if let Err(e) = result {
        log::warn!("the web view isn't watched: {e}");
    }
}

/// # Safety
///
/// `view` must be a live web view, used on the thread that owns it.
#[allow(unsafe_code)]
unsafe fn on_failure(view: &ICoreWebView2, window: WebviewWindow) -> windows::core::Result<()> {
    let handler = ProcessFailedEventHandler::create(Box::new(move |_, failed| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        if let Some(failed) = failed {
            // SAFETY: the event's own arguments, alive for this call; the kind goes into a local value.
            unsafe { failed.ProcessFailedKind(&raw mut kind)? };
        }
        let next = window.state::<Page>().after(kind);
        log::warn!("a process of the web view failed (kind {}): {next:?}", kind.0);
        // (not on this thread: the web view waits for the answer to its event)
        let window = window.clone();
        match next {
            Next::Nothing => {}
            Next::Load => drop(std::thread::spawn(move || load_again(&window))),
            Next::Restart => drop(std::thread::spawn(move || restart(&window))),
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: as this function's own; the token goes into a local value and isn't needed, as the handler stays as long
    // as the web view.
    unsafe { view.add_ProcessFailed(&handler, &raw mut token) }
}

/// Loads the page again, once the work it had started has stopped: the new page knows nothing of it, so nobody could see
/// or cancel it, and the user could start the same again beside it.
fn load_again(window: &WebviewWindow) {
    let stopped = crate::commands::stop_all();
    if stopped > 0 {
        log::info!("{stopped} running task(s) told to stop, as the page that showed them is gone");
        window.state::<Page>().stopped.store(true, Ordering::SeqCst);
        let told = Instant::now();
        while crate::commands::any_runs() && told.elapsed() < STOPS_WITHIN {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    if let Err(e) = window.reload() {
        log::error!("the page isn't loaded again: {e}");
        restart(window);
    }
}

/// Says that the window is gone, in Windows' own dialog, and starts Stroma again.
fn restart(window: &WebviewWindow) {
    let hwnd = window.hwnd().map_or(0, |h| h.0 as isize);
    let question = crate::question::Question {
        kind: crate::desktop::DialogKind::Warning,
        message: "Stroma's window stopped working",
        detail: "Press OK to start Stroma again. Work that is still running, such as a download, goes on until then.",
        buttons: &[],
        default: None,
        cancel: false,
        checkbox: None,
    };
    crate::desktop::show(hwnd, &question);
    if let Err(e) = crate::handoff::start_again(window) {
        log::error!("Stroma didn't start again: {e}");
        window.app_handle().exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED;

    const PAGE: COREWEBVIEW2_PROCESS_FAILED_KIND = COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED;

    #[test]
    fn a_page_that_ended_is_loaded_again_until_that_does_not_help() {
        let page = Page::default();
        assert_eq!(page.has_drawn(), None);
        assert_eq!(page.after(PAGE), Next::Load);
        assert_eq!(page.has_drawn(), Some(false), "it is told that it was loaded again");
        assert_eq!(page.has_drawn(), None, "once");
        assert_eq!(page.after(PAGE), Next::Load);
        assert_eq!(page.after(PAGE), Next::Restart, "it ended before it had drawn");
    }

    #[test]
    fn only_what_does_not_come_back_starts_stroma_again() {
        let page = Page::default();
        page.has_drawn();
        assert_eq!(page.after(COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED), Next::Nothing);
        assert_eq!(page.after(COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED), Next::Restart);
    }
}
