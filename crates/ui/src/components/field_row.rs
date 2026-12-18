// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Hàng cài đặt: nhãn (+ chú thích) bên trái, điều khiển bất kỳ bên phải.

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

#[derive(IntoElement)]
pub struct FieldRow {
    label: SharedString,
    hint: Option<SharedString>,
    control: AnyElement,
}

impl FieldRow {
    pub fn new(label: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self {
            label: label.into(),
            hint: None,
            control: control.into_any_element(),
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl RenderOnce for FieldRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(theme::S16)
            .min_h(theme::H32)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_role(Role::Body).child(self.label))
                    .when_some(self.hint, |d, h| {
                        d.child(div().text_role(Role::Caption).child(h))
                    }),
            )
            .child(div().flex_none().child(self.control))
    }
}
