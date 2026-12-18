// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Một phiên duy nhất. Windows: named mutex quyết ai là phiên đầu; phiên hai gọi `SetEvent` vào một
//! named event, phiên đầu hỏi [`Guard::take_show_request`] ở nhịp timer rồi đưa cửa sổ lên. Chọn
//! event thay vì tìm cửa sổ theo class vì class của GPUI là `Zed::Window`, trùng với Zed thật.
//! OS khác: bản đứng thế luôn là phiên đầu.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;

#[cfg(not(windows))]
mod unported;
#[cfg(not(windows))]
use unported as imp;

pub use imp::Guard;

pub enum Instance {
    /// Phiên đầu: giữ `Guard` suốt đời tiến trình.
    First(Guard),
    /// Đã có phiên khác chạy; (nếu được yêu cầu) đã báo nó hiện cửa sổ. Phiên này nên thoát.
    AlreadyRunning,
}

/// `notify_existing`: báo phiên đang chạy hiện cửa sổ (false khi tự khởi động nền).
pub fn acquire(notify_existing: bool) -> Instance {
    imp::acquire(notify_existing)
}
