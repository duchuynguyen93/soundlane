//! soundlane: the GPUI app. `main.rs` only calls [`run`], so examples can share this code.
#![recursion_limit = "512"]

mod assets;
pub mod flyout;
mod logging;

use std::process::ExitCode;
use std::time::Duration;

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::*;
use soundlane_platform::tray::{Tray, TrayEvent, TrayLabels};
use soundlane_ui::theme::{self, Role, StyledExt};

pub const APP_NAME: &str = "Soundlane";

fn load_fonts(cx: &mut App) {
    for (name, bytes) in assets::FONTS {
        if let Err(e) = cx
            .text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(bytes)])
        {
            log::warn!("cannot load font {name}: {e}");
        }
    }
}

fn tray_labels() -> TrayLabels {
    TrayLabels {
        tooltip: APP_NAME.into(),
        open: "Open Soundlane".into(),
        quit: "Quit".into(),
    }
}

/// Common start-up: logging, GPUI app with explicit quit, theme, fonts, assets.
fn start(on_ready: impl FnOnce(&mut App) + 'static) {
    gpui_kit::application()
        .with_assets(assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            gpui_kit::init(cx);
            load_fonts(cx);
            theme::apply(
                cx,
                match cx.window_appearance() {
                    WindowAppearance::Dark | WindowAppearance::VibrantDark => theme::Scheme::Dark,
                    _ => theme::Scheme::Light,
                },
            );
            on_ready(cx);
        });
}

/// Polls the tray every 50 ms on the main thread and drives the flyout. `Open` toggles the
/// flyout, `Quit` ends the app.
fn serve_tray(cx: &mut App, mut flyout: flyout::Flyout, open_first: bool) {
    let tray = match Tray::new(assets::TRAY_ICON_PNG, &tray_labels()) {
        Ok(t) => Some(t),
        Err(e) => {
            log::warn!("no tray icon: {e}");
            None
        }
    };
    if open_first {
        flyout.toggle(cx);
    }
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            let quit = cx.update(|cx| {
                let events = tray.as_ref().map(Tray::poll).unwrap_or_default();
                for ev in events {
                    match ev {
                        TrayEvent::Open => flyout.toggle(cx),
                        TrayEvent::Quit => {
                            cx.quit();
                            return true;
                        }
                    }
                }
                false
            });
            if quit {
                break;
            }
        }
    })
    .detach();
}

/// The flyout spike: tray icon + flyout. Used by `examples/flyout_spike.rs`.
pub fn run_flyout_spike() -> ExitCode {
    logging::init();
    log::info!("flyout spike starting");
    start(|cx| serve_tray(cx, flyout::Flyout::new(), true));
    ExitCode::SUCCESS
}

struct MainView;

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::frame())
            .child(
                TitleBar::new()
                    .h(theme::TITLE_BAR_H)
                    .bg(theme::frame())
                    .border_color(theme::line())
                    .child(div().ml(theme::S12).text_role(Role::Body).child(APP_NAME)),
            )
            .child(
                div().flex_1().flex().items_center().justify_center().child(
                    div()
                        .text_role(Role::PageTitle)
                        .child("Soundlane \u{2014} M0"),
                ),
            )
    }
}

/// The app. M0: a placeholder window plus the tray flyout.
pub fn run() -> ExitCode {
    logging::init();
    log::info!("Soundlane {} starting", env!("CARGO_PKG_VERSION"));
    start(|cx| {
        let bounds = Bounds::centered(None, size(px(720.), px(480.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(480.), px(320.))),
            ..TitleBar::window_options()
        };
        if let Err(e) = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| MainView)) {
            log::error!("cannot open window: {e}");
            cx.quit();
            return;
        }
        cx.on_window_closed(|cx, _| {
            // Only the main window and the flyout exist; the tray keeps the app alive in M1.
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        serve_tray(cx, flyout::Flyout::new(), false);
        cx.activate(true);
    });
    ExitCode::SUCCESS
}
