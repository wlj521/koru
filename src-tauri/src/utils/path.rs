use std::path::{Component, Path, PathBuf};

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
    ] {
        let sidecar = sidecar_path(destination, suffix);
        remove_single_download_artifact(&sidecar);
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

fn native_host_install_dir() -> PathBuf {
    // nmh 与 Koru.exe 同装于安装目录（与用户选择的目录无关）
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_else(koru_data_dir)
        .join("NativeMessagingHosts")
}

pub(crate) fn native_host_install_path() -> PathBuf {
    native_host_install_dir().join(crate::utils::browser::NATIVE_HOST_EXE)
}

pub(crate) fn native_manifest_path() -> PathBuf {
    native_host_install_dir().join(format!("{}.json", crate::utils::browser::NATIVE_HOST_NAME))
}
