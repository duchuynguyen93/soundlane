//! soundlane-core: model + pure rule engine + store + mock backend.
//!
//! No OS calls, no GPUI. Everything that touches Windows lives in `soundlane-platform`.

pub mod error;
pub mod mock;
pub mod model;
pub mod plan;
pub mod resolve;
pub mod store;

pub use error::BackendError;
pub use model::{
    Action, AppKey, Config, Device, DeviceRef, Persisted, ProcInfo, Rule, Runtime, Scene,
    SessionInfo, Settings, TemporaryRoute, normalize_device_id, same_device_id,
};
pub use plan::{Plan, merge_sessions, plan};
pub use resolve::resolve;
pub use store::{Store, StoreError};
