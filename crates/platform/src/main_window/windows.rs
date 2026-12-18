// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsIconic, SW_HIDE, SW_RESTORE, SW_SHOW,
    SetForegroundWindow, ShowWindow,
};

/// Class cửa sổ top-level của GPUI.
const GPUI_WINDOW_CLASS: &str = "Zed::Window";

struct Search {
    pid: u32,
    found: Option<HWND>,
}

unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: `lparam` là con trỏ tới `Search` trên stack của `find`, còn sống suốt EnumWindows.
    let search = unsafe { &mut *(lparam as *mut Search) };
    let mut pid = 0u32;
    // SAFETY: `hwnd` do EnumWindows đưa vào; `pid` là biến cục bộ hợp lệ.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid != search.pid {
        return 1;
    }
    let mut buf = [0u16; 64];
    // SAFETY: `buf` có đúng 64 phần tử như độ dài truyền vào.
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    let len = usize::try_from(len).unwrap_or(0);
    if String::from_utf16_lossy(&buf[..len]) == GPUI_WINDOW_CLASS {
        search.found = Some(hwnd);
        return 0;
    }
    1
}

/// Cửa sổ GPUI của tiến trình này (lọc theo pid để không nhầm với Zed đang chạy cùng máy).
fn find() -> Option<HWND> {
    let mut search = Search {
        // SAFETY: GetCurrentProcessId không có điều kiện tiên quyết.
        pid: unsafe { GetCurrentProcessId() },
        found: None,
    };
    // SAFETY: `visit` đúng chữ ký WNDENUMPROC; con trỏ `search` sống suốt lời gọi (EnumWindows đồng bộ).
    unsafe { EnumWindows(Some(visit), std::ptr::addr_of_mut!(search) as LPARAM) };
    search.found
}

pub fn hide() -> bool {
    let Some(hwnd) = find() else { return false };
    // SAFETY: `hwnd` vừa tìm thấy của chính tiến trình này, gọi trên luồng chính.
    unsafe { ShowWindow(hwnd, SW_HIDE) };
    true
}

pub fn show() -> bool {
    let Some(hwnd) = find() else { return false };
    // SAFETY: như `hide`.
    unsafe { ShowWindow(hwnd, SW_SHOW) };
    // SAFETY: `hwnd` hợp lệ.
    if unsafe { IsIconic(hwnd) } != 0 {
        // SAFETY: như trên.
        unsafe { ShowWindow(hwnd, SW_RESTORE) };
    }
    // SAFETY: `hwnd` hợp lệ; Windows có thể từ chối đưa lên trước nếu không phải do thao tác người dùng, không sao.
    unsafe { SetForegroundWindow(hwnd) };
    true
}
