//! Data model (plan section 3).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// Lower-case exe file name, e.g. `genshinimpact.exe`. Always normalised, so it can be compared
/// and used as a map key directly.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct AppKey(String);

impl AppKey {
    pub fn new(exe: &str) -> Self {
        Self(exe.trim().to_lowercase())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for AppKey {
    fn from(s: String) -> Self {
        Self::new(&s)
    }
}

impl From<AppKey> for String {
    fn from(k: AppKey) -> Self {
        k.0
    }
}

impl std::fmt::Display for AppKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// MMDevice id + the name at the time it was saved (Bluetooth re-pairing changes ids).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRef {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub nickname: Option<String>,
    pub present: bool,
    pub is_default: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub app: AppKey,
    pub label: String,
    /// Priority order: first one that resolves wins.
    pub devices: Vec<DeviceRef>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub hotkey: Option<String>,
    /// Replace the base rule of the same app (an override with `enabled == false` removes it).
    pub overrides: Vec<Rule>,
    pub system_default: Option<DeviceRef>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub autostart: bool,
    pub flyout_hotkey: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            theme: "system".into(),
            autostart: false,
            flyout_hotkey: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub rules: Vec<Rule>,
    pub scenes: Vec<Scene>,
    pub active_scene: Option<String>,
    /// The system default device from before a scene changed it: given back when no scene with a
    /// `system_default` is active any more. On disk, so a restart does not lose it.
    pub default_before_scene: Option<DeviceRef>,
    pub volumes: BTreeMap<AppKey, f32>,
    pub remember_volume: bool,
    /// Apps Soundlane has set a route for: it is responsible for undoing them.
    pub owned: BTreeSet<AppKey>,
    /// Device id -> user nickname.
    pub nicknames: BTreeMap<String, String>,
    pub settings: Settings,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            rules: Vec::new(),
            scenes: Vec::new(),
            active_scene: None,
            default_before_scene: None,
            volumes: BTreeMap::new(),
            remember_volume: true,
            owned: BTreeSet::new(),
            nicknames: BTreeMap::new(),
            settings: Settings::default(),
        }
    }
}

/// "Only this time" route of one app. Windows stores routes per exe, so the route belongs to the
/// app; `pids` are the processes it was made for and only decide when it expires.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemporaryRoute {
    pub device: DeviceRef,
    /// While any of these pids is alive (as a process of the same app) every live pid of the app
    /// targets `device`; when none is left the route expires.
    pub pids: BTreeSet<u32>,
}

/// What `GetPersistedDefaultAudioEndpoint` said about a pid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Persisted {
    /// The query failed or was not made: nothing is known, so nothing is done for this pid.
    Unknown,
    /// Routed to the system default.
    Default,
    /// Routed to this device (id as returned by Windows).
    Device(String),
}

/// State that is never written to disk.
#[derive(Clone, Debug, Default)]
pub struct Runtime {
    /// "Only this time" routes, by app.
    pub temporary: BTreeMap<AppKey, TemporaryRoute>,
    /// (pid, device id) sessions already seen.
    pub seen_sessions: HashSet<(u32, String)>,
    pub last_volume: HashMap<(u32, String), f32>,
    /// Scene whose `system_default` has been applied already (so it is applied once per activation).
    pub scene_default_applied: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcInfo {
    pub pid: u32,
    pub app: AppKey,
}

/// Device ids are compared case-insensitively: Windows hands the same endpoint back in different
/// spellings (the device-interface path is upper case, the enumerator is not).
pub fn normalize_device_id(id: &str) -> String {
    id.trim().to_lowercase()
}

pub fn same_device_id(a: &str, b: &str) -> bool {
    normalize_device_id(a) == normalize_device_id(b)
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionInfo {
    pub pid: u32,
    pub app: AppKey,
    pub label: String,
    pub device_id: String,
    pub volume: f32,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// `None` = back to the system default device.
    SetAppDevice {
        pid: u32,
        device_id: Option<String>,
    },
    SetVolume {
        pid: u32,
        volume: f32,
    },
    SetSystemDefault {
        device_id: String,
    },
}
