//! In-memory audio world for tests, demo mode and non-Windows builds. The method set mirrors the
//! `AudioSystem` and `Processes` traits of `soundlane-platform`, which implements them for this
//! type.

use std::collections::HashMap;

use crate::error::BackendError;
use crate::model::{AppKey, Device, ProcInfo, SessionInfo};

#[derive(Clone, Debug, Default)]
pub struct MockSystem {
    pub devices: Vec<Device>,
    pub sessions: Vec<SessionInfo>,
    pub procs: Vec<ProcInfo>,
    /// pid -> persisted device id. Missing = not set.
    pub persisted: HashMap<u32, String>,
    /// Every mutating call, as text, for assertions.
    pub log: Vec<String>,
}

impl MockSystem {
    /// Four devices and five apps, for demo mode and screenshots.
    pub fn demo() -> Self {
        let dev = |id: &str, name: &str, is_default: bool| Device {
            id: id.into(),
            name: name.into(),
            nickname: None,
            present: true,
            is_default,
        };
        let session = |pid: u32, exe: &str, label: &str, device: &str, volume: f32| SessionInfo {
            pid,
            app: AppKey::new(exe),
            label: label.into(),
            device_id: device.into(),
            volume,
            muted: false,
        };
        Self {
            devices: vec![
                dev("spk", "Speakers (Realtek)", true),
                dev("hs80", "Headset (CORSAIR HS80)", false),
                dev("mon", "Monitor (NVIDIA HD Audio)", false),
                dev("bt", "Headphones (Bluetooth)", false),
            ],
            sessions: vec![
                session(100, "GenshinImpact.exe", "Genshin Impact", "spk", 0.8),
                session(200, "vlc.exe", "VLC media player", "spk", 0.5),
                session(300, "chrome.exe", "Google Chrome", "spk", 1.0),
                session(400, "Discord.exe", "Discord", "spk", 0.7),
                session(500, "Spotify.exe", "Spotify", "spk", 0.4),
            ],
            procs: [
                (100, "GenshinImpact.exe"),
                (200, "vlc.exe"),
                (300, "chrome.exe"),
                (400, "Discord.exe"),
                (500, "Spotify.exe"),
            ]
            .into_iter()
            .map(|(pid, exe)| ProcInfo {
                pid,
                app: AppKey::new(exe),
            })
            .collect(),
            persisted: HashMap::new(),
            log: Vec::new(),
        }
    }

    pub fn devices(&mut self) -> Result<Vec<Device>, BackendError> {
        Ok(self.devices.clone())
    }

    pub fn sessions(&mut self) -> Result<Vec<SessionInfo>, BackendError> {
        Ok(self.sessions.clone())
    }

    pub fn persisted(&mut self, pid: u32) -> Result<Option<String>, BackendError> {
        Ok(self.persisted.get(&pid).cloned())
    }

    /// Setting a route also moves the pid's sessions to that device (what Windows eventually
    /// does); `None` moves them back to the system default.
    pub fn set_app_device(
        &mut self,
        pid: u32,
        device_id: Option<&str>,
    ) -> Result<(), BackendError> {
        if !self.procs.iter().any(|p| p.pid == pid) {
            return Err(BackendError::NotFound(format!("pid {pid}")));
        }
        if let Some(id) = device_id
            && !self.devices.iter().any(|d| d.id == id && d.present)
        {
            return Err(BackendError::NotFound(id.to_string()));
        }
        self.log.push(format!("set_app_device {pid} {device_id:?}"));
        let target = match device_id {
            Some(id) => {
                self.persisted.insert(pid, id.to_string());
                Some(id.to_string())
            }
            None => {
                self.persisted.remove(&pid);
                self.devices
                    .iter()
                    .find(|d| d.is_default && d.present)
                    .map(|d| d.id.clone())
            }
        };
        if let Some(t) = target {
            for s in self.sessions.iter_mut().filter(|s| s.pid == pid) {
                s.device_id.clone_from(&t);
            }
        }
        Ok(())
    }

    pub fn set_volume(&mut self, pid: u32, volume: f32) -> Result<(), BackendError> {
        self.log.push(format!("set_volume {pid} {volume}"));
        let mut hit = false;
        for s in self.sessions.iter_mut().filter(|s| s.pid == pid) {
            s.volume = volume;
            hit = true;
        }
        if hit {
            Ok(())
        } else {
            Err(BackendError::NotFound(format!("pid {pid}")))
        }
    }

    pub fn set_mute(&mut self, pid: u32, muted: bool) -> Result<(), BackendError> {
        self.log.push(format!("set_mute {pid} {muted}"));
        let mut hit = false;
        for s in self.sessions.iter_mut().filter(|s| s.pid == pid) {
            s.muted = muted;
            hit = true;
        }
        if hit {
            Ok(())
        } else {
            Err(BackendError::NotFound(format!("pid {pid}")))
        }
    }

    pub fn set_system_default(&mut self, device_id: &str) -> Result<(), BackendError> {
        if !self.devices.iter().any(|d| d.id == device_id && d.present) {
            return Err(BackendError::NotFound(device_id.to_string()));
        }
        self.log.push(format!("set_system_default {device_id}"));
        for d in &mut self.devices {
            d.is_default = d.id == device_id;
        }
        Ok(())
    }

    pub fn clear_all_app_devices(&mut self) -> Result<(), BackendError> {
        self.log.push("clear_all_app_devices".into());
        self.persisted.clear();
        Ok(())
    }

    pub fn snapshot(&mut self) -> Result<Vec<ProcInfo>, BackendError> {
        Ok(self.procs.clone())
    }
}
