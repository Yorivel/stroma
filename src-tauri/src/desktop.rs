//! Makes the window behave like a desktop app instead of a web page.
//!
//! The interface runs in WebView2, which brings browser behaviour along: F5 / Ctrl+R reload the whole interface,
//! Ctrl+F opens a find bar, Ctrl+P prints, and right-click shows the browser's menu (Back, Refresh, Save as, Print,
//! Inspect). VS Code and other desktop apps have none of that, so [`make_app_like`] switches it off through WebView2's
//! settings (Tauri doesn't expose these two).
//!
//! Windows' window menu (Restore, Move, Size, Minimize, Maximize, Close) normally belongs to the native title bar,
//! which Stroma draws itself; it opens on a right-click on our title bar ([`show_system_menu`]). Alt+Space opens it
//! without our help (Windows handles that key for every window).
//!
//! It also holds the few other Windows calls the core needs ([`is_network_path`]).
//!
//! This is the only module that may use `unsafe`: COM calls into WebView2 and Win32 calls. Each block
//! says why it is sound.

#![allow(unsafe_code)]

use std::path::{Component, Path, Prefix};

use tauri::{Runtime, WebviewWindow};

/// Switches off WebView2's browser shortcuts and its right-click menu.
///
/// Failures are logged and otherwise ignored: the app still works with browser behaviour left on.
pub fn make_app_like<R: Runtime>(window: &WebviewWindow<R>) {
    #[cfg(windows)]
    {
        let result = window.with_webview(|webview| {
            // SAFETY: Tauri calls this on the thread that owns the webview, with its live controller; the calls only
            // read interfaces from it and change two settings.
            if let Err(e) = unsafe { webview2::app_settings(&webview.controller()) } {
                log::warn!("browser behaviour left on: WebView2 settings failed: {e}");
            }
        });
        if let Err(e) = result {
            log::warn!("browser behaviour left on: no webview: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = window;
}

/// Shows Windows' window menu at the pointer (a right-click on the title bar) and carries out the chosen command.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)] // Tauri hands commands the window by value
pub fn show_system_menu<R: Runtime>(window: WebviewWindow<R>) {
    #[cfg(windows)]
    match window.hwnd() {
        // SAFETY: the handle belongs to this live window, and commands for it run on the main thread that owns it.
        Ok(hwnd) => unsafe { win32::system_menu(hwnd) },
        Err(e) => log::warn!("window menu: no window handle: {e}"),
    }
    #[cfg(not(windows))]
    let _ = window;
}

/// Opens the webview's developer tools (debug builds only: release builds have none). The browser shortcuts for them
/// are off, so the interface calls this for F12 and Ctrl+Shift+I.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)] // Tauri hands commands the window by value
pub fn open_devtools<R: Runtime>(window: WebviewWindow<R>) {
    #[cfg(debug_assertions)]
    window.open_devtools();
    #[cfg(not(debug_assertions))]
    let _ = window;
}

/// Whether `path` is on a network drive: a network share (`\\server\share`) or a drive letter mapped to one.
pub fn is_network_path(path: &Path) -> bool {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::UNC(..) | Prefix::VerbatimUNC(..) => true,
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => is_network_drive(letter),
            _ => false,
        },
        _ => false,
    }
}

#[cfg(windows)]
fn is_network_drive(letter: u8) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    /// `GetDriveTypeW`'s answer for a network drive (`DRIVE_REMOTE`).
    const DRIVE_REMOTE: u32 = 4;
    let root: Vec<u16> = format!("{}:\\", char::from(letter)).encode_utf16().chain([0]).collect();
    // SAFETY: `root` is a NUL-terminated UTF-16 string that outlives the call; the call only reads it.
    unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_REMOTE }
}

#[cfg(not(windows))]
fn is_network_drive(_letter: u8) -> bool {
    false
}

/// The product name in an exe's version information ("Crimson Desert" for `CrimsonDesert.exe`): the name Windows
/// shows for it. `None` when the file is missing or has no such entry.
pub fn exe_product_name(exe: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        // SAFETY: the path is a NUL-terminated UTF-16 string, the buffer is sized by Windows' own answer and outlives
        // every pointer VerQueryValueW hands back into it; nothing is written outside it.
        unsafe { win32::product_name(exe) }
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

#[cfg(windows)]
mod webview2 {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Controller, ICoreWebView2Settings3};
    use windows::core::{Interface, Result};

    /// Turns off the browser's right-click menu and its keyboard shortcuts.
    ///
    /// # Safety
    ///
    /// `controller` must be a live WebView2 controller, used on the thread that owns it.
    pub unsafe fn app_settings(controller: &ICoreWebView2Controller) -> Result<()> {
        let settings = controller.CoreWebView2()?.Settings()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        // Settings3 exists since WebView2 runtime 1.0.864 (2021); every Windows 11 has a newer one.
        settings.cast::<ICoreWebView2Settings3>()?.SetAreBrowserAcceleratorKeysEnabled(false)?;
        Ok(())
    }
}

#[cfg(windows)]
mod win32 {
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnableMenuItem, GetCursorPos, GetSystemMenu, IsZoomed, PostMessageW, SetMenuDefaultItem, TrackPopupMenu,
        MF_BYCOMMAND, MF_ENABLED, MF_GRAYED, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE,
        TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_SYSCOMMAND,
    };

    /// See [`super::exe_product_name`].
    ///
    /// # Safety
    ///
    /// None beyond Windows' own: `exe` is any path.
    pub unsafe fn product_name(exe: &std::path::Path) -> Option<String> {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

        let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
        let path = wide(exe.as_os_str());
        let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0_u8; size as usize];
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, data.as_mut_ptr().cast()).ok()?;

        // The first language/code page pair the file lists, then that table's ProductName.
        let mut ptr = std::ptr::null_mut();
        let mut len = 0_u32;
        let query = wide(std::ffi::OsStr::new(r"\VarFileInfo\Translation"));
        if !VerQueryValueW(data.as_ptr().cast(), PCWSTR(query.as_ptr()), &raw mut ptr, &raw mut len).as_bool()
            || len < 4
        {
            return None;
        }
        let pair = ptr.cast::<u16>();
        let (lang, codepage) = (*pair, *pair.add(1));
        let query = wide(std::ffi::OsStr::new(&format!(r"\StringFileInfo\{lang:04x}{codepage:04x}\ProductName")));
        if !VerQueryValueW(data.as_ptr().cast(), PCWSTR(query.as_ptr()), &raw mut ptr, &raw mut len).as_bool()
            || len == 0
        {
            return None;
        }
        let text = std::slice::from_raw_parts(ptr.cast::<u16>(), len as usize);
        let name = String::from_utf16_lossy(text).trim_end_matches(char::from(0)).trim().to_owned();
        (!name.is_empty()).then_some(name)
    }

    /// Shows the window menu at the pointer with the items a framed window would enable, then sends the choice.
    ///
    /// # Safety
    ///
    /// `hwnd` must be a live top-level window owned by this process, used on its own thread.
    pub unsafe fn system_menu(hwnd: HWND) {
        let menu = GetSystemMenu(hwnd, false);
        if menu.is_invalid() {
            log::warn!("window menu: the window has none");
            return;
        }
        // Windows only updates these for windows with a native frame, so set them the way it would.
        let maximized = IsZoomed(hwnd).as_bool();
        for (item, enabled) in [
            (SC_RESTORE, maximized),
            (SC_MOVE, !maximized),
            (SC_SIZE, !maximized),
            (SC_MINIMIZE, true),
            (SC_MAXIMIZE, !maximized),
            (SC_CLOSE, true),
        ] {
            let _ = EnableMenuItem(menu, item, MF_BYCOMMAND | if enabled { MF_ENABLED } else { MF_GRAYED });
        }
        // The bold item is what a double-click on the title bar does.
        let _ = SetMenuDefaultItem(menu, if maximized { SC_RESTORE } else { SC_MAXIMIZE }, 0);

        let mut at = POINT::default();
        if GetCursorPos(&raw mut at).is_err() {
            return;
        }
        let command = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, None, hwnd, None);
        if command.0 != 0 {
            #[allow(clippy::cast_sign_loss)] // a menu command id is a positive u16
            let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(command.0 as usize), LPARAM(0));
        }
    }
}
