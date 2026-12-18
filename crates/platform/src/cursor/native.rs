use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

pub fn monitor_under_cursor() -> Option<u64> {
    let mut pt = POINT { x: 0, y: 0 };
    // SAFETY: `pt` is a valid out parameter for the duration of the call.
    if unsafe { GetCursorPos(&mut pt) } == 0 {
        return None;
    }
    // SAFETY: plain FFI call with a value `POINT`; DEFAULTTONEAREST never returns null.
    let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    (!monitor.is_null()).then_some(monitor as usize as u64)
}
