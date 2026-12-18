// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Phím tắt toàn cục. [`Chord`] là kiểu trung lập (parse/format, không phụ thuộc OS) để app lưu
//! thành chuỗi "Ctrl+Alt+V"; [`Hotkeys`] đăng ký chord với hệ điều hành (Windows/macOS thật, OS khác
//! là bản đứng thế trả [`HotkeyError::Unsupported`]).

use std::fmt;

#[cfg(any(windows, target_os = "macos"))]
mod native;
#[cfg(any(windows, target_os = "macos"))]
pub use native::Hotkeys;

#[cfg(not(any(windows, target_os = "macos")))]
mod unported;
#[cfg(not(any(windows, target_os = "macos")))]
pub use unported::Hotkeys;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum HotkeyError {
    /// Tổ hợp đang được app khác (hoặc chính Soundlane ở mục khác) giữ.
    #[error("tổ hợp phím đã có chương trình khác dùng")]
    InUse,
    #[error("hệ điều hành này chưa hỗ trợ phím tắt toàn cục")]
    Unsupported,
    #[error("{0}")]
    Other(String),
}

/// Phím bổ trợ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Win (Windows) / Cmd (macOS).
    pub meta: bool,
}

impl Mods {
    pub fn any(self) -> bool {
        self.ctrl || self.alt || self.shift || self.meta
    }

    /// "Ctrl+Alt" (chỉ phím bổ trợ); chuỗi rỗng hoặc có phím khác → `None`.
    pub fn parse(s: &str) -> Option<Self> {
        let mut mods = Self::default();
        for part in s.split('+') {
            match part.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "option" | "opt" => mods.alt = true,
                "shift" => mods.shift = true,
                "win" | "cmd" | "command" | "super" | "meta" => mods.meta = true,
                _ => return None,
            }
        }
        mods.any().then_some(mods)
    }
}

impl fmt::Display for Mods {
    /// Thứ tự cố định Ctrl, Alt, Shift, Win, nối bằng "+".
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.meta, "Win"),
        ];
        let mut first = true;
        for (on, name) in names {
            if on {
                if !first {
                    f.write_str("+")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        Ok(())
    }
}

/// Phím chính. Chỉ gồm những phím không sinh ký tự khi gõ thường.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// `A`..=`Z`.
    Letter(char),
    /// 0..=9 (hàng phím trên).
    Digit(u8),
    /// F1..=F12.
    F(u8),
    Space,
    Enter,
    Tab,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
}

impl Key {
    /// Nhận cả tên chuẩn ("V", "F5", "PageUp") lẫn tên phím của GPUI ("v", "f5", "pageup").
    pub fn from_name(name: &str) -> Option<Self> {
        let n = name.trim().to_ascii_lowercase();
        let mut chars = n.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if c.is_ascii_lowercase() => {
                return Some(Self::Letter(c.to_ascii_uppercase()));
            }
            (Some(c), None) if c.is_ascii_digit() => {
                return Some(Self::Digit(c as u8 - b'0'));
            }
            _ => {}
        }
        if let Some(rest) = n.strip_prefix('f')
            && let Ok(k) = rest.parse::<u8>()
        {
            return (1..=12).contains(&k).then_some(Self::F(k));
        }
        Some(match n.as_str() {
            "space" => Self::Space,
            "enter" | "return" => Self::Enter,
            "tab" => Self::Tab,
            "insert" => Self::Insert,
            "delete" | "del" => Self::Delete,
            "home" => Self::Home,
            "end" => Self::End,
            "pageup" => Self::PageUp,
            "pagedown" => Self::PageDown,
            "up" => Self::Up,
            "down" => Self::Down,
            "left" => Self::Left,
            "right" => Self::Right,
            _ => return None,
        })
    }

    /// Phím này sinh ký tự khi gõ (chữ, số, cách): Shift một mình không đủ làm tổ hợp.
    fn types_text(self) -> bool {
        matches!(self, Self::Letter(_) | Self::Digit(_) | Self::Space)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Letter(c) => write!(f, "{c}"),
            Self::Digit(d) => write!(f, "{d}"),
            Self::F(k) => write!(f, "F{k}"),
            Self::Space => f.write_str("Space"),
            Self::Enter => f.write_str("Enter"),
            Self::Tab => f.write_str("Tab"),
            Self::Insert => f.write_str("Insert"),
            Self::Delete => f.write_str("Delete"),
            Self::Home => f.write_str("Home"),
            Self::End => f.write_str("End"),
            Self::PageUp => f.write_str("PageUp"),
            Self::PageDown => f.write_str("PageDown"),
            Self::Up => f.write_str("Up"),
            Self::Down => f.write_str("Down"),
            Self::Left => f.write_str("Left"),
            Self::Right => f.write_str("Right"),
        }
    }
}

/// Một tổ hợp phím: ít nhất một phím bổ trợ + một phím chính.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub mods: Mods,
    pub key: Key,
}

impl Chord {
    /// `None` khi thiếu phím bổ trợ, hoặc chỉ có Shift với phím sinh ký tự (sẽ chặn việc gõ chữ).
    pub fn new(mods: Mods, key: Key) -> Option<Self> {
        if !mods.any() {
            return None;
        }
        if mods.shift && !mods.ctrl && !mods.alt && !mods.meta && key.types_text() {
            return None;
        }
        Some(Self { mods, key })
    }

    /// "Ctrl+Alt+V", không phân biệt hoa thường; chấp nhận Cmd/Win/Super/Meta, Control, Option.
    pub fn parse(s: &str) -> Option<Self> {
        let mut mods = Mods::default();
        let mut key = None;
        for part in s.split('+') {
            match part.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "option" | "opt" => mods.alt = true,
                "shift" => mods.shift = true,
                "win" | "cmd" | "command" | "super" | "meta" => mods.meta = true,
                other => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(Key::from_name(other)?);
                }
            }
        }
        Self::new(mods, key?)
    }
}

impl fmt::Display for Chord {
    /// Thứ tự cố định Ctrl, Alt, Shift, Win rồi phím chính: parse(format(x)) == x.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}+{}", self.mods, self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_default_chords() {
        let c = Chord::parse("Ctrl+Alt+V").unwrap();
        assert!(c.mods.ctrl && c.mods.alt && !c.mods.shift && !c.mods.meta);
        assert_eq!(c.key, Key::Letter('V'));
        assert_eq!(c.to_string(), "Ctrl+Alt+V");
        assert_eq!(Chord::parse("ctrl + alt + 7").unwrap().key, Key::Digit(7));
    }

    #[test]
    fn roundtrip_every_key_kind() {
        let m = Mods {
            ctrl: true,
            alt: true,
            shift: true,
            meta: true,
        };
        let mut keys = vec![
            Key::Space,
            Key::Enter,
            Key::Tab,
            Key::Insert,
            Key::Delete,
            Key::Home,
            Key::End,
            Key::PageUp,
            Key::PageDown,
            Key::Up,
            Key::Down,
            Key::Left,
            Key::Right,
        ];
        keys.extend(('A'..='Z').map(Key::Letter));
        keys.extend((0..=9).map(Key::Digit));
        keys.extend((1..=12).map(Key::F));
        for k in keys {
            let c = Chord::new(m, k).unwrap();
            assert_eq!(Chord::parse(&c.to_string()), Some(c), "{c}");
        }
    }

    #[test]
    fn aliases_and_gpui_key_names() {
        let c = Chord::parse("Cmd+Option+PageUp").unwrap();
        assert!(c.mods.meta && c.mods.alt);
        assert_eq!(c.key, Key::PageUp);
        assert_eq!(Key::from_name("pagedown"), Some(Key::PageDown));
        assert_eq!(Key::from_name("f12"), Some(Key::F(12)));
        assert_eq!(Key::from_name("f13"), None);
        assert_eq!(Key::from_name("shift"), None);
    }

    #[test]
    fn mods_parse_and_format() {
        let m = Mods::parse("alt+Ctrl").unwrap();
        assert_eq!(m.to_string(), "Ctrl+Alt");
        assert_eq!(Mods::parse(""), None);
        assert_eq!(Mods::parse("Ctrl+V"), None);
    }

    #[test]
    fn rejects_invalid() {
        assert_eq!(Chord::parse(""), None);
        assert_eq!(Chord::parse("V"), None, "thiếu phím bổ trợ");
        assert_eq!(Chord::parse("Ctrl+Alt"), None, "thiếu phím chính");
        assert_eq!(Chord::parse("Ctrl+A+B"), None, "hai phím chính");
        assert_eq!(Chord::parse("Ctrl+Banana"), None);
        assert_eq!(
            Chord::parse("Shift+V"),
            None,
            "Shift một mình chặn việc gõ chữ"
        );
        assert!(Chord::parse("Shift+F5").is_some());
        assert!(Chord::parse("Ctrl+Shift+V").is_some());
    }
}
