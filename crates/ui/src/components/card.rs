// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Thẻ: tiêu đề nhỏ (card heading) + nội dung.

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

#[derive(IntoElement)]
pub struct Card {
    title: Option<SharedString>,
    trailing: Option<AnyElement>,
    tint: Option<Hsla>,
    children: Vec<AnyElement>,
}

impl Card {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: Some(title.into()),
            trailing: None,
            tint: None,
            children: Vec::new(),
        }
    }

    pub fn untitled() -> Self {
        Self {
            title: None,
            trailing: None,
            tint: None,
            children: Vec::new(),
        }
    }

    /// Phần tử ở mép phải của tiêu đề (chip, nút nhỏ).
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }

    /// Viền trên có màu (nhóm Clear Mic dùng xanh).
    pub fn tint(mut self, color: Hsla) -> Self {
        self.tint = Some(color);
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .p(theme::S16)
            .flex()
            .flex_col()
            .gap(theme::S8)
            .rounded(theme::R8)
            .bg(theme::card())
            .border_1()
            .border_color(self.tint.unwrap_or_else(theme::line))
            .when(self.title.is_some(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .min_h(theme::H24)
                        .child(div().text_role(Role::CardHeading).children(self.title))
                        .children(self.trailing),
                )
            })
            .children(self.children)
    }
}
