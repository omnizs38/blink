//! The few Win32 operations WinUI does not expose: topmost, focus and rounded corners.
#![allow(unsafe_code)]

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, SetWindowPos, ShowWindow,
    SwitchToThisWindow, GWL_EXSTYLE, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SW_RESTORE, WS_EX_TOOLWINDOW,
};

/// Finds this process's real top-level window and makes it topmost with rounded corners.
pub fn decorate() {
    let Some(hwnd) = find_window() else {
        return;
    };
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .ok();
    }

    let preference = DWM_WINDOW_CORNER_PREFERENCE(2);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&preference as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        )
        .ok();
    }

    force_foreground(hwnd);
}

fn force_foreground(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let foreground = GetForegroundWindow();
        let mut foreground_process = 0;
        let foreground_thread = GetWindowThreadProcessId(foreground, Some(&mut foreground_process));
        let current_thread = GetCurrentThreadId();
        let attached = foreground_thread != current_thread
            && AttachThreadInput(foreground_thread, current_thread, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        SwitchToThisWindow(hwnd, true);
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(foreground_thread, current_thread, false);
        }
    }
}

fn find_window() -> Option<HWND> {
    let mut found = None;
    unsafe {
        EnumWindows(
            Some(enum_window),
            LPARAM(&mut found as *mut Option<HWND> as isize),
        )
        .ok();
    }
    found
}

unsafe extern "system" fn enum_window(hwnd: HWND, param: LPARAM) -> BOOL {
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if !IsWindowVisible(hwnd).as_bool() || ex_style & WS_EX_TOOLWINDOW.0 != 0 {
            return true.into();
        }
        let mut process_id = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut process_id));
        if process_id != std::process::id() {
            return true.into();
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return true.into();
        }
        if rect.right - rect.left < 320 || rect.bottom - rect.top < 200 {
            return true.into();
        }
        let found = &mut *(param.0 as *mut Option<HWND>);
        *found = Some(hwnd);
        false.into()
    }
}
