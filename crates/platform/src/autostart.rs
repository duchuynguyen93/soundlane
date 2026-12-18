// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! "Khởi động cùng Windows": shortcut `.lnk` trong thư mục Startup của người dùng (không cần quyền
//! quản trị, không đụng registry). Windows thật; OS khác là bản đứng thế (`supported() == false`).

use std::path::Path;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;

#[cfg(not(windows))]
mod unported;
#[cfg(not(windows))]
use unported as imp;

/// Tên file shortcut trong thư mục Startup.
pub const SHORTCUT_NAME: &str = "Soundlane.lnk";

#[derive(Debug, thiserror::Error)]
pub enum AutostartError {
    #[error("hệ điều hành này chưa hỗ trợ khởi động cùng máy")]
    Unsupported,
    #[error("{0}")]
    Failed(String),
}

/// Có hỗ trợ không (để app ẩn tuỳ chọn trên OS chưa port).
pub fn supported() -> bool {
    imp::supported()
}

/// Shortcut đang tồn tại trong thư mục Startup.
pub fn is_enabled() -> bool {
    imp::is_enabled()
}

/// Bật = tạo (hoặc ghi đè) shortcut trỏ tới `exe` với tham số `args`; tắt = xoá shortcut.
pub fn set_enabled(enabled: bool, exe: &Path, args: &str) -> Result<(), AutostartError> {
    imp::set_enabled(enabled, exe, args)
}
