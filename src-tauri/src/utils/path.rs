use std::path::{Component, Path, PathBuf};

/// Append `.exe` only on Windows. Unix binaries use the bare tool name.
pub(crate) fn platform_binary_name(name: &str) -> String {
    #[cfg(windows)]
    {
        format!("{name}.exe")
    }
    #[cfg(not(windows))]
    {
        name.to_string()
    }
}

/// 目标路径所在卷的可用空间（字节）。查不到时返回 None（不阻断下载）。
#[cfg(windows)]
pub(crate) fn available_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free: u64 = 0;
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
pub(crate) fn available_space(_path: &Path) -> Option<u64> {
    None
}

/// 下载前预检磁盘空间。宁可提前报"磁盘不足"，也别让下载/合并跑到一半才失败
/// （那种错误会和网络失败混在一起，用户不知道该怎么办）。
pub(crate) fn ensure_free_space(destination: &Path, required: u64) -> Result<(), String> {
    const MARGIN: u64 = 64 * 1024 * 1024;
    let Some(free) = destination.parent().and_then(available_space) else {
        return Ok(());
    };
    let needed = required.saturating_add(MARGIN);
    if required > 0 && free < needed {
        return Err(format!(
            "磁盘空间不足：需要约 {}，可用 {}。请清理磁盘或更换保存位置。",
            format_bytes(needed),
            format_bytes(free)
        ));
    }
    Ok(())
}

fn format_bytes(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.1} GB", value / GB)
    } else {
        format!("{:.0} MB", (value / MB).max(1.0))
    }
}

/// 用 `from` 原子替换 `to`。
///
/// Windows 的 `rename` 不能覆盖已存在文件，所以各处都写成"先删目标再 rename"——
/// 一旦 rename 失败（杀软占用、跨卷、权限），旧文件已经没了，用户看到"文件消失"。
/// 这里改成：先把旧文件挪到 `.bak`，再 rename 新的，成功才删 `.bak`，失败回滚。
pub(crate) async fn replace_file(from: &Path, to: &Path) -> Result<(), String> {
    let backup = to.with_extension(format!(
        "{}.bak",
        to.extension().and_then(|ext| ext.to_str()).unwrap_or("tmp")
    ));
    let had_existing = tokio::fs::metadata(to).await.is_ok();
    if had_existing {
        let _ = tokio::fs::remove_file(&backup).await;
        tokio::fs::rename(to, &backup)
            .await
            .map_err(|e| format!("backup existing file: {e}"))?;
    }
    match tokio::fs::rename(from, to).await {
        Ok(()) => {
            if had_existing {
                let _ = tokio::fs::remove_file(&backup).await;
            }
            Ok(())
        }
        Err(error) => {
            if had_existing {
                let _ = tokio::fs::rename(&backup, to).await;
            }
            Err(format!("replace file: {error}"))
        }
    }
}

pub(crate) fn default_download_dir_path() -> PathBuf {
    dirs_next::download_dir()
        .or_else(dirs_next::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub(crate) fn resolve_destination(filename: &str, save_path: Option<&str>) -> PathBuf {
    let Some(raw_path) = save_path.map(str::trim).filter(|value| !value.is_empty()) else {
        return default_download_dir_path().join(filename);
    };

    let raw_path = PathBuf::from(raw_path);
    let path = if raw_path.is_absolute() {
        raw_path
    } else {
        resolve_relative_path(&raw_path)
    };

    if path_looks_like_file(&path, filename) {
        path
    } else {
        path.join(filename)
    }
}

/// 用户可能把另存为填成 `video.mpd` / `video.m3u8`；最终产物是视频容器，
/// 不能让清单扩展名覆盖已经归一化好的 `.mp4` / `.mkv` 文件名。
pub(crate) fn normalize_manifest_destination(destination: PathBuf, filename: &str) -> PathBuf {
    let destination_ext = destination
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);
    if !matches!(destination_ext.as_deref(), Some("mpd") | Some("m3u8")) {
        return destination;
    }
    let Some(filename_ext) = Path::new(filename)
        .extension()
        .and_then(|value| value.to_str())
        .filter(|value| value.eq_ignore_ascii_case("mp4") || value.eq_ignore_ascii_case("mkv"))
    else {
        return destination;
    };
    destination.with_extension(filename_ext)
}

pub(crate) fn resolve_relative_path(path: &Path) -> PathBuf {
    let mut components = path.components();
    if let Some(Component::Normal(first)) = components.next() {
        let first = first.to_string_lossy();
        if first.eq_ignore_ascii_case("download")
            || first.eq_ignore_ascii_case("downloads")
            || first == "下载"
        {
            return default_download_dir_path().join(components.as_path());
        }
    }

    dirs_next::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(path)
}

pub(crate) fn path_looks_like_file(path: &Path, filename: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case(filename))
        .unwrap_or(false)
        || path.extension().is_some()
}

pub(crate) fn task_file_path(task: &crate::task::store::TaskRow) -> PathBuf {
    let save_path = PathBuf::from(&task.save_path);
    if path_looks_like_file(&save_path, &task.filename) {
        save_path
    } else {
        save_path.join(&task.filename)
    }
}

pub(crate) fn part_file_path(destination: &Path) -> PathBuf {
    let mut value = destination.as_os_str().to_os_string();
    value.push(".part");
    PathBuf::from(value)
}

pub(crate) fn segment_dir_path(destination: &Path) -> PathBuf {
    let mut value = destination.as_os_str().to_os_string();
    value.push(".parts");
    PathBuf::from(value)
}

pub(crate) fn segment_part_path(segment_dir: &Path, index: u32) -> PathBuf {
    segment_dir.join(format!("part_{index:04}"))
}

pub(crate) fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(".");
    value.push(suffix);
    PathBuf::from(value)
}

pub(crate) fn remove_download_artifacts(destination: &Path) {
    remove_single_download_artifact(destination);
    for suffix in [
        "video.m4s",
        "audio.m4s",
        "video.stream",
        "audio.stream",
        "audio.mp3",
        // HLS 成功路径会删 `xxx.mp4.merged.ts`，失败/暂停/删任务时靠这里兜底。
        "merged.ts",
    ] {
        let sidecar = sidecar_path(destination, suffix);
        remove_single_download_artifact(&sidecar);
    }
    remove_ytdlp_intermediates(destination);
}

/// yt-dlp 以 `-o destination` 下载 `bv*+ba` 时会先落各轨道的中间文件：
/// `{stem}.f137.mp4`、`{stem}.f137.mp4.part`、`{stem}.f140.m4a.part`。
/// 这里严格匹配 `^{stem}\.f\d+($|\.)`，避免误删同目录下用户自己的文件
/// （例如 `{stem}.final.mp4` 不匹配）。
fn is_ytdlp_intermediate(file_name: &str, stem: &str) -> bool {
    let Some(rest) = file_name
        .strip_prefix(stem)
        .and_then(|rest| rest.strip_prefix(".f"))
    else {
        return false;
    };

    let digits_end = rest
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(rest.len());
    digits_end > 0 && (digits_end == rest.len() || rest.as_bytes()[digits_end] == b'.')
}

/// 清理 yt-dlp 遗留在 destination 同目录下的轨道中间文件。
/// 清理失败一律静默忽略：这个函数不能因为删不掉文件而让业务报错。
fn remove_ytdlp_intermediates(destination: &Path) {
    let Some(parent) = destination.parent() else {
        return;
    };
    let Some(stem) = destination.file_stem().and_then(|stem| stem.to_str()) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };

    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|file_type| file_type.is_file()) {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if is_ytdlp_intermediate(name, stem) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn remove_single_download_artifact(path: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(part_file_path(path));
    let _ = std::fs::remove_dir_all(segment_dir_path(path));
}

pub(crate) fn koru_data_dir() -> PathBuf {
    dirs_next::data_local_dir()
        .or_else(dirs_next::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Koru")
}

pub(crate) fn installed_extension_dir() -> PathBuf {
    koru_data_dir().join("Extension")
}

#[cfg(windows)]
fn native_host_install_dir() -> PathBuf {
    // nmh 与 Koru.exe 同装于安装目录（与用户选择的目录无关）
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_else(koru_data_dir)
        .join("NativeMessagingHosts")
}

#[cfg(not(windows))]
fn native_host_install_dir() -> PathBuf {
    // macOS app bundles are read-only/signed; keep host + manifest in app data.
    koru_data_dir().join("NativeMessagingHosts")
}

pub(crate) fn native_host_install_path() -> PathBuf {
    native_host_install_dir().join(crate::utils::browser::NATIVE_HOST_EXE)
}

pub(crate) fn native_manifest_path() -> PathBuf {
    native_host_install_dir().join(format!("{}.json", crate::utils::browser::NATIVE_HOST_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 卸载脚本按产品名删除数据目录（`$LOCALAPPDATA\Koru`）。目录名一旦和
    /// `tauri.conf.json` 的 productName 分叉，卸载就会留下 tasks.db（内含明文
    /// Cookie）和 api-token.txt。这里把两者钉在一起。
    #[test]
    fn data_dir_name_matches_the_product_name() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json"))
            .expect("parse tauri.conf.json");
        let product_name = conf["productName"].as_str().expect("productName");
        assert_eq!(
            koru_data_dir().file_name().and_then(|n| n.to_str()),
            Some(product_name),
            "数据目录名必须与 productName 一致，否则卸载脚本删不到它"
        );
    }

    #[test]
    fn is_ytdlp_intermediate_matches_only_strict_pattern() {
        for name in [
            "视频.f137.mp4",
            "视频.f140.m4a.part",
            "视频.f137.mp4.part",
            "视频.f137",
        ] {
            assert!(is_ytdlp_intermediate(name, "视频"), "{name} 应匹配");
        }
        for name in [
            "视频.final.mp4",
            "视频.f.mp4",
            "视频.f137a.mp4",
            "视频2.f137.mp4",
            "其他.f137.mp4",
        ] {
            assert!(!is_ytdlp_intermediate(name, "视频"), "{name} 不应匹配");
        }
    }

    #[test]
    fn remove_download_artifacts_cleans_sidecars_and_ytdlp_intermediates() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before unix epoch")
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("koru-path-cleanup-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp test dir");

        let destination = dir.join("out.mp4");
        for name in [
            "out.mp4",
            "out.mp4.merged.ts",
            "out.mp4.part",
            "out.f137.mp4.part",
            "out.f140.m4a.part",
            "out.final.mp4",
            "keep.txt",
        ] {
            std::fs::write(dir.join(name), b"x").expect("create test file");
        }

        remove_download_artifacts(&destination);

        for name in [
            "out.mp4",
            "out.mp4.merged.ts",
            "out.mp4.part",
            "out.f137.mp4.part",
            "out.f140.m4a.part",
        ] {
            assert!(!dir.join(name).exists(), "{name} 应被删除");
        }
        for name in ["out.final.mp4", "keep.txt"] {
            assert!(dir.join(name).exists(), "{name} 应保留");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn manifest_save_path_uses_the_video_extension() {
        assert_eq!(
            normalize_manifest_destination(PathBuf::from("a.mpd"), "a.mp4"),
            PathBuf::from("a.mp4")
        );
        assert_eq!(
            normalize_manifest_destination(PathBuf::from("a.m3u8"), "a.mp4"),
            PathBuf::from("a.mp4")
        );
        assert_eq!(
            normalize_manifest_destination(PathBuf::from("a.mp4"), "a.mp4"),
            PathBuf::from("a.mp4")
        );
        assert_eq!(
            normalize_manifest_destination(PathBuf::from("a.mpd"), "a.mpd"),
            PathBuf::from("a.mpd")
        );
    }
}
