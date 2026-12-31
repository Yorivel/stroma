//! What Windows is told of the work that goes on: the PC stays awake meanwhile, the taskbar button shows how far it is,
//! and a shutdown waits for the user while texts aren't saved. The interface knows all of it (`atwork.ts`) and says it
//! here, in one place, whenever it changes.

use std::sync::{Mutex, PoisonError};

use tauri::window::{ProgressBarState, ProgressBarStatus};

use crate::desktop::Awake;

/// The work now, as the interface tells it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct AtWork {
    /// The PC is to stay awake.
    awake: bool,
    /// What the taskbar button shows.
    bar: Bar,
    /// Why a shutdown has to wait ("Changes to Mod.ini aren't saved."); None: it hasn't to.
    unsaved: Option<String>,
}

/// The taskbar button's progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Bar {
    None,
    /// Something works, and can't say how far it is.
    Working,
    /// So many percent are done.
    Done(u8),
}

/// Keeps the PC awake while it holds something.
#[derive(Default)]
pub struct KeptAwake(Mutex<Option<Awake>>);

/// Tells Windows of the work. (Not async: Windows takes all three on the window's own thread only.)
#[tauri::command]
#[allow(clippy::needless_pass_by_value)] // Tauri hands commands their arguments by value
pub fn tell_work(window: tauri::WebviewWindow, kept: tauri::State<KeptAwake>, now: AtWork) {
    let mut kept = kept.0.lock().unwrap_or_else(PoisonError::into_inner);
    if now.awake != kept.is_some() {
        *kept = now.awake.then(Awake::now);
    }
    if let Err(e) = window.set_progress_bar(shown(now.bar)) {
        log::warn!("the taskbar button's progress: {e}");
    }
    #[cfg(windows)]
    match window.hwnd() {
        Ok(hwnd) => shutdown::wait_for(hwnd, now.unsaved.as_deref()),
        Err(e) => log::warn!("a shutdown isn't told of unsaved texts: {e}"),
    }
}

fn shown(bar: Bar) -> ProgressBarState {
    let (status, progress) = match bar {
        Bar::None => (ProgressBarStatus::None, None),
        Bar::Working => (ProgressBarStatus::Indeterminate, None),
        Bar::Done(percent) => (ProgressBarStatus::Normal, Some(percent.into())),
    };
    ProgressBarState { status: Some(status), progress }
}

/// Windows asks each window before it shuts down, restarts or signs out, and ends the program after a yes. It shows the
/// reason of one that says no, and the user chooses: back, or shut down anyway.
#[cfg(windows)]
#[allow(unsafe_code)]
mod shutdown {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Shutdown::{
        ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy, ShutdownBlockReasonQuery,
    };
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{ENDSESSION_CRITICAL, WM_QUERYENDSESSION};

    /// Has a shutdown wait, for `reason`; None: not any more. On the window's own thread.
    pub fn wait_for(hwnd: HWND, reason: Option<&str>) {
        // SAFETY: plain window calls on the window's own thread; the text outlives the call that copies it, and `asked`
        // is a function for as long as the program runs.
        let done = unsafe {
            match reason {
                Some(reason) => SetWindowSubclass(hwnd, Some(asked), 1, 0)
                    .ok()
                    .and_then(|()| ShutdownBlockReasonCreate(hwnd, &HSTRING::from(reason))),
                None if has_reason(hwnd) => ShutdownBlockReasonDestroy(hwnd),
                None => Ok(()),
            }
        };
        if let Err(e) = done {
            log::warn!("a shutdown isn't told of unsaved texts: {e}");
        }
    }

    fn has_reason(hwnd: HWND) -> bool {
        let mut letters = 0;
        // SAFETY: asks for the length only, which goes into a value that lives through the call.
        unsafe { ShutdownBlockReasonQuery(hwnd, None, &raw mut letters) }.is_ok()
    }

    unsafe extern "system" fn asked(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        // (a critical one doesn't wait for anybody)
        #[allow(clippy::cast_possible_wrap)]
        let critical = lparam.0 & ENDSESSION_CRITICAL as isize != 0;
        if message == WM_QUERYENDSESSION && !critical && has_reason(hwnd) {
            return LRESULT(0);
        }
        // SAFETY: Windows' own arguments, handed on as they came.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_interface_says_is_understood() {
        let said = |json: &str| serde_json::from_str::<AtWork>(json).unwrap();
        let now = said(r#"{"awake": true, "bar": {"done": 45}, "unsaved": "Changes to Mod.ini aren't saved."}"#);
        assert_eq!((now.awake, now.bar), (true, Bar::Done(45)));
        assert_eq!(now.unsaved.as_deref(), Some("Changes to Mod.ini aren't saved."));
        let now = said(r#"{"awake": false, "bar": "none", "unsaved": null}"#);
        assert_eq!(now, AtWork { awake: false, bar: Bar::None, unsaved: None });
        assert_eq!(said(r#"{"awake": true, "bar": "working", "unsaved": null}"#).bar, Bar::Working);
    }
}
