// Copied from duchuynguyen93/timbre @7f21409 (MIT), trimmed to the icons Soundlane uses.
//! Embedded assets: Lucide icons, then the default gpui-kit bundle as fallback.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[
            $((concat!("icons/", $name, ".svg"),
               include_bytes!(concat!("../assets/icons/", $name, ".svg")).as_slice())),*
        ];
    };
}

icons!("audio-lines", "headphones", "x");

/// Tray icon (36 px, drawn at 18 pt on Retina). Placeholder: still Timbre's glyph until Soundlane gets its own.
pub const TRAY_ICON_PNG: &[u8] = include_bytes!("../assets/icon/soundlane-tray.png");

/// Main font (Inter, OFL, see assets/fonts/OFL-Inter.txt).
pub const FONTS: [(&str, &[u8]); 1] = [("Inter", include_bytes!("../assets/fonts/Inter.ttf"))];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, data)) = ICONS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(data)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out: Vec<SharedString> = ICONS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect();
        out.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(out)
    }
}
