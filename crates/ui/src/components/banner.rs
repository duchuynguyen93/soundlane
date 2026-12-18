// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Banner thông báo (có icon + hành động tuỳ chọn) và chip trạng thái nhỏ.

use gpui_kit::prelude::*;
use gpui_kit::*;

use super::button::{Button, ButtonKind};
use super::parts::{Handler, icon};
use crate::theme::{self, Role, StyledExt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerKind {
    Info,
    Warn,
    Danger,
    Clear,
}

impl BannerKind {
    fn colors(self) -> (Hsla, Hsla, &'static str) {
        match self {
            Self::Info => (theme::surface(), theme::text_muted(), "info"),
            Self::Warn => (theme::warn_wash(), theme::warn(), "triangle-alert"),
            Self::Danger => (theme::danger_wash(), theme::danger(), "triangle-alert"),
            Self::Clear => (theme::clear_wash(), theme::clear(), "info"),
        }
    }
}

#[derive(IntoElement)]
pub struct Banner {
    kind: BannerKind,
    text: SharedString,
    action: Option<(SharedString, Handler)>,
    /// Nút thứ hai cạnh nút chính (vd "Bỏ qua bản này").
    action2: Option<(SharedString, Handler)>,
    dismiss: Option<Handler>,
}

impl Banner {
    pub fn new(kind: BannerKind, text: impl Into<SharedString>) -> Self {
        Self {
            kind,
            text: text.into(),
            action: None,
            action2: None,
            dismiss: None,
        }
    }

    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Box::new(f)));
        self
    }

    pub fn action2(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action2 = Some((label.into(), Box::new(f)));
        self
    }

    pub fn dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.dismiss = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Banner {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (bg, fg, glyph) = self.kind.colors();
        let border = if self.kind == BannerKind::Info {
            theme::line()
        } else {
            fg
        };
        div()
            .w_full()
            .px(theme::S12)
            .py(theme::S8)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme::S12)
            .rounded(theme::R8)
            .bg(bg)
            .border_1()
            .border_color(border)
            .child(icon(glyph, theme::ICON_M, fg))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_role(Role::Body)
                    .child(self.text),
            )
            .when_some(self.action, |d, (label, f)| {
                d.child(
                    Button::new("banner-action", label)
                        .kind(ButtonKind::Secondary)
                        .height(theme::H26)
                        .on_click(f),
                )
            })
            .when_some(self.action2, |d, (label, f)| {
                d.child(
                    Button::new("banner-action2", label)
                        .kind(ButtonKind::Ghost)
                        .height(theme::H26)
                        .on_click(f),
                )
            })
            .when_some(self.dismiss, |d, f| {
                d.child(
                    div()
                        .id("banner-dismiss")
                        .size(theme::H24)
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::R4)
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::wash_strong()))
                        .on_click(f)
                        .child(icon("x", theme::ICON_S, theme::text_muted())),
                )
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipKind {
    Neutral,
    Signal,
    Clear,
    Warn,
    Danger,
}

#[derive(IntoElement)]
pub struct Chip {
    text: SharedString,
    kind: ChipKind,
    mono: bool,
}

impl Chip {
    pub fn new(kind: ChipKind, text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            kind,
            mono: false,
        }
    }

    /// Chữ đơn cách (số liệu).
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (bg, fg) = match self.kind {
            ChipKind::Neutral => (theme::surface(), theme::text_muted()),
            ChipKind::Signal => (theme::signal_wash(), theme::signal()),
            ChipKind::Clear => (theme::clear_wash(), theme::clear()),
            ChipKind::Warn => (theme::warn_wash(), theme::warn()),
            ChipKind::Danger => (theme::danger_wash(), theme::danger()),
        };
        div()
            .h(theme::H24)
            .px(theme::S8)
            .flex()
            .items_center()
            .flex_none()
            .rounded(theme::R4)
            .bg(bg)
            .text_role(if self.mono { Role::Mono } else { Role::Caption })
            .text_color(fg)
            .child(self.text)
    }
}
