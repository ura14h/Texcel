//! The size the first document window opens at: the usual size, made smaller when the screen
//! has no room for it. The size is chosen before the window exists, because eframe resizes
//! its drawing surface only on a resize event, and a window resized after it was created
//! showed its first frame squeezed above a black band.

use std::sync::OnceLock;

use super::{DOCUMENT_WINDOW_MIN_SIZE, DOCUMENT_WINDOW_SIZE};

#[cfg(test)]
#[path = "window_size_test.rs"]
mod tests;

/// Returns the inner size, in points at the default UI scale, of the first document window.
/// Windows measures the screen under the pointer once; other systems use the usual size.
pub fn document_window_size() -> [f32; 2] {
    static SIZE: OnceLock<[f32; 2]> = OnceLock::new();
    *SIZE.get_or_init(|| {
        #[cfg(target_os = "windows")]
        if let Some(room) = windows::room_on_screen() {
            return fit_window_size(DOCUMENT_WINDOW_SIZE, DOCUMENT_WINDOW_MIN_SIZE, room);
        }
        DOCUMENT_WINDOW_SIZE
    })
}

/// Shrinks the usual size to the room a screen leaves for the window's inner area, but never
/// below the minimum size, which a window cannot go under anyway.
pub(super) fn fit_window_size(usual: [f32; 2], min: [f32; 2], room: [f32; 2]) -> [f32; 2] {
    [
        usual[0].min(room[0]).max(min[0]),
        usual[1].min(room[1]).max(min[1]),
    ]
}

#[cfg(target_os = "windows")]
mod windows {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
    };
    use windows_sys::Win32::UI::HiDpi::{
        AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor,
        MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, WS_OVERLAPPEDWINDOW};

    /// Measures the room for a document window's inner area on the screen under the pointer,
    /// where Windows opens it: the work area (without the taskbar) less the frame, title bar
    /// and menu bar, in points at 96 dots per inch.
    pub(super) fn room_on_screen() -> Option<[f32; 2]> {
        // Measure in real pixels, as winit will once its event loop starts; a later call by
        // winit fails harmlessly.
        // SAFETY: changes only this process's DPI awareness, before any window exists.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let mut cursor = POINT { x: 0, y: 0 };
        // SAFETY: `cursor` is a valid output buffer; on failure the primary screen is used.
        unsafe { GetCursorPos(&mut cursor) };
        // SAFETY: plain query; the flag always yields a monitor.
        let monitor = unsafe { MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY) };
        // SAFETY: a zeroed MONITORINFO with its size set is a valid output buffer.
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        // SAFETY: `monitor` came from Windows just now and `info` is a valid output buffer.
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return None;
        }
        let (mut dpi, mut dpi_y) = (0, 0);
        // SAFETY: as above; both outputs are valid.
        if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) } != 0
            || dpi == 0
        {
            return None;
        }
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `frame` is a valid in-out buffer; the style is a document window's.
        if unsafe { AdjustWindowRectExForDpi(&mut frame, WS_OVERLAPPEDWINDOW, 1, 0, dpi) } == 0 {
            return None;
        }
        let scale = dpi as f32 / 96.0;
        let work = info.rcWork;
        Some([
            ((work.right - work.left) - (frame.right - frame.left)) as f32 / scale,
            ((work.bottom - work.top) - (frame.bottom - frame.top)) as f32 / scale,
        ])
    }
}
