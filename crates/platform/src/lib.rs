//! soundlane-platform: every call into the operating system. No GPUI.
//!
//! The app goes through the facades here. Windows-only parts sit behind `cfg(windows)`; other
//! systems get an `unported` stand-in that returns `BackendError::Unsupported` or does nothing.
//! Tray and hotkeys also have a real macOS implementation so the app can be developed on a Mac.

pub mod audio;
pub mod autostart;
pub mod cursor;
pub mod hotkey;
pub mod instance;
pub mod main_window;
pub mod paths;
pub mod procs;
pub mod sysinfo;
pub mod tray;

pub use audio::{AudioSystem, PolicyProbe, Role, WinAudio};
pub use procs::{Processes, WinProcesses};
