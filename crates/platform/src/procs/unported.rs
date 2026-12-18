use soundlane_core::{BackendError, ProcInfo};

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
        Err(BackendError::Unsupported)
    }
}
