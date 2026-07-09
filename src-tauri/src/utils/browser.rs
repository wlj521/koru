use std::process::Command;
#[cfg(target_os = "windows")]
use winreg::enums::HKEY_CURRENT_USER;
#[cfg(target_os = "windows")]
use winreg::RegKey;

use serde::Serialize;
use tauri::Manager;

use crate::utils::path::{installed_extension_dir, native_host_install_path, native_manifest_path};

mod browser_config {
    include!("browser_config.generated.rs");
}

pub(crate) use browser_config::{BROWSER_EXTENSION_IDS, NATIVE_HOST_NAME, SIDELOAD_EXTENSION_ID};
pub(crate) const NATIVE_HOST_EXE: &str = "koru-nmh.exe";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrowserIntegrationInfo {
    pub extension_id: &'static str,
    pub extension_ids: &'static [&'static str],
    pub extension_path: String,
    pub extension_installed: bool,
    pub native_host_path: String,
    pub native_manifest_path: String,
    pub chrome_registered: bool,
    pub edge_registered: bool,
}

pub(crate) fn build_browser_integration_info(_app: &tauri::AppHandle) -> BrowserIntegrationInfo {
    let extension_path = installed_extension_dir();
    let native_host_path = native_host_install_path();
    let native_manifest_path = native_manifest_path();

    let chrome_registry_key = format!(
        r"Software\Google\Chrome\NativeMessagingHosts\{}",
        NATIVE_HOST_NAME
    );
    let edge_registry_key = format!(
        r"Software\Microsoft\Edge\NativeMessagingHosts\{}",
        NATIVE_HOST_NAME
    );

    BrowserIntegrationInfo {
        extension_id: SIDELOAD_EXTENSION_ID,
        extension_ids: BROWSER_EXTENSION_IDS,
        extension_installed: extension_path.join("manifest.json").is_file()
            && extension_path.join("dist").is_dir(),
        extension_path: extension_path.to_string_lossy().to_string(),
        native_host_path: native_host_path.to_string_lossy().to_string(),
        native_manifest_path: native_manifest_path.to_string_lossy().to_string(),
        chrome_registered: native_host_registry_matches(
            &chrome_registry_key,
            &native_manifest_path,
        ),
        edge_registered: native_host_registry_matches(&edge_registry_key, &native_manifest_path),
    }
}

/// Check if bundled extension version differs from installed version.
/// Returns true if an update notification is needed.
pub(crate) fn auto_update_extension(app: &tauri::AppHandle) -> bool {
    let bundled_version = app
        .path()
        .resource_dir()
        .ok()
        .and_then(|r: std::path::PathBuf| {
            std::fs::read_to_string(r.join("extension").join("manifest.json")).ok()
        })
        .and_then(|s: String| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v: serde_json::Value| v.get("version")?.as_str().map(String::from));

    let installed_version = installed_extension_dir()
        .join("version.txt")
        .exists()
        .then(|| {
            std::fs::read_to_string(installed_extension_dir().join("version.txt"))
                .ok()
                .map(|s| s.trim().to_string())
        })
        .flatten();

    !matches!(
        (bundled_version, installed_version),
        (Some(bundled), Some(installed)) if bundled == installed
    )
}

#[cfg(target_os = "windows")]
fn native_host_registry_matches(key: &str, manifest_path: &std::path::Path) -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(reg_key) = hkcu.open_subkey(key) else {
        return false;
    };
    let Ok(value): Result<String, _> = reg_key.get_value("") else {
        return false;
    };
    value
        .to_lowercase()
        .contains(&manifest_path.to_string_lossy().to_lowercase())
}

#[cfg(not(target_os = "windows"))]
fn native_host_registry_matches(_key: &str, _manifest_path: &std::path::Path) -> bool {
    false
}

pub(crate) fn open_browser_extension_page(browser: &str) -> Result<(), String> {
    let normalized = browser.to_ascii_lowercase();
    let is_edge = normalized == "edge" || normalized == "msedge";
    let url = if is_edge {
        "edge://extensions/"
    } else {
        "chrome://extensions/"
    };

    #[cfg(target_os = "windows")]
    let launched = Command::new("cmd")
        .args([
            "/C",
            "start",
            "",
            if is_edge { "msedge" } else { "chrome" },
            url,
        ])
        .spawn();

    #[cfg(target_os = "macos")]
    let launched = Command::new("open")
        .args([
            "-a",
            if is_edge {
                "Microsoft Edge"
            } else {
                "Google Chrome"
            },
            url,
        ])
        .spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let launched = Command::new(if is_edge {
        "microsoft-edge"
    } else {
        "google-chrome"
    })
    .arg(url)
    .spawn();

    launched
        .map(|_| ())
        .map_err(|e| format!("open browser extensions: {e}"))
}

pub(crate) fn open_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let launched = Command::new("rundll32.exe")
        .arg("url.dll,FileProtocolHandler")
        .arg(path)
        .spawn();

    #[cfg(target_os = "macos")]
    let launched = Command::new("open").arg(path).spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let launched = Command::new("xdg-open").arg(path).spawn();

    launched.map(|_| ()).map_err(|e| format!("open path: {e}"))
}

pub(crate) fn reveal_path(path: &std::path::Path) -> Result<(), String> {
    let target = if path.exists() {
        path.to_path_buf()
    } else {
        path.parent()
            .map(std::path::Path::to_path_buf)
            .filter(|parent| parent.exists())
            .ok_or_else(|| format!("文件位置不存在：{}", path.to_string_lossy()))?
    };

    #[cfg(target_os = "windows")]
    let launched = if target.is_file() {
        Command::new("explorer")
            .arg("/select,")
            .arg(&target)
            .spawn()
    } else {
        Command::new("explorer").arg(&target).spawn()
    };

    #[cfg(target_os = "macos")]
    let launched = if target.is_file() {
        Command::new("open")
            .args(["-R", &target.to_string_lossy()])
            .spawn()
    } else {
        Command::new("open").arg(&target).spawn()
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    let launched = Command::new("xdg-open")
        .arg(if target.is_file() {
            target.parent().unwrap_or_else(|| std::path::Path::new("."))
        } else {
            &target
        })
        .spawn();

    launched
        .map(|_| ())
        .map_err(|e| format!("reveal path: {e}"))
}
