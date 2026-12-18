// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Shortcut qua `IShellLinkW` + `IPersistFile`. COM chạy trên một luồng riêng ngắn hạn để không
//! phụ thuộc cách GPUI khởi tạo COM ở luồng chính.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};

use super::{AutostartError, SHORTCUT_NAME};

/// `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\Soundlane.lnk`.
fn shortcut_path() -> Option<PathBuf> {
    Some(
        dirs::config_dir()?
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup")
            .join(SHORTCUT_NAME),
    )
}

pub fn supported() -> bool {
    shortcut_path().is_some()
}

pub fn is_enabled() -> bool {
    shortcut_path().is_some_and(|p| p.is_file())
}

fn create(lnk: &Path, exe: &Path, args: &str) -> windows::core::Result<()> {
    // SAFETY: gọi một lần trên luồng riêng này; cặp với CoUninitialize ở hàm gọi.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
    let result = (|| {
        // SAFETY: COM đã khởi tạo trên luồng này; CLSID `ShellLink` và interface `IShellLinkW` khớp nhau.
        let link: IShellLinkW =
            unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }?;
        // SAFETY: `link` là đối tượng COM sống; HSTRING sống hết lời gọi.
        unsafe { link.SetPath(&HSTRING::from(exe.as_os_str())) }?;
        // SAFETY: như trên.
        unsafe { link.SetArguments(&HSTRING::from(args)) }?;
        if let Some(dir) = exe.parent() {
            // SAFETY: như trên.
            unsafe { link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str())) }?;
        }
        // SAFETY: như trên.
        unsafe { link.SetDescription(&HSTRING::from("Soundlane")) }?;
        let file: IPersistFile = link.cast()?;
        // SAFETY: `file` sống; đường dẫn là HSTRING sống hết lời gọi.
        unsafe { file.Save(&HSTRING::from(lnk.as_os_str()), true) }
    })();
    // SAFETY: cặp với CoInitializeEx thành công ở trên, cùng luồng.
    unsafe { CoUninitialize() };
    result
}

pub fn set_enabled(enabled: bool, exe: &Path, args: &str) -> Result<(), AutostartError> {
    let lnk = shortcut_path().ok_or(AutostartError::Unsupported)?;
    if !enabled {
        return match std::fs::remove_file(&lnk) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AutostartError::Failed(e.to_string())),
        };
    }
    if let Some(dir) = lnk.parent() {
        std::fs::create_dir_all(dir).map_err(|e| AutostartError::Failed(e.to_string()))?;
    }
    let (exe, args) = (exe.to_path_buf(), args.to_owned());
    std::thread::Builder::new()
        .name("autostart-com".into())
        .spawn(move || create(&lnk, &exe, &args))
        .map_err(|e| AutostartError::Failed(e.to_string()))?
        .join()
        .map_err(|_err| AutostartError::Failed("luồng tạo shortcut bị panic".into()))?
        .map_err(|e| AutostartError::Failed(e.to_string()))
}
