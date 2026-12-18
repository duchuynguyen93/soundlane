// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Hàng "nhãn + ô phím tắt": bấm ô để bắt đầu ghi tổ hợp, nút x để xoá. Chỉ vẽ; việc bắt phím
//! và lưu do app làm.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::parts::icon;
use crate::theme::{self, Role, StyledExt};

type Action = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyFieldState {
    Idle,
    /// Đang chờ người dùng bấm tổ hợp.
    Capturing,
}

#[derive(IntoElement)]
pub struct HotkeyField {
    id: ElementId,
    label: SharedString,
    /// Chữ trong ô khi không ghi ("Ctrl+Alt+V"); rỗng = chưa gán.
    value: SharedString,
    placeholder: SharedString,
    capturing_text: SharedString,
    state: HotkeyFieldState,
    warning: Option<SharedString>,
    on_click: Option<Action>,
    on_clear: Option<Action>,
}

impl HotkeyField {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            placeholder: SharedString::default(),
            capturing_text: SharedString::default(),
            state: HotkeyFieldState::Idle,
            warning: None,
            on_click: None,
            on_clear: None,
        }
    }

    /// Chữ khi chưa gán và chữ khi đang ghi ("Bấm tổ hợp phím…").
    pub fn texts(
        mut self,
        placeholder: impl Into<SharedString>,
        capturing: impl Into<SharedString>,
    ) -> Self {
        self.placeholder = placeholder.into();
        self.capturing_text = capturing.into();
        self
    }

    pub fn state(mut self, state: HotkeyFieldState) -> Self {
        self.state = state;
        self
    }

    /// Cảnh báo (vd phím bị app khác giữ) hiện dưới nhãn, màu cảnh báo.
    pub fn warning(mut self, text: Option<impl Into<SharedString>>) -> Self {
        self.warning = text.map(Into::into);
        self
    }

    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn on_clear(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for HotkeyField {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let capturing = self.state == HotkeyFieldState::Capturing;
        let assigned = !self.value.is_empty();
        let (text, color) = if capturing {
            (self.capturing_text, theme::signal())
        } else if assigned {
            (self.value, theme::text())
        } else {
            (self.placeholder, theme::text_subtle())
        };
        let border = if capturing {
            theme::signal()
        } else if self.warning.is_some() {
            theme::warn()
        } else {
            theme::line_strong()
        };
        let clear_id = ElementId::from((self.id.clone(), "clear"));
        let on_click = self.on_click;
        let on_clear = self.on_clear;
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
                    .when_some(self.warning, |d, w| {
                        d.child(
                            div()
                                .text_role(Role::Caption)
                                .text_color(theme::warn())
                                .child(w),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme::S4)
                    .child(
                        div()
                            .id(self.id)
                            .h(theme::H30)
                            .min_w(theme::HOTKEY_FIELD_W)
                            .px(theme::S12)
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(theme::R8)
                            .border_1()
                            .border_color(border)
                            .bg(theme::surface())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::wash_strong()))
                            .when_some(on_click, |d, f| d.on_click(move |_, w, cx| f(w, cx)))
                            .child(div().text_role(Role::Mono).text_color(color).child(text)),
                    )
                    .child(
                        div()
                            .id(clear_id)
                            .size(theme::H24)
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(theme::R4)
                            .when(assigned && !capturing, |d| {
                                d.cursor_pointer()
                                    .hover(|s| s.bg(theme::wash_strong()))
                                    .when_some(on_clear, |d, f| {
                                        d.on_click(move |_, w, cx| f(w, cx))
                                    })
                                    .child(icon("x", theme::ICON_S, theme::text_muted()))
                            }),
                    ),
            )
    }
}
