use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Windows build number (`CurrentBuildNumber`, e.g. 26100); `None` if the registry says nothing.
pub fn windows_build() -> Option<u32> {
    let key = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let value = wide("CurrentBuildNumber");
    let mut buf = [0u16; 32];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `key` and `value` are NUL-terminated and outlive the call; `buf` is writable for
    // `bytes` bytes; the type pointer may be null.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().parse().ok()
}

/// Closes the handle on drop.
struct Token(HANDLE);

impl Drop for Token {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful `OpenProcessToken`, closed once.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Whether the **current** process runs elevated (TokenElevation of its own token).
pub fn is_elevated() -> Option<bool> {
    let mut handle: HANDLE = std::ptr::null_mut();
    // SAFETY: no preconditions; the pseudo handle it returns needs no closing.
    let process = unsafe { GetCurrentProcess() };
    // SAFETY: `process` is the current-process pseudo handle; `handle` is a valid out pointer.
    let ok = unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut handle) };
    if ok == 0 {
        return None;
    }
    let token = Token(handle);
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut returned = 0u32;
    // SAFETY: the buffer is a `TOKEN_ELEVATION` and its size is passed; `token.0` is live.
    let ok = unsafe {
        GetTokenInformation(
            token.0,
            TokenElevation,
            std::ptr::addr_of_mut!(elevation).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    };
    (ok != 0).then_some(elevation.TokenIsElevated != 0)
}
