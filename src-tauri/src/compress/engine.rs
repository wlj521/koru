use std::path::Path;
use std::process::Stdio;

use tokio::process::Command;

use super::store::CompressParams;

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

    pub async fn compress(
        &self,
        input: &Path,
        output: &Path,
        params: &CompressParams,
    ) -> Result<(), String> {
        let args = self.build_args(input, output, params)?;
        let output_result = self
            .new_command()
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("ffmpeg compress exec: {e}"))?;

        if !output_result.status.success() {
            let stderr = String::from_utf8_lossy(&output_result.stderr);
            let last_line = stderr.lines().last().unwrap_or("").trim();
            return Err(format!(
                "ffmpeg failed (exit {:?}): {}",
                output_result.status.code(),
                last_line
            ));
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
            "-i".into(),
            input.to_string_lossy().into_owned(),
        ];

        match params.mode.as_str() {
            "compress" => {
                args.push("-map".into());
                args.push("0:v:0?".into());
                args.push("-map".into());
                args.push("0:a:0?".into());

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
                if let Some(resolution) = &params.resolution {
                    args.push("-vf".into());
                    args.push(format!("scale={resolution}"));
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

                if let Some(resolution) = &params.resolution {
                    args.push("-vf".into());
                    args.push(format!("scale={resolution}"));
                    args.push("-c:v".into());
                    args.push(
                        params
                            .encoder
                            .clone()
                            .unwrap_or_else(|| "libx264".into()),
                    );
                }
                if let Some(fps) = params.fps {
                    args.push("-r".into());
                    args.push(fps.to_string());
                    args.push("-c:v".into());
                    args.push(
                        params
                            .encoder
                            .clone()
                            .unwrap_or_else(|| "libx264".into()),
                    );
                }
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
