//! Tray flyout (M0 spike): a borderless, always-on-top GPUI window anchored to the bottom-right
//! of the work area of the display under the cursor. It closes when it loses focus or on Esc; a
//! tray click opens a fresh one (so it always lands on the display the cursor is on).
//!
//! GPUI on Windows has no "hide window", so closing and re-creating is the dependable way.
//! `WindowKind::PopUp` gives `WS_EX_TOOLWINDOW | WS_EX_TOPMOST` with no frame, which is exactly
//! the popup we want (no taskbar button, above other windows).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use gpui_kit::prelude::*;
use gpui_kit::*;
use soundlane_platform::cursor;
use soundlane_ui::theme::{self, Role, StyledExt};

pub const FLYOUT_W: f32 = 360.0;
pub const FLYOUT_H: f32 = 240.0;
/// Gap between the flyout and the edges of the work area.
const MARGIN: f32 = 12.0;
/// A tray click this soon after a blur-close is the click that caused the blur: swallow it so
/// the flyout toggles instead of flickering shut-then-open.
const REOPEN_GUARD_MS: u64 = 350;

static EPOCH: OnceLock<Instant> = OnceLock::new();
/// Milliseconds since `EPOCH` of the last blur/Esc close, plus one (0 = never).
static LAST_CLOSED_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn mark_closed() {
    LAST_CLOSED_MS.store(now_ms() + 1, Ordering::Relaxed);
}

fn closed_just_now() -> bool {
    let last = LAST_CLOSED_MS.load(Ordering::Relaxed);
    last != 0 && now_ms() + 1 - last < REOPEN_GUARD_MS
}

/// Where to put a flyout of `size`: the display under the cursor (primary when unknown), bottom
/// right corner of its work area.
fn placement(cx: &App, size: Size<Pixels>) -> (Option<DisplayId>, Bounds<Pixels>) {
    let wanted = cursor::monitor_under_cursor();
    let display = wanted
        .and_then(|id| cx.displays().into_iter().find(|d| u64::from(d.id()) == id))
        .or_else(|| cx.primary_display());
    let Some(display) = display else {
        return (None, Bounds::new(point(px(100.), px(100.)), size));
    };
    let area = display.visible_bounds();
    let origin = point(
        area.origin.x + area.size.width - size.width - px(MARGIN),
        area.origin.y + area.size.height - size.height - px(MARGIN),
    );
    (Some(display.id()), Bounds::new(origin, size))
}

pub struct Flyout {
    handle: Option<AnyWindowHandle>,
}

impl Flyout {
    pub fn new() -> Self {
        Self { handle: None }
    }

    fn is_open(&self, cx: &App) -> bool {
        self.handle
            .is_some_and(|h| cx.windows().iter().any(|w| w.window_id() == h.window_id()))
    }

    /// Tray click: show the flyout, or close it when it is already up.
    pub fn toggle(&mut self, cx: &mut App) {
        if self.is_open(cx) {
            if let Some(h) = self.handle.take() {
                let _ = h.update(cx, |_, window, _| window.remove_window());
            }
            return;
        }
        if closed_just_now() {
            return;
        }
        self.open(cx);
    }

    fn open(&mut self, cx: &mut App) {
        let size = size(px(FLYOUT_W), px(FLYOUT_H));
        let (display_id, bounds) = placement(cx, size);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            focus: true,
            show: true,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            display_id,
            ..Default::default()
        };
        let info = format!(
            "display {:?}  origin ({:.0}, {:.0})",
            display_id.map(u64::from),
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y)
        );
        match gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| FlyoutView::new(info, window, cx))
        }) {
            Ok((handle, _)) => self.handle = Some(handle),
            Err(e) => log::error!("cannot open flyout: {e}"),
        }
    }
}

impl Default for Flyout {
    fn default() -> Self {
        Self::new()
    }
}

struct FlyoutView {
    focus: FocusHandle,
    info: String,
    _blur: Subscription,
}

impl FlyoutView {
    fn new(info: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Lost focus (clicked elsewhere, Alt+Tab...) => close.
        let blur = cx.observe_window_activation(window, |_, window, _| {
            if !window.is_window_active() {
                mark_closed();
                window.remove_window();
            }
        });
        Self {
            focus,
            info,
            _blur: blur,
        }
    }
}

impl Render for FlyoutView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("flyout")
            .size_full()
            .p(theme::S16)
            .flex()
            .flex_col()
            .gap(theme::S8)
            .bg(theme::overlay())
            .border_1()
            .border_color(theme::line_strong())
            .rounded(theme::R12)
            .track_focus(&self.focus)
            .on_key_down(|ev, window, _| {
                if ev.keystroke.key == "escape" {
                    mark_closed();
                    window.remove_window();
                }
            })
            .child(
                div()
                    .text_role(Role::DialogTitle)
                    .child("Soundlane flyout (M0 spike)"),
            )
            .child(
                div()
                    .text_role(Role::Body)
                    .child("Esc or click outside closes it."),
            )
            .child(div().text_role(Role::Mono).child(self.info.clone()))
    }
}
