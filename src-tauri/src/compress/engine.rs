use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::process::Command;

use super::store::CompressParams;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct VideoProbeInfo {
    pub bitrate: Option<u64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_bitrate: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<f64>,
}

#[derive(Clone)]
#[allow(dead_code)]
pub(crate) struct CompressEngine {
    ffmpeg_bin: String,
}

impl CompressEngine {
    pub fn new(ffmpeg_bin: String) -> Self {
        Self { ffmpeg_bin }
    }

    pub fn binary(&self) -> &str {
        &self.ffmpeg_bin
    }

    fn new_command(&self) -> Command {
        let mut cmd = Command::new(&self.ffmpeg_bin);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        cmd
    }

    pub async fn probe(&self, input: &Path) -> Result<VideoProbeInfo, String> {
        // Derive ffprobe path: only replace the filename, not the directory name
        let ffprobe_bin = {
            let p = Path::new(&self.ffmpeg_bin);
            let parent = p.parent().unwrap_or(Path::new("."));
            let fname = p.file_name()
                .map(|f| f.to_string_lossy().replace("ffmpeg", "ffprobe"))
                .unwrap_or_else(|| "ffprobe.exe".into());
            let candidate = parent.join(&fname);
            if candidate.exists() {
                candidate.to_string_lossy().into_owned()
            } else {
                // Fallback: try ffprobe.exe in same directory
                parent.join("ffprobe.exe")
                    .exists()
                    .then(|| parent.join("ffprobe.exe").to_string_lossy().into_owned())
                    .unwrap_or_else(|| "ffprobe".into())
            }
        };

        let output_result = Command::new(&ffprobe_bin)
            .args([
                "-v", "quiet",
                "-print_format", "json",
                "-show_format",
                "-show_streams",
                &input.to_string_lossy(),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("ffprobe exec: {e}"))?;

        if !output_result.status.success() {
            return Err(format!("ffprobe failed (exit {:?})", output_result.status.code()));
        }

        let json_str = String::from_utf8_lossy(&output_result.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&json_str)
            .map_err(|e| format!("ffprobe parse: {e}"))?;

        let format = &parsed["format"];
        let bitrate = format["bit_rate"]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok());

        let mut video_codec = None;
        let mut audio_codec = None;
        let mut audio_bitrate = None;
        let mut width = None;
        let mut height = None;

        if let Some(streams) = parsed["streams"].as_array() {
            for stream in streams {
                let codec_type = stream["codec_type"].as_str().unwrap_or("");
                if codec_type == "video" && video_codec.is_none() {
                    video_codec = stream["codec_name"].as_str().map(|s| s.to_string());
                    width = stream["width"].as_u64().map(|v| v as u32);
                    height = stream["height"].as_u64().map(|v| v as u32);
                } else if codec_type == "audio" && audio_codec.is_none() {
                    audio_codec = stream["codec_name"].as_str().map(|s| s.to_string());
                    audio_bitrate = stream["bit_rate"]
                        .as_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .or_else(|| {
                            // Fallback: try tags/BSI for formats like MP3
                            stream["tags"]["BPS-eng"].as_str()
                                .and_then(|s| s.parse::<u64>().ok())
                        });
                }
            }
        }

        let duration = format["duration"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok());

        Ok(VideoProbeInfo {
            bitrate,
            video_codec,
            audio_codec,
            audio_bitrate,
            width,
            height,
            duration,
        })
    }

    pub async fn compress_with_progress<F>(
        &self,
        input: &Path,
        output: &Path,
        params: &CompressParams,
        total_duration: Option<f64>,
        on_progress: Option<F>,
        cancel: Option<Arc<AtomicBool>>,
    ) -> Result<(), String>
    where
        F: Fn(f64),
    {
        let args = self.build_args(input, output, params)?;
        let mut child = self
            .new_command()
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg compress exec: {e}"))?;

        if let Some(ref cancel_flag) = cancel {
            if let Some(pid) = child.id() {
                let flag = Arc::clone(cancel_flag);
                tokio::spawn(async move {
                    loop {
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                        if flag.load(Ordering::SeqCst) {
                            #[cfg(target_os = "windows")]
                            {
                                use std::os::windows::process::CommandExt;
                                let _ = std::process::Command::new("taskkill")
                                    .args(["/F", "/T", "/PID", &pid.to_string()])
                                    .creation_flags(0x08000000)
                                    .output();
                            }
                            #[cfg(not(target_os = "windows"))]
                            {
                                unsafe { libc::kill(pid as i32, libc::SIGKILL); }
                            }
                            break;
                        }
                    }
                });
            }
        }

        use tokio::io::AsyncReadExt;
        let mut stderr = child.stderr.take().ok_or("failed to capture stderr")?;

        // Use pre-probed duration; fall back to parsing from ffmpeg stderr
        let mut known_duration = total_duration;

        let mut buf = Vec::with_capacity(4096);
        let mut tmp = [0u8; 4096];
        loop {
            let n = match stderr.read(&mut tmp).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            buf.extend_from_slice(&tmp[..n]);

            // Process complete lines (ffmpeg uses \r between progress blocks, \n within)
            while let Some(pos) = buf.iter().position(|&b| b == b'\r' || b == b'\n') {
                let line_bytes: Vec<u8> = buf.drain(..=pos).collect();
                let line: String = line_bytes.iter()
                    .filter(|&&b| b >= 0x20 || b == b'\t')
                    .map(|&b| b as char)
                    .collect();
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }

                // Fallback: parse "Duration: HH:MM:SS.ss" from ffmpeg startup output
                if known_duration.is_none() {
                    if let Some(dur) = parse_duration_line(trimmed) {
                        known_duration = Some(dur);
                    }
                }

                if let Some(time_pos) = trimmed.find("time=") {
                    let time_part = &trimmed[time_pos + 5..];
                    let time_str = time_part.split_whitespace().next().unwrap_or("");
                    if let Some(current) = parse_ffmpeg_time(time_str) {
                        if let Some(total) = known_duration {
                            if total > 0.0 {
                                let progress = (current / total * 100.0).min(99.0);
                                if let Some(ref cb) = on_progress {
                                    cb(progress);
                                }
                            }
                        }
                    }
                }
            }

            // Prevent buffer growth if no line terminator found in huge data
            if buf.len() > 65536 {
                buf.clear();
            }
        }

        let status = child
            .wait()
            .await
            .map_err(|e| format!("ffmpeg wait: {e}"))?;

        if !status.success() {
            return Err(format!("ffmpeg failed (exit {:?})", status.code()));
        }
        Ok(())
    }

    fn build_args(
        &self,
        input: &Path,
        output: &Path,
        params: &CompressParams,
    ) -> Result<Vec<String>, String> {
        let mut args: Vec<String> = vec![
            "-y".into(),
            "-hide_banner".into(),
            "-stats_period".into(),
            "0.5".into(),
            "-i".into(),
            input.to_string_lossy().into_owned(),
        ];

        match params.mode.as_str() {
            "compress" => {
                args.push("-map".into());
                args.push("0:v:0?".into());
                args.push("-map".into());
                args.push("0:a:0?".into());

                if let Some(ref video_bitrate) = params.video_bitrate {
                    args.push("-c:v".into());
                    args.push(
                        params.encoder.as_deref().unwrap_or("libx264").into(),
                    );
                    if let Some(preset) = &params.preset {
                        args.push("-preset".into());
                        args.push(preset.clone());
                    }
                    args.push("-b:v".into());
                    args.push(video_bitrate.clone());
                    // Add maxrate + bufsize to enforce bitrate cap (prevents overshooting)
                    args.push("-maxrate".into());
                    args.push(video_bitrate.clone());
                    // bufsize = 2x bitrate for reasonable rate control window
                    let br_kbps: u64 = video_bitrate
                        .trim_end_matches('k')
                        .trim_end_matches('K')
                        .parse()
                        .unwrap_or(0);
                    if br_kbps > 0 {
                        args.push("-bufsize".into());
                        args.push(format!("{}k", br_kbps * 2));
                    }
                } else {
                    let encoder = params.encoder.as_deref().unwrap_or("libx264");
                    args.push("-c:v".into());
                    args.push(encoder.into());

                    if let Some(crf) = params.crf {
                        args.push("-crf".into());
                        args.push(crf.to_string());
                    }
                    if let Some(preset) = &params.preset {
                        args.push("-preset".into());
                        args.push(preset.clone());
                    }
                    if let Some(ref maxrate) = params.maxrate {
                        args.push("-maxrate".into());
                        args.push(maxrate.clone());
                        let buf = maxrate.replace("k", "000").replace("K", "000");
                        if let Ok(buf_val) = buf.parse::<u64>() {
                            args.push("-bufsize".into());
                            args.push(format!("{}k", buf_val / 1000));
                        }
                    }
                }

                if let Some(resolution) = &params.resolution {
                    // Convert resolution string (e.g. "1080p", "720p") to ffmpeg scale filter
                    let height = resolution.trim_end_matches('p').trim_end_matches('P');
                    if height.parse::<u32>().is_ok() {
                        args.push("-vf".into());
                        args.push(format!("scale=-2:{height}"));
                    }
                }
                if let Some(fps) = params.fps {
                    args.push("-r".into());
                    args.push(fps.to_string());
                }

                let audio_codec = params.audio_codec.as_deref().unwrap_or("aac");
                args.push("-c:a".into());
                args.push(audio_codec.into());
                if let Some(bitrate) = &params.audio_bitrate {
                    args.push("-b:a".into());
                    args.push(bitrate.clone());
                }
                if let Some(sr) = params.audio_sample_rate {
                    args.push("-ar".into());
                    args.push(sr.to_string());
                }
            }
            "convert" => {
                args.push("-map".into());
                args.push("0".into());
                args.push("-c".into());
                args.push("copy".into());
            }
            "extract_audio" => {
                args.push("-vn".into());
                args.push("-map".into());
                args.push("0:a:0?".into());

                let audio_codec = params.audio_codec.as_deref().unwrap_or("libmp3lame");
                args.push("-c:a".into());
                args.push(audio_codec.into());
                if let Some(bitrate) = &params.audio_bitrate {
                    args.push("-b:a".into());
                    args.push(bitrate.clone());
                }
                if let Some(sr) = params.audio_sample_rate {
                    args.push("-ar".into());
                    args.push(sr.to_string());
                }
            }
            other => {
                return Err(format!("unknown compress mode: {other}"));
            }
        }

        args.push(output.to_string_lossy().into_owned());
        Ok(args)
    }
}

fn parse_ffmpeg_time(time: &str) -> Option<f64> {
    let parts: Vec<&str> = time.split(':').collect();
    if parts.len() == 3 {
        let h: f64 = parts[0].parse().ok()?;
        let m: f64 = parts[1].parse().ok()?;
        let s: f64 = parts[2].parse().ok()?;
        Some(h * 3600.0 + m * 60.0 + s)
    } else {
        None
    }
}

/// Parse "Duration: HH:MM:SS.ss" from ffmpeg stderr header output.
fn parse_duration_line(line: &str) -> Option<f64> {
    let pos = line.find("Duration:")?;
    let rest = &line[pos + 9..];
    let time_str = rest.split_whitespace().next()?.trim_end_matches(',');
    parse_ffmpeg_time(time_str)
}
