// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
use std::ptr::null;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject,
};

use super::Instance;

/// `Local\` = theo phiên đăng nhập, hai người dùng cùng máy không đụng nhau.
const MUTEX_NAME: &str = "Local\\Soundlane.SingleInstance";
const EVENT_NAME: &str = "Local\\Soundlane.ShowWindow";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Giữ mutex (đánh dấu "đang chạy") và event (nhận yêu cầu hiện cửa sổ) đến khi tiến trình thoát.
pub struct Guard {
    mutex: HANDLE,
    event: HANDLE,
}

impl Guard {
    /// Có phiên thứ hai vừa mở và nhờ hiện cửa sổ (đọc là tiêu thụ tín hiệu).
    pub fn take_show_request(&self) -> bool {
        if self.event.is_null() {
            return false;
        }
        // SAFETY: `event` là handle event hợp lệ do `CreateEventW` trả về, còn mở đến khi Drop.
        unsafe { WaitForSingleObject(self.event, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if !self.event.is_null() {
            // SAFETY: handle hợp lệ, chỉ đóng một lần ở đây.
            unsafe { CloseHandle(self.event) };
        }
        if !self.mutex.is_null() {
            // SAFETY: như trên.
            unsafe { CloseHandle(self.mutex) };
        }
    }
}

fn open_event() -> HANDLE {
    let name = wide(EVENT_NAME);
    // SAFETY: `name` là chuỗi UTF-16 kết thúc NUL sống hết lời gọi; thuộc tính bảo mật null = mặc định.
    // Auto-reset, chưa báo hiệu. Nếu event đã tồn tại thì trả về handle của chính nó.
    unsafe { CreateEventW(null(), 0, 0, name.as_ptr()) }
}

pub fn acquire(notify_existing: bool) -> Instance {
    let name = wide(MUTEX_NAME);
    // SAFETY: `name` là chuỗi UTF-16 kết thúc NUL sống hết lời gọi; thuộc tính null = mặc định.
    let mutex = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    // SAFETY: đọc mã lỗi của luồng hiện tại ngay sau CreateMutexW.
    let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if mutex.is_null() {
        // Không tạo được mutex: không chặn người dùng, chạy như phiên đầu.
        log::warn!("không tạo được mutex phiên duy nhất");
        return Instance::First(Guard {
            mutex,
            event: std::ptr::null_mut(),
        });
    }
    let event = open_event();
    if already {
        if notify_existing && !event.is_null() {
            // SAFETY: `event` hợp lệ vừa mở ở trên.
            unsafe { SetEvent(event) };
        }
        if !event.is_null() {
            // SAFETY: handle hợp lệ, phiên này sắp thoát.
            unsafe { CloseHandle(event) };
        }
        // SAFETY: handle hợp lệ do CreateMutexW trả về.
        unsafe { CloseHandle(mutex) };
        return Instance::AlreadyRunning;
    }
    Instance::First(Guard { mutex, event })
}
