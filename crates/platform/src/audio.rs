//! Audio traits plus the Windows implementation (Core Audio + the per-app policy factory).
//!
//! COM threading: [`WinAudio`] holds no COM object. Every call initialises COM (MTA) on the
//! calling thread through a guard, builds what it needs and drops it before returning, so the
//! backend is `Send` and works from whichever thread the engine calls it on.

use soundlane_core::mock::MockSystem;
use soundlane_core::{BackendError, Device, SessionInfo};

pub mod device_path;

/// The two roles Soundlane sets (never `eCommunications`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Multimedia,
    Console,
}

impl Role {
    pub const ALL: [Self; 2] = [Self::Multimedia, Self::Console];

    pub fn name(self) -> &'static str {
        match self {
            Self::Multimedia => "eMultimedia",
            Self::Console => "eConsole",
        }
    }
}

#[cfg(windows)]
mod app_policy;
#[cfg(windows)]
mod com;
#[cfg(windows)]
mod native;
#[cfg(windows)]
mod policy_config;
#[cfg(windows)]
pub use native::WinAudio;

#[cfg(not(windows))]
mod unported;
#[cfg(not(windows))]
pub use unported::WinAudio;

/// Everything the engine needs from the audio stack (plan section 4).
pub trait AudioSystem {
    /// Render devices, present or not.
    fn devices(&mut self) -> Result<Vec<Device>, BackendError>;
    /// One entry per (pid, device) audio session of a render device.
    fn sessions(&mut self) -> Result<Vec<SessionInfo>, BackendError>;
    /// Device id the process is persistently routed to; `None` = system default.
    fn persisted(&mut self, pid: u32) -> Result<Option<String>, BackendError>;
    /// Diagnostics: what Get returns for one role, **raw** (the device-interface path exactly as
    /// Windows spelled it); `None` = null/empty = system default.
    fn persisted_raw(&mut self, pid: u32, role: Role) -> Result<Option<String>, BackendError>;
    /// Route a process to a device (`None` = back to the system default).
    fn set_app_device(&mut self, pid: u32, device_id: Option<&str>) -> Result<(), BackendError>;
    /// Set the volume (0..=1) of every session of the pid.
    fn set_volume(&mut self, pid: u32, volume: f32) -> Result<(), BackendError>;
    fn set_mute(&mut self, pid: u32, muted: bool) -> Result<(), BackendError>;
    fn set_system_default(&mut self, device_id: &str) -> Result<(), BackendError>;
    /// Drop every per-app route on the machine (not just Soundlane's).
    fn clear_all_app_devices(&mut self) -> Result<(), BackendError>;
}

/// Outcome of the two things `soundlane-probe selfcheck` verifies about the policy factory.
#[derive(Debug)]
pub struct PolicyProbe {
    /// Activating `Windows.Media.Internal.AudioPolicyConfig` with the Windows 11 IID.
    pub factory: Result<(), BackendError>,
    /// `GetPersistedDefaultAudioEndpoint` for the probe's own pid.
    pub get_own_pid: Result<Option<String>, BackendError>,
}

impl AudioSystem for MockSystem {
    fn devices(&mut self) -> Result<Vec<Device>, BackendError> {
        Self::devices(self)
    }
    fn sessions(&mut self) -> Result<Vec<SessionInfo>, BackendError> {
        Self::sessions(self)
    }
    fn persisted(&mut self, pid: u32) -> Result<Option<String>, BackendError> {
        Self::persisted(self, pid)
    }
    fn persisted_raw(&mut self, pid: u32, _role: Role) -> Result<Option<String>, BackendError> {
        Ok(Self::persisted(self, pid)?.map(|id| device_path::pack_render(&id)))
    }
    fn set_app_device(&mut self, pid: u32, device_id: Option<&str>) -> Result<(), BackendError> {
        Self::set_app_device(self, pid, device_id)
    }
    fn set_volume(&mut self, pid: u32, volume: f32) -> Result<(), BackendError> {
        Self::set_volume(self, pid, volume)
    }
    fn set_mute(&mut self, pid: u32, muted: bool) -> Result<(), BackendError> {
        Self::set_mute(self, pid, muted)
    }
    fn set_system_default(&mut self, device_id: &str) -> Result<(), BackendError> {
        Self::set_system_default(self, device_id)
    }
    fn clear_all_app_devices(&mut self) -> Result<(), BackendError> {
        Self::clear_all_app_devices(self)
    }
}
