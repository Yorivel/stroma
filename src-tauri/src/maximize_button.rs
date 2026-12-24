//! Windows 11's window layouts at the title bar's Maximize button. Windows shows them while the pointer rests on what a
//! window calls its Maximize button (`WM_NCHITTEST` answered with `HTMAXBUTTON`), and Stroma's is drawn by the page,
//! which Windows can't ask. So a window of nothing lies over it, as Windows Terminal has one over its title bar
//! (`NonClientIslandWindow.cpp`): it answers Windows, tells the page how to draw the button ([`Told`]) and takes the
//! click. The page says where the button is ([`place`]); without this window its own button works as before.

#![allow(unsafe_code)] // (a plain Win32 window)

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowExW, GetWindowLongPtrW, IsZoomed, RegisterClassW, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, GWLP_USERDATA, HTMAXBUTTON, HWND_TOP, SM_CYFRAME, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_HIDE, WINDOW_EX_STYLE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
    WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS,
};

/// What the pointer does with the button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Told {
    Away,
    Over,
    Pressed,
    Clicked,
}

/// Where the button is in the window: left, top, width and height, in physical pixels.
pub type Place = [i32; 4];

/// What Windows is told of the window: the Maximize button.
#[allow(clippy::cast_possible_wrap)] // (9)
const ANSWER: isize = HTMAXBUTTON as isize;
const CLASS: PCWSTR = w!("StromaMaximizeButton");

/// The window's own data.
struct Button {
    now: Told,
    tell: Box<dyn Fn(Told)>,
}

/// Puts the window over the button of `parent`, or takes it away (`at` None: there is no button now). `tell` is
/// called with what the pointer does there, on this thread, which has to be the parent's.
pub fn place(parent: HWND, at: Option<Place>, tell: impl Fn(Told) + 'static) -> windows::core::Result<()> {
    // SAFETY: plain window calls on the parent's own thread; every pointer is to a value that lives through its call.
    unsafe {
        let there = FindWindowExW(Some(parent), None, CLASS, None).ok();
        let Some([left, mut top, width, mut height]) = at else {
            if let Some(button) = there {
                let _ = ShowWindow(button, SW_HIDE);
            }
            return Ok(());
        };
        let button = if let Some(button) = there { button } else { make(parent, Box::new(tell))? };
        // (the window's top edge stays the one it is resized by)
        if !IsZoomed(parent).as_bool() {
            let edge = GetSystemMetricsForDpi(SM_CYFRAME, GetDpiForWindow(parent)).clamp(0, height / 2);
            (top, height) = (top + edge, height - edge);
        }
        SetWindowPos(button, Some(HWND_TOP), left, top, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW)
    }
}

/// Makes the window, still hidden.
///
/// # Safety
///
/// On the thread of `parent`, a window.
unsafe fn make(parent: HWND, tell: Box<dyn Fn(Told)>) -> windows::core::Result<HWND> {
    let instance: HINSTANCE = GetModuleHandleW(None)?.into();
    let class =
        WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: instance, lpszClassName: CLASS, ..Default::default() };
    RegisterClassW(&raw const class); // (a second time does nothing)
    let style = WS_CHILD | WS_CLIPSIBLINGS;
    let button =
        CreateWindowExW(WINDOW_EX_STYLE::default(), CLASS, None, style, 0, 0, 0, 0, Some(parent), None, None, None)?;
    // (given back at WM_NCDESTROY)
    SetWindowLongPtrW(button, GWLP_USERDATA, Box::into_raw(Box::new(Button { now: Told::Away, tell })) as isize);
    Ok(button)
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: the pointer `make` put there, only used on this thread and gone with the window; no reference to it is
    // held while `tell` runs, which may come back here (a click resizes the window).
    let data = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut Button;
    if data.is_null() {
        // SAFETY: Windows' own answer to its own message.
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    }
    let turn = |to: Told| {
        // SAFETY: as above.
        unsafe {
            if (*data).now != to {
                (*data).now = if to == Told::Clicked { Told::Over } else { to };
                ((*data).tell)(to);
            }
        }
    };
    // SAFETY: as above.
    let now = unsafe { (*data).now };
    match message {
        WM_NCHITTEST => return LRESULT(ANSWER),
        WM_NCMOUSEMOVE => {
            if now == Told::Away {
                let mut leaving = TRACKMOUSEEVENT {
                    cbSize: u32::try_from(size_of::<TRACKMOUSEEVENT>()).unwrap_or(0),
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                // SAFETY: a value of this function's.
                let _ = unsafe { TrackMouseEvent(&raw mut leaving) };
                turn(Told::Over);
            }
        }
        WM_NCMOUSELEAVE | WM_MOUSELEAVE => turn(Told::Away),
        // (0: Windows would draw and follow a button of its own)
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            turn(Told::Pressed);
            return LRESULT(0);
        }
        WM_NCLBUTTONUP => {
            if now == Told::Pressed {
                turn(Told::Clicked);
            }
            return LRESULT(0);
        }
        // (a right-click on the window's buttons does nothing, as in VS Code)
        WM_NCRBUTTONDOWN | WM_NCRBUTTONUP => return LRESULT(0),
        WM_NCDESTROY => {
            // SAFETY: the window's last message: what `make` gave it goes, and isn't there for another.
            unsafe {
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                drop(Box::from_raw(data));
            }
        }
        _ => {}
    }
    // SAFETY: Windows' own answer to its own message.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyWindow, GetWindowRect, IsWindowVisible, SendMessageW, WS_POPUP,
    };

    #[test]
    fn the_button_answers_windows_and_tells_the_page() {
        let told = Rc::new(RefCell::new(Vec::new()));
        // SAFETY: windows of this test's, on its thread.
        unsafe {
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Static"),
                None,
                WS_POPUP,
                0,
                0,
                800,
                600,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let put = |at| {
                let told = told.clone();
                place(parent, at, move |t| told.borrow_mut().push(t)).unwrap();
                FindWindowExW(Some(parent), None, CLASS, None).ok()
            };
            assert!(put(None).is_none(), "no button, no window");
            let button = put(Some([600, 0, 46, 33])).unwrap();
            assert_eq!(put(Some([700, 0, 46, 33])), Some(button), "the same one, moved");
            let mut rect = windows::Win32::Foundation::RECT::default();
            GetWindowRect(button, &raw mut rect).unwrap();
            assert_eq!((rect.left, rect.right, rect.bottom), (700, 746, 33));
            assert!(rect.top > 0, "the top edge resizes the window");
            let send = |message| SendMessageW(button, message, None, None).0;
            assert_eq!(send(WM_NCHITTEST), ANSWER);
            for message in [WM_NCLBUTTONUP, WM_NCMOUSEMOVE, WM_NCMOUSEMOVE, WM_NCLBUTTONDOWN, WM_NCMOUSELEAVE] {
                send(message);
            }
            assert_eq!(told.take(), [Told::Over, Told::Pressed, Told::Away], "let go elsewhere: no click");
            for message in [WM_NCMOUSEMOVE, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCLBUTTONUP] {
                send(message);
            }
            assert_eq!(told.take(), [Told::Over, Told::Pressed, Told::Clicked]);
            put(None);
            assert!(!IsWindowVisible(button).as_bool());
            DestroyWindow(parent).unwrap();
        }
        assert_eq!(Rc::strong_count(&told), 1, "what the window had is given back");
    }
}
