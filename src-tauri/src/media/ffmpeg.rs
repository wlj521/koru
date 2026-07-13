use std::path::Path;
use std::process::Stdio;

use tokio::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

/// Derive the ffprobe path from an ffmpeg binary path: swap only the filename
/// (keeping the directory), fall back to ffprobe.exe in the same dir, then bare "ffprobe".
pub(crate) fn ffprobe_path_from(ffmpeg_bin: &str) -> String {
    let p = Path::new(ffmpeg_bin);
    let parent = p.parent().unwrap_or(Path::new("."));
    let fname = p
        .file_name()
        .map(|f| f.to_string_lossy().replace("ffmpeg", "ffprobe"))
        .unwrap_or_else(|| "ffprobe.exe".into());
    let candidate = parent.join(&fname);
    if candidate.exists() {
        candidate.to_string_lossy().into_owned()
    } else if parent.join("ffprobe.exe").exists() {
        parent.join("ffprobe.exe").to_string_lossy().into_owned()
    } else {
        "ffprobe".into()
    }
}

#[derive(Clone)]
pub struct Ffmpeg {
    bin: String,
}

impl Ffmpeg {
    pub fn new() -> Self {
        let bin = Self::find_binary().unwrap_or_else(|| "ffmpeg".into());
        Self { bin }
    }

    pub fn find_binary() -> Option<String> {
        use std::path::PathBuf;

        let cwd = std::env::current_dir().unwrap_or_default();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_default();

        let mut candidates: Vec<PathBuf> = Vec::new();

        for base in &[cwd, exe_dir] {
            candidates.push(base.join("ffmpeg.exe"));
            candidates.push(base.join("ffmpeg").join("ffmpeg.exe"));
            candidates.push(base.join("..").join("ffmpeg").join("ffmpeg.exe"));
            candidates.push(base.join("_up_").join("ffmpeg").join("ffmpeg.exe"));
            candidates.push(base.join("resources").join("ffmpeg.exe"));
        }

        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local).join("Koru");
            candidates.push(base.join("ffmpeg.exe"));
            candidates.push(base.join("ffmpeg").join("ffmpeg.exe"));
            candidates.push(base.join("_up_").join("ffmpeg").join("ffmpeg.exe"));
        }

        candidates.push(PathBuf::from("ffmpeg"));
        candidates.push(PathBuf::from("ffmpeg.exe"));

        candidates
            .into_iter()
            .filter(|p| p.exists())
            .find(|p| {
                let mut cmd = std::process::Command::new(p);
                cmd.arg("-version");
                #[cfg(target_os = "windows")]
                cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                cmd.output().is_ok()
            })
            .map(|p| p.to_string_lossy().into_owned())
    }

    pub fn is_available(&self) -> bool {
        let mut cmd = std::process::Command::new(&self.bin);
        cmd.arg("-version");
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        cmd.output().is_ok()
    }

    pub fn binary(&self) -> &str {
        &self.bin
    }

    fn new_command(&self) -> Command {
        let mut cmd = Command::new(&self.bin);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        cmd
    }

    /// 用 ffprobe 检查首条音轨是否已是 mp3 编码（是则无需再转码为 mp3）
    pub async fn first_audio_is_mp3(&self, input: &Path) -> bool {
        let ffprobe_bin = ffprobe_path_from(&self.bin);
        let result = Command::new(&ffprobe_bin)
            .args([
                "-v",
                "quiet",
                "-select_streams",
                "a:0",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "csv=p=0",
                &input.to_string_lossy(),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .await;
        match result {
            Ok(output) => String::from_utf8_lossy(&output.stdout)
                .trim()
                .eq_ignore_ascii_case("mp3"),
            Err(_) => false, // ffprobe 失败时保守处理，走转码
        }
    }

    pub async fn merge_audio_video(
        &self,
        audio: &Path,
        video: &Path,
        output: &Path,
    ) -> Result<(), String> {
        let output_result = self
            .new_command()
            .args([
                "-y",
                "-hide_banner",
                "-i",
                &video.to_string_lossy(),
                "-i",
                &audio.to_string_lossy(),
                "-map",
                "0:v:0?",
                "-map",
                "1:a:0?",
                "-c",
                "copy",
                "-shortest",
                &output.to_string_lossy(),
            ])
            .output()
            .await
            .map_err(|e| format!("ffmpeg exec: {e}"))?;

        if !output_result.status.success() {
            let stderr = String::from_utf8_lossy(&output_result.stderr);
            return Err(format!(
                "ffmpeg merge failed with exit code {:?}: {}",
                output_result.status.code(),
                stderr.lines().last().unwrap_or("").trim()
            ));
        }
        Ok(())
    }

    pub async fn remux_to_mp4(&self, input: &Path, output: &Path) -> Result<(), String> {
        let mut child = self
            .new_command()
            .args([
                "-y",
                "-hide_banner",
                "-i",
                &input.to_string_lossy(),
                "-c",
                "copy",
                &output.to_string_lossy(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("ffmpeg remux: {e}"))?;

        // remux 只是换容器，不会很慢。超时 120 秒。
        match tokio::time::timeout(std::time::Duration::from_secs(120), child.wait()).await {
            Ok(Ok(status)) if status.success() => Ok(()),
            Ok(Ok(status)) => Err(format!(
                "ffmpeg remux failed with exit code {:?}",
                status.code()
            )),
            Ok(Err(e)) => Err(format!("ffmpeg remux error: {e}")),
            Err(_) => {
                // 超时：尝试杀进程。
                let _ = child.kill().await;
                Err("ffmpeg remux 超时（120秒）".to_string())
            }
        }
    }

    pub async fn extract_audio_to_mp3(&self, input: &Path, output: &Path) -> Result<(), String> {
        let status = self
            .new_command()
            .args([
                "-y",
                "-i",
                &input.to_string_lossy(),
                "-vn",
                "-map",
                "0:a:0?",
                "-c:a",
                "libmp3lame",
                "-q:a",
                "2",
                &output.to_string_lossy(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map_err(|e| format!("ffmpeg mp3: {e}"))?;

        if !status.success() {
            return Err(format!(
                "ffmpeg mp3 conversion failed with exit code {:?}",
                status.code()
            ));
        }
        Ok(())
    }
}
