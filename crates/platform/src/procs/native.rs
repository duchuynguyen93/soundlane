// Snapshot loop adapted from duchuynguyen93/respawn @aa4a6d6 (MIT) `respawn-win/src/proc.rs`.

use std::collections::HashMap;

use soundlane_core::{AppKey, BackendError, ProcInfo};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

use super::Processes;

#[derive(Debug, Default)]
pub struct WinProcesses;

impl WinProcesses {
    pub fn new() -> Self {
        Self
    }
}

impl Processes for WinProcesses {
    fn snapshot(&mut self) -> Result<Vec<ProcInfo>, BackendError> {
        snapshot()
    }
}

/// Closes the handle on drop.
struct Snapshot(HANDLE);

impl Drop for Snapshot {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful `CreateToolhelp32Snapshot`, closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn exe_name(entry: &PROCESSENTRY32W) -> String {
    let len = entry
        .szExeFile
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(entry.szExeFile.len());
    String::from_utf16_lossy(&entry.szExeFile[..len])
}

pub fn snapshot() -> Result<Vec<ProcInfo>, BackendError> {
    // SAFETY: plain FFI call; the handle is owned by `Snapshot` right away.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
        .map(Snapshot)
        .map_err(|e| BackendError::failed("CreateToolhelp32Snapshot", Some(e.code().0)))?;
    let mut out = Vec::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: `entry.dwSize` is set and `snap.0` is a live snapshot handle.
    unsafe { Process32FirstW(snap.0, &mut entry) }
        .map_err(|e| BackendError::failed("Process32FirstW", Some(e.code().0)))?;
    let mut ok = true;
    while ok {
        if entry.th32ProcessID != 0 {
            out.push(ProcInfo {
                pid: entry.th32ProcessID,
                app: AppKey::new(&exe_name(&entry)),
            });
        }
        // SAFETY: same as above.
        ok = unsafe { Process32NextW(snap.0, &mut entry) }.is_ok();
    }
    Ok(out)
}

/// pid -> app key, for labelling audio sessions consistently with [`snapshot`].
pub fn name_map() -> HashMap<u32, AppKey> {
    snapshot()
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.pid, p.app))
        .collect()
}
