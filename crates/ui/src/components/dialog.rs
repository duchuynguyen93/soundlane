// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Dialog: màn che + panel, nút góc phải theo thứ tự "Huỷ, rồi hành động".
//! Esc huỷ, Enter làm. Nút hành động gọi bằng động từ cụ thể ("Xoá preset"), không "OK".

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::button::{Button, ButtonKind};
use crate::theme::{self, Role, StyledExt};

type Action = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct DialogButtons {
    cancel_label: SharedString,
    action_label: SharedString,
    kind: ButtonKind,
    action_enabled: bool,
    on_cancel: Action,
    on_action: Action,
}

impl DialogButtons {
    pub fn new(
        cancel_label: impl Into<SharedString>,
        action_label: impl Into<SharedString>,
        on_cancel: impl Fn(&mut Window, &mut App) + 'static,
        on_action: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            cancel_label: cancel_label.into(),
            action_label: action_label.into(),
            kind: ButtonKind::Primary,
            action_enabled: true,
            on_cancel: Rc::new(on_cancel),
            on_action: Rc::new(on_action),
        }
    }

    /// Hành động phá huỷ (xoá): nút đỏ.
    pub fn danger(mut self) -> Self {
        self.kind = ButtonKind::Danger;
        self
    }

    pub fn action_enabled(mut self, enabled: bool) -> Self {
        self.action_enabled = enabled;
        self
    }
}

#[derive(IntoElement)]
pub struct Dialog {
    title: SharedString,
    width: Pixels,
    focus: Option<FocusHandle>,
    buttons: DialogButtons,
    children: Vec<AnyElement>,
}

impl Dialog {
    pub fn new(title: impl Into<SharedString>, buttons: DialogButtons) -> Self {
        Self {
            title: title.into(),
            width: theme::DIALOG_W_S,
            focus: None,
            buttons,
            children: Vec::new(),
        }
    }

    pub fn wide(mut self) -> Self {
        self.width = theme::DIALOG_W_M;
        self
    }

    /// Handle để bắt phím Esc/Enter khi không có ô nhập nào đang focus.
    pub fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Dialog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let b = self.buttons;
        let (on_cancel, on_action) = (Rc::clone(&b.on_cancel), Rc::clone(&b.on_action));
        let (cancel_key, action_key, enabled) = (
            Rc::clone(&on_cancel),
            Rc::clone(&on_action),
            b.action_enabled,
        );
        let (cancel_click, action_click) = (on_cancel, on_action);
        let panel = div()
            .id("dialog-panel")
            .w(self.width)
            .p(theme::S24)
            .flex()
            .flex_col()
            .gap(theme::S16)
            .rounded(theme::R12)
            .bg(theme::overlay())
            .border_1()
            .border_color(theme::line_strong())
            .shadow(theme::elev_float())
            .when_some(self.focus, |d, f| d.track_focus(&f))
            .on_key_down(move |ev, window, cx| match ev.keystroke.key.as_str() {
                "escape" => cancel_key(window, cx),
                "enter" if enabled => action_key(window, cx),
                _ => {}
            })
            .child(div().text_role(Role::DialogTitle).child(self.title))
            .children(self.children)
            .child(
                div()
                    .mt(theme::S8)
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap(theme::S8)
                    .child(
                        Button::new("dialog-cancel", b.cancel_label)
                            .on_click(move |_, w, cx| cancel_click(w, cx)),
                    )
                    .child(
                        Button::new("dialog-action", b.action_label)
                            .kind(b.kind)
                            .disabled(!enabled)
                            .on_click(move |_, w, cx| action_click(w, cx)),
                    ),
            );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::veil().opacity(0.72))
            .child(panel)
    }
}
