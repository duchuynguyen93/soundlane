// Release builds on Windows are GUI exes: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    soundlane::run()
}
