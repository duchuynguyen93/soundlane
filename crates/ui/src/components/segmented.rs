// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Điều khiển phân đoạn (tab, chọn một trong vài).

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Role, StyledExt};

type SelectHandler = std::rc::Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Segmented {
    id: &'static str,
    options: Vec<SharedString>,
    selected: usize,
    height: Pixels,
    fill: bool,
    tint: Hsla,
    on_select: Option<SelectHandler>,
}

impl Segmented {
    pub fn new(id: &'static str, options: Vec<SharedString>, selected: usize) -> Self {
        Self {
            id,
            options,
            selected,
            height: theme::H32,
            fill: false,
            tint: theme::text(),
            on_select: None,
        }
    }

    pub fn height(mut self, h: Pixels) -> Self {
        self.height = h;
        self
    }

    /// Các đoạn giãn đều theo chiều ngang.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Màu chữ của đoạn đang chọn.
    pub fn tint(mut self, c: Hsla) -> Self {
        self.tint = c;
        self
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(std::rc::Rc::new(f));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let inner_h = self.height - theme::S4 - theme::S2;
        div()
            .id(self.id)
            .flex()
            .flex_row()
            .items_center()
            .gap(theme::S2)
            .p(theme::S2)
            .rounded(theme::R8)
            .bg(theme::surface())
            .border_1()
            .border_color(theme::line())
            .children(self.options.into_iter().enumerate().map(|(i, label)| {
                let sel = i == self.selected;
                let handler = self.on_select.clone();
                div()
                    .id((self.id, i))
                    .when(self.fill, |d| d.flex_1())
                    .h(inner_h)
                    .px(theme::S16)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::R4)
                    .text_role(Role::Body)
                    .cursor_pointer()
                    .when(sel, |d| {
                        d.bg(theme::wash_strong())
                            .text_color(self.tint)
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!sel, |d| {
                        d.text_color(theme::text_muted())
                            .hover(|s| s.bg(theme::wash()).text_color(theme::text()))
                    })
                    .when_some(handler, |d, h| {
                        d.on_click(move |_, window, cx| h(i, window, cx))
                    })
                    .child(label)
            }))
    }
}
