//! In-memory audio world for tests, demo mode and non-Windows builds. The method set mirrors the
//! `AudioSystem` and `Processes` traits of `soundlane-platform`, which implements them for this
//! type.

use std::collections::{HashMap, HashSet};

use crate::error::BackendError;
use crate::model::{AppKey, Device, ProcInfo, SessionInfo, same_device_id};

fn injected(what: &str) -> BackendError {
    BackendError::failed(format!("{what} (injected)"), Some(0x8000_4005_u32 as i32))
}

#[derive(Clone, Debug, Default)]
pub struct MockSystem {
    pub devices: Vec<Device>,
    pub sessions: Vec<SessionInfo>,
    pub procs: Vec<ProcInfo>,
    /// pid -> persisted device id. Missing = not set. Used when `per_exe` is false.
    pub persisted: HashMap<u32, String>,
    /// Persist routes per exe instead of per pid (what Windows is believed to do, gate G0): a Set
    /// for one pid then applies to every process of the exe, now and later.
    pub per_exe: bool,
    /// exe -> persisted device id. Used when `per_exe` is true.
    pub persisted_exe: HashMap<AppKey, String>,
    /// Pids whose `persisted` (Get) fails.
    pub fail_get: HashSet<u32>,
    /// Pids whose `set_app_device` fails.
    pub fail_set: HashSet<u32>,
    /// Pids whose `set_volume` fails.
    pub fail_set_volume: HashSet<u32>,
    /// `set_system_default` fails.
    pub fail_system_default: bool,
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
            per_exe: false,
            persisted_exe: HashMap::new(),
            fail_get: HashSet::new(),
            fail_set: HashSet::new(),
            fail_set_volume: HashSet::new(),
            fail_system_default: false,
            log: Vec::new(),
        }
    }

    fn app_of(&self, pid: u32) -> Option<AppKey> {
        self.procs
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| p.app.clone())
    }

    pub fn devices(&mut self) -> Result<Vec<Device>, BackendError> {
        Ok(self.devices.clone())
    }

    pub fn sessions(&mut self) -> Result<Vec<SessionInfo>, BackendError> {
        Ok(self.sessions.clone())
    }

    pub fn persisted(&mut self, pid: u32) -> Result<Option<String>, BackendError> {
        if self.fail_get.contains(&pid) {
            return Err(injected("persisted"));
        }
        if self.per_exe {
            return Ok(self
                .app_of(pid)
                .and_then(|app| self.persisted_exe.get(&app).cloned()));
        }
        Ok(self.persisted.get(&pid).cloned())
    }

    /// Setting a route also moves the pid's sessions to that device (what Windows eventually
    /// does); `None` moves them back to the system default.
    pub fn set_app_device(
        &mut self,
        pid: u32,
        device_id: Option<&str>,
    ) -> Result<(), BackendError> {
        let Some(app) = self.app_of(pid) else {
            return Err(BackendError::NotFound(format!("pid {pid}")));
        };
        if self.fail_set.contains(&pid) {
            return Err(injected("set_app_device"));
        }
        if let Some(id) = device_id
            && !self
                .devices
                .iter()
                .any(|d| same_device_id(&d.id, id) && d.present)
        {
            return Err(BackendError::NotFound(id.to_string()));
        }
        self.log.push(format!("set_app_device {pid} {device_id:?}"));
        let target = match device_id {
            Some(id) => Some(id.to_string()),
            None => self
                .devices
                .iter()
                .find(|d| d.is_default && d.present)
                .map(|d| d.id.clone()),
        };
        // Pids whose live sessions follow the new route.
        let moved: Vec<u32> = if self.per_exe {
            match device_id {
                Some(id) => self.persisted_exe.insert(app.clone(), id.to_string()),
                None => self.persisted_exe.remove(&app),
            };
            self.procs
                .iter()
                .filter(|p| p.app == app)
                .map(|p| p.pid)
                .collect()
        } else {
            match device_id {
                Some(id) => self.persisted.insert(pid, id.to_string()),
                None => self.persisted.remove(&pid),
            };
            vec![pid]
        };
        if let Some(t) = target {
            for s in self.sessions.iter_mut().filter(|s| moved.contains(&s.pid)) {
                s.device_id.clone_from(&t);
            }
        }
        Ok(())
    }

    pub fn set_volume(&mut self, pid: u32, volume: f32) -> Result<(), BackendError> {
        if self.fail_set_volume.contains(&pid) {
            return Err(injected("set_volume"));
        }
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
        if self.fail_system_default {
            return Err(injected("set_system_default"));
        }
        if !self
            .devices
            .iter()
            .any(|d| same_device_id(&d.id, device_id) && d.present)
        {
            return Err(BackendError::NotFound(device_id.to_string()));
        }
        self.log.push(format!("set_system_default {device_id}"));
        for d in &mut self.devices {
            d.is_default = same_device_id(&d.id, device_id);
        }
        Ok(())
    }

    pub fn clear_all_app_devices(&mut self) -> Result<(), BackendError> {
        self.log.push("clear_all_app_devices".into());
        self.persisted.clear();
        self.persisted_exe.clear();
        Ok(())
    }

    pub fn snapshot(&mut self) -> Result<Vec<ProcInfo>, BackendError> {
        Ok(self.procs.clone())
    }
}
