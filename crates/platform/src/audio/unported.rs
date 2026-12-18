//! Stand-in for systems without the Windows audio stack: every call is `Unsupported`.

use soundlane_core::{BackendError, Device, SessionInfo};

use super::{AudioSystem, PolicyProbe, Role};

#[derive(Debug, Default)]
pub struct WinAudio;

impl WinAudio {
    pub fn new() -> Self {
        Self
    }

    pub fn policy_probe(&mut self, _pid: u32) -> PolicyProbe {
        PolicyProbe {
            factory: Err(BackendError::Unsupported),
            get_own_pid: Err(BackendError::Unsupported),
        }
    }
}

impl AudioSystem for WinAudio {
    fn devices(&mut self) -> Result<Vec<Device>, BackendError> {
        Err(BackendError::Unsupported)
    }
    fn sessions(&mut self) -> Result<Vec<SessionInfo>, BackendError> {
        Err(BackendError::Unsupported)
    }
    fn persisted(&mut self, _pid: u32) -> Result<Option<String>, BackendError> {
        Err(BackendError::Unsupported)
    }
    fn persisted_raw(&mut self, _pid: u32, _role: Role) -> Result<Option<String>, BackendError> {
        Err(BackendError::Unsupported)
    }
    fn set_app_device(&mut self, _pid: u32, _device_id: Option<&str>) -> Result<(), BackendError> {
        Err(BackendError::Unsupported)
    }
    fn set_volume(&mut self, _pid: u32, _volume: f32) -> Result<(), BackendError> {
        Err(BackendError::Unsupported)
    }
    fn set_mute(&mut self, _pid: u32, _muted: bool) -> Result<(), BackendError> {
        Err(BackendError::Unsupported)
    }
    fn set_system_default(&mut self, _device_id: &str) -> Result<(), BackendError> {
        Err(BackendError::Unsupported)
    }
    fn clear_all_app_devices(&mut self) -> Result<(), BackendError> {
        Err(BackendError::Unsupported)
    }
}
