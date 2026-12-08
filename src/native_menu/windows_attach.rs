//! Puts the shared menu on each Windows document window: its shortcut keys, attaching it to
//! a new window, taking it back before a window is destroyed, and telling Texcel's windows
//! and their roles apart.

use super::*;

// Lets Windows handle a menu shortcut before the app sees the key event.
pub(crate) fn translate_windows_message(message: *const std::ffi::c_void) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, TranslateAcceleratorW};
    if message.is_null() {
        return false;
    }
    // SAFETY: winit invokes this hook with a pointer to its current Win32 MSG.
    let message = unsafe { &*(message.cast::<MSG>()) };
    // Only document windows carry the menu bar; Help and the progress window do not.
    if !is_winit_window(message.hwnd)
        || window_role(message.hwnd) != crate::native_window::WindowRole::Document
    {
        return false;
    }
    let hwnd = message.hwnd as isize;
    let accelerator = crate::ui::attach_windows_native_menu(hwnd)
        .unwrap_or_else(|| WINDOW_ACCELERATOR.load(Ordering::Acquire));
    if accelerator == 0 {
        return false;
    }
    // SAFETY: the live menu owns this accelerator and the MSG targets its attached HWND.
    unsafe { TranslateAcceleratorW(message.hwnd, accelerator as _, message) != 0 }
}

/// Attaches the shared native menu to one additional Winit window and returns its accelerators.
/// The caller must not hold app state: `SetMenu` resizes the window, and eframe repaints it
/// synchronously on Windows, which runs the app again inside this call.
pub(crate) fn attach_windows_hwnd(menu: &Menu, hwnd: isize) -> Option<isize> {
    // SAFETY: the message hook verifies this is a live Winit HWND on the UI thread.
    if !unsafe { menu.is_visible_on_hwnd(hwnd) } {
        let client_height = client_height(hwnd);
        // SAFETY: the message hook verifies this is a live Winit HWND on the UI thread.
        match unsafe { menu.init_for_hwnd_with_theme(hwnd, menu_theme()) } {
            Ok(()) => (),
            // muda keeps a record for every window it was attached to, also after the
            // window closed. Windows reuses window handles, so a new window can match a
            // closed one's stale record; drop that record and attach again.
            Err(muda::Error::AlreadyInitialized) => {
                // SAFETY: as above; removing only clears muda's record and menu bar.
                let _ = unsafe { menu.remove_for_hwnd(hwnd) };
                // SAFETY: as above.
                unsafe { menu.init_for_hwnd_with_theme(hwnd, menu_theme()) }.ok()?;
            }
            Err(_) => return None,
        }
        keep_client_height(hwnd, client_height);
        keep_shared_menu_on_destroy(hwnd);
    }
    Some(menu.haccel())
}

/// Returns the height of a window's client area, where the app draws.
pub(super) fn client_height(hwnd: isize) -> Option<i32> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `hwnd` is a live window of this thread and `rect` is a valid output buffer.
    (unsafe { GetClientRect(hwnd as _, &mut rect) } != 0).then_some(rect.bottom - rect.top)
}

/// Grows a window by the height its new menu bar took from the client area. eframe sized its
/// drawing surface and laid the window out for the client area it created; a shorter one
/// showed the first frames squeezed above a black band, and each window opened after it
/// would have been a menu bar shorter than the one it follows. The window stays inside its
/// screen's work area: it moves up first, and grows less only when the screen is too short.
pub(super) fn keep_client_height(hwnd: isize, before: Option<i32>) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    };
    let (Some(before), Some(after)) = (before, client_height(hwnd)) else {
        return;
    };
    let lost = before - after;
    // A maximized window keeps filling the screen.
    // SAFETY: `hwnd` is a live window of this thread.
    if lost <= 0 || unsafe { IsZoomed(hwnd as _) } != 0 {
        return;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: as above; `rect` is a valid output buffer.
    if unsafe { GetWindowRect(hwnd as _, &mut rect) } == 0 {
        return;
    }
    let (top, height) = grown_span(rect.top, rect.bottom - rect.top, lost, work_area(hwnd));
    // SAFETY: as above; the window keeps its left edge and width.
    unsafe {
        SetWindowPos(
            hwnd as _,
            std::ptr::null_mut(),
            rect.left,
            top,
            rect.right - rect.left,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

/// Returns the top and height of a window grown by `extra`, kept inside the work area's
/// `(top, bottom)` when one is known: it moves up as far as needed, then grows less.
pub(super) fn grown_span(
    top: i32,
    height: i32,
    extra: i32,
    work: Option<(i32, i32)>,
) -> (i32, i32) {
    let wanted = height + extra;
    let Some((work_top, work_bottom)) = work else {
        return (top, wanted);
    };
    if top + wanted <= work_bottom {
        return (top, wanted);
    }
    // Never above the work area, and never smaller than the window already was.
    let moved = (work_bottom - wanted).max(work_top).min(top);
    (moved, wanted.min(work_bottom - moved).max(height))
}

/// Returns the top and bottom of the work area (the screen without the taskbar) of the
/// monitor a window is on.
fn work_area(hwnd: isize) -> Option<(i32, i32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    // SAFETY: `hwnd` is a live window of this thread.
    let monitor = unsafe { MonitorFromWindow(hwnd as _, MONITOR_DEFAULTTONEAREST) };
    // SAFETY: a zeroed MONITORINFO with its size set is a valid output buffer.
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    // SAFETY: `monitor` came from Windows just now and `info` is a valid output buffer.
    (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0)
        .then_some((info.rcWork.top, info.rcWork.bottom))
}

/// The theme last given to the menu bars: 1 light, 2 dark. Bars start light.
static MENU_THEME: AtomicU8 = AtomicU8::new(1);

/// The menu bar theme for a newly attached window.
pub(super) fn menu_theme() -> muda::MenuTheme {
    if MENU_THEME.load(Ordering::Acquire) == 2 {
        muda::MenuTheme::Dark
    } else {
        muda::MenuTheme::Light
    }
}

/// Gives every menu bar the app's applied theme when it changes. muda's automatic theme
/// waits for a Windows dark-mode opt-in that neither winit nor Texcel makes, so it stayed
/// light. Only the bar follows; Windows draws the opened menus itself.
pub(crate) fn set_windows_menu_theme(menu: &Menu, dark: bool) {
    let value = if dark { 2 } else { 1 };
    if MENU_THEME.load(Ordering::Acquire) == value {
        return;
    }
    // SAFETY: the windows belong to this thread and were listed just now.
    let windows = thread_windows()
        .into_iter()
        .filter(|hwnd| unsafe { menu.is_visible_on_hwnd(*hwnd) })
        .collect::<Vec<_>>();
    // muda redraws a bar by posting a pretend loss and regain of activation, ordered by
    // whether the window is active now. A window not yet shown is shown and activated before
    // the posts arrive, so the last one would deactivate it: the bar turned grey and winit
    // reported the window unfocused, which left the menu and shortcuts stale. Wait until
    // every window with the menu is shown; the app runs again once one is.
    if !windows.iter().all(|hwnd| is_window_shown(*hwnd)) {
        return;
    }
    MENU_THEME.store(value, Ordering::Release);
    let theme = menu_theme();
    for hwnd in windows {
        // SAFETY: as above. muda only records the theme and posts the redraw, so the app is
        // not entered again here.
        let _ = unsafe { menu.set_theme_for_hwnd(hwnd, theme) };
    }
}

/// Tells whether a window of this thread is shown.
fn is_window_shown(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    // SAFETY: `hwnd` was just listed among this thread's live windows.
    unsafe { IsWindowVisible(hwnd as _) != 0 }
}

/// Lists the live top-level windows of the UI thread.
fn thread_windows() -> Vec<isize> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;

    /// Adds one listed window to the vector that `lparam` points to.
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> i32 {
        // SAFETY: `lparam` is the vector below, alive for the whole enumeration.
        unsafe { (*(lparam as *mut Vec<isize>)).push(hwnd as isize) };
        1
    }

    let mut windows = Vec::new();
    // SAFETY: the callback only pushes into `windows`, which outlives the call.
    unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(collect),
            &mut windows as *mut Vec<isize> as LPARAM,
        )
    };
    windows
}

/// Subclass ID of the hook below, unique among the subclasses on Texcel's windows.
const SHARED_MENU_SUBCLASS_ID: usize = 0x5465_7863;

/// Makes a window give the shared menu back before it is destroyed. Every document window
/// shows the same menu handle, and Windows destroys a window's menu together with the window,
/// so a closing window would otherwise destroy the menu of every other window (and new
/// windows could no longer show one).
pub(super) fn keep_shared_menu_on_destroy(hwnd: isize) {
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    // SAFETY: `hwnd` is a live window of this thread; installing the same ID again replaces it.
    unsafe {
        SetWindowSubclass(
            hwnd as _,
            Some(detach_shared_menu),
            SHARED_MENU_SUBCLASS_ID,
            0,
        )
    };
}

/// Takes the shared menu off a window as it is destroyed, then removes itself.
unsafe extern "system" fn detach_shared_menu(
    hwnd: windows_sys::Win32::Foundation::HWND,
    message: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
    _subclass_id: usize,
    _data: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetMenu, WM_DESTROY, WM_NCDESTROY};
    match message {
        // SAFETY: the window is still valid while it handles WM_DESTROY.
        WM_DESTROY => unsafe {
            SetMenu(hwnd, std::ptr::null_mut());
        },
        // SAFETY: the last message a window gets; the subclass goes with it.
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(hwnd, Some(detach_shared_menu), SHARED_MENU_SUBCLASS_ID);
        },
        _ => {}
    }
    // SAFETY: passes the message on to the window's own procedure.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

/// Name of the window property that stores a Texcel window's role. A property lives and dies
/// with its window, so a window handle Windows reuses never inherits an old role.
const ROLE_PROPERTY: &str = "Texcel.WindowRole";

/// Returns a Winit window's role, giving a window seen for the first time the role announced
/// for the window eframe just created (the first window, made before any announcement, is a
/// document window).
fn window_role(hwnd: windows_sys::Win32::Foundation::HWND) -> crate::native_window::WindowRole {
    use crate::native_window::WindowRole;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetPropW, SetPropW};
    let roles = [WindowRole::Document, WindowRole::Help, WindowRole::Progress];
    let property = ROLE_PROPERTY
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    // SAFETY: `hwnd` is a live Winit window from the hook; the name is NUL-terminated.
    let stored = unsafe { GetPropW(hwnd, property.as_ptr()) } as usize;
    if let Some(role) = stored.checked_sub(1).and_then(|index| roles.get(index)) {
        return *role;
    }
    let role =
        crate::native_window::take_expected_window().map_or(WindowRole::Document, |(role, _)| role);
    let index = roles.iter().position(|known| *known == role).unwrap_or(0);
    // SAFETY: as above; the property holds a small number, not a pointer.
    unsafe { SetPropW(hwnd, property.as_ptr(), (index + 1) as _) };
    role
}

/// Filters message-hook windows to Winit's owned top-level class.
fn is_winit_window(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowThreadProcessId};
    if hwnd.is_null() {
        return false;
    }
    let mut class_name = [0u16; 64];
    // SAFETY: the buffer is writable and `hwnd` came from the current message hook.
    let length = unsafe { GetClassNameW(hwnd, class_name.as_mut_ptr(), class_name.len() as i32) };
    if length <= 0 || String::from_utf16_lossy(&class_name[..length as usize]) != "Window Class" {
        return false;
    }
    let mut process_id = 0;
    // SAFETY: the output pointer is valid and the HWND was checked above.
    unsafe { GetWindowThreadProcessId(hwnd, &mut process_id) };
    process_id == unsafe { GetCurrentProcessId() }
}

#[cfg(test)]
#[path = "windows_attach_test.rs"]
mod tests;
