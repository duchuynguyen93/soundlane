// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Mảnh nhỏ dùng chung: icon, thanh tiến độ, ô nhập.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme;

pub type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Icon SVG theo tên (`icons/<name>.svg` trong bundle của app).
pub fn icon(name: &str, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(size)
        .flex_none()
        .text_color(color)
}

/// Thanh tiến độ mảnh, `frac` 0..1.
#[derive(IntoElement)]
pub struct Progress {
    frac: f32,
    color: Hsla,
}

impl Progress {
    pub fn new(frac: f32, color: Hsla) -> Self {
        Self { frac, color }
    }
}

impl RenderOnce for Progress {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .h(theme::BAR_H)
            .rounded(theme::R4)
            .bg(theme::surface())
            .overflow_hidden()
            .child(
                div()
                    .h_full()
                    .w(relative(self.frac.clamp(0.0, 1.0)))
                    .rounded(theme::R4)
                    .bg(self.color),
            )
    }
}

/// Ô nhập một dòng.
#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
}

impl TextField {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
        }
    }
}

impl RenderOnce for TextField {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        Input::new(&self.state)
    }
}
