//! Process list (ToolHelp snapshot). Names only: no `OpenProcess`, so protected and anti-cheat
//! processes are listed like any other.

use soundlane_core::mock::MockSystem;
use soundlane_core::{BackendError, ProcInfo};

#[cfg(windows)]
pub(crate) mod native;
#[cfg(windows)]
pub use native::WinProcesses;

#[cfg(not(windows))]
mod unported;
#[cfg(not(windows))]
pub use unported::WinProcesses;

pub trait Processes {
    /// Every running process (pid + lower-case exe name).
    fn snapshot(&mut self) -> Result<Vec<ProcInfo>, BackendError>;
}

impl Processes for MockSystem {
    fn snapshot(&mut self) -> Result<Vec<ProcInfo>, BackendError> {
        Self::snapshot(self)
    }
}
