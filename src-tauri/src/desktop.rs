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
//! [`open_main_window`] opens the window as it was left and remembers it (`user_data::ui_state`, as VS Code's
//! `windowsStateHandler.ts`).
//!
//! [`show`] asks in Windows' own dialog, where there is no window to ask in (`question.rs`); [`pick_folder`] and the
//! others are Windows' pickers; [`webview2_version`] says whether the window can open at all.
//!
//! It also holds the few other Windows calls the core needs ([`is_network_path`], [`copy_file`] with progress,
//! [`known_folder`]).
//!
//! This is the only module that may use `unsafe`: COM calls into WebView2 and Win32 calls. Each block
//! says why it is sound.

#![allow(unsafe_code)]

use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::{Arc, Mutex, PoisonError};

use tauri::{AppHandle, Runtime, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::files::Document;
use crate::question::{Question, Reply};
use crate::user_data::ui_state::{fit_window, WindowState, WorkArea};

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

/// VS Code's size for a window with no folder open (`DEFAULT_EMPTY_WINDOW_SIZE`, platform/window/common/window.ts),
/// in logical pixels: Stroma's window before it knows any library (the first start).
pub const EMPTY_WINDOW_SIZE: (f64, f64) = (1200.0, 800.0);

/// Opens the main window (tauri.conf.json's "main", which Tauri leaves to us: `"create": false`) where it was left:
/// `file` (Window.toml), checked against today's screens by [`fit_window`]; with none, or one no screen shows any
/// more, in the middle of the screen at VS Code's default size: 1440 x 900 (tauri.conf.json's, VS Code's window with a
/// folder open), or with `empty` (no library known yet: the first start) [`EMPTY_WINDOW_SIZE`]. It is built at
/// that place, hidden: it shows once its page has drawn (`handoff.rs`), so neither the default place nor the page
/// half-built is ever seen. Then it remembers its size and place whenever it loses focus or closes, as VS Code does (a
/// crash or a power cut loses nothing). Taking over from another Stroma's window `from`, with no saved place, it is
/// centred on that window.
pub fn open_main_window<R: Runtime>(
    app: &AppHandle<R>,
    file: Option<PathBuf>,
    empty: bool,
    from: Option<isize>,
) -> tauri::Result<WebviewWindow<R>> {
    let config = app.config().app.windows.iter().find(|w| w.label == "main").cloned().unwrap_or_default();
    let mut builder = WebviewWindowBuilder::from_config(app, &config)?.visible(false).enable_clipboard_access();
    let mut centre_on = None;
    let monitors = app.available_monitors().unwrap_or_default();
    let screens: Vec<WorkArea> = monitors
        .iter()
        .map(|m| {
            let area = m.work_area();
            WorkArea { x: area.position.x, y: area.position.y, width: area.size.width, height: area.size.height }
        })
        .collect();
    let saved = file.as_deref().and_then(|f| {
        WindowState::read(f).unwrap_or_else(|e| {
            log::warn!("{e}; opening at the default size");
            None
        })
    });
    if let Some(state) = saved.and_then(|s| fit_window(s, &screens)) {
        // (the builder takes logical pixels: the saved physical ones at the scale of the screen it opens on)
        let scale = monitors
            .iter()
            .find(|m| {
                let area = m.work_area();
                state.x >= area.position.x
                    && state.y >= area.position.y
                    && i64::from(state.x) < i64::from(area.position.x) + i64::from(area.size.width)
                    && i64::from(state.y) < i64::from(area.position.y) + i64::from(area.size.height)
            })
            .map_or(1.0, tauri::Monitor::scale_factor);
        builder = builder
            .position(f64::from(state.x) / scale, f64::from(state.y) / scale)
            .inner_size(f64::from(state.width) / scale, f64::from(state.height) / scale)
            .maximized(state.maximized);
    } else {
        if saved.is_some() {
            log::info!("the window's saved place is on no screen now: opening at the default size");
        }
        if empty {
            builder = builder.inner_size(EMPTY_WINDOW_SIZE.0, EMPTY_WINDOW_SIZE.1);
        }
        builder = builder.center();
        centre_on = from.and_then(window_centre);
    }
    let window = builder.build()?;
    #[cfg(windows)]
    match window.hwnd() {
        Ok(hwnd) => win32::icon_from_exe(hwnd.0),
        Err(e) => log::warn!("window icon left as Tauri set it: {e}"),
    }
    if let Some((x, y)) = centre_on {
        // (hidden still: moved before anyone sees it)
        let size = window.outer_size()?;
        let half = |n: u32| i32::try_from(n / 2).unwrap_or(0);
        window.set_position(tauri::PhysicalPosition::new(x - half(size.width), y - half(size.height)))?;
    }
    if let Some(file) = file {
        remember_window(&window, file);
    }
    Ok(window)
}

/// Writes the window's size and place to `file` whenever it loses focus or closes: the size and place it goes back to
/// when it isn't maximised (the last ones it had while neither maximised nor minimised), and whether it is maximised.
fn remember_window<R: Runtime>(window: &WebviewWindow<R>, file: PathBuf) {
    let normal = Arc::new(Mutex::new(normal_bounds(window)));
    let watched = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let other = [watched.is_maximized(), watched.is_minimized(), watched.is_fullscreen()];
            if !other.into_iter().any(|on| on.unwrap_or(false)) {
                if let Some(bounds) = normal_bounds(&watched) {
                    *normal.lock().unwrap_or_else(PoisonError::into_inner) = Some(bounds);
                }
            }
        }
        WindowEvent::Focused(false) | WindowEvent::CloseRequested { .. } => {
            let Some(mut state) = *normal.lock().unwrap_or_else(PoisonError::into_inner) else { return };
            state.maximized = watched.is_maximized().unwrap_or(false);
            if let Err(e) = state.write(&file) {
                log::warn!("the window's size and place not remembered: {e}");
            }
        }
        _ => {}
    });
}

/// The window's place and size now, as a not-maximised [`WindowState`].
fn normal_bounds<R: Runtime>(window: &WebviewWindow<R>) -> Option<WindowState> {
    let place = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some(WindowState { x: place.x, y: place.y, width: size.width, height: size.height, maximized: false })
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

/// Windows' own window menu (Restore, Move, Size, Minimize, Maximize, Close), as VS Code shows it for a right-click on
/// the title bar's empty part or its app icon: at `at` (a point of the page, in physical pixels) or at the pointer.
/// Its items are enabled as Windows enables them (Restore and Maximize by whether the window is maximised), and the
/// one chosen is carried out by Windows itself (`WM_SYSCOMMAND`).
#[tauri::command]
#[allow(clippy::needless_pass_by_value)] // Tauri hands commands the window by value
pub fn show_window_menu<R: Runtime>(window: WebviewWindow<R>, at: Option<(i32, i32)>) {
    #[cfg(windows)]
    match window.hwnd() {
        Ok(hwnd) => win32::window_menu(hwnd.0, at),
        Err(e) => log::warn!("window menu: no window handle: {e}"),
    }
    #[cfg(not(windows))]
    let _ = (window, at);
}

/// Opens `path` as Explorer does on a double-click: in the app Windows has for its type, or - when it has none - with
/// Windows' "How do you want to open this file?" (owned by `window`; the choice can be made the default there).
/// Cancelling that dialog is no error. Blocks until the app is started or the dialog closes: call it off the main
/// thread.
pub fn open_file<R: Runtime>(window: &WebviewWindow<R>, path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let hwnd = window.hwnd().map_err(std::io::Error::other)?.0 as isize;
        win32::open_file(hwnd, path)
    }
    #[cfg(not(windows))]
    {
        let _ = (window, path);
        Err(std::io::Error::other("not supported"))
    }
}

/// Shows `path` in Explorer: its folder opens with it selected (VS Code's "Reveal in File Explorer",
/// `shell.showItemInFolder`). Several of one folder (`dir`, else `paths` is the one) are selected in one window. Blocks until
/// Explorer has it: call it off the main thread.
pub fn reveal(dir: Option<&Path>, paths: &[&Path]) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        win32::reveal(dir, paths)
    }
    #[cfg(not(windows))]
    {
        let _ = (dir, paths);
        Err(std::io::Error::other("not supported"))
    }
}

/// Opens a terminal in `dir`: a command prompt in a window of its own, which Windows shows in the terminal set as its
/// default (VS Code's Open in External Terminal, `externalTerminalService.ts`).
pub fn open_terminal(dir: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let windows = std::env::var_os("windir").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let new_console = windows::Win32::System::Threading::CREATE_NEW_CONSOLE.0;
        std::process::Command::new(windows.join(r"System32\cmd.exe"))
            .current_dir(dir)
            .creation_flags(new_console)
            .spawn()
            .map(drop)
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Err(std::io::Error::other("not supported"))
    }
}

/// The process of the exe at `exe`, opened to wait for its end; None when none runs.
pub fn process_of(exe: &Path) -> Option<WindowProcess> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        let pid = win32::process_running(exe)?;
        // SAFETY: a plain open by id; the handle is closed when the WindowProcess drops.
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok().map(WindowProcess)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

/// Whether a process of the exe at `exe` is there.
pub fn exe_runs(exe: &Path) -> bool {
    #[cfg(windows)]
    {
        win32::process_running(exe).is_some()
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        false
    }
}

/// The dialog's icon (VS Code's dialog `type`).
#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DialogKind {
    /// Information: VS Code's for a question about something the user chose (delete a profile).
    Info,
    /// Warning: work may be lost (unsaved changes).
    Warning,
}

/// Shows `question` in Windows' task dialog owned by `hwnd` (0: no window, centred on the screen), as VS Code's native
/// dialogs: the app's name as its title, the message as the main instruction, the buttons and Cancel. Blocks until it
/// closes: off the main thread. ([`crate::question::Asker`] asks; this is where there is no window to ask in.)
pub fn show(hwnd: isize, question: &Question) -> Reply {
    #[cfg(windows)]
    {
        win32::task_dialog(hwnd, question)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, question);
        (None, false)
    }
}

/// Windows' name and build, as its own About names them ("Windows 11 24H2 (26100.2033)"); None when it can't be read.
pub fn windows_version() -> Option<String> {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
        let key =
            RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").ok()?;
        let build: String = key.get_value("CurrentBuildNumber").ok()?;
        let revision: u32 = key.get_value("UBR").unwrap_or_default();
        let release: String = key.get_value("DisplayVersion").unwrap_or_default();
        // (its ProductName still says Windows 10 on 11, which starts at build 22000)
        let name = if build.parse::<u32>().is_ok_and(|b| b >= 22_000) { "Windows 11" } else { "Windows 10" };
        Some(format!("{name} {release} ({build}.{revision})").replace("  ", " "))
    }
    #[cfg(not(windows))]
    None
}

/// The names of the DLLs that Windows takes from System32 whatever lies beside a program (its known DLLs; those that these
/// import in turn aren't in the list).
pub fn known_dlls() -> Vec<String> {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
        let path = r"SYSTEM\CurrentControlSet\Control\Session Manager\KnownDLLs";
        let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path);
        let names =
            |key: RegKey| key.enum_values().flatten().filter_map(|(name, _)| key.get_value(name).ok()).collect();
        key.map_or_default(names)
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// Windows' folder picker ("Select Folder") over the window `hwnd`, starting in `start`; the folder chosen, or None
/// if cancelled.
pub fn pick_folder(hwnd: isize, title: &str, start: &Path) -> Option<PathBuf> {
    open_dialog(hwnd, title, &Pick::Folder { start }).into_iter().next()
}

/// Windows' file picker over the window `hwnd`, several files at once, showing only `filter`'s extensions (its name
/// and extensions without the dot), with `ok` as the open button's label (VS Code's Install from VSIX...: "&Install").
/// Starts where Windows last left it for Stroma. The files chosen; none if cancelled.
pub fn pick_files(hwnd: isize, title: &str, filter: (&str, &[&str]), ok: &str) -> Vec<PathBuf> {
    open_dialog(hwnd, title, &Pick::Files { filter, ok })
}

/// Windows' save dialog over the window `hwnd` (VS Code's Export: its title, a file name to start with, one file
/// type), starting in `start`; it asks before replacing a file. The file chosen, or None if cancelled.
pub fn save_file(hwnd: isize, title: &str, start: &Path, name: &str, filter: (&str, &[&str])) -> Option<PathBuf> {
    open_dialog(hwnd, title, &Pick::Save { start, name, filter }).into_iter().next()
}

/// What [`open_dialog`] picks.
enum Pick<'a> {
    Folder { start: &'a Path },
    Files { filter: (&'a str, &'a [&'a str]), ok: &'a str },
    Save { start: &'a Path, name: &'a str, filter: (&'a str, &'a [&'a str]) },
}

/// Windows' open and save dialogs (`IFileOpenDialog`, `IFileSaveDialog`), shared by the pickers.
fn open_dialog(hwnd: isize, title: &str, pick: &Pick) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        win32::open_dialog(hwnd, title, pick)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, title, pick);
        Vec::new()
    }
}

/// The window `hwnd`'s centre on the screen, in physical pixels (another process's window: the handoff).
pub fn window_centre(hwnd: isize) -> Option<(i32, i32)> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
        let mut rect = RECT::default();
        // SAFETY: `rect` outlives the call, which only writes it; a handle that names no window makes it fail.
        unsafe { GetWindowRect(HWND(hwnd as *mut core::ffi::c_void), &raw mut rect) }.ok()?;
        Some((i32::midpoint(rect.left, rect.right), i32::midpoint(rect.top, rect.bottom)))
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        None
    }
}

/// The process that owns the window `hwnd` (another Stroma's), opened to wait for its end; None when it is gone.
pub fn window_process(hwnd: isize) -> Option<WindowProcess> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
        let mut pid = 0;
        // SAFETY: `pid` outlives the call, which only writes it; a handle that names no window gives no thread.
        if unsafe { GetWindowThreadProcessId(HWND(hwnd as *mut core::ffi::c_void), Some(&raw mut pid)) } == 0 {
            return None;
        }
        // SAFETY: a plain open by id; the handle is closed when the WindowProcess drops.
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok().map(WindowProcess)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        None
    }
}

/// Another process, held open to wait for its end ([`window_process`], [`process_of`]).
pub struct WindowProcess(#[cfg(windows)] windows::Win32::Foundation::HANDLE);

// SAFETY: a process handle may be waited on and closed from any thread.
unsafe impl Send for WindowProcess {}

impl WindowProcess {
    /// Waits up to `limit` for the process to end: whether it did.
    pub fn wait(&self, limit: std::time::Duration) -> bool {
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::WAIT_OBJECT_0;
            use windows::Win32::System::Threading::WaitForSingleObject;
            let ms = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
            // SAFETY: the handle is open (closed only on drop).
            unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
        }
        #[cfg(not(windows))]
        {
            let _ = limit;
            true
        }
    }
}

impl Drop for WindowProcess {
    fn drop(&mut self) {
        #[cfg(windows)]
        // SAFETY: the handle is ours, closed once.
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Asks the window `hwnd` (another Stroma's) to close, as its close button would.
pub fn close_window(hwnd: isize) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
        // SAFETY: posting only queues the message; a handle that names no window makes it fail, harmlessly.
        let posted =
            unsafe { PostMessageW(Some(HWND(hwnd as *mut core::ffi::c_void)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        if let Err(e) = posted {
            log::warn!("couldn't close the window handed over from: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = hwnd;
}

/// One Stroma per user data folder, as VS Code is one app with its windows (`launchMainService.ts`): a second start
/// hands its arguments to the running one and quits. `key` names the user data folder (development builds and tests
/// with their own folder are separate apps). Answers true when a running Stroma took the arguments (this one then
/// quits); false when this one is the running one from now on: [`listen_for_instances`] then receives the next ones.
/// With `args` None (a Stroma taking over from the running one, `handoff.rs`) it only marks this one as running.
pub fn hand_to_running(key: &str, args: Option<&[String]>) -> bool {
    #[cfg(windows)]
    {
        win32::hand_to_running(key, args)
    }
    #[cfg(not(windows))]
    {
        let _ = (key, args);
        false
    }
}

/// Gives `args` to the Stroma running with `key`, waiting up to `wait` for one that is starting; whether it took them.
/// Unlike [`hand_to_running`], the caller doesn't become the running one.
pub fn send_to_running(key: &str, args: &[String], wait: std::time::Duration) -> bool {
    #[cfg(windows)]
    {
        win32::send_to_running(key, args, wait)
    }
    #[cfg(not(windows))]
    {
        let _ = (key, args, wait);
        false
    }
}

/// The key of the Stroma that works with `data` ([`hand_to_running`]).
pub fn instance_key(data: Option<&crate::user_data::UserData>) -> String {
    short_key(&data.map_or_default(|d| d.dir.to_string_lossy().into_owned()))
}

/// Receives the arguments of later starts ([`hand_to_running`]) for this run, handing each set to `on_start` (on a
/// thread of its own).
pub fn listen_for_instances(key: &str, on_start: impl Fn(Vec<String>) + Send + Sync + 'static) {
    #[cfg(windows)]
    win32::listen_for_instances(key, Box::new(on_start));
    #[cfg(not(windows))]
    let _ = (key, on_start);
}

/// Marks Stroma as running for its installer for the rest of this run: a named mutex the installer's `AppMutex` asks
/// about, so it asks to close Stroma first (VS Code holds `vscodeuser` the same way).
pub fn mark_running(name: &str) {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Threading::CreateMutexW;
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: `wide` is NUL-terminated and outlives the call. The handle is never closed: Windows drops it when
        // the process ends, which is when the mark should go.
        if let Err(e) = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) } {
            log::warn!("the installer won't see Stroma running: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = name;
}

/// StromaSetup.exe's entry in Windows' Apps list (`AppId` in StromaSetup.iss, as Inno Setup names it).
const UNINSTALL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8AC39090-0BE8-46F7-99E9-1DD78E75FC8B}_is1";

/// After an update put `version` in place of `exe`: the Apps list's entry says so, when the installer installed that
/// exe (its `InstallLocation` is the exe's folder). An exe elsewhere (a copy, a development build) changes nothing.
pub fn record_installed_version(exe: &Path, version: &str) {
    #[cfg(windows)]
    {
        let Some(folder) = exe.parent() else { return };
        match win32::set_installed_version(UNINSTALL_KEY, folder, version) {
            Ok(true) => log::info!("Apps list: Stroma {version}"),
            Ok(false) => {}
            Err(e) => log::warn!("the Apps list still shows the version before {version}: {e}"),
        }
    }
    #[cfg(not(windows))]
    let _ = (exe, version);
}

/// A short, stable name for `text` (FNV-1a, in hex): the user data folder in Windows object names.
pub fn short_key(text: &str) -> String {
    let hash = text
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{hash:016x}")
}

/// Writes out to the drive what Windows still holds of `file`, open for writing. The drive may keep it in its own cache until
/// the next `File::sync_all` of any file there: for many files, as a hard disk takes some 30 ms for each of those.
pub fn write_out(file: &std::fs::File) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Wdk::Storage::FileSystem::NtFlushBuffersFileEx;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::IO::IO_STATUS_BLOCK;
        const NO_SYNC: u32 = 2; // (`FLUSH_FLAGS_NO_SYNC`)
        let mut status = IO_STATUS_BLOCK::default();
        // SAFETY: the handle is the open file's, alive for the call; there are no parameters; `status` outlives it.
        let done = unsafe {
            NtFlushBuffersFileEx(HANDLE(file.as_raw_handle()), NO_SYNC, std::ptr::null(), 0, &raw mut status)
        };
        if done.is_ok() {
            return Ok(());
        }
    }
    file.sync_all() // (ReFS doesn't know the other one)
}

/// Renames `from` to `to`, in the place of a file that is read-only: one step, as `std::fs::rename`, which refuses that one.
#[cfg(windows)]
pub fn replace_read_only(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        FileRenameInfoEx, SetFileInformationByHandle, DELETE, FILE_RENAME_INFO, FILE_RENAME_INFO_0,
    };
    // (`FILE_RENAME_FLAG_REPLACE_IF_EXISTS`, `_POSIX_SEMANTICS` and `_IGNORE_READONLY_ATTRIBUTE`)
    const FLAGS: u32 = 0x1 | 0x2 | 0x40;
    let name: Vec<u16> = to.as_os_str().encode_wide().collect();
    let size = size_of::<FILE_RENAME_INFO>() + name.len() * 2;
    let too_long = |_| std::io::Error::from(std::io::ErrorKind::InvalidFilename);
    let (all, length) = (u32::try_from(size).map_err(too_long)?, u32::try_from(name.len() * 2).map_err(too_long)?);
    let file = std::fs::OpenOptions::new().access_mode(DELETE.0).open(from)?;
    // (of `u64`, for the alignment the structure needs)
    let mut buffer = vec![0u64; size.div_ceil(8)];
    let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    // SAFETY: `buffer` holds the structure and the name after it, aligned for it and all zero, and outlives the call; the name
    // is written within it (one letter is part of the structure, and there is room for all of them behind that); the handle is
    // the open file's, with the right to rename it.
    unsafe {
        (*info).Anonymous = FILE_RENAME_INFO_0 { Flags: FLAGS };
        (*info).FileNameLength = length;
        std::ptr::copy_nonoverlapping(name.as_ptr(), (&raw mut (*info).FileName).cast::<u16>(), name.len());
        SetFileInformationByHandle(HANDLE(file.as_raw_handle()), FileRenameInfoEx, info.cast(), all)?;
    }
    Ok(())
}

/// Which file `path` is (its volume and file index, as Windows numbers them), so a file put in its place later
/// (another install's exe copied over this one's) tells apart from it. None when it can't be read.
pub fn file_id(path: &Path) -> Option<(u32, u64)> {
    file_facts(path).map(|(id, _)| id)
}

/// How many names (hard links) the file at `path` has. None when it can't be read.
pub fn names_of_file(path: &Path) -> Option<u32> {
    file_facts(path).map(|(_, names)| names)
}

fn file_facts(path: &Path) -> Option<((u32, u64), u32)> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
        // (its content isn't asked for: a virus scanner would read each file first, and one that a program holds open couldn't be
        // looked at)
        let file = std::fs::OpenOptions::new().access_mode(0).open(path).ok()?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the handle is the open file's, alive for the call; `info` outlives it and is only written.
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &raw mut info) }.ok()?;
        let index = u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow);
        Some(((info.dwVolumeSerialNumber, index), info.nNumberOfLinks))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Lets the process `pid` (a Stroma this one started) bring its window to the front, as this one could.
pub fn allow_foreground(pid: u32) {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
        // SAFETY: takes a process id only; failing (this process isn't in front itself) changes nothing.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }
    #[cfg(not(windows))]
    let _ = pid;
}

/// Opens a web page in the default browser (before Tauri runs: the WebView2 check).
pub fn open_url(url: &str) {
    #[cfg(windows)]
    if let Err(e) = win32::open_file(0, Path::new(url)) {
        log::warn!("couldn't open {url}: {e}");
    }
    #[cfg(not(windows))]
    let _ = url;
}

/// The WebView2 runtime's version, or None when it is missing (Stroma's window can't open without it).
pub fn webview2_version() -> Option<String> {
    #[cfg(windows)]
    {
        win32::webview2_version()
    }
    #[cfg(not(windows))]
    {
        Some(String::new())
    }
}

/// Copies one file as `fs::copy` does (Windows' `CopyFileExW`: attributes and times kept), telling `copied` the bytes
/// of each chunk Windows reports and stopping when `cancel` is set (Windows removes the partial copy then).
/// Whether it completed.
pub fn copy_file(
    from: &Path,
    to: &Path,
    cancel: &std::sync::atomic::AtomicBool,
    copied: &mut dyn FnMut(u64),
) -> crate::error::Result<bool> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::Foundation::{ERROR_REQUEST_ABORTED, HANDLE};
        use windows::Win32::Storage::FileSystem::{
            CopyFileExW, COPYFILE_FLAGS, COPYPROGRESSROUTINE_PROGRESS, LPPROGRESS_ROUTINE_CALLBACK_REASON,
            PROGRESS_CANCEL, PROGRESS_CONTINUE,
        };
        struct Run<'a> {
            reported: u64,
            cancel: &'a std::sync::atomic::AtomicBool,
            copied: &'a mut dyn FnMut(u64),
        }
        unsafe extern "system" fn chunk(
            _total: i64,
            transferred: i64,
            _stream_size: i64,
            _stream_transferred: i64,
            _stream: u32,
            _reason: LPPROGRESS_ROUTINE_CALLBACK_REASON,
            _from: HANDLE,
            _to: HANDLE,
            data: *const std::ffi::c_void,
        ) -> COPYPROGRESSROUTINE_PROGRESS {
            // SAFETY: `data` is the `Run` below, alive for the whole CopyFileExW call, which calls back on this thread.
            let run = unsafe { &mut *(data as *mut Run) };
            let transferred = u64::try_from(transferred).unwrap_or(0);
            (run.copied)(transferred.saturating_sub(run.reported));
            run.reported = transferred;
            if run.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                PROGRESS_CANCEL
            } else {
                PROGRESS_CONTINUE
            }
        }
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
        let (source, target) = (wide(&crate::files::literal(from)), wide(&crate::files::literal(to)));
        let mut run = Run { reported: 0, cancel, copied };
        // SAFETY: both names are NUL-terminated and outlive the call; `run` is only used by `chunk` during it.
        let done = unsafe {
            CopyFileExW(
                windows::core::PCWSTR(source.as_ptr()),
                windows::core::PCWSTR(target.as_ptr()),
                Some(chunk),
                Some(std::ptr::from_mut(&mut run).cast()),
                None,
                COPYFILE_FLAGS(0),
            )
        };
        match done {
            Ok(()) => Ok(true),
            Err(e) if e.code() == ERROR_REQUEST_ABORTED.to_hresult() => Ok(false),
            Err(e) => Err(crate::error::Error::Io {
                action: "copy",
                path: from.to_owned(),
                source: std::io::Error::from_raw_os_error(e.code().0 & 0xFFFF),
            }),
        }
    }
    #[cfg(not(windows))]
    {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(false);
        }
        copied(std::fs::copy(from, to).map_err(crate::error::io("copy", from))?);
        Ok(true)
    }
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

/// Which volume `path` is on and where inside it: the volume's name (`\\?\Volume{GUID}\`, which stays the same when
/// its drive letter changes) and the path from the volume's root (`StromaLibrary` for `D:\StromaLibrary`). None for a path Windows
/// can't place (a network share, a missing drive).
pub fn volume_of(path: &Path) -> Option<(String, PathBuf)> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{GetVolumeNameForVolumeMountPointW, GetVolumePathNameW};
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut root = [0u16; 1024];
        // SAFETY: `wide` is NUL-terminated and outlives the call; `root` is a buffer the call writes, its length given.
        unsafe { GetVolumePathNameW(PCWSTR(wide.as_ptr()), &mut root) }.ok()?;
        let mut volume = [0u16; 64];
        // SAFETY: `root` is the NUL-terminated mount point the call above wrote; `volume` is written, length given.
        unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut volume) }.ok()?;
        let root = PathBuf::from(from_wide(&root));
        let inner = path.strip_prefix(&root).ok()?.to_owned();
        Some((from_wide(&volume), inner))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Where a volume (named as [`volume_of`] names it) is mounted now: its drive letters and folders (`E:\`), the first
/// one first. Empty when it isn't connected.
pub fn mount_points(volume: &str) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetVolumePathNamesForVolumeNameW;
        let wide: Vec<u16> = volume.encode_utf16().chain([0]).collect();
        let mut names = vec![0u16; 1024];
        let mut needed = 0u32;
        // SAFETY: `wide` is NUL-terminated and outlives the call; `names` is written up to its length, `needed` is set.
        if unsafe { GetVolumePathNamesForVolumeNameW(PCWSTR(wide.as_ptr()), Some(&mut names), &raw mut needed) }
            .is_err()
        {
            return Vec::new();
        }
        // (a list of NUL-terminated names, ended by an empty one)
        names
            .split(|&c| c == 0)
            .take_while(|n| !n.is_empty())
            .map(|n| PathBuf::from(String::from_utf16_lossy(n)))
            .collect()
    }
    #[cfg(not(windows))]
    {
        let _ = volume;
        Vec::new()
    }
}

/// A NUL-terminated UTF-16 buffer as text.
#[cfg(windows)]
fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// A drive's size and free space, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    /// Free for this user (Windows' answer with quotas applied).
    pub free: u64,
    /// The drive's size.
    pub total: u64,
}

/// The size and free space of the drive holding `path` (which needn't exist yet: the folder it goes into is asked, as a
/// drive can be mounted in one); None when Windows doesn't say.
pub fn disk_space(path: &Path) -> Option<Space> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let folder = path.ancestors().find(|dir| dir.is_dir()).map(Path::to_owned);
        let folder = folder.unwrap_or_else(|| crate::user_data::placement::drive_of(path).into());
        let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let (mut free, mut total) = (0u64, 0u64);
        // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call; `free` and `total` are valid u64s
        // to write to; the drive's whole free space isn't asked for (None).
        unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&raw mut free), Some(&raw mut total), None) }.ok()?;
        Some(Space { free, total })
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// The name the user gave the drive holding `path` ("Games"), as Explorer shows it; None for a drive without one.
pub fn drive_label(path: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetVolumeInformationW;
        let root = crate::user_data::placement::drive_of(path);
        let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
        let mut name = [0u16; 261];
        // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call; `name` is a buffer Windows writes
        // the label into (its length passed with it); nothing else is asked for.
        unsafe { GetVolumeInformationW(PCWSTR(wide.as_ptr()), Some(&mut name), None, None, None, None) }.ok()?;
        Some(from_wide(&name)).filter(|label| !label.is_empty())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Whether Windows keeps files from being dragged in from File Explorer: Stroma runs as administrator, and File Explorer
/// doesn't. Where both do (User Account Control turned off) nothing is blocked.
pub fn drops_are_blocked() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Security::{
            GetTokenInformation, TokenElevationType, TokenElevationTypeFull, TOKEN_ELEVATION_TYPE,
        };
        // (this process's token, which needs no closing)
        let token = HANDLE(-4_isize as *mut _);
        let mut kind = TOKEN_ELEVATION_TYPE::default();
        let mut size = 0;
        #[allow(clippy::cast_possible_truncation)] // (four bytes)
        // SAFETY: Windows writes at most as many bytes as `kind` has, and how many into `size`; both live through the call.
        let read = unsafe {
            GetTokenInformation(
                token,
                TokenElevationType,
                Some((&raw mut kind).cast()),
                size_of::<TOKEN_ELEVATION_TYPE>() as u32,
                &raw mut size,
            )
        };
        match read {
            Ok(()) => kind == TokenElevationTypeFull,
            Err(e) => {
                log::warn!("whether Stroma runs as administrator isn't known: {e}");
                false
            }
        }
    }
    #[cfg(not(windows))]
    false
}

/// Keeps the PC from going to sleep by itself while it is there; for the thread it is made on.
#[derive(Debug)]
pub struct Awake(());

impl Awake {
    /// From now on.
    pub fn now() -> Self {
        Self::ask(true);
        Self(())
    }

    fn ask(on: bool) {
        #[cfg(windows)]
        {
            use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
            // SAFETY: the call takes flags only, and counts for this thread until it is made again.
            unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
        }
        #[cfg(not(windows))]
        let _ = on;
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        Self::ask(false);
    }
}

/// Whether a file on the drive of `path` can have several names (NTFS and `ReFS`; not exFAT or FAT32).
pub fn has_hard_links(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetVolumeInformationW;
        /// `FILE_SUPPORTS_HARD_LINKS`.
        const HARD_LINKS: u32 = 0x0040_0000;
        let root = volume_of(path).map_or_else(|| crate::user_data::placement::drive_of(path), |(volume, _)| volume);
        let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
        let mut flags = 0;
        // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call; `flags` is only written.
        let read =
            unsafe { GetVolumeInformationW(PCWSTR(wide.as_ptr()), None, None, None, Some(&raw mut flags), None) };
        read.is_ok() && flags & HARD_LINKS != 0
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

/// The PC's local hard drives (`D:\\`...), in letter order: no network, removable or optical drives.
pub fn fixed_drives() -> Vec<String> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
        /// `GetDriveTypeW`'s answer for a local hard drive (`DRIVE_FIXED`).
        const DRIVE_FIXED: u32 = 3;
        // SAFETY: GetLogicalDrives takes nothing and answers a bit per drive letter.
        let present = unsafe { GetLogicalDrives() };
        (b'A'..=b'Z')
            .filter(|letter| present & (1 << (letter - b'A')) != 0)
            .map(|letter| format!("{}:\\", char::from(letter)))
            .filter(|root| {
                let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
                // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call; the call only reads it.
                unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) == DRIVE_FIXED }
            })
            .collect()
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// Files and folders on Windows' clipboard.
#[derive(Debug, Default, serde::Serialize)]
pub struct CopiedFiles {
    paths: Vec<PathBuf>,
    /// Counts what was put on the clipboard (`GetClipboardSequenceNumber`): the same number is the same content.
    at: u32,
}

/// The files and folders copied or cut in Windows' Explorer, or another program; none when something else is on the
/// clipboard.
pub fn copied_files() -> CopiedFiles {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        use windows::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
        };
        use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
        const CF_HDROP: u32 = 15;
        const COUNT: u32 = u32::MAX;
        // SAFETY: the clipboard is opened by this thread, read, and closed before it returns; the list of files is the
        // clipboard's and only used while it is open. Each name goes into a buffer of the length Windows gave, with room
        // for its NUL.
        unsafe {
            let at = GetClipboardSequenceNumber();
            if IsClipboardFormatAvailable(CF_HDROP).is_err() {
                return CopiedFiles { paths: Vec::new(), at };
            }
            // (another program may have it open for a moment)
            let open = (0..10).any(|n| {
                std::thread::sleep(std::time::Duration::from_millis(n * 10));
                OpenClipboard(None).is_ok()
            });
            if !open {
                log::warn!("the clipboard can't be read: another program has it open");
                return CopiedFiles { paths: Vec::new(), at };
            }
            let paths = GetClipboardData(CF_HDROP).map_or_else(
                |_| Vec::new(),
                |list| {
                    let list = HDROP(list.0);
                    let name = |n| {
                        let mut name = vec![0; DragQueryFileW(list, n, None) as usize + 1];
                        let length = DragQueryFileW(list, n, Some(&mut name)) as usize;
                        PathBuf::from(std::ffi::OsString::from_wide(&name[..length.min(name.len())]))
                    };
                    (0..DragQueryFileW(list, COUNT, None)).map(name).collect()
                },
            );
            let _ = CloseClipboard();
            CopiedFiles { paths, at }
        }
    }
    #[cfg(not(windows))]
    CopiedFiles::default()
}

/// Where one of the user's folders is on this PC, by its name in a game's profile folders
/// (`stroma_game_api::PROFILE_ROOTS`: `%SAVEDGAMES%`): Windows' known folder, wherever the user moved it.
pub fn known_folder(name: &str) -> Option<PathBuf> {
    // (a build for tests can have them all elsewhere, so that no test comes near the user's own saves)
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("STROMA_USER_FOLDERS") {
        return Some(PathBuf::from(dir).join(name.trim_matches('%')));
    }
    #[cfg(windows)]
    {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{
            FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramFiles,
            FOLDERID_RoamingAppData, FOLDERID_SavedGames, SHGetKnownFolderPath, KF_FLAG_DEFAULT,
        };
        let id = match name.to_ascii_uppercase().as_str() {
            "%SAVEDGAMES%" => FOLDERID_SavedGames,
            "%DOCUMENTS%" => FOLDERID_Documents,
            "%DOWNLOADS%" => FOLDERID_Downloads,
            "%LOCALAPPDATA%" => FOLDERID_LocalAppData,
            "%APPDATA%" => FOLDERID_RoamingAppData,
            "%USERPROFILE%" => FOLDERID_Profile,
            "%PROGRAMFILES%" => FOLDERID_ProgramFiles,
            _ => return None,
        };
        // SAFETY: `id` is one of Windows' known folder ids; no token (the current user). On success the path is a
        // NUL-terminated string Windows allocated, read once and freed with CoTaskMemFree as the function asks.
        unsafe {
            let path = SHGetKnownFolderPath(&raw const id, KF_FLAG_DEFAULT, None).ok()?;
            let text = path.to_string().ok();
            CoTaskMemFree(Some(path.0.cast()));
            text.map(PathBuf::from)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        None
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

/// The version of the product an exe or DLL is part of, in its version information; None when it has none.
pub fn product_version(exe: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        win32::product_version(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

/// What an exe says of its copyright; None when it says nothing.
pub fn exe_copyright(exe: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        win32::copyright(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

/// Whether the program `file` has a signature that fits it, so it is as its signer left it. Who that is isn't judged: some sign
/// with a certificate of their own, which Windows doesn't know.
pub fn is_signed(file: &Path) -> bool {
    #[cfg(windows)]
    {
        win32::is_signed(file)
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        false
    }
}

/// An exe's version in its version information ("1.0.0.3732"), None when it has none.
pub fn exe_version(exe: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        win32::version(exe)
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
pub(crate) use win32::ICON_ID;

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

    /// See [`super::show`]. (`hwnd` as a number: the
    /// handle crosses to the thread this runs on.) The task dialog is in Common Controls 6 only, which the app's
    /// manifest asks for (Tauri's); it is looked up at run time, so a process without it (the tests) still starts, and
    /// asks with a message box instead (OK as the first button).
    pub fn task_dialog(hwnd: isize, question: &super::Question) -> super::Reply {
        use windows::core::{s, w, HRESULT, PCWSTR};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        use windows::Win32::UI::Controls::{
            TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TASKDIALOG_BUTTON, TDCBF_CANCEL_BUTTON, TDCBF_OK_BUTTON,
            TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW, TD_INFORMATION_ICON, TD_WARNING_ICON,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            MessageBoxW, IDCANCEL, IDOK, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_OKCANCEL,
        };
        type TaskDialogIndirect =
            unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut windows::core::BOOL) -> HRESULT;
        /// The first button's id (custom buttons start above the common ones' ids).
        const FIRST: i32 = 100;

        let super::Question { kind, message, detail, buttons, default, cancel, checkbox } = *question;
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let text = |s: &str| -> Vec<u16> { wide(OsStr::new(s)) };
        let (title, main, content) = (text("Stroma"), text(message), text(detail));
        let checkbox = checkbox.map(text);
        let labels: Vec<Vec<u16>> = buttons.iter().map(|b| text(b)).collect();
        let id = |i: usize| FIRST + i32::try_from(i).unwrap_or(0);
        // SAFETY: every string is NUL-terminated UTF-16 that outlives the calls; the config and buttons are fully
        // initialised locals; the function pointer is comctl32's TaskDialogIndirect, cast to its documented signature;
        // `hwnd` is the app's own window or null (a dialog may be owned by a window of another thread).
        unsafe {
            let found = LoadLibraryW(w!("comctl32.dll"))
                .ok()
                .and_then(|module| GetProcAddress(module, s!("TaskDialogIndirect")));
            if let Some(found) = found {
                let task_dialog: TaskDialogIndirect = std::mem::transmute(found);
                let buttons: Vec<TASKDIALOG_BUTTON> = labels
                    .iter()
                    .enumerate()
                    .map(|(i, label)| TASKDIALOG_BUTTON { nButtonID: id(i), pszButtonText: PCWSTR(label.as_ptr()) })
                    .collect();
                let config = TASKDIALOGCONFIG {
                    cbSize: u32::try_from(std::mem::size_of::<TASKDIALOGCONFIG>()).unwrap_or(0),
                    hwndParent: hwnd,
                    dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
                    dwCommonButtons: if cancel { TDCBF_CANCEL_BUTTON } else { TDCBF_OK_BUTTON },
                    pszWindowTitle: PCWSTR(title.as_ptr()),
                    Anonymous1: TASKDIALOGCONFIG_0 {
                        pszMainIcon: match kind {
                            super::DialogKind::Info => TD_INFORMATION_ICON,
                            super::DialogKind::Warning => TD_WARNING_ICON,
                        },
                    },
                    pszMainInstruction: PCWSTR(main.as_ptr()),
                    pszContent: PCWSTR(content.as_ptr()),
                    cButtons: u32::try_from(buttons.len()).unwrap_or(0),
                    pButtons: buttons.as_ptr(),
                    nDefaultButton: default.map_or(if cancel { IDCANCEL.0 } else { IDOK.0 }, id),
                    pszVerificationText: checkbox.as_ref().map_or(PCWSTR::null(), |label| PCWSTR(label.as_ptr())),
                    ..Default::default()
                };
                let mut chosen = 0;
                let mut ticked = windows::core::BOOL::default();
                let shown =
                    task_dialog(&raw const config, &raw mut chosen, std::ptr::null_mut(), &raw mut ticked).is_ok();
                return ((0..buttons.len()).find(|&i| shown && chosen == id(i)), shown && ticked.as_bool());
            }
            log::warn!("no task dialog (Common Controls 6): asking with a message box");
            let body = text(&format!("{message}\n\n{detail}"));
            let icon = match kind {
                super::DialogKind::Info => MB_ICONINFORMATION,
                super::DialogKind::Warning => MB_ICONWARNING,
            };
            let style = match (cancel && !buttons.is_empty(), default) {
                (true, None) => MB_OKCANCEL | MB_DEFBUTTON2,
                (true, Some(_)) => MB_OKCANCEL,
                (false, _) => MB_OK,
            };
            let ok = MessageBoxW(Some(hwnd), PCWSTR(body.as_ptr()), PCWSTR(title.as_ptr()), style | icon) == IDOK;
            ((ok && cancel && !buttons.is_empty()).then_some(0), false)
        }
    }

    /// See [`super::open_dialog`].
    pub fn open_dialog(hwnd: isize, title: &str, pick: &super::Pick) -> Vec<std::path::PathBuf> {
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
        use windows::Win32::UI::Shell::{
            FileOpenDialog, FileSaveDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName,
            FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
            SIGDN_FILESYSPATH,
        };

        let title = wide(OsStr::new(title));
        // (the filter's two strings: "Mod Archives (*.zip)" and "*.zip")
        let (filter_name, filter_spec, ok) = match pick {
            super::Pick::Files { filter: (name, extensions), ok } => {
                let spec = extensions.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
                (wide(OsStr::new(&format!("{name} ({spec})"))), wide(OsStr::new(&spec)), wide(OsStr::new(ok)))
            }
            super::Pick::Save { filter: (name, extensions), .. } => {
                let spec = extensions.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
                (wide(OsStr::new(&format!("{name} ({spec})"))), wide(OsStr::new(&spec)), Vec::new())
            }
            super::Pick::Folder { .. } => (Vec::new(), Vec::new(), Vec::new()),
        };
        // SAFETY: COM is set up for this thread and torn down after; the strings are NUL-terminated and outlive the
        // calls; the dialog and items are COM objects released when dropped; each path the dialog returns is freed
        // with CoTaskMemFree, as its documentation asks.
        unsafe {
            let path_of = |item: &IShellItem| -> windows::core::Result<std::path::PathBuf> {
                let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = std::path::PathBuf::from(name.to_string()?);
                CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
                Ok(path)
            };
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            let owner = (hwnd != 0).then_some(windows::Win32::Foundation::HWND(hwnd as *mut _));
            let picked = (|| -> windows::core::Result<Vec<std::path::PathBuf>> {
                if let super::Pick::Save { start, name, filter: (_, extensions) } = pick {
                    let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
                    dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)?;
                    dialog.SetTitle(PCWSTR(title.as_ptr()))?;
                    let spec = COMDLG_FILTERSPEC {
                        pszName: PCWSTR(filter_name.as_ptr()),
                        pszSpec: PCWSTR(filter_spec.as_ptr()),
                    };
                    dialog.SetFileTypes(&[spec])?;
                    if let Some(extension) = extensions.first() {
                        let extension = wide(OsStr::new(extension));
                        dialog.SetDefaultExtension(PCWSTR(extension.as_ptr()))?;
                    }
                    let name = wide(OsStr::new(name));
                    dialog.SetFileName(PCWSTR(name.as_ptr()))?;
                    let start = wide(start.as_os_str());
                    if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(start.as_ptr()), None) {
                        dialog.SetFolder(&folder)?;
                    }
                    dialog.Show(owner)?;
                    return Ok(vec![path_of(&dialog.GetResult()?)?]);
                }
                let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                let options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
                dialog.SetTitle(PCWSTR(title.as_ptr()))?;
                match pick {
                    super::Pick::Folder { start } => {
                        dialog.SetOptions(options | FOS_PICKFOLDERS)?;
                        let start = wide(start.as_os_str());
                        if let Ok(folder) =
                            SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(start.as_ptr()), None)
                        {
                            dialog.SetFolder(&folder)?;
                        }
                    }
                    super::Pick::Files { .. } | super::Pick::Save { .. } => {
                        dialog.SetOptions(options | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST)?;
                        let spec = COMDLG_FILTERSPEC {
                            pszName: PCWSTR(filter_name.as_ptr()),
                            pszSpec: PCWSTR(filter_spec.as_ptr()),
                        };
                        dialog.SetFileTypes(&[spec])?;
                        dialog.SetOkButtonLabel(PCWSTR(ok.as_ptr()))?;
                    }
                }
                dialog.Show(owner)?;
                let items = dialog.GetResults()?;
                (0..items.GetCount()?).map(|i| path_of(&items.GetItemAt(i)?)).collect()
            })();
            if com {
                CoUninitialize();
            }
            picked.unwrap_or_default()
        }
    }

    /// See [`super::webview2_version`].
    pub fn webview2_version() -> Option<String> {
        use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
        use windows::core::PWSTR;
        use windows::Win32::System::Com::CoTaskMemFree;

        let mut version = PWSTR::null();
        // SAFETY: a null browser folder asks for the installed runtime; the string it returns is freed with
        // CoTaskMemFree, as its documentation asks.
        unsafe {
            GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &raw mut version).ok()?;
            if version.is_null() {
                return None;
            }
            let text = version.to_string().ok();
            CoTaskMemFree(Some(version.0 as *const core::ffi::c_void));
            text.filter(|v| !v.is_empty())
        }
    }

    /// A process whose image is `exe` (letters' case aside), if one runs; a bare file name: from whichever folder.
    pub fn process_running(exe: &std::path::Path) -> Option<u32> {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        };
        use windows::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        };

        let wanted = exe.as_os_str().to_string_lossy().to_lowercase();
        let file = exe.file_name()?.to_string_lossy().to_lowercase();
        let anywhere = wanted == file;
        // SAFETY: the snapshot and each process handle are closed after use; the entry struct is sized as the API
        // asks; the name buffer's length is passed with it.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
            let mut entry = PROCESSENTRY32W {
                dwSize: u32::try_from(std::mem::size_of::<PROCESSENTRY32W>()).unwrap_or(0),
                ..Default::default()
            };
            let mut found = None;
            let mut more = Process32FirstW(snapshot, &raw mut entry).is_ok();
            while more && found.is_none() {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                if String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase() == file {
                    if anywhere {
                        found = Some(entry.th32ProcessID);
                    } else if let Ok(process) =
                        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, entry.th32ProcessID)
                    {
                        let mut name = [0u16; 1024];
                        let mut size = u32::try_from(name.len()).unwrap_or(0);
                        let named = QueryFullProcessImageNameW(
                            process,
                            PROCESS_NAME_WIN32,
                            windows::core::PWSTR(name.as_mut_ptr()),
                            &raw mut size,
                        );
                        if named.is_ok() && String::from_utf16_lossy(&name[..size as usize]).to_lowercase() == wanted {
                            found = Some(entry.th32ProcessID);
                        }
                        let _ = CloseHandle(process);
                    }
                }
                more = Process32NextW(snapshot, &raw mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
            found
        }
    }

    /// See [`super::reveal`].
    pub fn reveal(dir: Option<&std::path::Path>, paths: &[&std::path::Path]) -> std::io::Result<()> {
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        use windows::Win32::UI::Shell::Common::ITEMIDLIST;
        use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFindLastID, ILFree, SHOpenFolderAndSelectItems};

        // SAFETY: the path is NUL-terminated and outlives the call.
        let item = |path: &std::path::Path| unsafe { ILCreateFromPathW(PCWSTR(wide(path.as_os_str()).as_ptr())) };
        // SAFETY: COM is set up for this thread and torn down after; the item lists ILCreateFromPathW gives are checked for
        // null and freed with ILFree after use, `within` pointing into those of `items`.
        unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            let folder = dir.map(item);
            // (one that has gone meanwhile leaves the others)
            let items: Vec<_> = paths.iter().map(|path| item(path)).filter(|item| !item.is_null()).collect();
            let result = match (folder, &items[..]) {
                (_, []) => Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
                (Some(folder), _) if !folder.is_null() => {
                    let within: Vec<*const ITEMIDLIST> =
                        items.iter().map(|&item| ILFindLastID(item).cast_const()).collect();
                    SHOpenFolderAndSelectItems(folder, Some(&within), 0).map_err(std::io::Error::other)
                }
                (_, [first, ..]) => SHOpenFolderAndSelectItems(*first, None, 0).map_err(std::io::Error::other),
            };
            items.into_iter().chain(folder).filter(|item| !item.is_null()).for_each(|item| ILFree(Some(item)));
            if com {
                CoUninitialize();
            }
            result
        }
    }

    /// See [`super::open_file`]. (`hwnd` as a number: the handle crosses to the thread this runs on.)
    pub fn open_file(hwnd: isize, path: &std::path::Path) -> std::io::Result<()> {
        use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_NO_ASSOCIATION, HWND};
        use windows::Win32::System::Com::{
            CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
        };
        use windows::Win32::UI::Shell::{
            SHOpenWithDialog, ShellExecuteExW, OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OAIF_REGISTER_EXT, OPENASINFO,
            SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
        };
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let file = wide(path.as_os_str());
        let is =
            |e: &windows::core::Error, code: windows::Win32::Foundation::WIN32_ERROR| e.code() == code.to_hresult();
        // SAFETY: COM is set up for this thread (as the shell asks of ShellExecuteEx callers) and torn down after;
        // `file` is a NUL-terminated string that outlives both calls; the structs are fully initialised locals;
        // `hwnd` is the app's own window (a dialog may be owned by a window of another thread).
        unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            let mut info = SHELLEXECUTEINFOW {
                cbSize: u32::try_from(std::mem::size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
                fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                hwnd,
                lpFile: PCWSTR(file.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            let result = match ShellExecuteExW(&raw mut info) {
                Err(e) if is(&e, ERROR_NO_ASSOCIATION) => {
                    let ask = OPENASINFO {
                        pcszFile: PCWSTR(file.as_ptr()),
                        oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_REGISTER_EXT | OAIF_EXEC,
                        ..Default::default()
                    };
                    match SHOpenWithDialog(Some(hwnd), &raw const ask) {
                        Err(e) if is(&e, ERROR_CANCELLED) => Ok(()),
                        other => other,
                    }
                }
                other => other,
            };
            if com {
                CoUninitialize();
            }
            result.map_err(std::io::Error::other)
        }
    }

    /// See [`super::show_window_menu`].
    pub fn window_menu(hwnd: *mut core::ffi::c_void, at: Option<(i32, i32)>) {
        use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnableMenuItem, GetCursorPos, GetSystemMenu, IsZoomed, PostMessageW, SetMenuDefaultItem, TrackPopupMenu,
            MENU_ITEM_FLAGS, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED, SC_MAXIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE,
            TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_SYSCOMMAND,
        };

        let hwnd = HWND(hwnd);
        let state = |on: bool| -> MENU_ITEM_FLAGS { MF_BYCOMMAND | if on { MF_ENABLED } else { MF_GRAYED } };
        // SAFETY: `hwnd` is this app's own live window, handed over by Tauri on the main thread that owns it; the
        // menu is the window's own system menu, and every pointer passed is to a local that outlives the call.
        unsafe {
            let menu = GetSystemMenu(hwnd, false);
            if menu.is_invalid() {
                log::warn!("window menu: Windows gave none");
                return;
            }
            let zoomed = IsZoomed(hwnd).as_bool();
            let _ = EnableMenuItem(menu, SC_RESTORE, state(zoomed));
            let _ = EnableMenuItem(menu, SC_MOVE, state(!zoomed));
            let _ = EnableMenuItem(menu, SC_SIZE, state(!zoomed));
            let _ = EnableMenuItem(menu, SC_MAXIMIZE, state(!zoomed));
            let _ = SetMenuDefaultItem(menu, if zoomed { SC_RESTORE } else { SC_MAXIMIZE }, 0);
            let mut point = POINT::default();
            if let Some((x, y)) = at {
                point = POINT { x, y };
                let _ = ClientToScreen(hwnd, &raw mut point);
            } else {
                let _ = GetCursorPos(&raw mut point);
            }
            let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, point.x, point.y, None, hwnd, None);
            if chosen.0 != 0 {
                #[allow(clippy::cast_sign_loss)] // (a command id: always positive)
                let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(chosen.0 as usize), LPARAM(0));
            }
        }
    }

    /// The exe's icon, at the id Tauri gives it (`LoadImageW`'s resource name).
    pub const ICON_ID: u16 = 32512;

    /// Takes back the icon Tauri gives the window (one frame of the exe's icon, 32 px at 96 DPI), so that Windows
    /// draws the window's icon from the exe's icon file, at the size it needs: the taskbar scales a window's own
    /// icon to its icon size with hard edges, where from the file it takes the frame made for that size
    /// (`scripts/make_icons.py`). Alt+Tab has no such way back to the file, so the window's class gets the exe's icon,
    /// at the sizes Windows names for icons, as VS Code's window has it (its own icons empty, its class's set). The title
    /// bar is our own, so the window shows no icon of its own anywhere. Done while the window is still hidden: the
    /// taskbar reads the icon when it makes the window's button.
    pub fn icon_from_exe(hwnd: *mut core::ffi::c_void) {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, LoadImageW, SendMessageW, SetClassLongPtrW, GCLP_HICON, GCLP_HICONSM, ICON_BIG,
            ICON_SMALL, IMAGE_ICON, LR_SHARED, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, WM_SETICON,
        };

        let hwnd = HWND(hwnd);
        for which in [ICON_SMALL, ICON_BIG] {
            // SAFETY: `hwnd` is this app's own live window, handed over by Tauri on the thread that owns it; the
            // message only clears its icon (Tauri keeps and frees its own).
            unsafe {
                let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(which as usize)), Some(LPARAM(0)));
            }
        }
        // SAFETY: no name: this process's exe, mapped for as long as it runs.
        let Ok(exe) = (unsafe { GetModuleHandleW(None) }) else { return };
        for (slot, x, y) in [(GCLP_HICON, SM_CXICON, SM_CYICON), (GCLP_HICONSM, SM_CXSMICON, SM_CYSMICON)] {
            // SAFETY: the exe's own icon resource, by id; shared, so Windows keeps it for the process's life and it is
            // never destroyed (the class holds it). The class is this app's own, set on its own window's thread.
            unsafe {
                let size = (GetSystemMetrics(x), GetSystemMetrics(y));
                let id = PCWSTR(ICON_ID as usize as *const u16);
                if let Ok(icon) = LoadImageW(Some(exe.into()), id, IMAGE_ICON, size.0, size.1, LR_SHARED) {
                    #[allow(clippy::cast_possible_wrap)] // (a handle's value, kept as the class's number)
                    SetClassLongPtrW(hwnd, slot, icon.0 as isize);
                }
            }
        }
    }

    /// An exe's version information.
    fn version_info(exe: &std::path::Path) -> Option<Vec<u8>> {
        let path = wide(exe.as_os_str());
        // SAFETY: `path` is NUL-terminated and outlives the call, which only reads it.
        let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None) };
        if size == 0 {
            return None;
        }
        let mut data = vec![0_u8; size as usize];
        // SAFETY: as above for `path`; `data` is `size` bytes long, the size the call is told and writes at most.
        unsafe { GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, data.as_mut_ptr().cast()) }.ok()?;
        Some(data)
    }

    /// See [`super::exe_version`].
    pub fn version(exe: &std::path::Path) -> Option<String> {
        let data = version_info(exe)?;
        // (VS_FIXEDFILEINFO's halves: its signature, its layout, then the file version, each pair's low one first)
        let fixed = query(&data, r"\", Length::Bytes).filter(|f| f.len() >= 8)?;
        Some(filled_in([fixed[5], fixed[4], fixed[7], fixed[6]], || text(&data, "FileVersion")))
    }

    /// See [`super::is_signed`].
    pub fn is_signed(file: &std::path::Path) -> bool {
        use windows::Win32::Foundation::{CERT_E_UNTRUSTEDROOT, HWND};
        use windows::Win32::Security::WinTrust::{
            WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
            WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
        };

        let size = |of: usize| u32::try_from(of).unwrap_or_default();
        let path = wide(file.as_os_str());
        let mut info = WINTRUST_FILE_INFO {
            cbStruct: size(size_of::<WINTRUST_FILE_INFO>()),
            pcwszFilePath: PCWSTR(path.as_ptr()),
            ..WINTRUST_FILE_INFO::default()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size(size_of::<WINTRUST_DATA>()),
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &raw mut info },
            dwStateAction: WTD_STATEACTION_VERIFY,
            ..WINTRUST_DATA::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        // SAFETY: `data` is filled in as the call asks, and what it points to (`info`, `path`) outlives both calls; the second
        // frees what the first kept in it.
        let found = unsafe {
            let found = WinVerifyTrust(HWND::default(), &raw mut action, (&raw mut data).cast());
            data.dwStateAction = WTD_STATEACTION_CLOSE;
            WinVerifyTrust(HWND::default(), &raw mut action, (&raw mut data).cast());
            found
        };
        found == 0 || found == CERT_E_UNTRUSTEDROOT.0
    }

    /// See [`super::product_version`].
    pub fn product_version(exe: &std::path::Path) -> Option<String> {
        let data = version_info(exe)?;
        // (as above, the product's after the file's)
        let fixed = query(&data, r"\", Length::Bytes).filter(|f| f.len() >= 12)?;
        Some(filled_in([fixed[9], fixed[8], fixed[11], fixed[10]], || text(&data, "ProductVersion")))
    }

    /// See [`super::exe_product_name`].
    pub fn product_name(exe: &std::path::Path) -> Option<String> {
        text(&version_info(exe)?, "ProductName")
    }

    /// See [`super::exe_copyright`].
    pub fn copyright(exe: &std::path::Path) -> Option<String> {
        text(&version_info(exe)?, "LegalCopyright")
    }

    /// The text `key` of the version info `data`, in the first language it lists.
    fn text(data: &[u8], key: &str) -> Option<String> {
        let pair = query(data, r"\VarFileInfo\Translation", Length::Bytes).filter(|p| p.len() >= 2)?;
        let (lang, codepage) = (pair[0], pair[1]);
        let text = query(data, &format!(r"\StringFileInfo\{lang:04x}{codepage:04x}\{key}"), Length::Chars)?;
        let text = String::from_utf16_lossy(text).trim_end_matches(char::from(0)).trim().to_owned();
        (!text.is_empty()).then_some(text)
    }

    /// The version the `numbers` say, or, where nobody filled them in (1.0.0.0), the one its `text` does: Skyrim's exe up
    /// to 1.5.97 has its own only there.
    pub fn filled_in(numbers: [u16; 4], text: impl FnOnce() -> Option<String>) -> String {
        let is_version =
            |text: &String| text.split('.').count() == 4 && text.split('.').all(|n| n.parse::<u16>().is_ok());
        let told = (numbers == [1, 0, 0, 0]).then(text).flatten().filter(is_version);
        told.unwrap_or_else(|| numbers.map(|n| n.to_string()).join("."))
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

    /// The window class that receives later starts' arguments (a message-only window per running Stroma).
    fn instance_class(key: &str) -> Vec<u16> {
        format!("Stroma.Instance.{key}").encode_utf16().chain([0]).collect()
    }

    /// `WM_COPYDATA`'s payload (`COPYDATASTRUCT`).
    #[repr(C)]
    struct CopyData {
        kind: usize,
        bytes: u32,
        data: *const core::ffi::c_void,
    }

    /// `WM_COPYDATA`.
    const WM_COPYDATA: u32 = 0x004A;

    /// See [`super::hand_to_running`]. The mutex marks a Stroma starting or running; one starting may not have its
    /// window yet, so this waits for it a few seconds.
    pub fn hand_to_running(key: &str, args: Option<&[String]>) -> bool {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows::Win32::System::Threading::CreateMutexW;
        let name: Vec<u16> = format!("Local\\Stroma.Instance.{key}").encode_utf16().chain([0]).collect();
        // SAFETY: `name` is NUL-terminated and outlives the call. The handle is kept for the process's life on
        // purpose (it marks this Stroma), so it is never closed.
        let mutex = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) };
        // SAFETY: reads this thread's last error, set by the call above.
        if mutex.is_err() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return false;
        }
        // (one that never gets its window up: this one runs)
        args.is_some_and(|args| send_to_running(key, args, std::time::Duration::from_secs(5)))
    }

    /// See [`super::send_to_running`].
    pub fn send_to_running(key: &str, args: &[String], wait: std::time::Duration) -> bool {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, FindWindowExW, GetWindowThreadProcessId, SendMessageTimeoutW, HWND_MESSAGE,
            SMTO_ABORTIFHUNG,
        };
        let class = instance_class(key);
        let started = std::time::Instant::now();
        let target = loop {
            // SAFETY: `class` is NUL-terminated and outlives the call; it only looks windows up.
            if let Ok(hwnd) = unsafe { FindWindowExW(Some(HWND_MESSAGE), None, PCWSTR(class.as_ptr()), PCWSTR::null()) }
            {
                break hwnd;
            }
            if started.elapsed() >= wait {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        let mut pid = 0_u32;
        // SAFETY: `pid` outlives the call, which only writes it.
        unsafe { GetWindowThreadProcessId(target, Some(&raw mut pid)) };
        // SAFETY: takes a process id only; it lets the running Stroma come to the front, as this start may.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
        let text: Vec<u16> = args.join("\0").encode_utf16().collect();
        let payload =
            CopyData { kind: 1, bytes: u32::try_from(text.len() * 2).unwrap_or(0), data: text.as_ptr().cast() };
        let mut result = 0_usize;
        // SAFETY: `payload` and the text it points to outlive the call, which copies them into the other process
        // (WM_COPYDATA); `result` is only written.
        let sent = unsafe {
            SendMessageTimeoutW(
                target,
                WM_COPYDATA,
                WPARAM(0),
                LPARAM(&raw const payload as isize),
                SMTO_ABORTIFHUNG,
                5000,
                Some(&raw mut result),
            )
        };
        sent.0 != 0 && result == 1
    }

    /// What receives the arguments, for the window procedure.
    static ON_START: std::sync::OnceLock<Box<dyn Fn(Vec<String>) + Send + Sync>> = std::sync::OnceLock::new();

    /// See [`super::listen_for_instances`]: a message-only window on a thread of its own, with its message loop.
    pub fn listen_for_instances(key: &str, on_start: Box<dyn Fn(Vec<String>) + Send + Sync>) {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, HWND_MESSAGE, MSG,
            WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
        };

        extern "system" fn receive(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            if message == WM_COPYDATA && lparam.0 != 0 {
                // SAFETY: Windows hands WM_COPYDATA a COPYDATASTRUCT valid for this call, its data `bytes` long.
                let payload = unsafe { &*(lparam.0 as *const CopyData) };
                let units = payload.bytes as usize / 2;
                let text = if payload.data.is_null() || units == 0 {
                    String::new()
                } else {
                    // SAFETY: as above: `data` points at `bytes` bytes of the sender's UTF-16 text, copied for us.
                    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(payload.data.cast::<u16>(), units) })
                };
                let args = if text.is_empty() { Vec::new() } else { text.split('\0').map(str::to_owned).collect() };
                if let Some(on_start) = ON_START.get() {
                    on_start(args);
                }
                return LRESULT(1);
            }
            // SAFETY: every other message goes to Windows' default handling, with what it was sent with.
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }

        if ON_START.set(on_start).is_err() {
            return; // (once per run)
        }
        let class = instance_class(key);
        let spawned = std::thread::Builder::new().name("instances".into()).spawn(move || {
            // SAFETY: the class and window are made on this thread, which then runs their message loop for the
            // process's life; `class` lives as long (it is moved into this thread and never dropped before the loop
            // ends).
            unsafe {
                let Ok(module) = GetModuleHandleW(None) else { return };
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(receive),
                    hInstance: module.into(),
                    lpszClassName: PCWSTR(class.as_ptr()),
                    ..Default::default()
                };
                if RegisterClassW(&raw const wc) == 0 {
                    log::warn!("a second start of Stroma won't find this one: no window class");
                    return;
                }
                let Ok(_window) = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    PCWSTR(class.as_ptr()),
                    PCWSTR::null(),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(module.into()),
                    None,
                ) else {
                    log::warn!("a second start of Stroma won't find this one: no message window");
                    return;
                };
                let mut msg = MSG::default();
                while GetMessageW(&raw mut msg, None, 0, 0).as_bool() {
                    DispatchMessageW(&raw const msg);
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("a second start of Stroma won't find this one: {e}");
        }
    }

    /// See [`super::record_installed_version`]: sets `DisplayVersion` under `key` (in the user's registry) when its
    /// `InstallLocation` is `folder`. Answers whether it did.
    pub fn set_installed_version(key: &str, folder: &std::path::Path, version: &str) -> windows::core::Result<bool> {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
            KEY_SET_VALUE, REG_SZ,
        };
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
        let mut hkey = HKEY::default();
        let path = wide(key);
        // SAFETY: `path` is NUL-terminated and outlives the call; `hkey` is written on success and closed below.
        let opened = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path.as_ptr()),
                None,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                &raw mut hkey,
            )
        };
        if opened.is_err() {
            return Ok(false); // (not installed by StromaSetup.exe)
        }
        let mut buffer = [0u16; 1024];
        let mut bytes = u32::try_from(std::mem::size_of_val(&buffer)).unwrap_or(0);
        let name = wide("InstallLocation");
        // SAFETY: `name` is NUL-terminated; `buffer` holds `bytes` bytes and outlives the call, which writes at most
        // that many and sets `bytes` to what it wrote.
        let read = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(name.as_ptr()),
                None,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&raw mut bytes),
            )
        };
        let location =
            String::from_utf16_lossy(&buffer[..(bytes as usize / 2)]).trim_end_matches(['\0', '\\']).to_owned();
        let ours = read.is_ok() && location.eq_ignore_ascii_case(folder.to_string_lossy().trim_end_matches('\\'));
        let result = if ours {
            let value = wide(version);
            let name = wide("DisplayVersion");
            // SAFETY: `value` and `name` are NUL-terminated and outlive the call; the data is `value`'s bytes.
            let data = unsafe { std::slice::from_raw_parts(value.as_ptr().cast::<u8>(), value.len() * 2) };
            // SAFETY: as above; `hkey` is the key opened for setting values.
            unsafe { RegSetValueExW(hkey, PCWSTR(name.as_ptr()), None, REG_SZ, Some(data)) }.ok().map(|()| true)
        } else {
            Ok(false)
        };
        // SAFETY: `hkey` is the key opened above, closed once.
        let _ = unsafe { RegCloseKey(hkey) };
        result
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn a_version_nobody_filled_in_is_read_from_its_text() {
        let told = |numbers, text: &str| super::win32::filled_in(numbers, || Some(text.to_owned()));
        assert_eq!(told([1, 0, 0, 0], "1.5.97.0"), "1.5.97.0");
        assert_eq!(told([1, 6, 640, 0], "9.9.9.9"), "1.6.640.0", "the numbers count when there are any");
        assert_eq!(told([1, 0, 0, 0], "final (beta)"), "1.0.0.0");
        assert_eq!(super::win32::filled_in([1, 0, 0, 0], || None), "1.0.0.0");
    }

    #[test]
    #[ignore = "opens a window of File Explorer"]
    fn several_files_are_selected_in_one_window() {
        let dir = std::path::Path::new(&std::env::var("REVEAL_IN").unwrap()).to_owned();
        let files = ["a.txt", "c.txt", "gone.txt"].map(|name| dir.join(name));
        super::reveal(Some(&dir), &files.each_ref().map(std::path::PathBuf::as_path)).unwrap();
    }

    #[test]
    fn an_exe_runs_until_its_process_ends() {
        // (a copy of ping.exe stands in for a game: it runs about two seconds)
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("Fake Game.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut child = std::process::Command::new(&exe)
            .args(["-n", "3", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert_eq!(super::win32::process_running(&exe), Some(child.id()));
        assert_eq!(super::win32::process_running(&tmp.path().join("Other.exe")), None);
        child.wait().unwrap();
        assert!(!super::exe_runs(&exe));
    }
}

/// Windows' double-click time in milliseconds: a second click later than that is a click of its own (File Explorer
/// then renames a selected file).
pub fn double_click_time() -> u32 {
    // SAFETY: it takes nothing and only reads the user's mouse setting.
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }
}
