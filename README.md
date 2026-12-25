# Soundlane

Route each app's audio to its own output device on Windows 11: Genshin Impact to the speakers,
VLC to the headphones. Rules with a priority list, scenes with hotkeys and a tray mixer are planned
(see `docs/plans/v1.md`).

Status: **M0** (foundation + probe). Nothing here is a usable app yet.

It uses the hidden WinRT factory `Windows.Media.Internal.AudioPolicyConfig` (the same mechanism as the
Windows "Volume mixer" and EarTrumpet). No DLL injection, no process memory access.

## Layout

- `crates/core` pure model, rule engine (`resolve`, `plan`), JSON store, mock backend
- `crates/platform` Windows calls behind traits (`AudioSystem`, `Processes`), tray, hotkey, autostart
- `crates/ui` GPUI theme and components
- `crates/app` the `soundlane` binary and `examples/flyout_spike.rs`
- `crates/probe` `soundlane-probe`, a Windows CLI to verify the routing mechanism on a real PC

## Probe

```
soundlane-probe list
soundlane-probe route <exe> <device-name-substring-or-exact-id>
soundlane-probe reset <exe>
soundlane-probe reset-all [--yes]   # asks y/N first
soundlane-probe selfcheck
soundlane-probe watch
```

Every command also writes `soundlane-probe-<date>-<time>-<ms>-<command>.txt` next to the exe (its path is the first line printed).

## Build

Rust 1.99.1 (see `rust-toolchain.toml`). `cargo test --workspace`.

## License

MIT. Parts are copied from the author's other MIT projects (Timbre, Respawn); each file says where from.
Third-party licenses (glass-mixer, com-policy-config, Inter, Lucide) are reproduced in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
