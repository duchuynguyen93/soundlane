// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Danh sách chọn một (kiểu radio) cho thiết bị và chế độ.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::parts::icon;
use crate::theme::{self, Role, StyledExt};

type ToggleHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Ngôi sao "yêu thích" ở mép phải một dòng: sáng + số thứ tự khi đã chọn.
pub struct StarToggle {
    on: bool,
    rank: Option<usize>,
    on_toggle: ToggleHandler,
}

impl StarToggle {
    /// `rank`: số thứ tự hiện cạnh sao khi `on` (bắt đầu từ 1).
    pub fn new(
        on: bool,
        rank: Option<usize>,
        on_toggle: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            on,
            rank,
            on_toggle: Rc::new(on_toggle),
        }
    }
}

pub struct RadioOption {
    pub label: SharedString,
    pub hint: Option<SharedString>,
    pub star: Option<StarToggle>,
}

impl RadioOption {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            hint: None,
            star: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn star(mut self, star: StarToggle) -> Self {
        self.star = Some(star);
        self
    }
}

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct RadioList {
    id: &'static str,
    options: Vec<RadioOption>,
    selected: Option<usize>,
    tint: Hsla,
    on_select: Option<SelectHandler>,
}

impl RadioList {
    pub fn new(id: &'static str, options: Vec<RadioOption>, selected: Option<usize>) -> Self {
        Self {
            id,
            options,
            selected,
            tint: theme::signal(),
            on_select: None,
        }
    }

    pub fn tint(mut self, c: Hsla) -> Self {
        self.tint = c;
        self
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for RadioList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .w_full()
            .flex()
            .flex_col()
            .gap(theme::S2)
            .children(self.options.into_iter().enumerate().map(|(i, opt)| {
                let sel = self.selected == Some(i);
                let handler = self.on_select.clone();
                div()
                    .id((self.id, i))
                    .w_full()
                    .min_h(theme::H32)
                    .px(theme::S12)
                    .py(theme::S4)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme::S12)
                    .rounded(theme::R8)
                    .cursor_pointer()
                    .when(sel, |d| d.bg(theme::wash_strong()))
                    .when(!sel, |d| d.hover(|s| s.bg(theme::wash())))
                    .when_some(handler, |d, h| d.on_click(move |_, w, cx| h(i, w, cx)))
                    .child(
                        div()
                            .size(theme::RADIO)
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(theme::R_FULL)
                            .border_1()
                            .border_color(if sel { self.tint } else { theme::line_strong() })
                            .when(sel, |d| {
                                d.child(div().size(theme::DOT).rounded(theme::R_FULL).bg(self.tint))
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_role(Role::Body).child(opt.label))
                            .when_some(opt.hint, |d, h| {
                                d.child(div().text_role(Role::Caption).child(h))
                            }),
                    )
                    .when_some(opt.star, |d, star| {
                        let toggle = star.on_toggle;
                        let color = if star.on {
                            theme::signal()
                        } else {
                            theme::text_subtle()
                        };
                        d.child(
                            div()
                                .id((self.id, 1000 + i))
                                .h(theme::H24)
                                .px(theme::S4)
                                .flex_none()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(theme::S2)
                                .rounded(theme::R4)
                                .hover(|s| s.bg(theme::wash_strong()))
                                // Chặn mouse-down để dòng cha không coi đây là cú bấm chọn preset.
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, w, cx| toggle(w, cx))
                                .when_some(star.rank.filter(|_| star.on), |d, n| {
                                    d.child(
                                        div()
                                            .text_role(Role::Mono)
                                            .text_color(theme::signal())
                                            .child(n.to_string()),
                                    )
                                })
                                .child(icon(
                                    if star.on { "star-fill" } else { "star" },
                                    theme::ICON_S,
                                    color,
                                )),
                        )
                    })
            }))
    }
}
