// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Một tham số: nhãn + giá trị (mono) + slider; chấm màu khi đã chỉnh khác gốc.

use gpui_kit::component::slider::{Slider, SliderState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

#[derive(IntoElement)]
pub struct ParamSlider {
    label: SharedString,
    value: SharedString,
    state: Entity<SliderState>,
    modified: Option<Hsla>,
}

impl ParamSlider {
    pub fn new(
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        state: &Entity<SliderState>,
    ) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            state: state.clone(),
            modified: None,
        }
    }

    /// Hiện chấm báo "đã chỉnh" với màu này.
    pub fn modified(mut self, color: Hsla) -> Self {
        self.modified = Some(color);
        self
    }
}

impl RenderOnce for ParamSlider {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(theme::S4)
            .py(theme::S4)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(theme::S8)
                            .child(div().text_role(Role::Body).child(self.label))
                            .when_some(self.modified, |d, c| {
                                d.child(div().size(theme::DOT).rounded(theme::R_FULL).bg(c))
                            }),
                    )
                    .child(div().text_role(Role::Mono).child(self.value)),
            )
            .child(Slider::new(&self.state))
    }
}
