// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Bản thật (Windows/macOS) trên crate `global-hotkey`. Phải tạo trên luồng chính, nơi GPUI đang
//! chạy vòng lặp message; sự kiện đi qua channel của crate, app đọc bằng [`Hotkeys::poll`].

use std::collections::HashMap;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use super::{Chord, HotkeyError, Key};

pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    /// Đã đăng ký: id của OS → (tag của app, phím).
    active: HashMap<u32, (usize, HotKey)>,
}

fn code_of(key: Key) -> Code {
    match key {
        Key::Letter(c) => match c {
            'A' => Code::KeyA,
            'B' => Code::KeyB,
            'C' => Code::KeyC,
            'D' => Code::KeyD,
            'E' => Code::KeyE,
            'F' => Code::KeyF,
            'G' => Code::KeyG,
            'H' => Code::KeyH,
            'I' => Code::KeyI,
            'J' => Code::KeyJ,
            'K' => Code::KeyK,
            'L' => Code::KeyL,
            'M' => Code::KeyM,
            'N' => Code::KeyN,
            'O' => Code::KeyO,
            'P' => Code::KeyP,
            'Q' => Code::KeyQ,
            'R' => Code::KeyR,
            'S' => Code::KeyS,
            'T' => Code::KeyT,
            'U' => Code::KeyU,
            'V' => Code::KeyV,
            'W' => Code::KeyW,
            'X' => Code::KeyX,
            'Y' => Code::KeyY,
            _ => Code::KeyZ,
        },
        Key::Digit(d) => match d {
            0 => Code::Digit0,
            1 => Code::Digit1,
            2 => Code::Digit2,
            3 => Code::Digit3,
            4 => Code::Digit4,
            5 => Code::Digit5,
            6 => Code::Digit6,
            7 => Code::Digit7,
            8 => Code::Digit8,
            _ => Code::Digit9,
        },
        Key::F(k) => match k {
            1 => Code::F1,
            2 => Code::F2,
            3 => Code::F3,
            4 => Code::F4,
            5 => Code::F5,
            6 => Code::F6,
            7 => Code::F7,
            8 => Code::F8,
            9 => Code::F9,
            10 => Code::F10,
            11 => Code::F11,
            _ => Code::F12,
        },
        Key::Space => Code::Space,
        Key::Enter => Code::Enter,
        Key::Tab => Code::Tab,
        Key::Insert => Code::Insert,
        Key::Delete => Code::Delete,
        Key::Home => Code::Home,
        Key::End => Code::End,
        Key::PageUp => Code::PageUp,
        Key::PageDown => Code::PageDown,
        Key::Up => Code::ArrowUp,
        Key::Down => Code::ArrowDown,
        Key::Left => Code::ArrowLeft,
        Key::Right => Code::ArrowRight,
    }
}

fn hotkey_of(chord: Chord) -> HotKey {
    let m = chord.mods;
    let mut mods = Modifiers::empty();
    mods.set(Modifiers::CONTROL, m.ctrl);
    mods.set(Modifiers::ALT, m.alt);
    mods.set(Modifiers::SHIFT, m.shift);
    mods.set(Modifiers::META, m.meta);
    HotKey::new(Some(mods), code_of(chord.key))
}

impl Hotkeys {
    pub fn new() -> Result<Self, HotkeyError> {
        let manager = GlobalHotKeyManager::new().map_err(|e| HotkeyError::Other(e.to_string()))?;
        Ok(Self {
            manager,
            active: HashMap::new(),
        })
    }

    /// Thay toàn bộ đăng ký bằng `bindings` (tag của app, chord). Kết quả theo thứ tự đầu vào;
    /// hai chord trùng nhau trong danh sách thì cái sau báo [`HotkeyError::InUse`]. Danh sách rỗng
    /// = gỡ hết (khi đang ghi tổ hợp mới, để OS không nuốt phím).
    pub fn set(&mut self, bindings: &[(usize, Chord)]) -> Vec<(usize, Result<(), HotkeyError>)> {
        for (_, (_, hk)) in self.active.drain() {
            if let Err(e) = self.manager.unregister(hk) {
                log::warn!("không gỡ được phím tắt: {e}");
            }
        }
        bindings
            .iter()
            .map(|&(tag, chord)| {
                let hk = hotkey_of(chord);
                let result = if self.active.contains_key(&hk.id()) {
                    Err(HotkeyError::InUse)
                } else {
                    match self.manager.register(hk) {
                        Ok(()) => {
                            self.active.insert(hk.id(), (tag, hk));
                            Ok(())
                        }
                        Err(global_hotkey::Error::AlreadyRegistered(_)) => Err(HotkeyError::InUse),
                        Err(e) => {
                            log::warn!("không đăng ký được phím tắt {chord}: {e}");
                            // Windows báo trùng với app khác bằng lỗi hệ thống chung; coi là "đang dùng".
                            Err(HotkeyError::InUse)
                        }
                    }
                };
                (tag, result)
            })
            .collect()
    }

    /// Tag của các phím vừa được nhấn xuống (bỏ sự kiện nhả).
    pub fn poll(&self) -> Vec<usize> {
        let mut out = Vec::new();
        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state == HotKeyState::Pressed
                && let Some((tag, _)) = self.active.get(&ev.id)
            {
                out.push(*tag);
            }
        }
        out
    }
}
