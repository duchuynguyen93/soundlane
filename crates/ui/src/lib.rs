// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! soundlane-ui: design system của Soundlane (token theo vai trò + component dùng chung).
//!
//! Luật: mọi màu / cỡ chữ / bo góc / khoảng cách nằm ở [`theme`]; component là `RenderOnce`
//! nhận input tường minh và không đọc state của app. Thiếu kiểu thì thêm variant ở đây,
//! đừng vẽ lại trong `soundlane`.

#![recursion_limit = "256"]

pub mod components;
pub mod theme;

pub use components::*;
