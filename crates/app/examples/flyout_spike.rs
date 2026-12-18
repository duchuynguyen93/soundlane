//! M0 spike: borderless always-on-top flyout anchored bottom-right on the display under the
//! cursor; hides on focus loss or Esc; a tray click shows it again.
//! `cargo run -p soundlane-app --example flyout_spike`

fn main() -> std::process::ExitCode {
    soundlane::run_flyout_spike()
}
