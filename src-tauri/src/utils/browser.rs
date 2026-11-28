use std::path::{Path, PathBuf};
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
#[cfg(target_os = "windows")]
pub(crate) const NATIVE_HOST_EXE: &str = "koru-nmh.exe";
#[cfg(not(target_os = "windows"))]
pub(crate) const NATIVE_HOST_EXE: &str = "koru-nmh";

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
    let bundled_dir = bundled_extension_dir(app);
    let bundled_version = bundled_dir
        .as_ref()
        .and_then(|dir| std::fs::read_to_string(dir.join("manifest.json")).ok())
        .and_then(|s: String| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v: serde_json::Value| v.get("version")?.as_str().map(String::from));

    let installed_dir = installed_extension_dir();
    // 只比版本号不够：残留 version.txt 但文件缺失时会永久跳过更新。
    let installed_complete = installed_dir.join("manifest.json").is_file()
        && installed_dir.join("dist").join("service.js").is_file();
    let installed_version = installed_complete
        .then(|| {
            std::fs::read_to_string(installed_dir.join("version.txt"))
                .ok()
                .map(|s| s.trim().to_string())
        })
        .flatten();

    let needs_update = !matches!(
        (bundled_version, installed_version),
        (Some(bundled), Some(installed)) if bundled == installed
    );
    if !needs_update {
        return false;
    }

    let Some(bundled_dir) = bundled_dir else {
        return false;
    };
    install_extension_from(&bundled_dir, &installed_dir).is_ok()
}

/// 打包后的扩展在 `resources\extension`（tauri.conf.json 的 resources 会保留
/// `resources/` 这一层）。只找 `resource_dir\extension` 会让启动自动修复在所有
/// 平台静默失效——安装器那条路径是好的，所以这个缺陷一直没暴露。
fn bundled_extension_dir(app: &tauri::AppHandle) -> Option<PathBuf> {
    let resource_dir = app.path().resource_dir().ok()?;
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf));

    let mut candidates = vec![resource_dir.join("resources").join("extension")];
    if let Some(exe_dir) = exe_dir {
        candidates.push(exe_dir.join("resources").join("extension"));
    }
    candidates
        .into_iter()
        .find(|dir| is_runtime_extension_dir(dir))
}

/// 判断一个目录是否是「可直接部署的扩展运行时目录」。
///
/// 必须同时满足两点，缺一不可：
/// - 有 `version.txt` + `manifest.json` + `dist\service.js`：运行时目录才有的文件；
/// - 没有 `package.json` / `src` / `node_modules`：源码目录才有的文件。
///
/// 第二条是关键。开发态 `resource_dir` 是仓库根目录，`extension/` 就是源码目录；
/// 而 `target\<profile>\resources\extension` 可能是老构建留下的混合目录。只看第一条
/// 会把 node_modules 一起拷进用户运行时目录。
fn is_runtime_extension_dir(dir: &Path) -> bool {
    let is_runtime = dir.join("version.txt").is_file()
        && dir.join("manifest.json").is_file()
        && dir.join("dist").join("service.js").is_file();
    let has_sources = dir.join("package.json").exists()
        || dir.join("src").is_dir()
        || dir.join("node_modules").is_dir();
    is_runtime && !has_sources
}

/// 先完整拷贝到同级临时目录，再整体替换目标目录。
/// 直接往目标目录写会在中途失败时留下缺文件的半成品，而扩展是"目录存在即视为已安装"，
/// 用户就会看到一个打不开的空扩展。
fn install_extension_from(source: &Path, destination: &Path) -> std::io::Result<()> {
    let staging = destination
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!(
            "{}.staging",
            destination
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "extension".to_string())
        ));
    if staging.exists() {
        std::fs::remove_dir_all(&staging)?;
    }
    std::fs::create_dir_all(&staging)?;
    if let Err(error) = copy_dir_all(source, &staging) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error);
    }
    if destination.exists() {
        std::fs::remove_dir_all(destination)?;
    }
    std::fs::rename(&staging, destination).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&staging);
    })
}

fn copy_dir_all(source: &Path, destination: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            std::fs::create_dir_all(&target)?;
            copy_dir_all(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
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
fn native_host_registry_matches(_key: &str, manifest_path: &std::path::Path) -> bool {
    manifest_path.is_file()
}

#[cfg(not(target_os = "windows"))]
fn native_manifest_dirs() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };

    #[cfg(target_os = "macos")]
    {
        vec![
            home.join("Library/Application Support/Google/Chrome/NativeMessagingHosts"),
            home.join("Library/Application Support/Microsoft Edge/NativeMessagingHosts"),
            home.join("Library/Application Support/Chromium/NativeMessagingHosts"),
        ]
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        vec![
            home.join(".config/google-chrome/NativeMessagingHosts"),
            home.join(".config/microsoft-edge/NativeMessagingHosts"),
            home.join(".config/chromium/NativeMessagingHosts"),
        ]
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn ensure_native_host_registered(app: &tauri::AppHandle) -> Result<(), String> {
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|e| format!("resource dir: {e}"))?;
    // 同 bundled_extension_dir：tauri.conf.json 的 resources 保留了 `resources/` 这一层。
    let resource_host = [resource_dir.join("resources/nmh"), resource_dir.join("nmh")]
        .into_iter()
        .map(|dir| dir.join(NATIVE_HOST_EXE))
        .find(|path| path.is_file())
        .ok_or_else(|| format!("native host not found under {}", resource_dir.display()))?;
    let installed_host = native_host_install_path();
    let host_dir = installed_host
        .parent()
        .ok_or_else(|| "invalid native host path".to_string())?;
    std::fs::create_dir_all(host_dir).map_err(|e| format!("create host dir: {e}"))?;
    std::fs::copy(&resource_host, &installed_host).map_err(|e| format!("copy native host: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&installed_host, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("chmod native host: {e}"))?;
    }

    let app_path = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    std::fs::write(
        host_dir.join("app-path.txt"),
        app_path.to_string_lossy().as_bytes(),
    )
    .map_err(|e| format!("write app path: {e}"))?;

    let manifest = serde_json::json!({
        "name": NATIVE_HOST_NAME,
        "description": "Koru Native Messaging Host",
        "path": installed_host.to_string_lossy(),
        "type": "stdio",
        "allowed_origins": BROWSER_EXTENSION_IDS
            .iter()
            .map(|id| format!("chrome-extension://{id}/"))
            .collect::<Vec<_>>(),
    });
    let manifest_text =
        serde_json::to_vec_pretty(&manifest).map_err(|e| format!("serialize manifest: {e}"))?;
    std::fs::write(native_manifest_path(), &manifest_text)
        .map_err(|e| format!("write manifest: {e}"))?;

    for dir in native_manifest_dirs() {
        std::fs::create_dir_all(&dir).map_err(|e| format!("create manifest dir: {e}"))?;
        std::fs::write(dir.join(format!("{NATIVE_HOST_NAME}.json")), &manifest_text)
            .map_err(|e| format!("write browser manifest: {e}"))?;
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before unix epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "koru-browser-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        dir
    }

    /// 扩展目录只有 version.txt 残留（用户遇到的实际故障）时必须重新安装，
    /// 否则版本号相同就永久跳过复制，扩展目录一直是空的。
    #[test]
    fn install_replaces_incomplete_extension_dir() {
        let root = scratch_dir("install");
        let source = root.join("bundled");
        let destination = root.join("Extension");

        std::fs::create_dir_all(source.join("dist")).expect("create source");
        std::fs::write(source.join("manifest.json"), b"{}").expect("write manifest");
        std::fs::write(source.join("dist/service.js"), b"//").expect("write service");

        std::fs::create_dir_all(&destination).expect("create destination");
        std::fs::write(destination.join("version.txt"), b"2.2.2\r\n").expect("write version");

        install_extension_from(&source, &destination).expect("install extension");

        assert!(destination.join("manifest.json").is_file());
        assert!(destination.join("dist/service.js").is_file());
        assert!(!root.join("Extension.staging").exists(), "临时目录必须清理");

        let _ = std::fs::remove_dir_all(&root);
    }

    /// 替换失败（源目录不存在）时不能动用户已有的扩展目录。
    #[test]
    fn failed_install_keeps_existing_extension_dir() {
        let root = scratch_dir("install-fail");
        let destination = root.join("Extension");
        std::fs::create_dir_all(&destination).expect("create destination");
        std::fs::write(destination.join("manifest.json"), b"old").expect("write manifest");

        let result = install_extension_from(&root.join("missing"), &destination);

        assert!(result.is_err());
        assert_eq!(
            std::fs::read(destination.join("manifest.json")).expect("read manifest"),
            b"old"
        );
        assert!(!root.join("Extension.staging").exists(), "临时目录必须清理");

        let _ = std::fs::remove_dir_all(&root);
    }

    fn write_runtime_layout(dir: &Path) {
        std::fs::create_dir_all(dir.join("dist")).expect("create dist");
        std::fs::write(dir.join("manifest.json"), b"{}").expect("write manifest");
        std::fs::write(dir.join("dist/service.js"), b"//").expect("write service");
        std::fs::write(dir.join("version.txt"), b"2.2.2\r\n").expect("write version");
    }

    #[test]
    fn runtime_dir_requires_version_manifest_and_service() {
        let root = scratch_dir("runtime-ok");
        let dir = root.join("extension");
        write_runtime_layout(&dir);
        assert!(is_runtime_extension_dir(&dir));

        std::fs::remove_file(dir.join("version.txt")).expect("remove version");
        assert!(
            !is_runtime_extension_dir(&dir),
            "缺 version.txt 不能当成运行时目录"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    /// 开发态的 extension/ 就是源码目录，误判会把 node_modules 拷进运行时目录。
    #[test]
    fn source_extension_dir_is_rejected() {
        let root = scratch_dir("runtime-src");
        let dir = root.join("extension");
        write_runtime_layout(&dir);
        std::fs::write(dir.join("package.json"), b"{}").expect("write package.json");
        assert!(!is_runtime_extension_dir(&dir));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn node_modules_dir_is_rejected() {
        let root = scratch_dir("runtime-nm");
        let dir = root.join("extension");
        write_runtime_layout(&dir);
        std::fs::create_dir_all(dir.join("node_modules")).expect("create node_modules");
        assert!(!is_runtime_extension_dir(&dir));

        let _ = std::fs::remove_dir_all(&root);
    }
}
