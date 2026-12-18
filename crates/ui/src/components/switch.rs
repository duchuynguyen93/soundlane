// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Công tắc bật/tắt (bọc gpui-component) và hàng nhãn + công tắc.

use gpui_kit::component::switch::Switch as InnerSwitch;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

type ChangeHandler = Box<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    color: Hsla,
    on_change: Option<ChangeHandler>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            id: id.into(),
            checked,
            color: theme::signal(),
            on_change: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = color;
        self
    }

    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut s = InnerSwitch::new(self.id)
            .checked(self.checked)
            .color(self.color);
        if let Some(f) = self.on_change {
            s = s.on_change(move |v, w, cx| f(*v, w, cx));
        }
        s
    }
}

/// Nhãn (+ chú thích) bên trái, công tắc bên phải.
#[derive(IntoElement)]
pub struct SwitchRow {
    label: SharedString,
    hint: Option<SharedString>,
    switch: Switch,
}

impl SwitchRow {
    pub fn new(label: impl Into<SharedString>, switch: Switch) -> Self {
        Self {
            label: label.into(),
            hint: None,
            switch,
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl RenderOnce for SwitchRow {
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
            .child(self.switch)
    }
}
