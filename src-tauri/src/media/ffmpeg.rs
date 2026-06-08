use std::path::Path;
use std::process::Stdio;

use tokio::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Clone)]
pub struct Ffmpeg {
    bin: String,
}

impl Ffmpeg {
    pub fn new() -> Self {
        let bin = Self::find_binary().unwrap_or_else(|| "ffmpeg".into());
        Self { bin }
    }

    #[allow(dead_code)]
    pub fn with_binary(bin: &str) -> Self {
        Self {
            bin: bin.to_string(),
        }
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
            let base = PathBuf::from(local).join("VideoTool");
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

    pub async fn merge_audio_video(
        &self,
        audio: &Path,
        video: &Path,
        output: &Path,
    ) -> Result<(), String> {
        let output_result = self.new_command()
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
        let status = self.new_command()
            .args([
                "-i",
                &input.to_string_lossy(),
                "-c",
                "copy",
                &output.to_string_lossy(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map_err(|e| format!("ffmpeg remux: {e}"))?;

        if !status.success() {
            return Err(format!(
                "ffmpeg remux failed with exit code {:?}",
                status.code()
            ));
        }
        Ok(())
    }

    pub async fn extract_audio_to_mp3(&self, input: &Path, output: &Path) -> Result<(), String> {
        let status = self.new_command()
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

    pub async fn embed_subtitles(
        &self,
        video: &Path,
        subtitle_files: &[std::path::PathBuf],
        output: &Path,
    ) -> Result<(), String> {
        if subtitle_files.is_empty() {
            return Err("no subtitle files to embed".to_string());
        }

        let is_mkv = output
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("mkv"))
            .unwrap_or(false);
        let sub_codec = if is_mkv { "srt" } else { "mov_text" };

        let mut args: Vec<String> = vec!["-y".into(), "-hide_banner".into()];

        args.push("-i".into());
        args.push(video.to_string_lossy().into_owned());

        for sub in subtitle_files {
            args.push("-i".into());
            args.push(sub.to_string_lossy().into_owned());
        }

        args.push("-map".into());
        args.push("0:v:0?".into());
        args.push("-map".into());
        args.push("0:a:0?".into());

        for i in 0..subtitle_files.len() {
            args.push("-map".into());
            args.push(format!("{}", i + 1));
        }

        args.push("-c:v".into());
        args.push("copy".into());
        args.push("-c:a".into());
        args.push("copy".into());
        args.push("-c:s".into());
        args.push(sub_codec.into());

        args.push(output.to_string_lossy().into_owned());

        let output_result = self
            .new_command()
            .args(&args)
            .output()
            .await
            .map_err(|e| format!("ffmpeg embed subs exec: {e}"))?;

        if !output_result.status.success() {
            let stderr = String::from_utf8_lossy(&output_result.stderr);
            return Err(format!(
                "ffmpeg embed subtitles failed with exit code {:?}: {}",
                output_result.status.code(),
                stderr.lines().last().unwrap_or("").trim()
            ));
        }
        Ok(())
    }
}
