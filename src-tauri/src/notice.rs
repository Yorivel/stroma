//! The notice in the screen's bottom right corner while a game plays its Stroma mods though it was started outside
//! Stroma (Steam, a shortcut): the folder DLL starts `Stroma.exe --game-notice <pid>` with the game, whether Stroma is
//! open or not, and it lasts as long as the game.
//!
//! - It never takes the focus and never shows over the game: it hides while a window of the game's reaches its place,
//!   in front or behind other programs, and shows while none does (the game loading, minimized, or in a small window).
//! - Open Stroma, Don't Show Again (the `game-notice` setting off) and a close button.
//! - A plain Windows window in the theme's notification colours, without WebView2: the game has the PC to itself.

use std::path::{Path, PathBuf};

use crate::user_data::settings::{ColorTheme, Settings};
use crate::user_data::UserData;

/// The argument that starts it, the game's process id after it.
pub const ARG: &str = stroma_vfs::folder::NOTICE_ARG;

/// Shows the notice for the game whose process id is in `args` until it ends (or the notice is closed). Nothing when
/// the setting is off or the process isn't a game with Stroma's note.
pub fn run(args: &[String]) {
    let Some(pid) = args.iter().skip_while(|a| *a != ARG).nth(1).and_then(|pid| pid.parse().ok()) else { return };
    let settings = UserData::locate().map_or_default(|data| Settings::load(&data.settings_file()).0);
    if !settings.game_notice {
        return;
    }
    #[cfg(windows)]
    win32::show(pid, Colors::of(settings.color_theme));
}

/// The game's name, from the note beside its exe.
fn game_name(exe: &Path) -> Option<String> {
    let note = stroma_vfs::folder::Note::read(exe.parent()?)?;
    Some(note.game.file_name()?.to_string_lossy().into_owned())
}

/// Don't Show Again: the setting off, in Settings.toml (an open Stroma notices).
fn turn_off() {
    let Ok(data) = UserData::locate() else { return };
    let file = data.settings_file();
    let (before, _) = Settings::load(&file);
    let mut after = before.clone();
    after.game_notice = false;
    after.set.insert("game-notice".into());
    let _ = after.save_changes(&before, &file);
}

fn open_stroma() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}

/// The notification colours of a theme (`app.css`, `themes.generated.css`), 0xRRGGBB.
#[derive(Debug, Clone, Copy)]
struct Colors {
    background: u32,
    border: u32,
    text: u32,
    description: u32,
    button: u32,
    button_hover: u32,
    button_border: u32,
}

impl Colors {
    const fn of(theme: ColorTheme) -> Self {
        let [background, border, text, description, button, button_hover, button_border] = match theme {
            ColorTheme::DarkPlus => {
                [0x25_25_26, 0x30_30_31, 0xCC_CC_CC, 0x9A_9A_9A, 0x2A_2D_2E, 0x33_36_37, 0x42_45_46]
            }
            ColorTheme::LightPlus => {
                [0xF3_F3_F3, 0xD4_D4_D4, 0x61_61_61, 0x71_71_71, 0xE8_E8_E8, 0xFF_FF_FF, 0xD4_D4_D4]
            }
            ColorTheme::DarkHc => [0x0C_14_1F, 0x6F_C3_DF, 0xFF_FF_FF, 0xB6_B9_BC, 0x0C_14_1F, 0x0C_14_1F, 0x6F_C3_DF],
            ColorTheme::LightHc => [0xFF_FF_FF, 0x0F_4A_85, 0x29_29_29, 0x69_69_69, 0xFF_FF_FF, 0xFF_FF_FF, 0x0F_4A_85],
        };
        Self { background, border, text, description, button, button_hover, button_border }
    }
}

/// What the pointer can press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Close,
    Never,
    Open,
}

/// The notice's boxes at 96 DPI: left, top, width, height.
type Area = [i32; 4];
const SIZE: [i32; 2] = [380, 118];
const MARGIN: i32 = 12;
const ICON: Area = [12, 12, 20, 20];
const TITLE: Area = [42, 12, 300, 20];
const DETAIL: Area = [42, 34, 326, 36];
const BUTTONS: [(Button, Area, &str); 3] = [
    (Button::Close, [352, 8, 22, 22], "\u{E8BB}"), // (Segoe Fluent Icons' ChromeClose)
    (Button::Never, [142, 82, 126, 26], "Don't Show Again"),
    (Button::Open, [276, 82, 92, 26], "Open Stroma"),
];

/// The button at a point (96 DPI).
fn button_at(x: i32, y: i32) -> Option<Button> {
    let inside =
        |[left, top, width, height]: Area| (left..left + width).contains(&x) && (top..top + height).contains(&y);
    BUTTONS.iter().find(|(_, area, _)| inside(*area)).map(|(button, ..)| *button)
}

#[cfg(windows)]
#[allow(unsafe_code)] // (a plain Win32 window)
mod win32 {
    use std::cell::RefCell;

    use windows::core::{w, BOOL, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WAIT_OBJECT_0, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
        GetMonitorInfoW, IntersectRect, InvalidateRect, MonitorFromWindow, RoundRect, SelectObject, SetBkMode,
        SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DRAW_TEXT_FORMAT, DT_CENTER, DT_LEFT,
        DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FW_NORMAL, FW_SEMIBOLD, HDC, MONITORINFO,
        MONITOR_DEFAULTTOPRIMARY, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, INFINITE, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE,
    };
    use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
    use windows::Win32::UI::HiDpi::{
        GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, DrawIconEx, EnumWindows, GetWindowLongW,
        GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, LoadCursorW, LoadImageW,
        MsgWaitForMultipleObjectsEx, PeekMessageW, PostQuitMessage, RegisterClassW, SetWindowPos, ShowWindow,
        TranslateMessage, DI_NORMAL, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GWL_EXSTYLE, HICON, HWND_TOPMOST, IDC_ARROW, IMAGE_ICON,
        LR_DEFAULTCOLOR, MA_NOACTIVATE, MSG, MWMO_INPUTAVAILABLE, OBJID_WINDOW, PM_REMOVE, QS_ALLINPUT, SWP_NOACTIVATE,
        SW_HIDE, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WINEVENT_OUTOFCONTEXT, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
        WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_QUIT, WM_SETTINGCHANGE, WNDCLASSW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    use super::{button_at, game_name, Area, Button, Colors, BUTTONS, DETAIL, ICON, MARGIN, SIZE, TITLE};

    /// `WM_MOUSELEAVE` (in Controls' part of the headers).
    const WM_MOUSELEAVE: u32 = 0x02A3;

    struct Notice {
        window: HWND,
        pid: u32,
        title: String,
        colors: Colors,
        hover: Option<Button>,
    }

    thread_local! {
        static NOTICE: RefCell<Option<Notice>> = const { RefCell::new(None) };
    }

    /// See [`super::run`].
    pub fn show(pid: u32, colors: Colors) {
        // SAFETY: plain window code on this thread: every string is NUL-terminated and alive for its call, the structs
        // are initialised locals, the process handle is closed at the end, and the hooks end with the process.
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return;
            };
            if let Some(name) = exe_of(process).and_then(|exe| game_name(&exe)) {
                if let Some(window) = make_window(&name) {
                    let title = format!("{name} Is Running with Stroma");
                    NOTICE.set(Some(Notice { window, pid, title, colors, hover: None }));
                    // (the game's windows coming, going, moving, and being minimized)
                    for (from, to) in [
                        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
                        (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
                    ] {
                        let _ = SetWinEventHook(from, to, None, Some(on_event), pid, 0, WINEVENT_OUTOFCONTEXT);
                    }
                    dress(window, colors);
                    place(window);
                    update();
                    until_over(process);
                    let _ = DestroyWindow(window);
                }
            }
            let _ = CloseHandle(process);
        }
    }

    unsafe fn exe_of(process: HANDLE) -> Option<super::PathBuf> {
        let mut path = [0u16; 1024];
        let mut length = 1024;
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut length).ok()?;
        Some(String::from_utf16_lossy(&path[..length as usize]).into())
    }

    unsafe fn make_window(name: &str) -> Option<HWND> {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("StromaGameNotice"),
            ..Default::default()
        };
        RegisterClassW(&raw const class);
        let title: Vec<u16> = format!("{name} Is Running with Stroma").encode_utf16().chain([0]).collect();
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("StromaGameNotice"),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            0,
            0,
            SIZE[0],
            SIZE[1],
            None,
            None,
            Some(instance),
            None,
        )
        .ok()
    }

    /// Windows 11's round corners and the theme's border.
    unsafe fn dress(window: HWND, colors: Colors) {
        let corners = DWMWCP_ROUND.0;
        let border = rgb(colors.border).0;
        let size = 4;
        let _ = DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corners).cast(), size);
        let _ = DwmSetWindowAttribute(window, DWMWA_BORDER_COLOR, (&raw const border).cast(), size);
    }

    /// Handles messages until the game's process ends or the notice is closed.
    unsafe fn until_over(process: HANDLE) {
        loop {
            let woken = MsgWaitForMultipleObjectsEx(Some(&[process]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            if woken == WAIT_OBJECT_0 {
                return;
            }
            let mut message = MSG::default();
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    return;
                }
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
    }

    /// The bottom right corner of the main screen's work area.
    unsafe fn place(window: HWND) {
        let screen = monitor_of(HWND::default()).rcWork;
        let mut scale = scale_of(window);
        for _ in 0..2 {
            // (moved onto that screen, the window has its scale: placed again at that)
            let [width, height, margin] = [SIZE[0], SIZE[1], MARGIN].map(|v| scaled(v, scale));
            let (left, top) = (screen.right - width - margin, screen.bottom - height - margin);
            let _ = SetWindowPos(window, Some(HWND_TOPMOST), left, top, width, height, SWP_NOACTIVATE);
            scale = scale_of(window);
        }
    }

    unsafe fn monitor_of(window: HWND) -> MONITORINFO {
        let mut info = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(0),
            ..Default::default()
        };
        let _ = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY), &raw mut info);
        info
    }

    unsafe fn scale_of(window: HWND) -> i32 {
        i32::try_from(GetDpiForWindow(window)).ok().filter(|dpi| *dpi > 0).unwrap_or(96)
    }

    fn scaled(value: i32, dpi: i32) -> i32 {
        (value * dpi + 48) / 96
    }

    /// A window of the game's changed.
    unsafe extern "system" fn on_event(_: HWINEVENTHOOK, _: u32, _: HWND, object: i32, _: i32, _: u32, _: u32) {
        if object == OBJID_WINDOW.0 {
            update();
        }
    }

    /// What [`update`] looks for among the windows.
    struct Search {
        pid: u32,
        place: RECT,
        reached: bool,
    }

    /// Shows the notice, or hides it while a window of the game's reaches its place.
    unsafe fn update() {
        let Some((window, pid)) = NOTICE.with_borrow(|n| n.as_ref().map(|n| (n.window, n.pid))) else { return };
        let mut search = Search { pid, place: RECT::default(), reached: false };
        let _ = GetWindowRect(window, &raw mut search.place);
        let _ = EnumWindows(Some(reaches), LPARAM((&raw mut search) as isize));
        if IsWindowVisible(window).as_bool() == search.reached {
            let _ = ShowWindow(window, if search.reached { SW_HIDE } else { SW_SHOWNOACTIVATE });
        }
    }

    unsafe extern "system" fn reaches(window: HWND, search: LPARAM) -> BOOL {
        let search = &mut *(search.0 as *mut Search);
        let mut owner = 0;
        GetWindowThreadProcessId(window, Some(&raw mut owner));
        // (a window that can't be activated is an overlay of Windows' own in the game's process, as the input indicator)
        let style = WINDOW_EX_STYLE(GetWindowLongW(window, GWL_EXSTYLE).cast_unsigned());
        let shows = IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool();
        if owner == search.pid && shows && !style.contains(WS_EX_NOACTIVATE) {
            let (mut at, mut shared) = (RECT::default(), RECT::default());
            search.reached = GetWindowRect(window, &raw mut at).is_ok()
                && IntersectRect(&raw mut shared, &raw const at, &raw const search.place).as_bool();
        }
        (!search.reached).into()
    }

    unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match message {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE.cast_signed() as isize),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                paint(window);
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                let mut leave = TRACKMOUSEEVENT {
                    cbSize: u32::try_from(std::mem::size_of::<TRACKMOUSEEVENT>()).unwrap_or(0),
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&raw mut leave);
                hover(window, at(window, lparam));
            }
            WM_MOUSELEAVE => hover(window, None),
            WM_LBUTTONUP => {
                let pressed = at(window, lparam);
                match pressed {
                    Some(Button::Never) => super::turn_off(),
                    Some(Button::Open) => super::open_stroma(),
                    Some(Button::Close) | None => {}
                }
                if pressed.is_some() {
                    PostQuitMessage(0);
                }
            }
            WM_SETTINGCHANGE | WM_DPICHANGED => {
                place(window); // (the taskbar or the screen changed)
                update();
                let _ = InvalidateRect(Some(window), None, false);
            }
            WM_DESTROY => NOTICE.set(None),
            _ => {}
        }
        DefWindowProcW(window, message, wparam, lparam)
    }

    /// The button at a mouse message's point.
    unsafe fn at(window: HWND, lparam: LPARAM) -> Option<Button> {
        let dpi = scale_of(window);
        let [x, y] = [lparam.0, lparam.0 >> 16].map(|v| i32::try_from(v & 0xFFFF).unwrap_or(0) * 96 / dpi);
        button_at(x, y)
    }

    unsafe fn hover(window: HWND, button: Option<Button>) {
        let changed =
            NOTICE.with_borrow_mut(|n| n.as_mut().is_some_and(|n| std::mem::replace(&mut n.hover, button) != button));
        if changed {
            let _ = InvalidateRect(Some(window), None, false);
        }
    }

    const fn rgb(color: u32) -> COLORREF {
        COLORREF((color & 0xFF) << 16 | color & 0xFF00 | color >> 16)
    }

    unsafe fn paint(window: HWND) {
        let mut paint = PAINTSTRUCT::default();
        let dc = BeginPaint(window, &raw mut paint);
        let dpi = scale_of(window);
        let area = |[left, top, width, height]: Area| RECT {
            left: scaled(left, dpi),
            top: scaled(top, dpi),
            right: scaled(left + width, dpi),
            bottom: scaled(top + height, dpi),
        };
        NOTICE.with_borrow(|notice| {
            let Some(Notice { title, colors, hover, .. }) = notice.as_ref() else { return };
            let background = CreateSolidBrush(rgb(colors.background));
            FillRect(dc, &raw const paint.rcPaint, background);
            let _ = DeleteObject(background.into());
            SetBkMode(dc, TRANSPARENT);

            let icon = area(ICON);
            let side = icon.right - icon.left;
            // (the exe's own icon, at the id Tauri gives it)
            let id = PCWSTR(32512 as *const u16);
            let module = GetModuleHandleW(None).unwrap_or_default();
            if let Ok(image) = LoadImageW(Some(module.into()), id, IMAGE_ICON, side, side, LR_DEFAULTCOLOR) {
                let _ = DrawIconEx(dc, icon.left, icon.top, HICON(image.0), side, side, 0, None, DI_NORMAL);
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(HICON(image.0));
            }

            let line = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
            let (text, icons) = (w!("Segoe UI"), w!("Segoe Fluent Icons"));
            write(dc, title, area(TITLE), (text, scaled(13, dpi), true), colors.text, line | DT_LEFT);
            let detail =
                "It plays the mods of its default profile. Changes you make in Stroma now reach it at its next start.";
            let wrapped = DT_WORDBREAK | DT_NOPREFIX | DT_LEFT;
            write(dc, detail, area(DETAIL), (text, scaled(12, dpi), false), colors.description, wrapped);
            for (button, at, label) in BUTTONS {
                let at = area(at);
                let hovered = *hover == Some(button);
                let close = button == Button::Close;
                if !close || hovered {
                    let fill = CreateSolidBrush(rgb(if hovered { colors.button_hover } else { colors.button }));
                    let edge =
                        CreatePen(PS_SOLID, 1, rgb(if close { colors.button_hover } else { colors.button_border }));
                    let old = (SelectObject(dc, fill.into()), SelectObject(dc, edge.into()));
                    let round = scaled(8, dpi);
                    let _ = RoundRect(dc, at.left, at.top, at.right, at.bottom, round, round);
                    SelectObject(dc, old.0);
                    SelectObject(dc, old.1);
                    let _ = DeleteObject(fill.into());
                    let _ = DeleteObject(edge.into());
                }
                let font = if close { (icons, scaled(10, dpi), false) } else { (text, scaled(12, dpi), false) };
                write(dc, label, at, font, colors.text, line | DT_CENTER);
            }
        });
        let _ = EndPaint(window, &raw const paint);
    }

    unsafe fn write(
        dc: HDC,
        text: &str,
        mut at: RECT,
        (family, size, bold): (PCWSTR, i32, bool),
        color: u32,
        format: DRAW_TEXT_FORMAT,
    ) {
        let weight = if bold { FW_SEMIBOLD } else { FW_NORMAL };
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            i32::try_from(weight.0).unwrap_or(400),
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            family,
        );
        let old = SelectObject(dc, font.into());
        SetTextColor(dc, rgb(color));
        let mut text: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(dc, &mut text, &raw mut at, format);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_are_where_they_are_drawn_and_inside() {
        for (button, [left, top, width, height], _) in BUTTONS {
            assert_eq!(button_at(left + width / 2, top + height / 2), Some(button));
            assert!(left + width <= SIZE[0] && top + height <= SIZE[1]);
        }
        assert_eq!(button_at(60, 20), None);
    }
}
