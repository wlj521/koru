use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tokio::io::AsyncReadExt;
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
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let mut child = self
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
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg exec: {e}"))?;

        // 合并是本项目唯一"必然阻塞数秒到数十秒"的步骤。原先用 output() 等它跑完，
        // 期间既不能取消也没有超时：用户点暂停后合并会继续做完，最终把暂停状态
        // 覆盖成"已完成"。这里改成轮询 try_wait，并单独把 stderr 读干——否则管道
        // 写满会让 ffmpeg 卡在写 stderr 上，try_wait 永远等不到退出。
        let mut stderr_pipe = child.stderr.take();
        let stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(pipe) = stderr_pipe.as_mut() {
                let _ = pipe.read_to_end(&mut buf).await;
            }
            buf
        });

        let status = loop {
            if cancel.load(Ordering::SeqCst) {
                // kill() 内部已包含 wait，避免留下僵尸进程。
                let _ = child.kill().await;
                let _ = stderr_task.await;
                return Err(crate::download::types::paused_error());
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => tokio::time::sleep(Duration::from_millis(100)).await,
                Err(e) => return Err(format!("ffmpeg merge wait: {e}")),
            }
        };

        let stderr = stderr_task.await.unwrap_or_default();
        if !status.success() {
            let stderr = String::from_utf8_lossy(&stderr);
            return Err(format!(
                "ffmpeg merge failed with exit code {:?}: {}",
                status.code(),
                stderr.lines().last().unwrap_or("").trim()
            ));
        }
        Ok(())
    }

    /// remux 只是换容器，不会很慢，但耗时与文件大小基本线性相关。
    /// 固定 120 秒对大文件偏紧（机械盘 + 杀软扫描下，10GB 的 4K 文件可能超时，
    /// 会被误判成失败并退化成 .ts）。按 10MB/s 的下限放宽，并留一个上限。
    fn remux_timeout_secs(input_bytes: u64) -> u64 {
        let scaled = 120 + input_bytes / (10 * 1024 * 1024);
        scaled.min(1800)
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

        let input_bytes = tokio::fs::metadata(input)
            .await
            .map(|meta| meta.len())
            .unwrap_or(0);
        let limit = Duration::from_secs(Self::remux_timeout_secs(input_bytes));
        match tokio::time::timeout(limit, child.wait()).await {
            Ok(Ok(status)) if status.success() => Ok(()),
            Ok(Ok(status)) => Err(format!(
                "ffmpeg remux failed with exit code {:?}",
                status.code()
            )),
            Ok(Err(e)) => Err(format!("ffmpeg remux error: {e}")),
            Err(_) => {
                // 超时：尝试杀进程。
                let _ = child.kill().await;
                Err(format!("ffmpeg remux 超时（{}秒）", limit.as_secs()))
            }
        }
    }

    pub async fn extract_audio_to_mp3(
        &self,
        input: &Path,
        output: &Path,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        let mut child = self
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
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg mp3: {e}"))?;

        // 全片 libmp3lame 重编码可能跑几分钟，沿用 merge_audio_video 的做法：
        // 轮询 try_wait 以便及时响应暂停，并单独把 stderr 读干——否则管道写满会让
        // ffmpeg 卡在写日志上，永远等不到退出。
        let mut stderr_pipe = child.stderr.take();
        let stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(pipe) = stderr_pipe.as_mut() {
                let _ = pipe.read_to_end(&mut buf).await;
            }
            buf
        });

        // 超时口径与 remux 一致：按输入大小放宽，避免大文件在慢盘/杀软下被误判。
        let input_bytes = tokio::fs::metadata(input)
            .await
            .map(|meta| meta.len())
            .unwrap_or(0);
        let timeout = Duration::from_secs(Self::remux_timeout_secs(input_bytes));
        let started = Instant::now();

        let status = loop {
            if cancel.load(Ordering::SeqCst) {
                let _ = child.kill().await;
                let _ = stderr_task.await;
                let _ = tokio::fs::remove_file(output).await;
                return Err(crate::download::types::paused_error());
            }
            if started.elapsed() >= timeout {
                let _ = child.kill().await;
                let _ = stderr_task.await;
                let _ = tokio::fs::remove_file(output).await;
                return Err(format!(
                    "ffmpeg mp3 超时（{}秒，输入 {} 字节）",
                    timeout.as_secs(),
                    input_bytes
                ));
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => tokio::time::sleep(Duration::from_millis(100)).await,
                Err(e) => {
                    let _ = child.kill().await;
                    let _ = stderr_task.await;
                    let _ = tokio::fs::remove_file(output).await;
                    return Err(format!("ffmpeg mp3 wait: {e}"));
                }
            }
        };

        let stderr = stderr_task.await.unwrap_or_default();
        if !status.success() {
            let stderr = String::from_utf8_lossy(&stderr);
            return Err(format!(
                "ffmpeg mp3 conversion failed with exit code {:?}: {}",
                status.code(),
                stderr.lines().last().unwrap_or("").trim()
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Ffmpeg;

    /// 固定 120 秒对大文件偏紧：10GB 的 4K 文件在机械盘 / 杀软扫描下 remux
    /// 可能超过 120s，被误判成超时后整单退化。超时应当随输入大小放宽。
    #[test]
    fn remux_timeout_scales_with_input_size() {
        assert_eq!(Ffmpeg::remux_timeout_secs(0), 120);
        // 1GiB => 120 + 102 秒
        assert_eq!(Ffmpeg::remux_timeout_secs(1024 * 1024 * 1024), 222);
        // 极大输入被上限截断，避免变相"永不超时"
        assert_eq!(Ffmpeg::remux_timeout_secs(u64::MAX / 2), 1800);
    }
}
