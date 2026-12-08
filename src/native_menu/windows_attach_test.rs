use super::*;
use std::cell::RefCell;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, SW_SHOW,
    ShowWindow, TranslateMessage, WM_NCACTIVATE, WS_OVERLAPPEDWINDOW,
};

thread_local! {
    /// The activation flag of each WM_NCACTIVATE the test window received.
    static ACTIVATIONS: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

/// Records the WM_NCACTIVATE messages that reach the test window.
unsafe extern "system" fn record_activation(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass_id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_NCACTIVATE {
        ACTIVATIONS.with(|activations| activations.borrow_mut().push(wparam != 0));
    }
    // SAFETY: passes the message on to the window's own procedure.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

/// Handles the messages posted to this thread's windows so far.
fn pump_messages() {
    // SAFETY: a zeroed MSG is a valid output buffer for PeekMessageW.
    let mut message: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: reads and dispatches only this thread's queued messages.
    while unsafe { PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Takes the recorded activations.
fn take_activations() -> Vec<bool> {
    ACTIVATIONS.with(|activations| std::mem::take(&mut *activations.borrow_mut()))
}

#[test]
// A window not shown yet gets a new menu bar theme only once shown, and the last redraw muda
// asks for then matches whether the window is active. Given while the window was hidden, the
// redraw ended on a pretend deactivation that arrived after the window was shown and
// activated, which left the bar grey and winit reporting the window unfocused.
fn a_hidden_window_gets_the_menu_theme_once_shown() {
    let class = "STATIC"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    // SAFETY: creates a hidden top-level window of the predefined static class on this thread.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            320,
            200,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    assert!(!hwnd.is_null(), "the test window is created");
    let menu = Menu::new();
    menu.append(&Submenu::new("File", true))
        .expect("the menu gets a submenu");
    // SAFETY: the window is live and belongs to this thread.
    unsafe {
        menu.init_for_hwnd_with_theme(hwnd as isize, menu_theme())
            .expect("the menu is attached");
        SetWindowSubclass(hwnd, Some(record_activation), 1, 0);
    }
    pump_messages();
    take_activations();

    // The app applies its theme on the first pass, before eframe shows the window.
    set_windows_menu_theme(&menu, true);
    // SAFETY: shows and activates the live test window.
    unsafe { ShowWindow(hwnd, SW_SHOW) };
    pump_messages();
    assert_eq!(
        take_activations().last(),
        Some(&true),
        "the shown window stays active"
    );

    // The next pass applies the theme; the redraw ends active, as the window is.
    set_windows_menu_theme(&menu, true);
    pump_messages();
    assert!(matches!(menu_theme(), muda::MenuTheme::Dark));
    assert_eq!(take_activations().last(), Some(&true));

    set_windows_menu_theme(&menu, false);
    // SAFETY: takes the menu off and destroys the window this test created.
    unsafe {
        let _ = menu.remove_for_hwnd(hwnd as isize);
        DestroyWindow(hwnd);
    }
    pump_messages();
}
