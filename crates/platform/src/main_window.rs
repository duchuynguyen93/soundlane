// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Ẩn/hiện cửa sổ chính ở mức hệ điều hành. GPUI trên Windows chưa có "ẩn cửa sổ", nên đây là bản thật
//! cho Windows (tìm cửa sổ của chính tiến trình này); macOS/OS khác là bản đứng thế trả `false` và
//! app dùng đường của GPUI (`cx.hide()` / `activate`).

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;

#[cfg(not(windows))]
mod unported;
#[cfg(not(windows))]
use unported as imp;

/// Ẩn cửa sổ chính khỏi màn hình và thanh tác vụ. `false` = không làm được ở OS này.
pub fn hide() -> bool {
    imp::hide()
}

/// Hiện lại, khôi phục nếu đang thu nhỏ và đưa lên trước. `false` = không làm được ở OS này.
pub fn show() -> bool {
    imp::show()
}
