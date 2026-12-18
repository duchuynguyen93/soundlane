//! Which monitor the mouse cursor is on. GPUI has no global cursor query, so the flyout asks
//! the OS. The returned id is what GPUI calls `DisplayId` on Windows (the `HMONITOR` value).

#[cfg(windows)]
mod native;
#[cfg(windows)]
use native as imp;

#[cfg(not(windows))]
mod unported;
#[cfg(not(windows))]
use unported as imp;

/// `HMONITOR` of the monitor under the cursor; `None` when unknown or not on Windows.
pub fn monitor_under_cursor() -> Option<u64> {
    imp::monitor_under_cursor()
}
