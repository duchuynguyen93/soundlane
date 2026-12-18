// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Khay hệ thống (tray icon) + menu. Bản thật cho Windows/macOS trên crate `tray-icon`, OS khác là
//! bản đứng thế. Phải tạo trên luồng chính; sự kiện đi qua channel, app đọc bằng [`Tray::poll`].
//! Chữ trong menu do app đưa vào ([`TrayLabels`]); platform không giữ chuỗi giao diện.

#[cfg(any(windows, target_os = "macos"))]
mod native;
#[cfg(any(windows, target_os = "macos"))]
pub use native::Tray;

#[cfg(not(any(windows, target_os = "macos")))]
mod unported;
#[cfg(not(any(windows, target_os = "macos")))]
pub use unported::Tray;

#[derive(Debug, thiserror::Error)]
pub enum TrayError {
    #[error("hệ điều hành này chưa hỗ trợ khay hệ thống")]
    Unsupported,
    #[error("không tạo được khay: {0}")]
    Create(String),
}

/// Chuỗi hiển thị của menu khay.
#[derive(Clone, Debug)]
pub struct TrayLabels {
    pub tooltip: String,
    pub open: String,
    pub quit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// Menu "Mở Soundlane" hoặc bấm trái icon.
    Open,
    Quit,
}
