//! The notice in the screen's bottom right corner while a game plays its Stroma mods though it was started outside
//! Stroma (Steam, a shortcut): the folder DLL starts `Stroma.exe --game-notice <pid>` with the game, whether Stroma is
//! open or not, and it lasts as long as the game.
//!
//! - It never takes the focus and never shows over the game: it hides while a window of the game's reaches its place,
//!   in front or behind other programs, and shows while none does (the game loading, minimized, or in a small window).
//! - It starts as a pill naming the game and its profile, and after a few seconds is a badge, only Stroma's icon. The
//!   pointer opens either into one line with its buttons: Don't Show Again (the `game-notice` setting off), Open
//!   Stroma and close; the one pointed at says what it does.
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

/// What the notice says: the game and its default profile, from the note beside its exe.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Says {
    game: String,
    profile: String,
}

impl Says {
    fn of(exe: &Path) -> Option<Self> {
        let note = stroma_vfs::folder::Note::read(exe.parent()?)?;
        if stroma_vfs::made::changed(&note.index, &note.game).is_some() {
            return None; // (a game update: this run has no mods)
        }
        // (the index is in the game's library folder, in `Generated\`)
        let profile = note.index.ancestors().nth(2).and_then(crate::games::default_profile_in).unwrap_or_default();
        Some(Self { game: note.game.file_name()?.to_string_lossy().into_owned(), profile })
    }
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
    hover: u32,
}

impl Colors {
    const fn of(theme: ColorTheme) -> Self {
        let [background, border, text, description, hover] = match theme {
            ColorTheme::DarkPlus => [0x25_25_26, 0x3C_3C_3D, 0xCC_CC_CC, 0x9A_9A_9A, 0x3F_40_41],
            ColorTheme::LightPlus => [0xF3_F3_F3, 0xD4_D4_D4, 0x61_61_61, 0x71_71_71, 0xE0_E0_E0],
            ColorTheme::DarkHc => [0x0C_14_1F, 0x6F_C3_DF, 0xFF_FF_FF, 0xB6_B9_BC, 0x24_3B_4D],
            ColorTheme::LightHc => [0xFF_FF_FF, 0x0F_4A_85, 0x29_29_29, 0x69_69_69, 0xD5_E2_EE],
        };
        Self { background, border, text, description, hover }
    }
}

/// What the pointer can press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Never,
    Open,
    Close,
}

/// The buttons, left to right: the icon (Segoe Fluent Icons, in Windows 10's older set too) and what each does.
const BUTTONS: [(Button, &str, &str); 3] = [
    (Button::Never, "\u{E7ED}", "Don't Show Again"),
    (Button::Open, "\u{E8A7}", "Open Stroma"),
    (Button::Close, "\u{E8BB}", "Close"),
];

// The sizes at 96 DPI.
const HEIGHT: i32 = 28;
const MARGIN: i32 = 12;
const ICON: i32 = 16;
const TEXT_LEFT: i32 = 30;
const GAP: i32 = 7;
const END: i32 = 12;
const BUTTON: i32 = 22;

/// Where the pill's parts are, in pixels from its left edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Layout {
    dpi: i32,
    /// The width of the game's name.
    name: i32,
    /// Where the text ends when the buttons show (the longest of what it can say).
    text_end: i32,
    /// The pill's width without its buttons, and with them.
    pill: i32,
    open: i32,
}

impl Layout {
    /// For texts `name`, `profile` and the longest button's `action` pixels wide.
    fn new(dpi: i32, name: i32, profile: i32, action: i32) -> Self {
        let px = |v| scaled(v, dpi);
        let says = name + if profile > 0 { px(GAP) + profile } else { 0 };
        let text_end = px(TEXT_LEFT) + says.max(action);
        let buttons = i32::try_from(BUTTONS.len()).unwrap_or(0) * px(BUTTON);
        Self {
            dpi,
            name,
            text_end,
            pill: px(TEXT_LEFT) + says + px(END),
            open: text_end + px(GAP) * 2 + buttons + px(4),
        }
    }

    /// Button `index`'s left, top, right and bottom.
    fn button(&self, index: i32) -> [i32; 4] {
        let side = scaled(BUTTON, self.dpi);
        let left = self.text_end + scaled(GAP, self.dpi) * 2 + index * side;
        let top = (scaled(HEIGHT, self.dpi) - side) / 2;
        [left, top, left + side, top + side]
    }

    fn button_at(&self, x: i32, y: i32) -> Option<Button> {
        (0..).zip(BUTTONS).find_map(|(index, (button, ..))| {
            let [left, top, right, bottom] = self.button(index);
            ((left..right).contains(&x) && (top..bottom).contains(&y)).then_some(button)
        })
    }
}

fn scaled(value: i32, dpi: i32) -> i32 {
    (value * dpi + 48) / 96
}

/// How much of the pixel at `x`, `y` a rounded box covers (0 to 1): its edges come out smooth.
#[allow(clippy::cast_precision_loss)] // (pixels on a screen)
fn covered([left, top, right, bottom]: [i32; 4], radius: f32, x: i32, y: i32) -> f32 {
    let (half_w, half_h) = ((right - left) as f32 / 2.0, (bottom - top) as f32 / 2.0);
    let dx = ((x - left) as f32 + 0.5 - half_w).abs() - half_w + radius;
    let dy = ((y - top) as f32 + 0.5 - half_h).abs() - half_h + radius;
    let distance = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
    (0.5 - distance).clamp(0.0, 1.0)
}

/// `over` on `under`, as much as `amount` (0 to 1) says; both 0xRRGGBB.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)] // (8-bit channels)
fn blend(under: u32, over: u32, amount: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |all, shift| {
        let (a, b) = ((under >> shift & 0xFF) as f32, (over >> shift & 0xFF) as f32);
        all | ((a + (b - a) * amount).round() as u32) << shift
    })
}

#[cfg(windows)]
#[allow(unsafe_code)] // (a plain Win32 window)
mod win32 {
    use std::cell::RefCell;
    use std::time::Instant;

    use windows::core::{w, BOOL, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WAIT_OBJECT_0, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW, GdiFlush,
        GetMonitorInfoW, GetTextExtentPoint32W, IntersectRect, MonitorFromWindow, SelectObject, SetBkMode,
        SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CENTER, DT_LEFT, DT_NOPREFIX,
        DT_SINGLELINE, DT_VCENTER, FW_NORMAL, HDC, MONITORINFO, MONITOR_DEFAULTTOPRIMARY, OUT_DEFAULT_PRECIS,
        TRANSPARENT,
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
        CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, DrawIconEx, EnumWindows,
        GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, KillTimer, LoadCursorW,
        LoadImageW, MsgWaitForMultipleObjectsEx, PeekMessageW, PostQuitMessage, RegisterClassW, SetTimer, SetWindowPos,
        ShowWindow, SystemParametersInfoW, TranslateMessage, UpdateLayeredWindow, DI_NORMAL, EVENT_OBJECT_DESTROY,
        EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
        GWL_EXSTYLE, HICON, HWND_TOPMOST, IDC_ARROW, IMAGE_ICON, LR_DEFAULTCOLOR, MA_NOACTIVATE, MSG,
        MWMO_INPUTAVAILABLE, OBJID_WINDOW, PM_REMOVE, QS_ALLINPUT, SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SW_HIDE,
        SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, ULW_ALPHA, WINDOW_EX_STYLE, WINEVENT_OUTOFCONTEXT,
        WM_DESTROY, WM_DPICHANGED, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_QUIT, WM_SETTINGCHANGE, WM_TIMER,
        WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    use super::{blend, covered, scaled, Button, Colors, Layout, Says, BUTTONS, GAP, HEIGHT, ICON, MARGIN, TEXT_LEFT};

    /// `WM_MOUSELEAVE` (in Controls' part of the headers).
    const WM_MOUSELEAVE: u32 = 0x02A3;
    /// How long it takes to open and close, in milliseconds, and the timer that draws it meanwhile.
    const SLIDE: f32 = 160.0;
    const SLIDE_TIMER: usize = 1;
    /// How long the pill stays before it is the badge, in milliseconds: time to read it.
    const READ: u32 = 5000;
    const READ_TIMER: usize = 2;

    struct Notice {
        window: HWND,
        pid: u32,
        says: Says,
        colors: Colors,
        layout: Layout,
        /// The pill's bottom right corner on the screen.
        corner: POINT,
        /// Only the icon shows, unless the pointer is there.
        badge: bool,
        /// The pointer is over it, and over which button.
        inside: bool,
        hover: Option<Button>,
        /// The width drawn now, and the slide to the one it should have: from where, and since when.
        width: i32,
        slide: Option<(i32, Instant)>,
    }

    impl Notice {
        fn wanted(&self) -> i32 {
            match (self.inside, self.badge) {
                (true, _) => self.layout.open,
                (false, true) => scaled(HEIGHT, self.layout.dpi),
                (false, false) => self.layout.pill,
            }
        }

        /// Where it can be: the open pill's box on the screen.
        fn reach(&self) -> RECT {
            let height = scaled(HEIGHT, self.layout.dpi);
            let POINT { x: right, y: bottom } = self.corner;
            RECT { left: right - self.layout.open, top: bottom - height, right, bottom }
        }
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
            if let Some(says) = exe_of(process).and_then(|exe| Says::of(&exe)) {
                if let Some(window) = make_window(&says.game) {
                    let layout = Layout::new(96, 0, 0, 0);
                    NOTICE.set(Some(Notice {
                        window,
                        pid,
                        says,
                        colors,
                        layout,
                        corner: POINT::default(),
                        badge: false,
                        inside: false,
                        hover: None,
                        width: 0,
                        slide: None,
                    }));
                    // (the game's windows coming, going, moving, and being minimized)
                    for (from, to) in [
                        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
                        (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
                    ] {
                        let _ = SetWinEventHook(from, to, None, Some(on_event), pid, 0, WINEVENT_OUTOFCONTEXT);
                    }
                    place(window);
                    update();
                    SetTimer(Some(window), READ_TIMER, READ, None);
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
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("StromaGameNotice"),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            0,
            0,
            HEIGHT,
            HEIGHT,
            None,
            None,
            Some(instance),
            None,
        )
        .ok()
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

    /// The bottom right corner of the main screen's work area, the texts measured for that screen's scale.
    unsafe fn place(window: HWND) {
        let mut info = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(0),
            ..Default::default()
        };
        let _ = GetMonitorInfoW(MonitorFromWindow(HWND::default(), MONITOR_DEFAULTTOPRIMARY), &raw mut info);
        let screen = info.rcWork;
        // (onto that screen first: then it has its scale)
        let at = (screen.right - 2 * HEIGHT, screen.bottom - 2 * HEIGHT);
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), at.0, at.1, HEIGHT, HEIGHT, SWP_NOACTIVATE);
        let dpi = i32::try_from(GetDpiForWindow(window)).ok().filter(|dpi| *dpi > 0).unwrap_or(96);
        NOTICE.with_borrow_mut(|n| {
            let Some(n) = n else { return };
            let dc = CreateCompatibleDC(None);
            let action = BUTTONS.iter().map(|(.., action)| width_of(dc, action, dpi)).max().unwrap_or(0);
            let (name, profile) = (width_of(dc, &n.says.game, dpi), width_of(dc, &n.says.profile, dpi));
            let _ = DeleteDC(dc);
            n.layout = Layout::new(dpi, name, profile, action);
            let margin = scaled(MARGIN, dpi);
            n.corner = POINT { x: screen.right - margin, y: screen.bottom - margin };
            n.width = n.wanted();
            n.slide = None;
            draw(n);
        });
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

    /// Shows the notice, or hides it while a window of the game's reaches its place; from then on it is the badge.
    unsafe fn update() {
        let Some((window, pid, place)) = NOTICE.with_borrow(|n| n.as_ref().map(|n| (n.window, n.pid, n.reach())))
        else {
            return;
        };
        let mut search = Search { pid, place, reached: false };
        let _ = EnumWindows(Some(reaches), LPARAM((&raw mut search) as isize));
        if IsWindowVisible(window).as_bool() != search.reached {
            return;
        }
        let _ = ShowWindow(window, if search.reached { SW_HIDE } else { SW_SHOWNOACTIVATE });
        if search.reached {
            NOTICE.with_borrow_mut(|n| {
                let Some(n) = n else { return };
                (n.badge, n.inside, n.hover, n.slide) = (true, false, None, None);
                n.width = n.wanted();
                draw(n);
            });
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
            WM_MOUSEMOVE => {
                let mut leave = TRACKMOUSEEVENT {
                    cbSize: u32::try_from(std::mem::size_of::<TRACKMOUSEEVENT>()).unwrap_or(0),
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&raw mut leave);
                point(true, button_at(lparam));
            }
            WM_MOUSELEAVE => point(false, None),
            WM_TIMER if wparam.0 == READ_TIMER => {
                let _ = KillTimer(Some(window), READ_TIMER);
                NOTICE.with_borrow_mut(|n| {
                    let Some(n) = n else { return };
                    n.badge = true;
                    resize(n);
                });
            }
            WM_TIMER => NOTICE.with_borrow_mut(|n| n.as_mut().map_or((), |n| slide(n))),
            WM_LBUTTONUP => {
                let pressed = button_at(lparam);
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
            }
            WM_DESTROY => NOTICE.set(None),
            _ => {}
        }
        DefWindowProcW(window, message, wparam, lparam)
    }

    /// The button at a mouse message's point, while the buttons show.
    fn button_at(lparam: LPARAM) -> Option<Button> {
        let [x, y] = [lparam.0, lparam.0 >> 16].map(|v| i32::try_from(v & 0xFFFF).unwrap_or(0));
        NOTICE.with_borrow(|n| n.as_ref().filter(|n| n.inside && x < n.width)?.layout.button_at(x, y))
    }

    /// The pointer came, moved over `button`, or left: the pill opens or closes.
    unsafe fn point(inside: bool, button: Option<Button>) {
        NOTICE.with_borrow_mut(|n| {
            let Some(n) = n else { return };
            if (n.inside, n.hover) == (inside, button) {
                return;
            }
            (n.inside, n.hover) = (inside, button);
            resize(n);
        });
    }

    /// Brings the pill to the width it should have: it slides there, unless Windows' animations are off.
    unsafe fn resize(n: &mut Notice) {
        if n.width != n.wanted() {
            let mut animate = BOOL(1);
            let into = Some((&raw mut animate).cast());
            let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, into, none);
            if animate.as_bool() {
                n.slide = Some((n.width, Instant::now()));
                SetTimer(Some(n.window), SLIDE_TIMER, 10, None);
            } else {
                n.width = n.wanted();
            }
        }
        draw(n);
    }

    /// The next step of the slide (decelerating).
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // (pixels on a screen)
    unsafe fn slide(n: &mut Notice) {
        let done = n.slide.map_or(1.0, |(_, since)| (since.elapsed().as_millis() as f32 / SLIDE).min(1.0));
        let from = n.slide.map_or(n.width, |(from, _)| from);
        let eased = 1.0 - (1.0 - done).powi(3);
        n.width = from + ((n.wanted() - from) as f32 * eased).round() as i32;
        if done >= 1.0 {
            n.slide = None;
            let _ = KillTimer(Some(n.window), SLIDE_TIMER);
        }
        draw(n);
    }

    /// Draws the pill at its width: its parts from its left edge on, what doesn't fit cut off; smooth round ends.
    unsafe fn draw(n: &Notice) {
        let dpi = n.layout.dpi;
        let (width, height) = (n.width, scaled(HEIGHT, dpi));
        let header = BITMAPINFOHEADER {
            biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
            biWidth: width,
            biHeight: -height, // (top down)
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(None, &raw const info, DIB_RGB_COLORS, &raw mut bits, None, 0) else {
            return;
        };
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        let count = usize::try_from(width * height).unwrap_or(0);
        // SAFETY: the bitmap has that many 32-bit pixels, and lives until it is deleted below; GDI's own drawing into
        // it is flushed before they are touched again.
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), count);
        let places = || (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let hovered = (0..).zip(BUTTONS).find(|(_, (button, ..))| n.hover == Some(*button));
        let line = n.layout.text_end + scaled(GAP, dpi);
        #[allow(clippy::cast_precision_loss)] // (pixels on a screen)
        let round = |v: i32| scaled(v, dpi) as f32;
        for (pixel, (x, y)) in pixels.iter_mut().zip(places()) {
            *pixel = n.colors.background;
            if let Some((index, _)) = hovered {
                *pixel = blend(*pixel, n.colors.hover, covered(n.layout.button(index), round(5), x, y));
            }
            if n.width > n.layout.pill && x == line && (height / 4..height - height / 4).contains(&y) {
                *pixel = n.colors.border;
            }
        }
        parts(n, dc, hovered.map(|(_, (.., action))| action));
        let _ = GdiFlush();
        for (pixel, (x, y)) in pixels.iter_mut().zip(places()) {
            let whole = [0, 0, width, height];
            let inner = covered([1, 1, width - 1, height - 1], round(HEIGHT) / 2.0 - 1.0, x, y);
            let color = blend(n.colors.border, *pixel & 0xFF_FF_FF, inner);
            let alpha = covered(whole, round(HEIGHT) / 2.0, x, y);
            // (the colour times the alpha, as Windows takes it)
            *pixel = blend(0, color, alpha) | blend(0, 0xFF, alpha) << 24;
        }
        let (size, from) = (SIZE { cx: width, cy: height }, POINT::default());
        let at = POINT { x: n.corner.x - width, y: n.corner.y - height };
        let faint = n.badge && !n.inside && n.slide.is_none();
        let blending = BLENDFUNCTION {
            BlendOp: u8::try_from(AC_SRC_OVER).unwrap_or(0),
            SourceConstantAlpha: if faint { 217 } else { 255 },
            AlphaFormat: u8::try_from(AC_SRC_ALPHA).unwrap_or(1),
            ..Default::default()
        };
        let _ = UpdateLayeredWindow(
            n.window,
            None,
            Some(&raw const at),
            Some(&raw const size),
            Some(dc),
            Some(&raw const from),
            COLORREF(0),
            Some(&raw const blending),
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
    }

    /// The icon, the text (the game and its profile, or what the button pointed at does), and the buttons' icons.
    unsafe fn parts(n: &Notice, dc: HDC, action: Option<&str>) {
        let dpi = n.layout.dpi;
        let (height, side) = (scaled(HEIGHT, dpi), scaled(ICON, dpi));
        let inset = (height - side) / 2;
        SetBkMode(dc, TRANSPARENT);
        // (the exe's own icon, at the id Tauri gives it)
        let id = PCWSTR(32512 as *const u16);
        let module = GetModuleHandleW(None).unwrap_or_default();
        if let Ok(image) = LoadImageW(Some(module.into()), id, IMAGE_ICON, side, side, LR_DEFAULTCOLOR) {
            let _ = DrawIconEx(dc, inset, inset, HICON(image.0), side, side, 0, None, DI_NORMAL);
            let _ = DestroyIcon(HICON(image.0));
        }
        if n.width <= height {
            return;
        }
        let left = scaled(TEXT_LEFT, dpi);
        let text = |left| RECT { left, top: 0, right: n.layout.open, bottom: height };
        if let Some(action) = action {
            write(dc, action, text(left), (w!("Segoe UI"), 12, dpi), n.colors.text, DT_LEFT);
        } else {
            write(dc, &n.says.game, text(left), (w!("Segoe UI"), 12, dpi), n.colors.text, DT_LEFT);
            let after = left + n.layout.name + scaled(GAP, dpi);
            write(dc, &n.says.profile, text(after), (w!("Segoe UI"), 12, dpi), n.colors.description, DT_LEFT);
        }
        if n.width > n.layout.pill {
            for (index, (_, icon, _)) in (0..).zip(BUTTONS) {
                let [left, top, right, bottom] = n.layout.button(index);
                let at = RECT { left, top, right, bottom };
                write(dc, icon, at, (w!("Segoe Fluent Icons"), 12, dpi), n.colors.text, DT_CENTER);
            }
        }
    }

    unsafe fn width_of(dc: HDC, text: &str, dpi: i32) -> i32 {
        let font = font(w!("Segoe UI"), scaled(12, dpi));
        let old = SelectObject(dc, font.into());
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &text, &raw mut size);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        size.cx
    }

    unsafe fn write(
        dc: HDC,
        text: &str,
        mut at: RECT,
        (family, size, dpi): (PCWSTR, i32, i32),
        color: u32,
        aligned: DRAW_TEXT_FORMAT,
    ) {
        let font = font(family, scaled(size, dpi));
        let old = SelectObject(dc, font.into());
        SetTextColor(dc, COLORREF((color & 0xFF) << 16 | color & 0xFF00 | color >> 16));
        let mut text: Vec<u16> = text.encode_utf16().collect();
        if !text.is_empty() {
            DrawTextW(dc, &mut text, &raw mut at, aligned | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        }
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }

    /// (smoothed in greys: the pill has no fixed colour behind it for `ClearType`'s)
    unsafe fn font(family: PCWSTR, size: i32) -> windows::Win32::Graphics::Gdi::HFONT {
        CreateFontW(
            -size,
            0,
            0,
            0,
            i32::try_from(FW_NORMAL.0).unwrap_or(400),
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            family,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_are_inside_the_open_pill_at_any_scale() {
        for dpi in [96, 120, 144, 192] {
            let layout = Layout::new(dpi, 80, 40, 100);
            assert!(layout.pill < layout.open);
            for (index, (button, ..)) in (0..).zip(BUTTONS) {
                let [left, top, right, bottom] = layout.button(index);
                assert_eq!(layout.button_at(i32::midpoint(left, right), i32::midpoint(top, bottom)), Some(button));
                assert!(right <= layout.open && top >= 0 && bottom <= scaled(HEIGHT, dpi));
            }
            assert_eq!(layout.button_at(5, 5), None);
        }
    }

    #[test]
    #[allow(clippy::float_cmp)] // (exactly none and all)
    fn a_round_end_covers_its_middle_and_not_its_corner() {
        let pill = [0, 0, 100, 28];
        assert_eq!(covered(pill, 14.0, 0, 0), 0.0);
        assert_eq!(covered(pill, 14.0, 50, 14), 1.0);
        assert_eq!(blend(0x00_00_00, 0xFF_80_00, 0.5), 0x80_40_00);
    }
}
