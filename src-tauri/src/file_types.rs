use std::path::PathBuf;

const DEFAULT_FILE_TYPES: &[&str] = &[
    "3gp", "7z", "aac", "ace", "aif", "apk", "arj", "asf", "avi",
    "bin", "bz2", "exe", "gz", "gzip", "img", "iso", "lzh",
    "m4a", "m4v", "mkv", "mov", "mp3", "mp4", "mpa", "mpe", "mpeg",
    "mpg", "msi", "msu", "ogg", "ogv", "pdf", "plj", "pps", "ppt",
    "qt", "r0*", "r1*", "ra", "rar", "rm", "rmvb", "sea", "sit",
    "sitx", "tar", "tif", "tiff", "wav", "wma", "wmv", "z", "zip",
];

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FileTypesConfig {
    pub file_types: Vec<String>,
    #[serde(default = "default_intercept_enabled")]
    pub intercept_enabled: bool,
}

fn default_intercept_enabled() -> bool {
    true
}

impl Default for FileTypesConfig {
    fn default() -> Self {
        Self {
            file_types: DEFAULT_FILE_TYPES.iter().map(|s| s.to_string()).collect(),
            intercept_enabled: true,
        }
    }
}

fn file_types_path() -> PathBuf {
    crate::utils::path::video_tool_data_dir().join("file-types.json")
}

pub fn load_config() -> FileTypesConfig {
    let path = file_types_path();
    if path.exists() {
        let data = std::fs::read_to_string(&path).unwrap_or_default();
        serde_json::from_str(&data).unwrap_or_default()
    } else {
        let config = FileTypesConfig::default();
        save_config(&config);
        config
    }
}

pub fn save_config(config: &FileTypesConfig) {
    let path = file_types_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        std::fs::write(path, json).ok();
    }
}
