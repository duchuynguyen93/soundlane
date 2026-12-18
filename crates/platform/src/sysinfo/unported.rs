//! Non-Windows stand-ins: nothing is known.

pub fn windows_build() -> Option<u32> {
    None
}

pub fn is_elevated() -> Option<bool> {
    None
}
