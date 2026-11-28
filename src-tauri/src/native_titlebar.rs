#![allow(dead_code)]

use raw_window_handle::HasWindowHandle;
#[cfg(windows)]
use raw_window_handle::RawWindowHandle;
use tauri::Manager;

#[cfg(windows)]
mod dwm {
    use std::ffi::c_void;

    pub const DWMWA_CAPTION_COLOR: u32 = 35;
    pub const DWMWA_TEXT_COLOR: u32 = 36;

    #[repr(C)]
    pub struct RgbColor {
        pub b: u8,
        pub g: u8,
        pub r: u8,
        pub a: u8,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }
}

#[derive(Clone, Copy, Default, serde::Deserialize, serde::Serialize)]
pub struct ThemeColors {
    pub background: [u8; 3],
    pub text: [u8; 3],
    pub primary: [u8; 3],
}

#[cfg(windows)]
fn rgb_to_colorref(rgb: [u8; 3]) -> dwm::RgbColor {
    dwm::RgbColor {
        b: rgb[2],
        g: rgb[1],
        r: rgb[0],
        a: 0,
    }
}

#[cfg(windows)]
fn set_dwm_attribute(hwnd: isize, attribute: u32, color: &dwm::RgbColor) -> bool {
    unsafe {
        dwm::DwmSetWindowAttribute(
            hwnd as *mut std::ffi::c_void,
            attribute,
            color as *const dwm::RgbColor as *const std::ffi::c_void,
            std::mem::size_of::<dwm::RgbColor>() as u32,
        ) == 0
    }
}

#[cfg(windows)]
pub fn apply<W: HasWindowHandle>(window: &W, colors: &ThemeColors) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return;
    };
    let hwnd = h.hwnd.get();

    let bg = rgb_to_colorref(colors.background);
    let fg = rgb_to_colorref(colors.text);
    set_dwm_attribute(hwnd, dwm::DWMWA_CAPTION_COLOR, &bg);
    set_dwm_attribute(hwnd, dwm::DWMWA_TEXT_COLOR, &fg);
}

#[cfg(not(windows))]
pub fn apply<W: HasWindowHandle>(_window: &W, _colors: &ThemeColors) {}

#[tauri::command]
pub fn apply_native_titlebar_theme(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    theme: ThemeColors,
) {
    // Cache the latest theme in AppState so focus handlers can reapply
    if let Some(state) = app.try_state::<crate::AppState>() {
        if let Ok(mut cached) = state.theme_colors.write() {
            *cached = theme;
        }
    }
    apply_to_all(&app, &theme);
    let _ = window;
}

pub fn apply_to_all(app: &tauri::AppHandle, colors: &ThemeColors) {
    for window in app.webview_windows().values() {
        apply(window, colors);
    }
}
