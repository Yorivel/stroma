//! Makes the window behave like a desktop app instead of a web page.
//!
//! The interface runs in WebView2, which brings browser behaviour along: F5 / Ctrl+R reload the whole interface,
//! Ctrl+F opens a find bar, Ctrl+P prints, and right-click shows the browser's menu (Back, Refresh, Save as, Print,
//! Inspect). VS Code and other desktop apps have none of that, so [`make_app_like`] switches it off through WebView2's
//! settings (Tauri doesn't expose these two).
//!
//! Windows' window menu (Restore, Move, Size, Minimize, Maximize, Close) opens with Alt+Space without our help
//! (Windows handles that key for every window); a right-click on the title bar shows Stroma's own menu, as VS Code's
//! does.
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
        win32::product_name(exe)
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
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

    /// `s` as a NUL-terminated UTF-16 string, as Win32 calls take text.
    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain([0]).collect()
    }

    /// See [`super::exe_product_name`].
    pub fn product_name(exe: &std::path::Path) -> Option<String> {
        let path = wide(exe.as_os_str());
        // SAFETY: `path` is NUL-terminated and outlives the call, which only reads it.
        let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None) };
        if size == 0 {
            return None;
        }
        let mut data = vec![0_u8; size as usize];
        // SAFETY: as above for `path`; `data` is `size` bytes long, the size the call is told and writes at most.
        unsafe { GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, data.as_mut_ptr().cast()) }.ok()?;

        // The first language/code page pair the file lists, then that table's ProductName.
        let pair = query(&data, r"\VarFileInfo\Translation", Length::Bytes).filter(|p| p.len() >= 2)?;
        let (lang, codepage) = (pair[0], pair[1]);
        let text = query(&data, &format!(r"\StringFileInfo\{lang:04x}{codepage:04x}\ProductName"), Length::Chars)?;
        let name = String::from_utf16_lossy(text).trim_end_matches(char::from(0)).trim().to_owned();
        (!name.is_empty()).then_some(name)
    }

    /// What `VerQueryValueW`'s length counts: bytes for binary values (the translation table), characters for text.
    #[derive(Clone, Copy)]
    enum Length {
        Bytes,
        Chars,
    }

    /// A value in the version info `data` (as `GetFileVersionInfoW` filled it in), as UTF-16 units.
    fn query<'a>(data: &'a [u8], sub_block: &str, length: Length) -> Option<&'a [u16]> {
        let sub_block = wide(OsStr::new(sub_block));
        let (mut ptr, mut len) = (std::ptr::null_mut(), 0_u32);
        // SAFETY: `data` is version info and `sub_block` is NUL-terminated, both outliving the call; `ptr` and `len`
        // are valid places for the answer.
        let found =
            unsafe { VerQueryValueW(data.as_ptr().cast(), PCWSTR(sub_block.as_ptr()), &raw mut ptr, &raw mut len) };
        let units = match length {
            Length::Bytes => len / 2,
            Length::Chars => len,
        } as usize;
        if !found.as_bool() || ptr.is_null() || units == 0 {
            return None;
        }
        // SAFETY: on success Windows points `ptr` at the value inside `data` (2-byte aligned, as version info is),
        // `units` UTF-16 units long; the slice borrows `data`, so it can't outlive it.
        Some(unsafe { std::slice::from_raw_parts(ptr.cast::<u16>(), units) })
    }
}
