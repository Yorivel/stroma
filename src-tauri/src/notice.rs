//! The notice in the screen's bottom right corner while a game plays its Stroma mods though it was started outside
//! Stroma (Steam, a shortcut): the folder DLL starts `Stroma.exe --game-notice <pid>` with the game, whether Stroma is
//! open or not, and it lasts as long as the game.
//!
//! - It never takes the focus and never shows over the game: it hides while a window of the game's reaches its place,
//!   in front or behind other programs, and shows while none does (the game loading, minimized, or in a small window).
//! - It starts as a pill that shows how far the mods are in the game, as the session log says ([`Mounting`]), then what
//!   is in it; after a few seconds it is a badge, only Stroma's icon. When something of the mods isn't in, it stays a pill. The
//!   pointer opens either into one line with its buttons: Don't Show Again (the `game-notice` setting off), Open
//!   Stroma and close; the one pointed at says what it does.
//! - A plain Windows window, without WebView2: the game has the PC to itself. It is drawn as VS Code's notifications
//!   (Notifications.svelte: their colours, corners, shadow, text and codicons), on one line.
//!
//! The same pill asks about a game update before such a start ([`ask`]): the folder DLL holds the game and starts
//! `Stroma.exe --game-updated <pid>`, whose exit code says how the game goes on. It stays open with its buttons
//! spelt out, and shows a progress bar while the mods are made ready for the new version.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stroma_game_api::{GamePlugin, Progress};
use stroma_vfs::access::Mounting;
use stroma_vfs::folder::{Answer, Note};

use crate::files::Document;
use crate::games::steam::SteamApp;
use crate::games::{version, ManagedGame};
use crate::library::load_order::LoadOrder;
use crate::user_data::settings::{ColorTheme, Settings};
use crate::user_data::ui_state::UiState;
use crate::user_data::UserData;

/// The argument that starts it, the game's process id after it.
pub const ARG: &str = stroma_vfs::folder::NOTICE_ARG;
/// The argument that starts [`ask`], the held game's process id after it.
pub const ASK_ARG: &str = stroma_vfs::folder::UPDATED_ARG;

/// Asks about the update of the game whose process id is in `args` (held by the folder DLL) and makes its mods ready
/// for the new version, when they are to be played: how the game goes on.
pub fn ask(args: &[String]) -> Answer {
    let Some(pid) = args.iter().skip_while(|a| *a != ASK_ARG).nth(1).and_then(|pid| pid.parse().ok()) else {
        return Answer::Play;
    };
    let Ok(data) = UserData::locate() else { return Answer::Play };
    let about = |exe: &Path| {
        let note = Note::read(exe.parent()?)?;
        let (game, app) = version::find(&data, note.index.ancestors().nth(2)?)?;
        let plugin = game.plugin()?;
        let order = game.setup.load_order(game.profile()).ok()?.0;
        let updated = version::updated(&game.setup, &order, &app, plugin).ok()??;
        let name = game.name.to_string();
        Some(Question {
            asks: Says {
                main: format!("{name} was updated"),
                detail: format!("{} \u{2192} {}", updated.from, updated.to),
                ..Says::default()
            },
            works: Says { main: "Preparing mods".into(), detail: name, progress: Some(0), stays: true },
            work: Box::new(move |progress| make_ready(&game, &app, plugin, &order, progress)),
        })
    };
    let colors = Colors::shown(&data, &Settings::load(&data.settings_file()).0);
    #[cfg(windows)]
    return win32::ask(pid, colors, about);
    #[cfg(not(windows))]
    {
        let _: (u32, _, _) = (pid, colors, about);
        Answer::Play
    }
}

/// Makes the default profile's mods ready for the game as it is now. Whether they are.
fn make_ready(
    game: &ManagedGame,
    app: &SteamApp,
    plugin: &dyn GamePlugin,
    order: &LoadOrder,
    progress: Progress,
) -> bool {
    let ready = || {
        let setup = game.default_setup()?;
        let profile = setup.profiles_dir().join(game.default_profile());
        crate::session::prepare(&setup, order, &profile, &app.folder, Some(plugin), crate::session::INDEX, progress)?;
        version::accept(&setup, app, plugin)
    };
    ready().is_ok()
}

/// What [`ask`] asks, and what it does once the mods are to be played.
struct Question {
    asks: Says,
    /// What the pill says during the work.
    works: Says,
    /// The work, told to a progress bar; whether it worked.
    work: Box<dyn FnOnce(Progress) -> bool + Send>,
}

/// Shows the notice for the game whose process id is in `args` until it ends (or the notice is closed). Nothing when
/// the setting is off or the process isn't a game with Stroma's note.
pub fn run(args: &[String]) {
    let Some(pid) = args.iter().skip_while(|a| *a != ARG).nth(1).and_then(|pid| pid.parse().ok()) else { return };
    let data = UserData::locate().ok();
    let settings = data.as_ref().map_or_default(|data| Settings::load(&data.settings_file()).0);
    if !settings.game_notice {
        return;
    }
    #[cfg(windows)]
    win32::show(pid, data.map_or(Colors::of(settings.color_theme), |data| Colors::shown(&data, &settings)));
}

/// What the pill says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Says {
    main: String,
    /// In the description's colour after it.
    detail: String,
    /// How far something is, per mille: the bar.
    progress: Option<u32>,
    /// It has to be seen: the pill stays a pill.
    stays: bool,
}

/// What the pill says of a running game, as its session log goes on.
struct Running {
    game: Says,
    log: PathBuf,
}

impl Running {
    /// The game and its default profile, from the note beside its exe.
    fn of(exe: &Path) -> Option<Self> {
        let note = Note::read(exe.parent()?)?;
        if stroma_vfs::made::changed(&note.index, &note.game).is_some() {
            return None; // (a game update: this run has no mods)
        }
        // (the index is in the game's library folder, in `Generated\`)
        let detail = note.index.ancestors().nth(2).and_then(crate::games::default_profile_in).unwrap_or_default();
        let main = note.game.file_name()?.to_string_lossy().into_owned();
        Some(Self { game: Says { main, detail, ..Says::default() }, log: note.log })
    }

    /// What it says now.
    fn says(&self) -> Says {
        let text = std::fs::read_to_string(&self.log).unwrap_or_default();
        self.with(&Mounting::read(&text).unwrap_or_default())
    }

    fn with(&self, mods: &Mounting) -> Says {
        let Says { main, detail: profile, .. } = self.game.clone();
        if !mods.over {
            let doing = if mods.doing.is_empty() { "Mounting its mods" } else { &mods.doing };
            return Says { main, detail: doing.into(), progress: Some(mods.mille), stays: true };
        }
        let detail = match &mods.failed[..] {
            [] => [&[profile][..], &mods.mounted].concat().join(" \u{B7} "),
            [only] if only.chars().count() <= 60 => only.clone(),
            _ => "Some of its mods aren't loaded: Stroma's log says why".into(),
        };
        Says { main, detail, progress: None, stays: !mods.failed.is_empty() }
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

/// The notification colours of a theme (`app.css`, `themes.generated.css`; translucent ones over the notification's
/// background), 0xRRGGBB.
#[derive(Debug, Clone, Copy)]
struct Colors {
    background: u32,
    border: u32,
    text: u32,
    description: u32,
    /// An icon button, and its fill under the pointer.
    icon: u32,
    hover: u32,
    /// The main button, the others, and the progress bar.
    main: Fill,
    other: Fill,
    progress: u32,
}

/// A button with its text on it: its fill, also under the pointer, its border and its text.
#[derive(Debug, Clone, Copy)]
struct Fill {
    rest: u32,
    hover: u32,
    border: u32,
    text: u32,
}

impl Colors {
    /// The theme's that shows, the user's own one included.
    fn shown(data: &UserData, settings: &Settings) -> Self {
        let colors = Self::of(settings.color_theme);
        if settings.own_theme.is_empty() {
            return colors;
        }
        colors.with(&UiState::read_or_default(&data.state_file()).notice_colors)
    }

    /// These, with the ones the interface worked out of the user's own theme (`themes.ts` noticeColors) over them.
    fn with(mut self, own: &BTreeMap<String, String>) -> Self {
        for (name, color) in own {
            let Some(color) = color.strip_prefix('#').filter(|hex| hex.len() == 6) else { continue };
            let Ok(color) = u32::from_str_radix(color, 16) else { continue };
            *match name.as_str() {
                "background" => &mut self.background,
                "border" => &mut self.border,
                "text" => &mut self.text,
                "description" => &mut self.description,
                "icon" => &mut self.icon,
                "hover" => &mut self.hover,
                "progress" => &mut self.progress,
                "main" => &mut self.main.rest,
                "main-hover" => &mut self.main.hover,
                "main-border" => &mut self.main.border,
                "main-text" => &mut self.main.text,
                "other" => &mut self.other.rest,
                "other-hover" => &mut self.other.hover,
                "other-border" => &mut self.other.border,
                "other-text" => &mut self.other.text,
                _ => continue,
            } = color;
        }
        self
    }

    fn of(theme: ColorTheme) -> Self {
        let [background, border, text, description, icon, hover, progress] = match theme {
            ColorTheme::DarkPlus => {
                [0x25_25_26, 0x30_30_31, 0xCC_CC_CC, 0x9A_9A_9A, 0xC5_C5_C5, 0x36_37_38, 0x0E_70_C0]
            }
            ColorTheme::LightPlus => {
                [0xF3_F3_F3, 0xD4_D4_D4, 0x61_61_61, 0x71_71_71, 0x42_42_42, 0xE1_E1_E1, 0x0E_70_C0]
            }
            ColorTheme::DarkHc => [0x0C_14_1F, 0x6F_C3_DF, 0xFF_FF_FF, 0xB6_B9_BC, 0xFF_FF_FF, 0x24_3B_4D, 0x6F_C3_DF],
            ColorTheme::LightHc => [0xFF_FF_FF, 0x0F_4A_85, 0x29_29_29, 0x69_69_69, 0x29_29_29, 0xD5_E2_EE, 0x0F_4A_85],
        };
        let [main, other] = match theme {
            ColorTheme::DarkPlus => {
                [[0x0E_63_9C, 0x11_77_BB, 0x0E_63_9C, 0xFF_FF_FF], [0x2A_2D_2E, 0x33_36_37, 0x42_45_46, text]]
            }
            ColorTheme::LightPlus => {
                [[0x00_7A_CC, 0x00_62_A3, 0x00_7A_CC, 0xFF_FF_FF], [0xE8_E8_E8, 0xFF_FF_FF, 0xD4_D4_D4, text]]
            }
            ColorTheme::DarkHc => [[0, 0, border, 0xFF_FF_FF], [background, hover, border, text]],
            ColorTheme::LightHc => [[border, border, border, 0xFF_FF_FF], [background, hover, border, text]],
        };
        let fill = |[rest, hover, border, text]: [u32; 4]| Fill { rest, hover, border, text };
        Self { background, border, text, description, icon, hover, main: fill(main), other: fill(other), progress }
    }
}

/// What the pointer can press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Never,
    Open,
    Close,
    /// How a game held for a question goes on.
    Goes(Answer),
}

/// A button: what it does, its icon (a codicon; None: its text is on it), and
/// its text (an icon's shows while the pointer is on it).
type Choice = (Button, Option<&'static str>, &'static str);

/// The buttons while the game runs, left to right.
const RUNNING: &[Choice] = &[
    (Button::Never, Some("\u{EC08}"), "Don't Show Again"),
    (Button::Open, Some("\u{EB7F}"), "Open Stroma"),
    (Button::Close, Some("\u{EA76}"), "Close"),
];
/// The answers about an update; the first is the main one.
const ASKING: &[Choice] = &[
    (Button::Goes(Answer::Play), None, "Play"),
    (Button::Goes(Answer::WithoutMods), None, "Play Without Mods"),
    (Button::Goes(Answer::DontPlay), None, "Cancel"),
];
/// The ones left when the mods couldn't be made ready.
const WITHOUT: &[Choice] = &[ASKING[1], ASKING[2]];

// The sizes at 96 DPI, the box's 1 px border included.
const HEIGHT: i32 = 32;
const MARGIN: i32 = 12;
const RADIUS: i32 = 8;
const ICON: i32 = 16;
const TEXT_LEFT: i32 = 32;
const GAP: i32 = 8;
const END: i32 = 11;
/// After the last button.
const BUTTONS_END: i32 = 5;
const BUTTON: i32 = 22;
const BUTTON_RADIUS: i32 = 4;
/// The text's size, and a button's.
const TEXT: i32 = 13;
const BUTTON_TEXT: i32 = 12;
const PROGRESS: i32 = 2;
/// How far the shadow reaches (`--shadow-lg`: `0 0 12px rgba(0, 0, 0, 0.14)`).
const SHADOW: i32 = 12;
const SHADOW_ALPHA: f32 = 0.14;
/// The room for what is being done, beside a progress bar: it changes too often for the pill to follow its width.
const DOING: i32 = 250;
/// A button's space beside its text, and between two of them.
const BUTTON_PAD: i32 = 10;
const BUTTON_GAP: i32 = 6;

/// Where the pill's parts are, in pixels from its left edge.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Layout {
    dpi: i32,
    /// The width of the main text.
    main: i32,
    /// Where the text ends when the buttons show (the longest of what it can say).
    text_end: i32,
    /// The pill's width without its buttons, and with them.
    pill: i32,
    open: i32,
    /// Each button, and its left and right edge.
    buttons: Vec<(Button, [i32; 2])>,
}

impl Layout {
    /// For the two texts' widths, and `choices` with the widths of theirs.
    fn new(dpi: i32, [main, detail]: [i32; 2], choices: &[Choice], widths: &[i32]) -> Self {
        let px = |v| scaled(v, dpi);
        let says = main + if detail > 0 { px(GAP) + detail } else { 0 };
        let each = || choices.iter().zip(widths);
        let action = each().filter(|((_, icon, _), _)| icon.is_some()).map(|(_, width)| *width).max().unwrap_or(0);
        let text_end = px(TEXT_LEFT) + says.max(action);
        let pill = px(TEXT_LEFT) + says + px(END);
        let mut at = text_end + px(GAP);
        let mut buttons = Vec::new();
        for ((button, icon, _), width) in each() {
            let right = at + if icon.is_some() { px(BUTTON) } else { width + px(BUTTON_PAD) * 2 };
            buttons.push((*button, [at, right]));
            at = right + if icon.is_some() { 0 } else { px(BUTTON_GAP) };
        }
        let open = buttons.last().map_or(pill, |(_, [_, right])| right + px(BUTTONS_END));
        Self { dpi, main, text_end, pill, open, buttons }
    }

    /// A button's left, top, right and bottom, by its edges.
    fn button(&self, [left, right]: [i32; 2]) -> [i32; 4] {
        let side = scaled(BUTTON, self.dpi);
        let top = (scaled(HEIGHT, self.dpi) - side) / 2;
        [left, top, right, top + side]
    }

    fn button_at(&self, x: i32, y: i32) -> Option<Button> {
        self.buttons.iter().find_map(|(button, edges)| {
            let [left, top, right, bottom] = self.button(*edges);
            ((left..right).contains(&x) && (top..bottom).contains(&y)).then_some(*button)
        })
    }
}

fn scaled(value: i32, dpi: i32) -> i32 {
    (value * dpi + 48) / 96
}

/// How far the middle of the pixel at `x`, `y` is outside a rounded box (inside: less than 0).
#[allow(clippy::cast_precision_loss)] // (pixels on a screen)
fn outside([left, top, right, bottom]: [i32; 4], radius: f32, x: i32, y: i32) -> f32 {
    let (half_w, half_h) = ((right - left) as f32 / 2.0, (bottom - top) as f32 / 2.0);
    let dx = ((x - left) as f32 + 0.5 - half_w).abs() - half_w + radius;
    let dy = ((y - top) as f32 + 0.5 - half_h).abs() - half_h + radius;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// How much of the pixel at `x`, `y` a rounded box covers (0 to 1): its edges come out smooth.
fn covered(bounds: [i32; 4], radius: f32, x: i32, y: i32) -> f32 {
    (0.5 - outside(bounds, radius, x, y)).clamp(0.0, 1.0)
}

/// How dark the box's shadow is `distance` from its edge (0 to [`SHADOW_ALPHA`]), reaching `reach`: CSS's blur, a
/// Gaussian half as wide, its sum (a logistic curve comes within 1 % of it).
fn shade(distance: f32, reach: f32) -> f32 {
    SHADOW_ALPHA / (1.0 + (distance / (reach / 2.0) * 1.702).exp())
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
    use std::cell::{Cell, RefCell};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Instant;

    use windows::core::{w, BOOL, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WAIT_OBJECT_0, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        AddFontMemResourceEx, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
        GdiFlush, GetMonitorInfoW, GetTextExtentPoint32W, IntersectRect, MonitorFromWindow, SelectObject, SetBkMode,
        SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
        DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_NORMAL, HDC, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
        OUT_DEFAULT_PRECIS, TRANSPARENT,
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
        LoadImageW, MsgWaitForMultipleObjectsEx, PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer,
        SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage, UpdateLayeredWindow, DI_NORMAL,
        EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_MINIMIZEEND,
        EVENT_SYSTEM_MINIMIZESTART, GWL_EXSTYLE, HICON, HWND_TOPMOST, IDC_ARROW, IMAGE_ICON, LR_DEFAULTCOLOR,
        MA_NOACTIVATE, MSG, MWMO_INPUTAVAILABLE, OBJID_WINDOW, PM_REMOVE, QS_ALLINPUT, SPI_GETCLIENTAREAANIMATION,
        SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, ULW_ALPHA, WINDOW_EX_STYLE,
        WINEVENT_OUTOFCONTEXT, WM_APP, WM_DESTROY, WM_DPICHANGED, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
        WM_QUIT, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    use super::{
        blend, covered, outside, scaled, shade, Answer, Button, Choice, Colors, Fill, Layout, Question, Running, Says,
        ASKING, BUTTON_RADIUS, BUTTON_TEXT, DOING, GAP, HEIGHT, ICON, MARGIN, PROGRESS, RADIUS, RUNNING, SHADOW, TEXT,
        TEXT_LEFT, WITHOUT,
    };
    use crate::progress::Told;
    use crate::user_data::settings;

    /// `WM_MOUSELEAVE` (in Controls' part of the headers).
    const WM_MOUSELEAVE: u32 = 0x02A3;
    /// How long it takes to open and close, in milliseconds, and the timer that draws it meanwhile.
    const SLIDE: f32 = 160.0;
    const SLIDE_TIMER: usize = 1;
    /// How long the pill stays before it is the badge, in milliseconds: time to read it.
    const READ: u32 = 5000;
    const READ_TIMER: usize = 2;
    /// Another thread has [`NEWS`] for the pill, and the work after [`ask`]'s answer is over (wparam: whether it worked).
    const NEWS_CAME: u32 = WM_APP;
    const OVER: u32 = WM_APP + 1;

    /// What the pill says next.
    static NEWS: Mutex<Option<Says>> = Mutex::new(None);

    /// Has the pill say `says`, from any thread. (`window`: an `HWND`'s value)
    fn tell(window: usize, says: Says) {
        *NEWS.lock().unwrap_or_else(PoisonError::into_inner) = Some(says);
        post(window, NEWS_CAME, 0);
    }

    fn post(window: usize, message: u32, value: usize) {
        // SAFETY: posting to a window that may be gone by now only fails.
        let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), message, WPARAM(value), LPARAM(0)) };
    }

    struct Notice {
        window: HWND,
        /// Its shadow, which the pointer goes through: a window of its own under it.
        shadow: HWND,
        pid: u32,
        says: Says,
        buttons: &'static [Choice],
        /// It asks, or shows how far the work is: it stays open.
        asks: bool,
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
            match (self.inside || self.asks, self.badge) {
                (true, _) => self.layout.open,
                (false, true) => scaled(HEIGHT, self.layout.dpi),
                (false, false) => self.layout.pill,
            }
        }

        /// How a button with its text on it looks.
        fn fill(&self, button: Button) -> Fill {
            if button == Button::Goes(Answer::Play) {
                self.colors.main
            } else {
                self.colors.other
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
        /// The question the pill asks, and its answer.
        static QUESTION: RefCell<Option<Question>> = const { RefCell::new(None) };
        static ANSWER: Cell<Answer> = const { Cell::new(Answer::Play) };
    }

    /// See [`super::ask`]: `about` gives the question for the game's exe; None: nothing to ask.
    pub fn ask(pid: u32, colors: Colors, about: impl FnOnce(&super::Path) -> Option<Question>) -> Answer {
        let opened = |exe: &super::Path| {
            let question = about(exe)?;
            let says = question.asks.clone();
            QUESTION.set(Some(question));
            ANSWER.set(Answer::DontPlay); // (unless it is answered: the game was ended while it was held)
            Some(says)
        };
        open(pid, colors, ASKING, opened, |_| ());
        ANSWER.get()
    }

    /// See [`super::run`].
    pub fn show(pid: u32, colors: Colors) {
        let running = Cell::new(None);
        let says = |exe: &super::Path| {
            let of = Running::of(exe)?;
            let says = of.says();
            running.set(Some(Arc::new(of)));
            Some(says)
        };
        // (the session log is read until the mods are in: nothing more is done while the game is played)
        let watch = Arc::new(Mutex::new(None));
        open(pid, colors, RUNNING, says, |window| {
            let Some(running) = running.take() else { return };
            let window = window.0 as usize;
            let log = running.log.clone();
            let look = {
                let watch = Arc::downgrade(&watch);
                move || {
                    let says = running.says();
                    let over = says.progress.is_none();
                    tell(window, says);
                    if let Some(watch) = watch.upgrade().filter(|_| over) {
                        // (a watch can't be ended from its own call)
                        let watch = watch.lock().unwrap_or_else(PoisonError::into_inner).take();
                        std::thread::spawn(move || drop(watch));
                    }
                }
            };
            let on = settings::watch(&log, look.clone()).ok();
            *watch.lock().unwrap_or_else(PoisonError::into_inner) = on;
            look();
        });
    }

    /// The pill for the game `pid` with `buttons`, saying what `says` gives for its exe, until that game ends or the
    /// pill closes; `opened` gets its window.
    fn open(
        pid: u32,
        colors: Colors,
        buttons: &'static [Choice],
        says: impl FnOnce(&super::Path) -> Option<Says>,
        opened: impl FnOnce(HWND),
    ) {
        let asks = buttons == ASKING;
        // SAFETY: plain window code on this thread: every string is NUL-terminated and alive for its call, the structs
        // are initialised locals, the process handle is closed at the end, and the hooks end with the process.
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return;
            };
            if let Some(says) = exe_of(process).and_then(|exe| says(&exe)) {
                if let Some([shadow, window]) = make_windows(&says.main, asks) {
                    let layout = Layout::new(96, [0, 0], &[], &[]);
                    NOTICE.set(Some(Notice {
                        window,
                        shadow,
                        pid,
                        says,
                        buttons,
                        asks,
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
                    if !asks {
                        SetTimer(Some(window), READ_TIMER, READ, None);
                    }
                    opened(window);
                    until_over(process);
                    let _ = DestroyWindow(shadow); // (and with it the notice it owns)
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

    /// The codicons' family, VS Code's icon font.
    const CODICON: PCWSTR = w!("codicon");
    static CODICON_FONT: &[u8] = include_bytes!("../../node_modules/@vscode/codicons/dist/codicon.ttf");

    /// The shadow, and the notice over it.
    unsafe fn make_windows(says: &str, asks: bool) -> Option<[HWND; 2]> {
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
        load_codicons();
        let title = if asks { says.to_owned() } else { format!("{says} Is Running with Stroma") };
        let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let style = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let make = |style, class, title, owner| {
            CreateWindowExW(style, class, title, WS_POPUP, 0, 0, HEIGHT, HEIGHT, owner, None, Some(instance), None).ok()
        };
        let shadow = make(style | WS_EX_TRANSPARENT, w!("Static"), PCWSTR::null(), None)?;
        // (a window is always over its owner)
        Some([shadow, make(style, w!("StromaGameNotice"), PCWSTR(title.as_ptr()), Some(shadow))?])
    }

    /// The icons' font, for this process only.
    unsafe fn load_codicons() {
        let (mut fonts, size) = (0, u32::try_from(CODICON_FONT.len()).unwrap_or(0));
        let _ = AddFontMemResourceEx(CODICON_FONT.as_ptr().cast(), size, None, &raw mut fonts);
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
            measure(n, dpi);
            let margin = scaled(MARGIN, dpi);
            n.corner = POINT { x: screen.right - margin, y: screen.bottom - margin };
            draw(n);
        });
    }

    /// Lays the pill out for what it says, at its whole width.
    unsafe fn measure(n: &mut Notice, dpi: i32) {
        let dc = CreateCompatibleDC(None);
        // (an icon's action shows as text, the others' on their button)
        let size = |icon: Option<_>| if icon.is_some() { TEXT } else { BUTTON_TEXT };
        let widths = n.buttons.iter().map(|(_, icon, action)| width_of(dc, action, size(*icon), dpi));
        let actions: Vec<i32> = widths.collect();
        let mut texts = [&n.says.main, &n.says.detail].map(|text| width_of(dc, text, TEXT, dpi));
        if n.says.progress.is_some() {
            texts[1] = scaled(DOING, dpi);
        }
        let _ = DeleteDC(dc);
        n.layout = Layout::new(dpi, texts, n.buttons, &actions);
        n.width = n.wanted();
        n.slide = None;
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
        let about = NOTICE.with_borrow(|n| n.as_ref().map(|n| ([n.shadow, n.window], n.pid, n.reach())));
        let Some((windows, pid, place)) = about else { return };
        let mut search = Search { pid, place, reached: false };
        let _ = EnumWindows(Some(reaches), LPARAM((&raw mut search) as isize));
        if IsWindowVisible(windows[1]).as_bool() != search.reached {
            return;
        }
        for window in windows {
            let _ = ShowWindow(window, if search.reached { SW_HIDE } else { SW_SHOWNOACTIVATE });
        }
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
                    let Some(n) = n.as_mut().filter(|n| !n.says.stays) else { return };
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
                    Some(Button::Goes(Answer::Play)) => {
                        work(window);
                        return LRESULT(0);
                    }
                    Some(Button::Goes(answer)) => ANSWER.set(answer),
                    Some(Button::Close) | None => {}
                }
                if pressed.is_some() {
                    PostQuitMessage(0);
                }
            }
            NEWS_CAME => {
                let Some(says) = NEWS.lock().unwrap_or_else(PoisonError::into_inner).take() else { return LRESULT(0) };
                // (a badge stays one: it was told enough, or a window of the game's came over it)
                let further = NOTICE.with_borrow_mut(|n| {
                    let n = n.as_mut()?;
                    let same_width = n.says.progress.is_some() && says.progress.is_some() && n.says.main == says.main;
                    n.says = says.clone();
                    same_width.then(|| draw(n))
                });
                if further.is_none() {
                    place(window);
                    if says.progress.is_none() {
                        SetTimer(Some(window), READ_TIMER, READ, None);
                    }
                }
            }
            OVER if wparam.0 == 1 => {
                ANSWER.set(Answer::Play);
                PostQuitMessage(0);
            }
            OVER => {
                let detail = "Launch it from Stroma to see why".into();
                let main = "The mods can't be prepared".into();
                now_says(window, Says { main, detail, ..Says::default() }, WITHOUT);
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

    /// The answer is to play with the mods: they are made ready on a thread, the pill showing how far it is.
    unsafe fn work(window: HWND) {
        let Some(Question { works, work, .. }) = QUESTION.take() else { return };
        now_says(window, works.clone(), &[]);
        let window = window.0 as usize;
        std::thread::spawn(move || {
            let told = Told::new(move |mille, doing| {
                let detail = if doing.is_empty() { works.detail.clone() } else { doing.to_owned() };
                tell(window, Says { detail, progress: Some(mille), ..works.clone() });
            });
            let worked = work(&|done, doing| {
                told.tell(done, doing);
                Ok(())
            });
            post(window, OVER, worked.into());
        });
    }

    /// The pill says something else from now on, with other buttons.
    unsafe fn now_says(window: HWND, says: Says, buttons: &'static [Choice]) {
        NOTICE.with_borrow_mut(|n| {
            let Some(n) = n else { return };
            (n.says, n.buttons, n.hover) = (says, buttons, None);
        });
        place(window);
    }

    /// The button at a mouse message's point, while the buttons show.
    fn button_at(lparam: LPARAM) -> Option<Button> {
        let [x, y] = [lparam.0, lparam.0 >> 16].map(|v| i32::try_from(v & 0xFFFF).unwrap_or(0));
        NOTICE.with_borrow(|n| n.as_ref().filter(|n| (n.inside || n.asks) && x < n.width)?.layout.button_at(x, y))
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

    /// Draws the pill at its width, and its shadow around it.
    unsafe fn draw(n: &Notice) {
        let dpi = n.layout.dpi;
        let (width, height, reach) = (n.width, scaled(HEIGHT, dpi), scaled(SHADOW, dpi));
        let alpha = if n.badge && !n.inside && n.slide.is_none() { 230 } else { 255 };
        let at = POINT { x: n.corner.x - width, y: n.corner.y - height };
        show_drawn(n.window, at, (width, height), alpha, |dc, pixels| paint(n, dc, pixels));
        let around = POINT { x: at.x - reach, y: at.y - reach };
        show_drawn(n.shadow, around, (width + 2 * reach, height + 2 * reach), alpha, |_, pixels| {
            paint_shadow(pixels, (width, height), dpi);
        });
    }

    /// Puts a picture of `size` on a window, at `at` on the screen: `paint` makes its pixels, the colours times their
    /// alpha, as Windows takes them.
    unsafe fn show_drawn(
        window: HWND,
        at: POINT,
        (width, height): (i32, i32),
        alpha: u8,
        paint: impl FnOnce(HDC, &mut [u32]),
    ) {
        let (size, from) = (SIZE { cx: width, cy: height }, POINT::default());
        let blending = BLENDFUNCTION {
            BlendOp: u8::try_from(AC_SRC_OVER).unwrap_or(0),
            SourceConstantAlpha: alpha,
            AlphaFormat: u8::try_from(AC_SRC_ALPHA).unwrap_or(1),
            ..Default::default()
        };
        on_bitmap((width, height), |dc, pixels| {
            paint(dc, pixels);
            let _ = UpdateLayeredWindow(
                window,
                None,
                Some(&raw const at),
                Some(&raw const size),
                Some(dc),
                Some(&raw const from),
                COLORREF(0),
                Some(&raw const blending),
                ULW_ALPHA,
            );
        });
    }

    /// A black bitmap of `size` to draw on, with GDI (flushed before its pixels are touched) or pixel by pixel.
    unsafe fn on_bitmap((width, height): (i32, i32), draw: impl FnOnce(HDC, &mut [u32])) {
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
        // SAFETY: the bitmap has that many 32-bit pixels, and lives until it is deleted below.
        draw(dc, std::slice::from_raw_parts_mut(bits.cast::<u32>(), count));
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
    }

    fn places((width, height): (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
        (0..height).flat_map(move |y| (0..width).map(move |x| (x, y)))
    }

    /// The pill: its parts from its left edge on, what doesn't fit cut off; smooth round corners.
    unsafe fn paint(n: &Notice, dc: HDC, pixels: &mut [u32]) {
        let dpi = n.layout.dpi;
        let size @ (width, height) = (n.width, scaled(HEIGHT, dpi));
        #[allow(clippy::cast_precision_loss)] // (pixels on a screen)
        let round = |v: i32| scaled(v, dpi) as f32;
        // (the buttons with a fill: those with their text on them, and the icon under the pointer)
        let fills: Vec<_> = (n.buttons.iter().zip(&n.layout.buttons))
            .filter_map(|((button, icon, _), (_, edges))| {
                let over = n.hover == Some(*button);
                let fill = n.fill(*button);
                let fills = match icon {
                    None => Some((fill.border, if over { fill.hover } else { fill.rest })),
                    Some(_) => over.then_some((n.colors.hover, n.colors.hover)),
                };
                fills.map(|colors| (n.layout.button(*edges), colors))
            })
            .collect();
        // (how far it is, along the bottom edge)
        let done = n.says.progress.map(|mille| i32::try_from(mille).unwrap_or(0) * width / 1000);
        let bar = height - 1 - scaled(PROGRESS, dpi);
        for (pixel, (x, y)) in pixels.iter_mut().zip(places(size)) {
            *pixel = n.colors.background;
            for (bounds @ [left, top, right, bottom], (border, fill)) in &fills {
                let inner = [left + 1, top + 1, right - 1, bottom - 1];
                *pixel = blend(*pixel, *border, covered(*bounds, round(BUTTON_RADIUS), x, y));
                *pixel = blend(*pixel, *fill, covered(inner, round(BUTTON_RADIUS) - 1.0, x, y));
            }
            if y >= bar && done.is_some_and(|done| x < done) {
                *pixel = n.colors.progress;
            }
        }
        let pointed = n.buttons.iter().find(|(button, icon, _)| icon.is_some() && n.hover == Some(*button));
        parts(n, dc, pixels, pointed.map(|(.., action)| *action));
        for (pixel, (x, y)) in pixels.iter_mut().zip(places(size)) {
            let inner = covered([1, 1, width - 1, height - 1], round(RADIUS) - 1.0, x, y);
            let color = blend(n.colors.border, *pixel & 0xFF_FF_FF, inner);
            let alpha = covered([0, 0, width, height], round(RADIUS), x, y);
            *pixel = blend(0, color, alpha) | blend(0, 0xFF, alpha) << 24;
        }
    }

    /// The shadow of a box of `size`, around it (not under it).
    fn paint_shadow(pixels: &mut [u32], (width, height): (i32, i32), dpi: i32) {
        let reach = scaled(SHADOW, dpi);
        let bounds = [reach, reach, reach + width, reach + height];
        #[allow(clippy::cast_precision_loss)] // (pixels on a screen)
        let [radius, far] = [scaled(RADIUS, dpi) as f32, reach as f32];
        for (pixel, (x, y)) in pixels.iter_mut().zip(places((width + 2 * reach, height + 2 * reach))) {
            let distance = outside(bounds, radius, x, y);
            let alpha = shade(distance, far) * (1.0 - covered(bounds, radius, x, y));
            *pixel = blend(0, 0xFF, alpha) << 24;
        }
    }

    /// The icon, the text (the game and its profile, or what the button pointed at does), and the buttons' icons.
    unsafe fn parts(n: &Notice, dc: HDC, pixels: &mut [u32], action: Option<&str>) {
        let dpi = n.layout.dpi;
        let (height, side) = (scaled(HEIGHT, dpi), scaled(ICON, dpi));
        let inset = (height - side) / 2;
        let id = PCWSTR(crate::desktop::ICON_ID as usize as *const u16); // (the exe's own icon)
        let module = GetModuleHandleW(None).unwrap_or_default();
        if let Ok(image) = LoadImageW(Some(module.into()), id, IMAGE_ICON, side, side, LR_DEFAULTCOLOR) {
            let _ = DrawIconEx(dc, inset, inset, HICON(image.0), side, side, 0, None, DI_NORMAL);
            let _ = DestroyIcon(HICON(image.0));
        }
        let _ = GdiFlush();
        if n.width <= height {
            return;
        }
        let left = scaled(TEXT_LEFT, dpi);
        let text = |left| RECT { left, top: 0, right: n.layout.open, bottom: height };
        let font = (w!("Segoe UI"), TEXT, dpi);
        let mut write = |text: &str, at: RECT, font, color, aligned| {
            write((&mut *pixels, n.width), text, at, font, color, aligned);
        };
        if let Some(action) = action {
            write(action, text(left), font, n.colors.text, DT_LEFT);
        } else {
            write(&n.says.main, text(left), font, n.colors.text, DT_LEFT);
            let after = left + n.layout.main + scaled(GAP, dpi);
            let mut at = text(after);
            at.right = at.right.min(n.layout.text_end);
            let cut = DT_LEFT | DT_END_ELLIPSIS;
            write(&n.says.detail, at, font, n.colors.description, cut);
        }
        if n.width > n.layout.pill {
            for ((button, icon, action), (_, edges)) in n.buttons.iter().zip(&n.layout.buttons) {
                let [left, top, right, bottom] = n.layout.button(*edges);
                let at = RECT { left, top, right, bottom };
                let (text, font, color) = match icon {
                    Some(icon) => (*icon, (CODICON, ICON, dpi), n.colors.icon),
                    None => (*action, (w!("Segoe UI"), BUTTON_TEXT, dpi), n.fill(*button).text),
                };
                write(text, at, font, color, DT_CENTER);
            }
        }
    }

    /// Text is drawn this many times as large and scaled down: as light and as smooth as the browser draws it, where GDI
    /// fits small letters to whole pixels.
    const FINER: i32 = 4;

    unsafe fn width_of(dc: HDC, text: &str, size: i32, dpi: i32) -> i32 {
        let font = font(w!("Segoe UI"), scaled(size * FINER, dpi));
        let old = SelectObject(dc, font.into());
        let text: Vec<u16> = text.encode_utf16().collect();
        let mut extent = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &text, &raw mut extent);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        (extent.cx + FINER - 1) / FINER
    }

    /// Writes `text` at `at` into `pixels`, which are `across` wide.
    unsafe fn write(
        (pixels, across): (&mut [u32], i32),
        text: &str,
        at: RECT,
        (family, size, dpi): (PCWSTR, i32, i32),
        color: u32,
        aligned: DRAW_TEXT_FORMAT,
    ) {
        let (width, height) = (at.right - at.left, at.bottom - at.top);
        let mut text: Vec<u16> = text.encode_utf16().collect();
        if text.is_empty() || width <= 0 {
            return;
        }
        on_bitmap((width * FINER, height * FINER), |dc, finer| {
            let font = font(family, scaled(size * FINER, dpi));
            let old = SelectObject(dc, font.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0xFF_FF_FF));
            let mut all = RECT { left: 0, top: 0, right: width * FINER, bottom: height * FINER };
            DrawTextW(dc, &mut text, &raw mut all, aligned | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
            SelectObject(dc, old);
            let _ = DeleteObject(font.into());
            let _ = GdiFlush();
            let index = |x: i32, y: i32, across: i32| usize::try_from(y * across + x).unwrap_or(usize::MAX);
            for (x, y) in places((width.min(across - at.left), height)) {
                let each = places((FINER, FINER)).map(|(dx, dy)| {
                    finer.get(index(x * FINER + dx, y * FINER + dy, width * FINER)).map_or(0, |white| white & 0xFF)
                });
                #[allow(clippy::cast_precision_loss)] // (at most 16 times 255)
                let covered = each.sum::<u32>() as f32 / (255 * FINER * FINER) as f32;
                if let Some(pixel) = pixels.get_mut(index(at.left + x, at.top + y, across)).filter(|_| covered > 0.0) {
                    *pixel = blend(*pixel & 0xFF_FF_FF, color, covered);
                }
            }
        });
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

    /// Draws every state in every theme into `%TEMP%\stroma-notice` (raw 32-bit pixels, `name-widthxheight.bgra`), to
    /// look at without a game: `cargo test drawn_to_look_at -- --ignored`.
    #[test]
    #[ignore = "writes pictures to look at"]
    fn drawn_to_look_at() {
        use crate::user_data::settings::ColorTheme;
        let folder = std::env::temp_dir().join("stroma-notice");
        std::fs::create_dir_all(&folder).unwrap();
        // SAFETY: GDI on this thread, without a window.
        unsafe { load_codicons() };
        let says = |main: &str, detail: &str, progress| Says {
            main: main.into(),
            detail: detail.into(),
            progress,
            stays: false,
        };
        let loaded = says("Crimson Desert", "Default \u{B7} 3 packed files \u{B7} 2 plugins", None);
        let states = [
            ("load", says("Crimson Desert", "Loading OutfitManager.asi", Some(420)), RUNNING, None, false),
            ("done", loaded.clone(), RUNNING, None, false),
            ("badge", loaded.clone(), RUNNING, None, true),
            ("hover", loaded, RUNNING, Some(Button::Open), false),
            ("ask", says("Crimson Desert was updated", "2.06 \u{2192} 2.07", None), ASKING, None, false),
        ];
        let themes = [ColorTheme::DarkPlus, ColorTheme::LightPlus, ColorTheme::DarkHc, ColorTheme::LightHc];
        for (theme, dpi) in themes.map(|t| (t, 96)).into_iter().chain([(ColorTheme::DarkPlus, 144)]) {
            for (name, says, buttons, hover, badge) in states.clone() {
                let mut n = Notice {
                    window: HWND::default(),
                    shadow: HWND::default(),
                    pid: 0,
                    says,
                    buttons,
                    asks: buttons == ASKING,
                    colors: Colors::of(theme),
                    layout: Layout::new(dpi, [0, 0], &[], &[]),
                    corner: POINT::default(),
                    badge,
                    inside: hover.is_some(),
                    hover,
                    width: 0,
                    slide: None,
                };
                // SAFETY: as above; a picture for no window only isn't shown.
                unsafe {
                    measure(&mut n, dpi);
                    let size = (n.width, scaled(HEIGHT, dpi));
                    show_drawn(HWND::default(), POINT::default(), size, 255, |dc, pixels| {
                        paint(&n, dc, pixels);
                        let bytes: Vec<u8> = pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
                        let file = format!("{theme:?}-{dpi}-{name}-{}x{}.bgra", size.0, size.1);
                        std::fs::write(folder.join(file), bytes).unwrap();
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_own_themes_colors_lie_over_the_built_in_ones() {
        let own = [("text", "#123456"), ("main-hover", "#abcdef"), ("icon", "red"), ("glow", "#ffffff")];
        let own = own.map(|(name, color)| (name.to_owned(), color.to_owned())).into();
        let base = Colors::of(ColorTheme::LightPlus);
        let colors = base.with(&own);
        assert_eq!((colors.text, colors.main.hover), (0x12_34_56, 0xAB_CD_EF));
        assert_eq!((colors.icon, colors.background), (base.icon, base.background));
    }

    #[test]
    fn it_says_how_far_the_mods_are_then_what_is_in() {
        use stroma_vfs::access;
        let game = Says { main: "Game".into(), detail: "Modded".into(), ..Says::default() };
        let running = Running { game, log: PathBuf::new() };
        let says = |log: &str| running.with(&Mounting::read(log).unwrap_or_default());
        assert_eq!((says("").detail.as_str(), says("").progress), ("Mounting its mods", Some(0)));
        let mut log =
            access::step(0, 2, "") + &access::mounted("3 packed files") + &access::step(1, 2, "Loading A.asi");
        assert_eq!((says(&log).detail.as_str(), says(&log).progress), ("Loading A.asi", Some(500)));
        log += &(access::asi("A.asi", &access::Loaded::Yes) + &access::step(2, 2, ""));
        let over = says(&log);
        assert_eq!(over.detail, "Modded \u{B7} 3 packed files \u{B7} 1 plugin");
        assert!(over.progress.is_none() && !over.stays);
        log += &access::asi("B.asi", &access::Loaded::Theirs);
        assert!(says(&log).stays && says(&log).detail == "B.asi in the game's folder is used, not the mod's");
    }

    #[test]
    fn the_buttons_are_inside_the_open_pill_at_any_scale() {
        for dpi in [96, 120, 144, 192] {
            for choices in [RUNNING, ASKING, WITHOUT] {
                let layout = Layout::new(dpi, [80, 40], choices, &[100, 60, 50]);
                assert!(layout.pill < layout.open);
                assert_eq!(layout.buttons.len(), choices.len());
                for &(button, edges) in &layout.buttons {
                    let [left, top, right, bottom] = layout.button(edges);
                    let at = layout.button_at(i32::midpoint(left, right), i32::midpoint(top, bottom));
                    assert_eq!(at, Some(button));
                    assert!(left >= layout.text_end && right <= layout.open);
                    assert!(top >= 0 && bottom <= scaled(HEIGHT, dpi));
                }
                assert_eq!(layout.button_at(5, 5), None);
            }
            let working = Layout::new(dpi, [80, 40], &[], &[]);
            assert_eq!(working.open, working.pill, "no buttons: only the text");
        }
    }

    #[test]
    #[allow(clippy::float_cmp)] // (exactly none and all)
    fn a_round_corner_is_not_covered_and_the_shadow_fades_out() {
        let pill = [0, 0, 100, 32];
        assert_eq!(covered(pill, 8.0, 0, 0), 0.0);
        assert_eq!(covered(pill, 8.0, 50, 16), 1.0);
        assert_eq!(shade(0.0, 12.0), SHADOW_ALPHA / 2.0);
        assert!(shade(12.0, 12.0) < 0.005);
        assert_eq!(blend(0x00_00_00, 0xFF_80_00, 0.5), 0x80_40_00);
    }
}
