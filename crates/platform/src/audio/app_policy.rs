// Vtable layout from ppolkadot/glass-mixer @045a590 (MIT) `src/audio/app_routing.rs`, which in
// turn follows EarTrumpet's `IAudioPolicyConfigFactoryVariantFor21H2`. Rewritten for render-only,
// Windows 11 only (no downlevel IID), with `Unsupported`-aware errors.
// Copyright and license text of glass-mixer: see THIRD-PARTY-NOTICES.md at the repo root.
//! Per-app output device through the hidden WinRT factory `Windows.Media.Internal.AudioPolicyConfig`.
//!
//! Windows stores the choice per app (exe), so it also applies to the app's later launches. A
//! null device id resets that app to the system default. Both `eMultimedia` and `eConsole` are
//! set, never `eCommunications` (same as EarTrumpet).

#![allow(non_snake_case, reason = "COM method names are fixed by the vtable")]

use std::ffi::c_void;

use soundlane_core::BackendError;
use windows::Win32::Media::Audio::{EDataFlow, ERole, eConsole, eMultimedia, eRender};
use windows::Win32::System::WinRT::RoGetActivationFactory;
use windows::core::{HRESULT, HSTRING, IUnknown, IUnknown_Vtbl};

use super::device_path::{pack_render, unpack};

const CLASS: &str = "Windows.Media.Internal.AudioPolicyConfig";

/// The factory interface (Windows 10 21H2 and later). It derives from `IInspectable`, whose
/// three methods are declared as placeholders because the `interface` macro cannot derive from
/// it; the next 19 are placeholders too. Placeholders are never called: they only keep the used
/// methods in their vtable slots (25, 26, 27 counting from 0, IUnknown included).
#[windows_core::interface("ab3d4648-e242-459f-b02f-541c70306324")]
pub unsafe trait IAudioPolicyConfigFactory: IUnknown {
    pub unsafe fn _GetIids(&self) -> HRESULT;
    pub unsafe fn _GetRuntimeClassName(&self) -> HRESULT;
    pub unsafe fn _GetTrustLevel(&self) -> HRESULT;
    pub unsafe fn _AddCtxVolumeChange(&self) -> HRESULT;
    pub unsafe fn _RemoveCtxVolumeChanged(&self) -> HRESULT;
    pub unsafe fn _AddRingerVibrateStateChanged(&self) -> HRESULT;
    pub unsafe fn _RemoveRingerVibrateStateChange(&self) -> HRESULT;
    pub unsafe fn _SetVolumeGroupGainForId(&self) -> HRESULT;
    pub unsafe fn _GetVolumeGroupGainForId(&self) -> HRESULT;
    pub unsafe fn _GetActiveVolumeGroupForEndpointId(&self) -> HRESULT;
    pub unsafe fn _GetVolumeGroupsForEndpoint(&self) -> HRESULT;
    pub unsafe fn _GetCurrentVolumeContext(&self) -> HRESULT;
    pub unsafe fn _SetVolumeGroupMuteForId(&self) -> HRESULT;
    pub unsafe fn _GetVolumeGroupMuteForId(&self) -> HRESULT;
    pub unsafe fn _SetRingerVibrateState(&self) -> HRESULT;
    pub unsafe fn _GetRingerVibrateState(&self) -> HRESULT;
    pub unsafe fn _SetPreferredChatApplication(&self) -> HRESULT;
    pub unsafe fn _ResetPreferredChatApplication(&self) -> HRESULT;
    pub unsafe fn _GetPreferredChatApplication(&self) -> HRESULT;
    pub unsafe fn _GetCurrentChatApplications(&self) -> HRESULT;
    pub unsafe fn _AddChatContextChanged(&self) -> HRESULT;
    pub unsafe fn _RemoveChatContextChanged(&self) -> HRESULT;
    pub unsafe fn SetPersistedDefaultAudioEndpoint(
        &self,
        process: u32,
        flow: EDataFlow,
        role: ERole,
        device: *mut c_void,
    ) -> HRESULT;
    pub unsafe fn GetPersistedDefaultAudioEndpoint(
        &self,
        process: u32,
        flow: EDataFlow,
        role: ERole,
        device: *mut *mut c_void,
    ) -> HRESULT;
    pub unsafe fn ClearAllPersistedApplicationDefaultEndpoints(&self) -> HRESULT;
}

fn failed(what: &str, hr: HRESULT) -> BackendError {
    BackendError::failed(what, Some(hr.0))
}

/// Name of a role in error messages.
fn role_name(role: ERole) -> &'static str {
    if role == eMultimedia {
        "eMultimedia"
    } else if role == eConsole {
        "eConsole"
    } else {
        "role?"
    }
}

/// A live factory. Lives and dies inside one audio call on one thread (COM must be initialised).
pub struct AppPolicy(IAudioPolicyConfigFactory);

impl AppPolicy {
    pub fn create() -> Result<Self, BackendError> {
        let class = HSTRING::from(CLASS);
        // SAFETY: COM/WinRT is initialised by the caller's guard; `class` outlives the call.
        unsafe { RoGetActivationFactory::<IAudioPolicyConfigFactory>(&class) }
            .map(Self)
            .map_err(|e| failed("RoGetActivationFactory(AudioPolicyConfig)", e.code()))
    }

    /// Sets (`Some`) or resets (`None`) the device of the app owning `pid`.
    pub fn set(&self, pid: u32, device_id: Option<&str>) -> Result<(), BackendError> {
        let device = device_id.map(|id| HSTRING::from(pack_render(id)));
        for role in [eMultimedia, eConsole] {
            let raw: *mut c_void = match &device {
                // SAFETY: HSTRING is a transparent wrapper of its handle pointer; this copies the
                // handle without taking ownership, `device` keeps it alive past the call.
                Some(h) => unsafe { std::mem::transmute_copy::<HSTRING, *mut c_void>(h) },
                None => std::ptr::null_mut(),
            };
            // SAFETY: `raw` is null or a live HSTRING handle; the vtable layout is declared above.
            let hr = unsafe {
                self.0
                    .SetPersistedDefaultAudioEndpoint(pid, eRender, role, raw)
            };
            if hr.is_err() {
                return Err(failed(
                    &format!("SetPersistedDefaultAudioEndpoint({})", role_name(role)),
                    hr,
                ));
            }
        }
        Ok(())
    }

    /// The device `pid` is routed to; `None` = system default.
    pub fn get(&self, pid: u32) -> Result<Option<String>, BackendError> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: `raw` is a valid out pointer.
        let hr = unsafe {
            self.0
                .GetPersistedDefaultAudioEndpoint(pid, eRender, eMultimedia, &mut raw)
        };
        if hr.is_err() {
            return Err(failed("GetPersistedDefaultAudioEndpoint", hr));
        }
        if raw.is_null() {
            return Ok(None);
        }
        // SAFETY: the factory returned an owned HSTRING handle; taking it over releases it on drop.
        let value = unsafe { std::mem::transmute::<*mut c_void, HSTRING>(raw) };
        Ok(unpack(&value.to_string_lossy()))
    }

    /// What `get` reads for one role, as Windows returned it: no unpacking, no normalising.
    /// `None` = null/empty handle (system default). For diagnostics (the probe).
    pub fn get_raw(&self, pid: u32, role: ERole) -> Result<Option<String>, BackendError> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: `raw` is a valid out pointer.
        let hr = unsafe {
            self.0
                .GetPersistedDefaultAudioEndpoint(pid, eRender, role, &mut raw)
        };
        if hr.is_err() {
            return Err(failed(
                &format!("GetPersistedDefaultAudioEndpoint({})", role_name(role)),
                hr,
            ));
        }
        if raw.is_null() {
            return Ok(None);
        }
        // SAFETY: the factory returned an owned HSTRING handle; taking it over releases it on drop.
        let value = unsafe { std::mem::transmute::<*mut c_void, HSTRING>(raw) };
        Ok(Some(value.to_string_lossy()))
    }

    pub fn clear_all(&self) -> Result<(), BackendError> {
        // SAFETY: no arguments.
        let hr = unsafe { self.0.ClearAllPersistedApplicationDefaultEndpoints() };
        if hr.is_err() {
            return Err(failed("ClearAllPersistedApplicationDefaultEndpoints", hr));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vtable_puts_the_used_methods_after_iinspectable_and_19_others() {
        // IUnknown (3) + IInspectable (3) + 19 placeholders = slot 25.
        let size = std::mem::size_of::<usize>();
        let set = std::mem::offset_of!(
            IAudioPolicyConfigFactory_Vtbl,
            SetPersistedDefaultAudioEndpoint
        );
        let get = std::mem::offset_of!(
            IAudioPolicyConfigFactory_Vtbl,
            GetPersistedDefaultAudioEndpoint
        );
        let clear = std::mem::offset_of!(
            IAudioPolicyConfigFactory_Vtbl,
            ClearAllPersistedApplicationDefaultEndpoints
        );
        assert_eq!((set / size, get / size, clear / size), (25, 26, 27));
    }
}
