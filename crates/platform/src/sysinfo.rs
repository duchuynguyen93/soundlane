//! Facts about the machine for diagnostics (the probe prints them in its report header). Only
//! the current process is looked at: no other process is ever opened.

#[cfg(windows)]
mod native;
#[cfg(windows)]
pub use native::{is_elevated, windows_build};

#[cfg(not(windows))]
mod unported;
#[cfg(not(windows))]
pub use unported::{is_elevated, windows_build};
