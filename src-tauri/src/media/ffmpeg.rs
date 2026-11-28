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
    let fallback = crate::utils::path::platform_binary_name("ffprobe");
    let fname = p
        .file_name()
        .map(|f| f.to_string_lossy().replace("ffmpeg", "ffprobe"))
        .unwrap_or_else(|| fallback.clone());
    let candidate = parent.join(&fname);
    if candidate.exists() {
        candidate.to_string_lossy().into_owned()
    } else if parent.join(&fallback).exists() {
        parent.join(&fallback).to_string_lossy().into_owned()
    } else {
        "ffprobe".into()
    }
}

fn ffmpeg_output_works(path: &Path) -> bool {
    let mut cmd = std::process::Command::new(path);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd.output().is_ok()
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
        let tool_name = crate::utils::path::platform_binary_name("ffmpeg");

        for base in &[cwd, exe_dir] {
            candidates.push(base.join(&tool_name));
            candidates.push(base.join("ffmpeg").join(&tool_name));
            candidates.push(base.join("..").join("ffmpeg").join(&tool_name));
            candidates.push(base.join("_up_").join("ffmpeg").join(&tool_name));
            candidates.push(base.join("resources").join(&tool_name));
            candidates.push(base.join("resources").join("ffmpeg").join(&tool_name));

            #[cfg(target_os = "macos")]
            {
                // Tauri app bundle: Contents/MacOS -> Contents/Resources
                candidates.push(base.join("..").join("Resources").join(&tool_name));
                candidates.push(
                    base.join("..")
                        .join("Resources")
                        .join("ffmpeg")
                        .join(&tool_name),
                );
            }

            #[cfg(all(unix, not(target_os = "macos")))]
            {
                // deb / AppImage resource layouts.
                candidates.push(
                    base.join("..")
                        .join("lib")
                        .join("Koru")
                        .join("ffmpeg")
                        .join(&tool_name),
                );
                candidates.push(
                    base.join("..")
                        .join("lib")
                        .join("koru")
                        .join("ffmpeg")
                        .join(&tool_name),
                );
            }
        }

        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local).join("Koru");
            candidates.push(base.join(&tool_name));
            candidates.push(base.join("ffmpeg").join(&tool_name));
            candidates.push(base.join("_up_").join("ffmpeg").join(&tool_name));
        }

        candidates.push(PathBuf::from("ffmpeg"));
        candidates.push(PathBuf::from("ffmpeg.exe"));

        let found = candidates
            .into_iter()
            .find(|p| p.exists() && ffmpeg_output_works(p));
        if let Some(path) = found {
            return Some(path.to_string_lossy().into_owned());
        }

        // Bare names are not real files in the cwd; let the OS search PATH.
        for name in ["ffmpeg", "ffmpeg.exe"] {
            if ffmpeg_output_works(Path::new(name)) {
                return Some(name.to_string());
            }
        }
        None
    }

    pub fn is_available(&self) -> bool {
        ffmpeg_output_works(Path::new(&self.bin))
    }

    pub fn binary(&self) -> &str {
        &self.bin
    }

    fn new_command(&self) -> Command {
        let mut cmd = Command::new(&self.bin);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                                        // 下载任务被 abort 时，tokio 只 drop 掉 `Child`，默认**不杀进程**——
                                        // ffmpeg 会变成孤儿继续写目标文件，用户看到的是「任务停了但磁盘还在动」。
                                        // 正常取消路径会显式 kill，这里兜住 abort / panic / 提前 return 的情况。
        cmd.kill_on_drop(true);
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

    /// 进程是否仍存在。
    ///
    /// 用 `OpenProcess` 而不是 `tasklist`：后者每次要起一个进程、耗时上百毫秒，
    /// 轮询几十次会把测试拖到几十秒，正好拖过子进程自然结束的时间点，
    /// 于是测试会在「进程自己跑完了」的情况下假通过。
    fn process_is_alive(pid: u32) -> bool {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
            use windows_sys::Win32::System::Threading::{
                GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            };
            // SAFETY: 只查询进程状态，句柄立即关闭。
            unsafe {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if handle.is_null() {
                    return false;
                }
                let mut code = 0u32;
                let ok = GetExitCodeProcess(handle, &mut code) != 0;
                CloseHandle(handle);
                ok && code == STILL_ACTIVE as u32
            }
        }
        #[cfg(not(windows))]
        {
            std::process::Command::new("kill")
                .args(["-0", &pid.to_string()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
    }

    /// 下载任务被 abort 时，tokio 只会 drop 掉 `Child`，**不会**杀进程——
    /// ffmpeg 会变成孤儿继续写目标文件。`kill_on_drop(true)` 让 drop 也杀进程。
    ///
    /// 用一个长 sleep 模拟 ffmpeg：drop 之后该 pid 必须已经不存在。
    #[tokio::test]
    async fn dropping_a_spawned_child_kills_the_process() {
        let ffmpeg = Ffmpeg {
            // 绝对路径：Git Bash 的 PATH 里有同名程序，会抢在系统程序之前。
            bin: if cfg!(windows) {
                r"C:\Windows\System32\PING.EXE"
            } else {
                "sleep"
            }
            .to_string(),
        };
        let mut cmd = ffmpeg.new_command();
        // 必须真的跑几十秒：若子进程秒退，这条测试会在什么都没验证的情况下通过。
        // 直接调 PING.EXE（不经 shell），避免 `>` 被当成参数。
        #[cfg(windows)]
        cmd.args(["-n", "30", "127.0.0.1"]);
        #[cfg(not(windows))]
        cmd.arg("30");

        let child = cmd.spawn().expect("spawn test child");
        let pid = child.id().expect("child should have a pid");
        // 先确认它真的活着，否则「drop 后进程没了」可能只是它自己秒退了。
        assert!(process_is_alive(pid), "测试子进程应当仍在运行");
        drop(child);

        // drop 是同步的，但进程退出需要一点时间；轮询确认它确实没了。
        let mut dead = false;
        for _ in 0..50 {
            if !process_is_alive(pid) {
                dead = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert!(dead, "drop 之后子进程 {pid} 仍在运行（会成为孤儿）");
    }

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
