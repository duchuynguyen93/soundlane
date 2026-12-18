// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Component dùng chung. Mỗi cái là `RenderOnce` nhận input tường minh, không đọc state app.

mod banner;
mod button;
mod card;
mod dialog;
mod field_row;
mod hotkey_field;
mod meter;
mod param_slider;
mod parts;
mod radio_list;
mod segmented;
mod switch;

pub use banner::{Banner, BannerKind, Chip, ChipKind};
pub use button::{Button, ButtonKind};
pub use card::Card;
pub use dialog::{Dialog, DialogButtons};
pub use field_row::FieldRow;
pub use hotkey_field::{HotkeyField, HotkeyFieldState};
pub use meter::{Meter, db_from_peak};
pub use param_slider::ParamSlider;
pub use parts::{Handler, Progress, TextField, icon};
pub use radio_list::{RadioList, RadioOption, StarToggle};
pub use segmented::Segmented;
pub use switch::{Switch, SwitchRow};
