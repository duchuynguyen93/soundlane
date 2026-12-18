// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Bản thật (Windows/macOS) trên `tray-icon`.

use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::{TrayError, TrayEvent, TrayLabels};

const ID_OPEN: &str = "open";
const ID_QUIT: &str = "quit";

pub struct Tray {
    icon: TrayIcon,
    open: MenuItem,
    quit: MenuItem,
}

/// Giải mã PNG RGBA 8 bit (icon khay nhúng sẵn trong app).
fn decode_png(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("ảnh quá lớn")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        other => return Err(format!("kiểu ảnh {other:?} chưa hỗ trợ")),
    };
    Ok((rgba, info.width, info.height))
}

fn make_icon(png_bytes: &[u8]) -> Result<Icon, TrayError> {
    // Windows: icon id 1 nhúng trong exe (build.rs) có đủ cỡ, sắc nét hơn ảnh co từ PNG.
    #[cfg(windows)]
    if let Ok(icon) = Icon::from_resource(1, None) {
        return Ok(icon);
    }
    let (rgba, w, h) = decode_png(png_bytes).map_err(TrayError::Create)?;
    // 2.0: ảnh 36 px vẽ ở 18 pt, nét trên màn Retina (macOS); Windows bỏ qua hệ số này.
    Icon::from_rgba_with_scale(rgba, w, h, 2.0).map_err(|e| TrayError::Create(e.to_string()))
}

impl Tray {
    /// Tạo icon + menu. Gọi trên luồng chính.
    pub fn new(icon_png: &[u8], labels: &TrayLabels) -> Result<Self, TrayError> {
        let err = |e: tray_icon::menu::Error| TrayError::Create(e.to_string());
        let open = MenuItem::with_id(ID_OPEN, &labels.open, true, None);
        let quit = MenuItem::with_id(ID_QUIT, &labels.quit, true, None);

        let menu = Menu::new();
        menu.append(&open).map_err(err)?;
        menu.append(&quit).map_err(err)?;

        let icon = TrayIconBuilder::new()
            .with_icon(make_icon(icon_png)?)
            .with_tooltip(&labels.tooltip)
            .with_menu(Box::new(menu))
            // Bấm trái = mở flyout/cửa sổ; menu ở bấm phải.
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| TrayError::Create(e.to_string()))?;
        Ok(Self { icon, open, quit })
    }

    /// Đổi chữ của menu và tooltip (đổi ngôn ngữ khi app đang chạy).
    pub fn set_labels(&self, labels: &TrayLabels) {
        self.open.set_text(&labels.open);
        self.quit.set_text(&labels.quit);
        let _ = self.icon.set_tooltip(Some(&labels.tooltip));
    }

    /// Sự kiện menu/icon từ lần poll trước.
    pub fn poll(&self) -> Vec<TrayEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            let id = ev.id.0.as_str();
            match id {
                ID_OPEN => out.push(TrayEvent::Open),
                ID_QUIT => out.push(TrayEvent::Quit),
                _ => {}
            }
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                out.push(TrayEvent::Open);
            }
        }
        out
    }
}
