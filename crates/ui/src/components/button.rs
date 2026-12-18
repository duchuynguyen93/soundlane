// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Nút: Primary (san hô), Clear (xanh), Secondary, Ghost, Danger.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;

use super::parts::{Handler, icon};
use crate::theme::{self, Role, StyledExt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Clear,
    Secondary,
    Ghost,
    Danger,
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    kind: ButtonKind,
    icon: Option<SharedString>,
    height: Pixels,
    disabled: bool,
    tooltip: Option<SharedString>,
    on_click: Option<Handler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: ButtonKind::Secondary,
            icon: None,
            height: theme::H30,
            disabled: false,
            tooltip: None,
            on_click: None,
        }
    }

    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        self.icon = Some(name.into());
        self
    }

    pub fn height(mut self, h: Pixels) -> Self {
        self.height = h;
        self
    }

    pub fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }

    /// Chú thích hiện khi rê chuột vào (kể cả khi nút đang mờ, để giải thích vì sao).
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

/// (nền, hover, pressed, chữ, viền)
fn palette(kind: ButtonKind) -> (Hsla, Hsla, Hsla, Hsla, Hsla) {
    use ButtonKind::{Clear, Danger, Ghost, Primary, Secondary};
    match kind {
        Primary => (
            theme::signal(),
            theme::accent_hover(),
            theme::accent_pressed(),
            theme::on_signal(),
            theme::signal(),
        ),
        Clear => (
            theme::clear(),
            theme::clear_hover(),
            theme::clear_pressed(),
            theme::on_clear(),
            theme::clear(),
        ),
        Danger => (
            theme::danger(),
            theme::danger_hover(),
            theme::danger_pressed(),
            theme::on_signal(),
            theme::danger(),
        ),
        Secondary => (
            theme::surface(),
            theme::wash_strong(),
            theme::line(),
            theme::text(),
            theme::line_strong(),
        ),
        Ghost => (
            theme::card(),
            theme::wash(),
            theme::wash_strong(),
            theme::text_muted(),
            theme::card(),
        ),
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (bg, hover, pressed, fg, border) = palette(self.kind);
        let (bg, fg, border) = if self.disabled {
            (
                theme::fill_disabled(),
                theme::text_disabled(),
                theme::fill_disabled(),
            )
        } else {
            (bg, fg, border)
        };
        let radius = if self.height <= theme::H24 {
            theme::R4
        } else {
            theme::R8
        };
        let enabled = !self.disabled;
        let mut el = div()
            .id(self.id)
            .h(self.height)
            .px(theme::S12)
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(theme::S8)
            .flex_none()
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(fg)
            .when(enabled, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
            });
        if let (Some(handler), true) = (self.on_click, enabled) {
            el = el.on_click(handler);
        }
        el.when_some(self.tooltip, |d, text| {
            d.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        })
        .when_some(self.icon, |d, name| d.child(icon(&name, theme::ICON_S, fg)))
        .child(
            div()
                .text_role(Role::Body)
                .text_color(fg)
                .font_weight(FontWeight::MEDIUM)
                .child(self.label),
        )
    }
}
