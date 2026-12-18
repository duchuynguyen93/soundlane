// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
use std::path::Path;

use super::AutostartError;

pub fn supported() -> bool {
    false
}

pub fn is_enabled() -> bool {
    false
}

pub fn set_enabled(_enabled: bool, _exe: &Path, _args: &str) -> Result<(), AutostartError> {
    Err(AutostartError::Unsupported)
}
