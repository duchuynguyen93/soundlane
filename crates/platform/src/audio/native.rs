// Device and session enumeration adapted from duchuynguyen93/respawn @aa4a6d6 (MIT)
// `respawn-win/src/audio.rs`.

#![allow(
    clippy::multiple_unsafe_ops_per_block,
    reason = "COM call sequences on live interfaces, one SAFETY comment per block"
)]

use std::collections::HashMap;

use soundlane_core::{AppKey, BackendError, Device, SessionInfo, same_device_id};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    AudioSessionStateExpired, DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATEMASK_ALL,
    IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::core::{HSTRING, Interface, PCWSTR};

use super::app_policy::AppPolicy;
use super::com::{Apartment, ComGuard};
use super::policy_config::PolicyConfig;
use super::{AudioSystem, PolicyProbe, Role};
use crate::procs::native::name_map;

/// `AUDCLNT_S_NO_SINGLE_PROCESS`: the session mixes several processes, so it has no pid.
const NO_SINGLE_PROCESS: i32 = 0x0889_000D;

#[derive(Debug, Default)]
pub struct WinAudio;

impl WinAudio {
    pub fn new() -> Self {
        Self
    }

    /// What `soundlane-probe selfcheck` verifies: the factory activates and `Get` answers for
    /// the given pid (the probe passes its own).
    pub fn policy_probe(&mut self, pid: u32) -> PolicyProbe {
        let _com = ComGuard::init(Apartment::Multi);
        match AppPolicy::create() {
            Ok(policy) => PolicyProbe {
                factory: Ok(()),
                get_own_pid: policy.get(pid),
            },
            Err(e) => PolicyProbe {
                factory: Err(e.clone()),
                get_own_pid: Err(e),
            },
        }
    }
}

fn com_err(what: &str, e: &windows::core::Error) -> BackendError {
    BackendError::failed(what, Some(e.code().0))
}

fn enumerator() -> Result<IMMDeviceEnumerator, BackendError> {
    // SAFETY: COM is initialised by the caller's guard.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
        .map_err(|e| com_err("MMDeviceEnumerator", &e))
}

fn device_id(dev: &IMMDevice) -> Option<String> {
    // SAFETY: the returned string is owned by us and freed with `CoTaskMemFree`.
    unsafe {
        let p = dev.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}

fn friendly_name(dev: &IMMDevice) -> Option<String> {
    // SAFETY: plain COM calls on live interfaces.
    let value = unsafe {
        let store = dev.OpenPropertyStore(STGM_READ).ok()?;
        store.GetValue(&PKEY_Device_FriendlyName).ok()?
    };
    let name = value.to_string();
    (!name.trim().is_empty()).then_some(name)
}

struct Endpoint {
    info: Device,
    raw: IMMDevice,
}

/// Render endpoints in every state; `present` = active.
fn endpoints(en: &IMMDeviceEnumerator) -> Result<Vec<Endpoint>, BackendError> {
    // SAFETY: plain COM call on a live interface.
    let list = unsafe { en.EnumAudioEndpoints(eRender, DEVICE_STATE(DEVICE_STATEMASK_ALL)) }
        .map_err(|e| com_err("EnumAudioEndpoints", &e))?;
    // SAFETY: as above.
    let count = unsafe { list.GetCount() }.unwrap_or(0);
    let default = default_id(en);
    let mut out = Vec::new();
    for i in 0..count {
        // SAFETY: `i < count`.
        let Ok(raw) = (unsafe { list.Item(i) }) else {
            continue;
        };
        let Some(id) = device_id(&raw) else {
            continue;
        };
        // SAFETY: plain COM call on a live interface.
        let present = unsafe { raw.GetState() }.is_ok_and(|s| s == DEVICE_STATE_ACTIVE);
        let name = friendly_name(&raw).unwrap_or_else(|| id.clone());
        out.push(Endpoint {
            info: Device {
                is_default: default.as_deref().is_some_and(|d| same_device_id(d, &id)),
                id,
                name,
                nickname: None,
                present,
            },
            raw,
        });
    }
    Ok(out)
}

fn default_id(en: &IMMDeviceEnumerator) -> Option<String> {
    // SAFETY: plain COM call.
    let dev = unsafe { en.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
    device_id(&dev)
}

struct SessionHandle {
    info: SessionInfo,
    volume: ISimpleAudioVolume,
}

fn display_name_of(ctl: &IAudioSessionControl2, app: &AppKey) -> String {
    // SAFETY: the returned string is owned by us and freed with `CoTaskMemFree`.
    let from_session = unsafe {
        ctl.GetDisplayName().ok().and_then(|p| {
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0.cast()));
            s
        })
    };
    match from_session {
        // `@%SystemRoot%\...` is an unresolved resource string, not a name.
        Some(s) if !s.trim().is_empty() && !s.starts_with('@') => s,
        _ => app
            .as_str()
            .strip_suffix(".exe")
            .unwrap_or(app.as_str())
            .to_string(),
    }
}

/// One session, or `None` for system sounds, multi-process sessions and anything that errors.
fn open_session(
    ctl2: &IAudioSessionControl2,
    device_id: &str,
    names: &HashMap<u32, AppKey>,
) -> Option<SessionHandle> {
    // SAFETY: plain COM calls on live interfaces; `pid` is a valid out parameter.
    unsafe {
        if ctl2.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
            return None;
        }
        let mut pid = 0u32;
        let hr = (Interface::vtable(ctl2).GetProcessId)(Interface::as_raw(ctl2), &mut pid);
        if hr.is_err() || hr.0 == NO_SINGLE_PROCESS || pid == 0 {
            return None;
        }
        // A closed session lingers until Windows reaps it; it is no longer a live stream.
        if ctl2
            .GetState()
            .is_ok_and(|st| st == AudioSessionStateExpired)
        {
            return None;
        }
        let volume: ISimpleAudioVolume = ctl2.cast().ok()?;
        // A session whose volume or mute cannot be read is skipped entirely: a made-up 1.0 would
        // look like a real volume change and be written into the remembered volumes.
        let master = volume.GetMasterVolume().ok()?;
        let muted = volume.GetMute().ok()?.as_bool();
        let app = names
            .get(&pid)
            .cloned()
            .unwrap_or_else(|| AppKey::new(&format!("pid-{pid}")));
        let info = SessionInfo {
            pid,
            label: display_name_of(ctl2, &app),
            app,
            device_id: device_id.to_string(),
            volume: master,
            muted,
        };
        Some(SessionHandle { info, volume })
    }
}

fn sessions_of(ep: &Endpoint, names: &HashMap<u32, AppKey>) -> Vec<SessionHandle> {
    // SAFETY: plain COM calls on live interfaces.
    unsafe {
        let mgr: IAudioSessionManager2 = match ep.raw.Activate(CLSCTX_ALL, None) {
            Ok(m) => m,
            Err(e) => {
                log::debug!("no session manager for {}: {e}", ep.info.name);
                return Vec::new();
            }
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            return Vec::new();
        };
        let count = list.GetCount().unwrap_or(0);
        let mut out = Vec::new();
        for i in 0..count {
            let Ok(ctl) = list.GetSession(i) else {
                continue;
            };
            let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if let Some(s) = open_session(&ctl2, &ep.info.id, names) {
                out.push(s);
            }
        }
        out
    }
}

fn all_sessions(en: &IMMDeviceEnumerator) -> Result<Vec<SessionHandle>, BackendError> {
    let names = name_map();
    Ok(endpoints(en)?
        .iter()
        .filter(|ep| ep.info.present)
        .flat_map(|ep| sessions_of(ep, &names))
        .collect())
}

impl AudioSystem for WinAudio {
    fn devices(&mut self) -> Result<Vec<Device>, BackendError> {
        let _com = ComGuard::init(Apartment::Multi);
        let en = enumerator()?;
        Ok(endpoints(&en)?.into_iter().map(|e| e.info).collect())
    }

    fn sessions(&mut self) -> Result<Vec<SessionInfo>, BackendError> {
        let _com = ComGuard::init(Apartment::Multi);
        let en = enumerator()?;
        Ok(all_sessions(&en)?.into_iter().map(|s| s.info).collect())
    }

    fn persisted(&mut self, pid: u32) -> Result<Option<String>, BackendError> {
        let _com = ComGuard::init(Apartment::Multi);
        AppPolicy::create()?.get(pid)
    }

    fn persisted_raw(&mut self, pid: u32, role: Role) -> Result<Option<String>, BackendError> {
        let _com = ComGuard::init(Apartment::Multi);
        let role = match role {
            Role::Multimedia => eMultimedia,
            Role::Console => eConsole,
        };
        AppPolicy::create()?.get_raw(pid, role)
    }

    fn set_app_device(&mut self, pid: u32, device_id: Option<&str>) -> Result<(), BackendError> {
        let _com = ComGuard::init(Apartment::Multi);
        AppPolicy::create()?.set(pid, device_id)
    }

    fn set_volume(&mut self, pid: u32, volume: f32) -> Result<(), BackendError> {
        for_pid(pid, |s| {
            // SAFETY: plain COM call; a null event context is allowed.
            unsafe {
                s.volume
                    .SetMasterVolume(volume.clamp(0.0, 1.0), std::ptr::null())
            }
        })
    }

    fn set_mute(&mut self, pid: u32, muted: bool) -> Result<(), BackendError> {
        for_pid(pid, |s| {
            // SAFETY: plain COM call; a null event context is allowed.
            unsafe { s.volume.SetMute(muted, std::ptr::null()) }
        })
    }

    fn set_system_default(&mut self, device_id: &str) -> Result<(), BackendError> {
        let _com = ComGuard::init(Apartment::Multi);
        let en = enumerator()?;
        if !endpoints(&en)?
            .iter()
            .any(|e| e.info.present && same_device_id(&e.info.id, device_id))
        {
            return Err(BackendError::NotFound(device_id.to_string()));
        }
        let policy = PolicyConfig::new().map_err(|e| com_err("IPolicyConfig", &e))?;
        let id = HSTRING::from(device_id);
        let mut failed = Vec::new();
        // Console + Multimedia, like per-app routing; Communications is left alone.
        for role in [eConsole, eMultimedia] {
            if let Err(e) = policy.set_default_endpoint(PCWSTR(id.as_ptr()), role) {
                failed.push((role.0, e));
            }
        }
        match failed.len() {
            0 => Ok(()),
            2 => Err(com_err("SetDefaultEndpoint", &failed[0].1)),
            _ => {
                log::warn!(
                    "SetDefaultEndpoint partly failed: role {}: {}",
                    failed[0].0,
                    failed[0].1
                );
                Ok(())
            }
        }
    }

    fn clear_all_app_devices(&mut self) -> Result<(), BackendError> {
        let _com = ComGuard::init(Apartment::Multi);
        AppPolicy::create()?.clear_all()
    }
}

/// Runs `f` on every session of `pid`. No session is `NotFound`; all failing is an error.
fn for_pid(
    pid: u32,
    f: impl Fn(&SessionHandle) -> windows::core::Result<()>,
) -> Result<(), BackendError> {
    let _com = ComGuard::init(Apartment::Multi);
    let en = enumerator()?;
    let hits: Vec<_> = all_sessions(&en)?
        .into_iter()
        .filter(|s| s.info.pid == pid)
        .collect();
    if hits.is_empty() {
        return Err(BackendError::NotFound(format!("pid {pid}")));
    }
    let mut ok = 0;
    let mut last_err = None;
    for s in &hits {
        match f(s) {
            Ok(()) => ok += 1,
            Err(e) => {
                log::warn!("session {} (pid {}): {e}", s.info.app, s.info.pid);
                last_err = Some(e);
            }
        }
    }
    match (ok, last_err) {
        (0, Some(e)) => Err(com_err("session volume", &e)),
        _ => Ok(()),
    }
}
