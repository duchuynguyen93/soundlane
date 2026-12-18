// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Token thiết kế, đặt theo VAI TRÒ chứ không theo giá trị. Đây là nơi duy nhất được viết
//! màu hex, cỡ chữ, bo góc, khoảng cách. Xem docs/design.md.
//!
//! Hai palette: tối ("phòng thu ban đêm") và sáng, chọn bằng [`set_scheme`]. Trạng thái
//! hover/pressed/disabled là MÀU đặc, không phải opacity.

use gpui_kit::{BoxShadow, Hsla, Pixels, SharedString, Styled, point, px, rgb};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

/// Tên family chữ chính (đóng gói trong app).
pub const FONT: &str = "Inter";
/// Chữ số liệu: font đơn cách có sẵn trên từng hệ điều hành.
pub const FONT_MONO: &str = if cfg!(target_os = "windows") {
    "Cascadia Mono"
} else {
    "Menlo"
};

/// Bảng màu đang dùng. Mỗi token có đủ hai giá trị (tối, sáng) nên thiếu một bên là lỗi biên dịch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Dark,
    Light,
}

static SCHEME: AtomicU8 = AtomicU8::new(0);

/// Palette hiện hành (đọc ở mọi lần vẽ).
pub fn scheme() -> Scheme {
    if SCHEME.load(Ordering::Relaxed) == 1 {
        Scheme::Light
    } else {
        Scheme::Dark
    }
}

macro_rules! colors {
    ($($(#[$doc:meta])* $name:ident = $dark:literal / $light:literal),* $(,)?) => {
        $(
            $(#[$doc])*
            pub fn $name() -> Hsla {
                match scheme() {
                    Scheme::Dark => rgb($dark).into(),
                    Scheme::Light => rgb($light).into(),
                }
            }
        )*

        /// (tên token, giá trị tối, giá trị sáng) của mọi màu, để test tương phản.
        pub const PALETTE: &[(&str, u32, u32)] = &[$((stringify!($name), $dark, $light),)*];
    };
}

colors! {
    // Bề mặt, từ sâu đến nổi.
    /// Nền cửa sổ + thanh tiêu đề.
    frame = 0x0E0F12 / 0xE8EAEE,
    /// Nền vùng nội dung.
    paper = 0x121317 / 0xF2F3F6,
    /// Thẻ / panel.
    card = 0x16181D / 0xFFFFFF,
    /// Control nền (ô nhập, rãnh slider, mục chọn).
    surface = 0x1D2026 / 0xE4E7EC,
    /// Dialog, popover.
    overlay = 0x1F2229 / 0xFFFFFF,
    /// Màn che sau dialog (đặc, pha sẵn với paper).
    veil = 0x07080A / 0x20232A,

    // Viền.
    line = 0x262A31 / 0xD5D9E0,
    line_strong = 0x363B45 / 0xB4BAC4,

    // Chữ.
    text = 0xECEDEF / 0x16181D,
    text_muted = 0x8B909A / 0x4F5560,
    text_subtle = 0x80858F / 0x5C626E,
    text_disabled = 0x4A4E57 / 0x9CA2AC,

    // Giọng nói: san hô (bản sáng đậm hơn để chữ/icon san hô đủ tương phản trên nền sáng).
    signal = 0xFF6B4A / 0xB53219,
    on_signal = 0x1A0B07 / 0xFFFFFF,
    accent_hover = 0xFF7F63 / 0xC23C1C,
    accent_pressed = 0xE85A3B / 0x9A2C13,
    /// Nền dịu của vùng san hô (chip, hàng đang chọn).
    signal_wash = 0x2A1A16 / 0xFCE9E3,

    // Clear Mic: xanh lam.
    clear = 0x5CC8F5 / 0x0A6A93,
    on_clear = 0x06202B / 0xFFFFFF,
    clear_wash = 0x14232C / 0xDDF0F9,

    clear_hover = 0x7AD4F7 / 0x0B76A3,
    clear_pressed = 0x45B4E0 / 0x08587A,

    danger = 0xF2605A / 0xC62828,
    danger_hover = 0xF77A75 / 0xD23A3A,
    danger_pressed = 0xDB4B45 / 0xA81E1E,
    danger_wash = 0x2C1818 / 0xFCE6E4,
    /// Mức tốt (đồng hồ, trạng thái).
    ok = 0x4FD18B / 0x15774A,
    /// Mức sắp quá (đồng hồ, cảnh báo).
    warn = 0xF2C14E / 0x8A5200,
    warn_wash = 0x2A2414 / 0xFBEFD3,

    // Trạng thái của control (màu, không phải opacity).
    /// Hover.
    wash = 0x1D2026 / 0xEEF0F4,
    /// Pressed / đang bật.
    wash_strong = 0x272B33 / 0xDCE0E7,
    fill_disabled = 0x1A1C21 / 0xEDEFF3,
}

// Khoảng cách: bội của 4.
pub const S4: Pixels = px(4.);
pub const S8: Pixels = px(8.);
pub const S12: Pixels = px(12.);
pub const S16: Pixels = px(16.);
pub const S20: Pixels = px(20.);
pub const S24: Pixels = px(24.);
pub const S32: Pixels = px(32.);
pub const S2: Pixels = px(2.);

// Chiều cao control.
pub const H24: Pixels = px(24.);
pub const H26: Pixels = px(26.);
pub const H30: Pixels = px(30.);
pub const H32: Pixels = px(32.);
/// Nút chủ đạo duy nhất (bật/tắt đổi giọng).
pub const H_HERO: Pixels = px(44.);

// Bán kính: control ≤24 → 4; control 26–32, hàng, thẻ → 8; nổi (dialog, menu) → 12.
pub const R4: Pixels = px(4.);
pub const R8: Pixels = px(8.);
pub const R12: Pixels = px(12.);
pub const R_FULL: Pixels = px(999.);

pub const LINE_W: Pixels = px(1.);

// Hình học nhỏ của component.
pub const DOT: Pixels = px(6.);
pub const ICON_S: Pixels = px(14.);
pub const ICON_M: Pixels = px(16.);
pub const ICON_L: Pixels = px(20.);
pub const BAR_H: Pixels = px(8.);
pub const HOLD_W: Pixels = px(2.);
pub const RADIO: Pixels = px(16.);
pub const DIALOG_W_S: Pixels = px(420.);
pub const DIALOG_W_M: Pixels = px(520.);
/// Rộng tối thiểu ô phím tắt.
pub const HOTKEY_FIELD_W: Pixels = px(168.);
/// Dải dB của đồng hồ mức: từ MIN_DB (đáy) đến 0 dBFS.
pub const METER_MIN_DB: f32 = -60.0;

/// Chiều cao thanh tiêu đề tuỳ biến.
pub const TITLE_BAR_H: Pixels = px(40.);

/// Motion: switch, chuyển trạng thái nhỏ.
pub const FAST: Duration = Duration::from_millis(120);
/// Motion: dialog, flyout, toast.
pub const BASE: Duration = Duration::from_millis(180);

/// Vai trò chữ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// 24 semibold.
    PageTitle,
    /// 15 semibold.
    DialogTitle,
    /// 13 semibold, muted.
    CardHeading,
    /// 14.
    Body,
    /// 12, muted.
    Caption,
    /// 12 đơn cách (số liệu).
    Mono,
}

/// `.text_role(Role::Body)` đặt cỡ + độ đậm + màu + font cho một phần tử.
pub trait StyledExt: Styled + Sized {
    fn text_role(self, role: Role) -> Self {
        use gpui_kit::FontWeight;
        match role {
            Role::PageTitle => self
                .text_size(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text()),
            Role::DialogTitle => self
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text()),
            Role::CardHeading => self
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text_muted()),
            Role::Body => self.text_size(px(14.)).text_color(text()),
            Role::Caption => self.text_size(px(12.)).text_color(text_muted()),
            Role::Mono => self
                .text_size(px(12.))
                .font_family(SharedString::from(FONT_MONO))
                .text_color(text_muted()),
        }
    }
}

impl<T: Styled + Sized> StyledExt for T {}

/// Bóng của bề mặt nổi (dialog).
pub fn elev_float() -> Vec<BoxShadow> {
    let alpha = match scheme() {
        Scheme::Dark => 0.55,
        Scheme::Light => 0.28,
    };
    vec![BoxShadow {
        color: Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: alpha,
        },
        offset: point(px(0.), px(16.)),
        blur_radius: px(48.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// Ánh sáng nhẹ quanh nút chủ đạo khi đang bật.
pub fn glow(color: Hsla) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: Hsla { a: 0.35, ..color },
        offset: point(px(0.), px(0.)),
        blur_radius: px(24.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// Màu đồng hồ mức theo dB: xanh → vàng → đỏ.
pub fn meter_color(db: f32) -> Hsla {
    if db >= -3.0 {
        danger()
    } else if db >= -12.0 {
        warn()
    } else {
        ok()
    }
}

/// Chọn palette rồi ánh xạ theme của gpui-component (slider, switch, tooltip...) sang token ở trên.
/// Gọi lại mỗi khi đổi sáng/tối; view nào `notify` sau đó sẽ vẽ bằng màu mới.
pub fn apply(cx: &mut gpui_kit::App, scheme: Scheme) {
    use gpui_kit::component::theme::{Theme, ThemeMode};

    SCHEME.store(u8::from(scheme == Scheme::Light), Ordering::Relaxed);
    Theme::change(
        match scheme {
            Scheme::Dark => ThemeMode::Dark,
            Scheme::Light => ThemeMode::Light,
        },
        None,
        cx,
    );
    Theme::update(cx, |t| {
        t.background = frame();
        t.foreground = text();
        t.muted_foreground = text_subtle();
        t.border = line();
        t.input = line();
        t.popover = overlay();
        t.popover_foreground = text();
        t.secondary = wash_strong();
        t.muted = wash_strong();
        t.primary = signal();
        t.ring = signal();
        t.font_family = FONT.into();
        t.tokens.switch = wash_strong().into();
        t.tokens.switch_thumb = text().into();
        t.tokens.slider_bar = signal().into();
        t.tokens.slider_thumb = text().into();
    });
}

/// Đổi màu phần đã kéo của mọi slider (mỗi tab một màu: san hô cho giọng, xanh cho Clear Mic).
pub fn tint_sliders(cx: &mut gpui_kit::App, color: Hsla) {
    use gpui_kit::component::theme::Theme;
    Theme::update(cx, |t| {
        t.primary = color;
        t.tokens.slider_bar = color.into();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(c: u32) -> f64 {
        let v = f64::from(c) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(hex: u32) -> f64 {
        0.2126 * channel(hex >> 16 & 255)
            + 0.7152 * channel(hex >> 8 & 255)
            + 0.0722 * channel(hex & 255)
    }

    /// Tỉ lệ tương phản WCAG 2.x giữa hai màu.
    fn contrast(a: u32, b: u32) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    fn hex(name: &str, light: bool) -> u32 {
        let (_, d, l) = PALETTE.iter().find(|(n, _, _)| *n == name).expect(name);
        if light { *l } else { *d }
    }

    /// (chữ, nền, ngưỡng) của các cặp chữ thật sự gặp trong giao diện.
    fn pairs() -> Vec<(&'static str, &'static str, f64)> {
        let mut v = Vec::new();
        for bg in [
            "frame",
            "paper",
            "card",
            "surface",
            "overlay",
            "wash",
            "wash_strong",
        ] {
            v.push(("text", bg, 4.5));
            // Chữ phụ trên màu "đang nhấn" chỉ thoáng qua (nút ghost bị giữ chuột).
            if bg != "wash_strong" {
                v.push(("text_muted", bg, 4.5));
            }
        }
        for bg in ["frame", "paper", "card"] {
            v.push(("text_subtle", bg, 4.5));
        }
        for fg_bg in [
            ("on_signal", "signal"),
            ("on_signal", "accent_hover"),
            ("on_signal", "accent_pressed"),
            ("on_signal", "danger"),
            ("on_signal", "danger_hover"),
            ("on_signal", "danger_pressed"),
            ("on_clear", "clear"),
            ("on_clear", "clear_hover"),
            ("on_clear", "clear_pressed"),
            ("signal", "card"),
            ("signal", "paper"),
            ("signal", "signal_wash"),
            ("signal", "wash_strong"),
            ("clear", "card"),
            ("clear", "paper"),
            ("clear", "clear_wash"),
            ("clear", "wash_strong"),
            ("danger", "card"),
            ("danger", "danger_wash"),
            ("warn", "card"),
            ("warn", "warn_wash"),
            ("ok", "card"),
            ("ok", "paper"),
        ] {
            v.push((fg_bg.0, fg_bg.1, 4.5));
        }
        v
    }

    #[test]
    fn text_pairs_meet_wcag_aa_in_both_palettes() {
        let mut bad = Vec::new();
        for light in [false, true] {
            for (fg, bg, min) in pairs() {
                let r = contrast(hex(fg, light), hex(bg, light));
                if r < min {
                    bad.push(format!(
                        "{} {fg} trên {bg}: {r:.2} < {min}",
                        if light { "sáng" } else { "tối" }
                    ));
                }
            }
        }
        assert!(bad.is_empty(), "tương phản thấp:\n{}", bad.join("\n"));
    }

    /// In tương phản thấp nhất mỗi palette: `cargo test -p soundlane-ui -- --nocapture lowest`.
    #[test]
    fn lowest_contrast_is_reported() {
        for light in [false, true] {
            let (fg, bg, r) = pairs()
                .into_iter()
                .map(|(fg, bg, _)| (fg, bg, contrast(hex(fg, light), hex(bg, light))))
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .unwrap();
            println!(
                "lowest {}: {fg} / {bg} = {r:.2}",
                if light { "light" } else { "dark" }
            );
        }
    }

    #[test]
    fn palettes_differ_for_surfaces() {
        assert_ne!(hex("card", false), hex("card", true));
        assert!(luminance(hex("paper", true)) > luminance(hex("paper", false)));
    }
}
