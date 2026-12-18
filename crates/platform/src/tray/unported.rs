// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Bản đứng thế cho OS chưa hỗ trợ khay hệ thống.

use super::{TrayError, TrayEvent, TrayLabels};

pub struct Tray;

impl Tray {
    pub fn new(_icon_png: &[u8], _labels: &TrayLabels) -> Result<Self, TrayError> {
        Err(TrayError::Unsupported)
    }

    pub fn set_labels(&self, _labels: &TrayLabels) {}

    pub fn poll(&self) -> Vec<TrayEvent> {
        Vec::new()
    }
}
