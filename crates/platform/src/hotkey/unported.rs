// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Bản đứng thế cho OS chưa hỗ trợ phím tắt toàn cục.

use super::{Chord, HotkeyError};

pub struct Hotkeys;

impl Hotkeys {
    pub fn new() -> Result<Self, HotkeyError> {
        Err(HotkeyError::Unsupported)
    }

    pub fn set(&mut self, bindings: &[(usize, Chord)]) -> Vec<(usize, Result<(), HotkeyError>)> {
        bindings
            .iter()
            .map(|(tag, _)| (*tag, Err(HotkeyError::Unsupported)))
            .collect()
    }

    pub fn poll(&self) -> Vec<usize> {
        Vec::new()
    }
}
