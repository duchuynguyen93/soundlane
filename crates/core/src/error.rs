//! Error shared by every audio backend (real Windows one, unported stub, mock).

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BackendError {
    /// This OS has no implementation (non-Windows builds).
    #[error("unsupported on this OS")]
    Unsupported,
    /// A device, process or session that was asked for does not exist (any more).
    #[error("not found: {0}")]
    NotFound(String),
    /// A system call failed. `hresult` is the raw HRESULT when there is one.
    #[error("{what} failed{}", hresult.map(|h| format!(" (HRESULT 0x{:08X})", h as u32)).unwrap_or_default())]
    Failed { what: String, hresult: Option<i32> },
}

impl BackendError {
    pub fn failed(what: impl Into<String>, hresult: Option<i32>) -> Self {
        Self::Failed {
            what: what.into(),
            hresult,
        }
    }
}
