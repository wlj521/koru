# 视频压缩 v2 实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 将现有视频压缩功能从"目标比例压缩"重构为 HandBrake 风格 CRF 质量控制模式。

**Architecture:** Rust 后端 CompressParams 扩展为 20+ 字段（去掉 target_ratio，新增 tune/profile/level/滤镜/硬件加速等）；engine.rs 新增 `build_filter_args()`，删除所有 target_ratio 自适应逻辑；前端从单文件 CompressWindow.vue 拆分为 9 个组件放入 `src/components/compress/` 目录。

**Tech Stack:** Rust + Tauri 2.x + Vue 3 + ffmpeg

---

### Task 1: 重写 CompressParams 结构体（store.rs）

**Files:**
- Modify: `src-tauri/src/compress/store.rs:12-28`

- [ ] **Step 1: 替换 CompressParams**

删除旧的 `CompressParams`，替换为新版本：

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CompressParams {
    // === 基础 ===
    pub mode: String, // "compress" | "convert" | "extract_audio"
    pub encoder: Option<String>, // "libx264" | "libx265" | "libsvtav1" | "libvpx-vp9"
    pub crf: Option<u32>,
    pub preset: Option<String>, // ultrafast~veryslow
    pub resolution: Option<String>, // 原始 / 1080p / 720p / 480p / 360p
    pub fps: Option<u32>,

    // === 视频高级 ===
    pub tune: Option<String>, // film/animation/grain/fastdecode/zerolatency
    pub profile: Option<String>, // baseline/main/high
    pub level: Option<String>, // 3.0/3.1/4.0/4.1/5.0/5.1/6.0/6.1
    pub fps_limit: Option<String>, // 原始/60/30/24
    pub start_time: Option<String>, // HH:MM:SS.mmm，留空则从开头
    pub end_time: Option<String>, // HH:MM:SS.mmm，留空则到结尾

    // === 音频 ===
    pub audio_codec: Option<String>, // libfdk_aac/libmp3lame/libopus/flac/copy
    pub audio_bitrate: Option<String>,
    pub audio_sample_rate: Option<u32>,
    pub audio_channels: Option<String>, // 原始/立体声/单声道
    #[serde(default)]
    pub audio_normalize: bool,

    // === 滤镜 ===
    pub deinterlace: Option<String>, // none/yadif/bwdif
    pub denoise: Option<String>, // none/弱/中/强
    pub sharpen: Option<String>, // none/弱/中/强
    #[serde(default)]
    pub stabilize: bool,
    pub brightness: Option<i32>, // -100 ~ +100
    pub contrast: Option<i32>, // -100 ~ +100
    pub saturation: Option<i32>, // -100 ~ +100

    // === 高级 ===
    pub encoding_mode: Option<String>, // crf/abr/2pass
    pub video_bitrate: Option<String>, // abr/2pass 目标码率
    pub hardware_accel: Option<String>, // auto/disable/nvenc/amf/qsv
    pub keyint: Option<u32>,
    pub threads: Option<u32>,
    pub custom_args: Option<String>,
}
```

- [ ] **Step 2: 验证编译**

```bash
cd src-tauri && cargo check 2>&1 | head -30
```

预期：编译通过（dead_code 警告正常）

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/compress/store.rs
git commit -m "refactor: rewrite CompressParams with HandBrake-style fields"
```

---

### Task 2: 删除旧的 target_ratio 逻辑（commands.rs）

**Files:**
- Modify: `src-tauri/src/compress/commands.rs`

- [ ] **Step 1: 删除 start_compress_task 中的 target_ratio 逻辑**

在 `commands.rs` 的 `start_compress_task` 里，删除第 97-218 行（从 `if params.mode == "compress"` 到旧 CRF fallback 结束）。

替换为简洁版本：

```rust
            eprintln!("[compress] task={task_id} mode={} file_size={}",
                params.mode, file_size);

            // CRF 模式：直接用参数，不做自适应计算
            // 编码模式选择
            if let Some(ref mode) = params.encoding_mode {
                match mode.as_str() {
                    "abr" | "2pass" => {
                        // 保持 video_bitrate（前端已设置）
                        params.crf = None;
                    }
                    _ => {
                        // CRF 模式（默认），保持 crf 值
                        params.video_bitrate = None;
                    }
                }
            } else {
                // 默认 CRF
                params.video_bitrate = None;
            }
```

- [ ] **Step 2: 删除 res_rank 函数**

删除文件末尾的 `res_rank` 函数（第 463-470 行）。

- [ ] **Step 2.5: 修改 `start_compress` 命令签名**

在 `start_compress` 命令中添加 `target_format` 参数，用于格式转换模式指定输出格式：

```rust
#[tauri::command]
pub async fn start_compress(
    app: AppHandle,
    task_ids: Vec<i64>,
    params: CompressParams,
    target_format: Option<String>,  // 新增：格式转换时的目标格式（mp4/mkv/mov）
) -> Result<(), String> {
```

在格式转换模式下，用 `target_format` 修改输出文件扩展名：

```rust
// 在 start_compress_task 内部，构建输出路径时
let output_path = if params.mode == "convert" {
    if let Some(ref fmt) = target_format {
        let mut p = output_path;
        p.set_extension(fmt);
        p
    } else {
        output_path
    }
} else {
    output_path
};
```

- [ ] **Step 4: 修改 open_compress_window 窗口尺寸**

```rust
    let window = tauri::WebviewWindowBuilder::new(
        &app,
        label,
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("Koru 视频压缩")
    .inner_size(950.0, 680.0) // 改为 950x680
    .min_inner_size(700.0, 400.0)
    .resizable(true)
    .center()
    .focused(true)
    .build()
    .map_err(|e| format!("open compress window: {e}"))?;
```

- [ ] **Step 5: 修改默认 CompressParams**

在 `start_compress` 里找到第 392-405 行的默认 CompressParams，更新为：

```rust
        let params = task.params.clone().unwrap_or(CompressParams {
            mode: "compress".into(),
            encoder: Some("libx264".into()),
            crf: Some(22),
            preset: Some("medium".into()),
            resolution: None,
            fps: None,
            tune: None,
            profile: None,
            level: None,
            fps_limit: None,
            start_time: None,
            end_time: None,
            audio_codec: Some("aac".into()),
            audio_bitrate: Some("128k".into()),
            audio_sample_rate: None,
            audio_channels: None,
            audio_normalize: false,
            deinterlace: None,
            denoise: None,
            sharpen: None,
            stabilize: false,
            brightness: None,
            contrast: None,
            saturation: None,
            encoding_mode: None,
            video_bitrate: None,
            hardware_accel: None,
            keyint: None,
            threads: None,
            custom_args: None,
        });
```

- [ ] **Step 6: 验证编译**

```bash
cd src-tauri && cargo check 2>&1 | head -20
```

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/compress/commands.rs
git commit -m "refactor: remove target_ratio logic, simplify compress pipeline"
```

---

### Task 3: 重写 engine.rs 的 build_args 方法

**Files:**
- Modify: `src-tauri/src/compress/engine.rs:248-373`（build_args）

- [ ] **Step 1: 替换 build_args 方法**

将第 248-373 行的 `build_args` 替换为新版本：

```rust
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
        ];

        // 裁剪：开始时间（放在 -i 前，快速定位）
        if let Some(ref start) = params.start_time {
            if !start.is_empty() {
                args.push("-ss".into());
                args.push(start.clone());
            }
        }

        args.push("-i".into());
        args.push(input.to_string_lossy().into_owned());

        // 裁剪：结束时间
        if let Some(ref end) = params.end_time {
            if !end.is_empty() {
                args.push("-to".into());
                args.push(end.clone());
            }
        }

        match params.mode.as_str() {
            "compress" => {
                // 确定编码器（含硬件加速）
                let encoder = params.encoder.as_deref().unwrap_or("libx264");
                let actual_encoder = match params.hardware_accel.as_deref() {
                    Some("nvenc") if encoder == "libx264" => "h264_nvenc",
                    Some("nvenc") if encoder == "libx265" => "hevc_nvenc",
                    Some("qsv") if encoder == "libx264" => "h264_qsv",
                    Some("qsv") if encoder == "libx265" => "hevc_qsv",
                    _ => encoder,
                };

                // 自动检测：如果选择 auto 硬件加速，尝试 nvenc → qsv → 软件
                let actual_encoder = if matches!(params.hardware_accel.as_deref(), Some("auto")) {
                    if Self::encoder_available("h264_nvenc") { "h264_nvenc" }
                    else if Self::encoder_available("h264_qsv") { "h264_qsv" }
                    else { encoder }
                } else {
                    actual_encoder
                };

                args.push("-c:v".into());
                args.push(actual_encoder.into());

                // 编码模式
                match params.encoding_mode.as_deref().unwrap_or("crf") {
                    "abr" => {
                        if let Some(ref bitrate) = params.video_bitrate {
                            args.push("-b:v".into());
                            args.push(bitrate.clone());
                        }
                        if let Some(preset) = &params.preset {
                            args.push("-preset".into());
                            args.push(preset.clone());
                        }
                    }
                    "2pass" => {
                        // 2-pass 需要特殊处理：两次运行
                        // 暂时简化为单次 abr
                        if let Some(ref bitrate) = params.video_bitrate {
                            args.push("-b:v".into());
                            args.push(bitrate.clone());
                        }
                        if let Some(preset) = &params.preset {
                            args.push("-preset".into());
                            args.push(preset.clone());
                        }
                    }
                    _ => {
                        // CRF 模式（默认）
                        if let Some(crf) = params.crf {
                            args.push("-crf".into());
                            args.push(crf.to_string());
                        }
                        if let Some(preset) = &params.preset {
                            args.push("-preset".into());
                            args.push(preset.clone());
                        }
                    }
                }

                // tune
                if let Some(ref tune) = params.tune {
                    args.push("-tune".into());
                    args.push(tune.clone());
                }

                // profile
                if let Some(ref profile) = params.profile {
                    args.push("-profile:v".into());
                    args.push(profile.clone());
                }

                // level
                if let Some(ref level) = params.level {
                    args.push("-level".into());
                    args.push(level.clone());
                }

                // fps
                if let Some(fps) = params.fps {
                    args.push("-r".into());
                    args.push(fps.to_string());
                }

                // fps 上限（fps_limit 非"原始"时，限制输出帧率）
                if let Some(ref fl) = params.fps_limit {
                    if fl != "原始" {
                        if let Ok(fps_val) = fl.parse::<u32>() {
                            args.push("-r".into());
                            args.push(fps_val.to_string());
                        }
                    }
                }

                // 关键帧间隔
                if let Some(keyint) = params.keyint {
                    args.push("-g".into());
                    args.push(keyint.to_string());
                }

                // 并行线程
                if let Some(threads) = params.threads {
                    args.push("-threads".into());
                    args.push(threads.to_string());
                }

                // 滤镜
                let filter_args = self.build_filter_args(params);
                args.extend(filter_args);

                // 音频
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
                // 声道
                match params.audio_channels.as_deref() {
                    Some("立体声") => { args.push("-ac".into()); args.push("2".into()); }
                    Some("单声道") => { args.push("-ac".into()); args.push("1".into()); }
                    _ => {}
                }
                // 音量归一化
                if params.audio_normalize {
                    args.push("-af".into());
                    args.push("loudnorm=I=-16:TP=-1.5:LRA=11".into());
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

        // 自定义参数
        if let Some(ref custom) = params.custom_args {
            for arg in custom.split_whitespace() {
                args.push(arg.into());
            }
        }

        args.push(output.to_string_lossy().into_owned());
        Ok(args)
    }
```

- [ ] **Step 2: 新增 build_filter_args 方法**

在 `impl CompressEngine` 块内（`build_args` 方法之后）添加：

```rust
    fn build_filter_args(&self, params: &CompressParams) -> Vec<String> {
        let mut filters: Vec<String> = Vec::new();

        // 分辨率缩放
        if let Some(ref res) = params.resolution {
            if res != "原始" {
                let h = res.trim_end_matches('p').trim_end_matches('P');
                if h.parse::<u32>().is_ok() {
                    filters.push(format!("scale=-2:{h}"));
                }
            }
        }

        // 去隔行
        match params.deinterlace.as_deref() {
            Some("yadif") => filters.push("yadif".into()),
            Some("bwdif") => filters.push("bwdif".into()),
            _ => {}
        }

        // 降噪
        match params.denoise.as_deref() {
            Some("弱")  => filters.push("hqdn3d=2:1.5:3:2.25".into()),
            Some("中")  => filters.push("hqdn3d=4:3:6:4.5".into()),
            Some("强")  => filters.push("hqdn3d=8:6:12:9".into()),
            _ => {}
        }

        // 锐化
        match params.sharpen.as_deref() {
            Some("弱")  => filters.push("unsharp=3:3:1.0:3:3:0.0".into()),
            Some("中")  => filters.push("unsharp=3:3:1.5:3:3:0.5".into()),
            Some("强")  => filters.push("unsharp=5:5:2.0:5:5:1.0".into()),
            _ => {}
        }

        // 亮度/对比度/饱和度（ffmpeg eq 滤镜，值范围 -1.0~1.0）
        let b = params.brightness.unwrap_or(0);
        let c = params.contrast.unwrap_or(0);
        let s = params.saturation.unwrap_or(0);
        if b != 0 || c != 0 || s != 0 {
            let mut parts: Vec<String> = Vec::new();
            if b != 0 { parts.push(format!("brightness={:.2}", b as f64 / 100.0)); }
            if c != 0 { parts.push(format!("contrast={:.2}", 1.0 + c as f64 / 100.0)); }
            if s != 0 { parts.push(format!("saturation={:.2}", 1.0 + s as f64 / 100.0)); }
            filters.push(format!("eq={}", parts.join(":")));
        }

        // 去抖动（暂不实现 vidstab，需两次运行）
        // TODO: vidstab 需要单独处理

        if filters.is_empty() {
            return vec![];
        }

        vec!["-vf".into(), filters.join(",")]
    }

    fn encoder_available(encoder: &str) -> bool {
        std::process::Command::new("ffmpeg")
            .args(["-encoders"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(encoder))
            .unwrap_or(false)
    }
```

- [ ] **Step 3: 验证编译**

```bash
cd src-tauri && cargo check 2>&1 | grep -E "^error" | head -10
```

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/compress/engine.rs
git commit -m "refactor: rewrite build_args for CRF mode + filter engine"
```

---

### Task 4: 创建前端组件目录和类型定义

**Files:**
- Create: `src/components/compress/types.ts`
- Create: `src/components/compress/index.ts`（re-export）
- Modify: `src/App.vue:12`（更新 import 路径）

- [ ] **Step 1: 创建类型定义**

创建 `src/components/compress/types.ts`：

```typescript
export interface CompressParams {
  mode: string
  encoder: string | null
  crf: number | null
  preset: string | null
  resolution: string | null
  fps: number | null
  // 视频高级
  tune: string | null
  profile: string | null
  level: string | null
  fps_limit: string | null
  start_time: string | null
  end_time: string | null
  // 音频
  audio_codec: string | null
  audio_bitrate: string | null
  audio_sample_rate: number | null
  audio_channels: string | null
  audio_normalize: boolean
  // 滤镜
  deinterlace: string | null
  denoise: string | null
  sharpen: string | null
  stabilize: boolean
  brightness: number | null
  contrast: number | null
  saturation: number | null
  // 高级
  encoding_mode: string | null
  video_bitrate: string | null
  hardware_accel: string | null
  keyint: number | null
  threads: number | null
  custom_args: string | null
}

export interface CompressTask {
  id: number
  input_path: string
  output_path: string
  filename: string
  preset: string | null
  params: CompressParams | null
  status: string
  file_size: number
  progress: number
  error_message: string | null
  created_at: string
}

export interface VideoProbeInfo {
  bitrate: number | null
  video_codec: string | null
  audio_codec: string | null
  audio_bitrate: number | null
  width: number | null
  height: number | null
  duration: number | null
  fps: number | null
}

export const PRESETS = [
  { key: 'fast', label: '极速', encoder: 'libx264', crf: 28, preset: 'ultrafast', tune: null, profile: null, level: null, resolution: '原始', fps_limit: '原始', audio_codec: 'aac', audio_bitrate: '96k', audio_normalize: false },
  { key: 'balanced', label: '均衡', encoder: 'libx264', crf: 22, preset: 'medium', tune: null, profile: null, level: null, resolution: '原始', fps_limit: '原始', audio_codec: 'aac', audio_bitrate: '128k', audio_normalize: false },
  { key: 'quality', label: '高画质', encoder: 'libx265', crf: 20, preset: 'slow', tune: null, profile: null, level: null, resolution: '原始', fps_limit: '原始', audio_codec: 'aac', audio_bitrate: '128k', audio_normalize: false },
  { key: 'minimal', label: '极致体积', encoder: 'libx265', crf: 28, preset: 'veryslow', tune: null, profile: null, level: null, resolution: '720p', fps_limit: '30', audio_codec: 'aac', audio_bitrate: '96k', audio_normalize: false },
] as const

export type PresetKey = typeof PRESETS[number]['key']

export const MODES = [
  { key: 'compress', label: '压缩' },
  { key: 'convert', label: '格式转换' },
  { key: 'extract_audio', label: '提取音频' },
] as const

export const TARGET_FORMATS = [
  { ext: 'mp4', label: 'MP4', desc: '通用兼容，支持 H.264/H.265' },
  { ext: 'mkv', label: 'MKV', desc: '支持更多编码器，可保留字幕' },
  { ext: 'mov', label: 'MOV', desc: 'Apple 生态兼容' },
] as const

export function defaultParams(): CompressParams {
  return {
    mode: 'compress', encoder: 'libx264', crf: 22, preset: 'medium',
    resolution: '原始', fps: null, tune: null, profile: null, level: null, fps_limit: '原始',
    start_time: null, end_time: null,
    audio_codec: 'aac', audio_bitrate: '128k', audio_sample_rate: null,
    audio_channels: '原始', audio_normalize: false,
    deinterlace: 'none', denoise: 'none', sharpen: 'none', stabilize: false,
    brightness: 0, contrast: 0, saturation: 0,
    encoding_mode: 'crf', video_bitrate: null, hardware_accel: 'disable',
    keyint: null, threads: null, custom_args: null,
  }
}

export function applyPreset(presetKey: PresetKey, base: CompressParams): CompressParams {
  const p = PRESETS.find(pr => pr.key === presetKey)
  if (!p) return base
  return {
    ...base,
    encoder: p.encoder,
    crf: p.crf,
    preset: p.preset,
    tune: p.tune,
    profile: p.profile,
    level: p.level,
    resolution: p.resolution,
    fps_limit: p.fps_limit,
    audio_codec: p.audio_codec,
    audio_bitrate: p.audio_bitrate,
    audio_normalize: p.audio_normalize,
    encoding_mode: 'crf',
    video_bitrate: null,
  }
}
```

- [ ] **Step 2: 更新 App.vue 导入路径**

```bash
grep -n "CompressWindow" src/App.vue
```

修改 `src/App.vue:12`：

```diff
-import CompressWindow from './components/CompressWindow.vue'
+import CompressWindow from './components/compress/CompressWindow.vue'
```

- [ ] **Step 3: 验证前端类型检查**

```bash
npx vue-tsc --noEmit 2>&1 | grep -E "^src/components" | head -10
```

- [ ] **Step 4: Commit**

```bash
git add src/components/compress/ src/App.vue
git commit -m "feat: add compress types, presets, and component directory"
```

---

### Task 5: 创建 CompressModeTabs + CompressPresets 组件

**Files:**
- Create: `src/components/compress/CompressModeTabs.vue`
- Create: `src/components/compress/CompressPresets.vue`

- [ ] **Step 1: 创建 CompressModeTabs.vue**

```vue
<script setup lang="ts">
import { MODES } from './types'

const props = defineProps<{ mode: string }>()
const emit = defineEmits<{ 'update:mode': [value: string] }>()
</script>

<template>
  <div class="mode-tabs">
    <button
      v-for="m in MODES"
      :key="m.key"
      :class="['mode-tab', { active: mode === m.key }]"
      type="button"
      @click="emit('update:mode', m.key)"
    >{{ m.label }}</button>
  </div>
</template>

<style scoped>
.mode-tabs { display: flex; gap: 4px; }
.mode-tab {
  padding: 5px 14px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  background: var(--color-input-bg);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s;
}
.mode-tab:hover { border-color: var(--color-primary); color: var(--color-text); }
.mode-tab.active {
  background: var(--color-primary-gradient);
  border-color: transparent;
  color: var(--color-primary-text);
  font-weight: 600;
}
</style>
```

- [ ] **Step 2: 创建 CompressPresets.vue**

```vue
<script setup lang="ts">
import { PRESETS } from './types'
import type { CompressParams } from './types'

const props = defineProps<{ params: CompressParams; activePreset: string | null }>()
const emit = defineEmits<{ select: [key: string] }>()

const currentSummary = computed(() => {
  const p = props.params
  const encName = p.encoder === 'libx264' ? 'H.264'
    : p.encoder === 'libx265' ? 'H.265'
    : p.encoder ?? '-'
  return `${encName} · CRF ${p.crf ?? '-'} · ${p.resolution ?? '原始'}`
})
</script>

<template>
  <div class="presets-bar">
    <div class="presets-row">
      <button
        v-for="pr in PRESETS"
        :key="pr.key"
        :class="['preset-btn', { active: activePreset === pr.key }]"
        type="button"
        @click="emit('select', pr.key)"
      >
        <span class="preset-label">{{ pr.label }}</span>
        <span class="preset-hint">{{ pr.crf }}</span>
      </button>
      <span v-if="activePreset" class="preset-modified">（已修改）</span>
    </div>
    <div class="preset-summary">{{ currentSummary }}</div>
  </div>
</template>

<style scoped>
.presets-bar { display: flex; flex-direction: column; gap: 6px; padding: 8px 14px; }
.presets-row { display: flex; gap: 6px; align-items: center; }
.preset-btn {
  padding: 6px 16px;
  border: 1px solid var(--color-input-border);
  border-radius: 6px;
  background: var(--color-input-bg);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  cursor: pointer;
  transition: all 0.15s;
  display: flex; flex-direction: column; gap: 2px;
}
.preset-btn:hover { border-color: var(--color-primary); color: var(--color-text); }
.preset-btn.active {
  background: var(--color-primary-gradient);
  border-color: transparent;
  color: var(--color-primary-text);
}
.preset-label { font-weight: 600; }
.preset-hint { font-size: 10px; opacity: 0.7; }
.preset-modified {
  font-size: 11px;
  color: var(--color-text-muted);
  margin-left: 4px;
}
.preset-summary {
  font-size: 11px;
  color: var(--color-text-muted);
}
</style>
```

- [ ] **Step 3: Commit**

```bash
git add src/components/compress/CompressModeTabs.vue src/components/compress/CompressPresets.vue
git commit -m "feat: add CompressModeTabs and CompressPresets components"
```

---

### Task 6: 创建参数面板子标签组件（4 个文件）

**Files:**
- Create: `src/components/compress/CompressVideoTab.vue`
- Create: `src/components/compress/CompressAudioTab.vue`
- Create: `src/components/compress/CompressFilterTab.vue`
- Create: `src/components/compress/CompressAdvancedTab.vue`
- Create: `src/components/compress/CompressParams.vue`

- [ ] **Step 1: 创建 CompressVideoTab.vue**

```vue
<script setup lang="ts">
import type { CompressParams } from './types'
const props = defineProps<{ params: CompressParams }>()
const emit = defineEmits<{ update: [field: string, value: any] }>()

const encoderOpts = [
  { value: 'libx264', label: 'H.264' },
  { value: 'libx265', label: 'H.265' },
  { value: 'libsvtav1', label: 'AV1' },
  { value: 'libvpx-vp9', label: 'VP9' },
]
const presetOpts = [
  { value: 'ultrafast', label: '极快' },
  { value: 'superfast', label: '超快' },
  { value: 'veryfast', label: '很快' },
  { value: 'faster', label: '较快' },
  { value: 'fast', label: '快' },
  { value: 'medium', label: '适中' },
  { value: 'slow', label: '慢' },
  { value: 'slower', label: '较慢' },
  { value: 'veryslow', label: '很慢' },
]
const tuneOpts = [
  { value: null, label: '无' },
  { value: 'film', label: '电影' },
  { value: 'animation', label: '动画' },
  { value: 'grain', label: '胶片质感' },
  { value: 'fastdecode', label: '快速解码' },
  { value: 'zerolatency', label: '低延迟' },
]
const profileOpts = [
  { value: null, label: '自动' },
  { value: 'baseline', label: '基础(baseline)' },
  { value: 'main', label: '主流(main)' },
  { value: 'high', label: '高质量(high)' },
]
const levelOpts = [null, '3.0', '3.1', '4.0', '4.1', '5.0', '5.1', '6.0', '6.1']
const resOpts = ['原始', '4K', '1080p', '720p', '480p', '360p']
const fpsOpts = ['原始', '60', '30', '24']

function crfLabel(crf: number | null): string {
  if (crf == null) return ''
  if (crf <= 18) return '近乎无损'
  if (crf <= 22) return '画质优秀'
  if (crf <= 26) return '画质良好'
  if (crf <= 30) return '画质一般'
  return '画质较差'
}
</script>

<template>
  <div class="tab-body">
    <div class="field">
      <label>编码器</label>
      <select :value="params.encoder" @change="emit('update', 'encoder', ($event.target as HTMLSelectElement).value)">
        <option v-for="o in encoderOpts" :key="o.value" :value="o.value">{{ o.label }}</option>
      </select>
    </div>

    <div class="field">
      <label>质量 (CRF)</label>
      <div class="crf-row">
        <input type="range" min="0" max="51" :value="params.crf ?? 22"
          @input="emit('update', 'crf', Number(($event.target as HTMLInputElement).value))" />
        <span class="crf-val">{{ params.crf ?? 22 }} — {{ crfLabel(params.crf) }}</span>
      </div>
    </div>

    <div class="field">
      <label>编码速度</label>
      <select :value="params.preset" @change="emit('update', 'preset', ($event.target as HTMLSelectElement).value)">
        <option v-for="o in presetOpts" :key="o.value" :value="o.value">{{ o.label }}</option>
      </select>
    </div>

    <div class="field">
      <label>画面优化</label>
      <select :value="params.tune" @change="emit('update', 'tune', ($event.target as HTMLSelectElement).value || null)">
        <option v-for="o in tuneOpts" :key="o.label" :value="o.value">{{ o.label }}</option>
      </select>
    </div>

    <div class="field-row">
      <div class="field">
        <label>编码规格</label>
        <select :value="params.profile" @change="emit('update', 'profile', ($event.target as HTMLSelectElement).value || null)">
          <option v-for="o in profileOpts" :key="o.label" :value="o.value">{{ o.label }}</option>
        </select>
      </div>
      <div class="field">
        <label>编码级别</label>
        <select :value="params.level" @change="emit('update', 'level', ($event.target as HTMLSelectElement).value || null)">
          <option v-for="o in levelOpts" :key="o ?? 'auto'" :value="o">{{ o ?? '自动' }}</option>
        </select>
      </div>
    </div>

    <div class="field-row">
      <div class="field">
        <label>分辨率上限</label>
        <select :value="params.resolution" @change="emit('update', 'resolution', ($event.target as HTMLSelectElement).value)">
          <option v-for="o in resOpts" :key="o" :value="o">{{ o }}</option>
        </select>
      </div>
      <div class="field">
        <label>帧率上限</label>
        <select :value="params.fps_limit" @change="emit('update', 'fps_limit', ($event.target as HTMLSelectElement).value)">
          <option v-for="o in fpsOpts" :key="o" :value="o">{{ o }}</option>
        </select>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tab-body { display: flex; flex-direction: column; gap: 10px; }
.field { display: flex; flex-direction: column; gap: 4px; }
.field label { font-size: 11px; color: var(--color-text-muted); font-weight: 500; }
.field select {
  height: 30px; padding: 0 8px;
  border: 1px solid var(--color-input-border); border-radius: 6px;
  background: var(--color-input-bg); color: var(--color-text);
  font-size: var(--font-size-xs);
}
.field-row { display: flex; gap: 12px; }
.field-row .field { flex: 1; }
.crf-row { display: flex; align-items: center; gap: 10px; }
.crf-row input[type="range"] { flex: 1; }
.crf-val { font-size: 11px; color: var(--color-text-secondary); min-width: 120px; }
</style>
```

- [ ] **Step 2: 创建 CompressAudioTab.vue**

```vue
<script setup lang="ts">
import type { CompressParams } from './types'
defineProps<{ params: CompressParams }>()
const emit = defineEmits<{ update: [field: string, value: any] }>()

const codecOpts = [
  { value: 'aac', label: 'AAC' },
  { value: 'libmp3lame', label: 'MP3' },
  { value: 'flac', label: 'FLAC (无损)' },
  { value: 'libopus', label: 'Opus' },
  { value: 'copy', label: '不转换' },
]
const bitrateOpts = ['64k', '96k', '128k', '160k', '192k', '256k', '320k']
const srOpts = [{ value: null, label: '原始' }, { value: '44100', label: '44.1kHz' }, { value: '48000', label: '48kHz' }]
const chOpts = ['原始', '立体声', '单声道']
</script>

<template>
  <div class="tab-body">
    <div class="field">
      <label>编码器</label>
      <select :value="params.audio_codec" @change="emit('update', 'audio_codec', ($event.target as HTMLSelectElement).value)">
        <option v-for="o in codecOpts" :key="o.value" :value="o.value">{{ o.label }}</option>
      </select>
    </div>
    <div class="field">
      <label>码率</label>
      <select :value="params.audio_bitrate" @change="emit('update', 'audio_bitrate', ($event.target as HTMLSelectElement).value)">
        <option v-for="b in bitrateOpts" :key="b" :value="b">{{ b }}</option>
      </select>
    </div>
    <div class="field">
      <label>采样率</label>
      <select :value="params.audio_sample_rate" @change="emit('update', 'audio_sample_rate', ($event.target as HTMLSelectElement).value ? Number(($event.target as HTMLSelectElement).value) : null)">
        <option v-for="o in srOpts" :key="o.label" :value="o.value">{{ o.label }}</option>
      </select>
    </div>
    <div class="field">
      <label>声道</label>
      <select :value="params.audio_channels" @change="emit('update', 'audio_channels', ($event.target as HTMLSelectElement).value)">
        <option v-for="c in chOpts" :key="c" :value="c">{{ c }}</option>
      </select>
    </div>
    <div class="field toggle-row">
      <label>音量归一化（EBU R128）</label>
      <button type="button" :class="['toggle', { on: params.audio_normalize }]"
        @click="emit('update', 'audio_normalize', !params.audio_normalize)">
        {{ params.audio_normalize ? '开启' : '关闭' }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.tab-body { display: flex; flex-direction: column; gap: 10px; }
.field { display: flex; flex-direction: column; gap: 4px; }
.field label { font-size: 11px; color: var(--color-text-muted); font-weight: 500; }
.field select {
  height: 30px; padding: 0 8px;
  border: 1px solid var(--color-input-border); border-radius: 6px;
  background: var(--color-input-bg); color: var(--color-text); font-size: var(--font-size-xs);
}
.toggle-row { flex-direction: row; align-items: center; justify-content: space-between; }
.toggle {
  padding: 4px 12px; border-radius: 6px; font-size: 11px; font-weight: 500;
  border: 1px solid var(--color-input-border); background: var(--color-input-bg); color: var(--color-text-secondary);
  cursor: pointer; transition: all 0.15s;
}
.toggle.on { background: var(--color-primary-gradient); color: var(--color-primary-text); border-color: transparent; }
</style>
```

- [ ] **Step 3: 创建 CompressFilterTab.vue**

```vue
<script setup lang="ts">
import type { CompressParams } from './types'
defineProps<{ params: CompressParams }>()
const emit = defineEmits<{ update: [field: string, value: any] }>()

const deinterlaceOpts = [
  { value: 'none', label: '关闭' },
  { value: 'auto', label: '自动' },
  { value: 'yadif', label: '隔行转逐行 (YADIF)' },
  { value: 'bwdif', label: '运动自适应 (BWDIF)' },
]
const strengthOpts = ['none', '弱', '中', '强']
const strengthLabels: Record<string, string> = { none: '关闭', '弱': '弱', '中': '中', '强': '强' }
</script>

<template>
  <div class="tab-body">
    <div class="field">
      <label>去隔行</label>
      <select :value="params.deinterlace" @change="emit('update', 'deinterlace', ($event.target as HTMLSelectElement).value)">
        <option v-for="o in deinterlaceOpts" :key="o.value" :value="o.value">{{ o.label }}</option>
      </select>
      <span class="hint">旧视频（DVD、电视录制）有横纹时启用</span>
    </div>
    <div class="field">
      <label>降噪</label>
      <select :value="params.denoise" @change="emit('update', 'denoise', ($event.target as HTMLSelectElement).value)">
        <option v-for="v in strengthOpts" :key="v" :value="v">{{ strengthLabels[v] }}</option>
      </select>
      <span class="hint">减少画面噪点，提高压缩效率</span>
    </div>
    <div class="field">
      <label>锐化</label>
      <select :value="params.sharpen" @change="emit('update', 'sharpen', ($event.target as HTMLSelectElement).value)">
        <option v-for="v in strengthOpts" :key="v" :value="v">{{ strengthLabels[v] }}</option>
      </select>
      <span class="hint">让模糊的视频更清晰</span>
    </div>
    <div class="field toggle-row">
      <label>去抖动（vidstab）</label>
      <button type="button" :class="['toggle', { on: params.stabilize }]"
        @click="emit('update', 'stabilize', !params.stabilize)">
        {{ params.stabilize ? '开启' : '关闭' }}
      </button>
    </div>
    <span class="hint">去抖动需要两次编码，耗时较长</span>

    <div class="divider"></div>

    <div class="field">
      <label>亮度</label>
      <div class="slider-row">
        <input type="range" min="-100" max="100" :value="params.brightness ?? 0"
          @input="emit('update', 'brightness', Number(($event.target as HTMLInputElement).value))" />
        <span class="slider-val">{{ params.brightness ?? 0 }}</span>
      </div>
    </div>
    <div class="field">
      <label>对比度</label>
      <div class="slider-row">
        <input type="range" min="-100" max="100" :value="params.contrast ?? 0"
          @input="emit('update', 'contrast', Number(($event.target as HTMLInputElement).value))" />
        <span class="slider-val">{{ params.contrast ?? 0 }}</span>
      </div>
    </div>
    <div class="field">
      <label>饱和度</label>
      <div class="slider-row">
        <input type="range" min="-100" max="100" :value="params.saturation ?? 0"
          @input="emit('update', 'saturation', Number(($event.target as HTMLInputElement).value))" />
        <span class="slider-val">{{ params.saturation ?? 0 }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tab-body { display: flex; flex-direction: column; gap: 10px; }
.field { display: flex; flex-direction: column; gap: 4px; }
.field label { font-size: 11px; color: var(--color-text-muted); font-weight: 500; }
.field select {
  height: 30px; padding: 0 8px;
  border: 1px solid var(--color-input-border); border-radius: 6px;
  background: var(--color-input-bg); color: var(--color-text); font-size: var(--font-size-xs);
}
.toggle-row { flex-direction: row; align-items: center; justify-content: space-between; }
.toggle {
  padding: 4px 12px; border-radius: 6px; font-size: 11px; font-weight: 500;
  border: 1px solid var(--color-input-border); background: var(--color-input-bg); color: var(--color-text-secondary);
  cursor: pointer; transition: all 0.15s;
}
.toggle.on { background: var(--color-primary-gradient); color: var(--color-primary-text); border-color: transparent; }
.hint { font-size: 10px; color: var(--color-text-muted); }
.divider { height: 1px; background: var(--color-border); margin: 4px 0; }
.slider-row { display: flex; align-items: center; gap: 10px; }
.slider-row input[type="range"] { flex: 1; }
.slider-val { font-size: 11px; color: var(--color-text-secondary); min-width: 36px; text-align: right; font-family: var(--font-mono); }
</style>
```

- [ ] **Step 4: 创建 CompressAdvancedTab.vue**

```vue
<script setup lang="ts">
import type { CompressParams } from './types'
defineProps<{ params: CompressParams }>()
const emit = defineEmits<{ update: [field: string, value: any] }>()

const modeOpts = [
  { value: 'crf', label: '常量质量 (CRF)' },
  { value: 'abr', label: '平均码率 (ABR)' },
  { value: '2pass', label: '2次编码 (2-Pass)' },
]
const hwOpts = [
  { value: 'disable', label: '关闭' },
  { value: 'auto', label: '自动' },
  { value: 'nvenc', label: 'NVIDIA (NVENC)' },
  { value: 'qsv', label: 'Intel (QSV)' },
]
const keyintOpts = [null, '10', '30', '60', '120', '240']
const threadOpts = [null, '1', '2', '4', '8', '16']
</script>

<template>
  <div class="tab-body">
    <div class="field">
      <label>编码方式</label>
      <select :value="params.encoding_mode" @change="emit('update', 'encoding_mode', ($event.target as HTMLSelectElement).value)">
        <option v-for="o in modeOpts" :key="o.value" :value="o.value">{{ o.label }}</option>
      </select>
    </div>

    <div v-if="params.encoding_mode === 'abr' || params.encoding_mode === '2pass'" class="field">
      <label>目标码率 (kbps)</label>
      <input type="number" :value="params.video_bitrate" placeholder="例如 2000"
        @input="emit('update', 'video_bitrate', ($event.target as HTMLInputElement).value ? ($event.target as HTMLInputElement).value + 'k' : null)" />
    </div>

    <div class="field">
      <label>硬件加速</label>
      <select :value="params.hardware_accel" @change="emit('update', 'hardware_accel', ($event.target as HTMLSelectElement).value)">
        <option v-for="o in hwOpts" :key="o.value" :value="o.value">{{ o.label }}</option>
      </select>
      <span class="hint">速度提升 3-10 倍，体积增加 10-20%</span>
    </div>

    <div class="field-row">
      <div class="field">
        <label>关键帧间隔</label>
        <select :value="params.keyint" @change="emit('update', 'keyint', ($event.target as HTMLSelectElement).value ? Number(($event.target as HTMLSelectElement).value) : null)">
          <option v-for="v in keyintOpts" :key="v ?? 'auto'" :value="v">{{ v ?? '自动' }}</option>
        </select>
      </div>
      <div class="field">
        <label>并行线程</label>
        <select :value="params.threads" @change="emit('update', 'threads', ($event.target as HTMLSelectElement).value ? Number(($event.target as HTMLSelectElement).value) : null)">
          <option v-for="v in threadOpts" :key="v ?? 'auto'" :value="v">{{ v ?? '自动' }}</option>
        </select>
      </div>
    </div>

    <div class="field-row">
      <div class="field">
        <label>开始时间</label>
        <input type="text" :value="params.start_time" placeholder="HH:MM:SS.mmm，留空从开头"
          @input="emit('update', 'start_time', ($event.target as HTMLInputElement).value || null)" />
      </div>
      <div class="field">
        <label>结束时间</label>
        <input type="text" :value="params.end_time" placeholder="HH:MM:SS.mmm，留空到结尾"
          @input="emit('update', 'end_time', ($event.target as HTMLInputElement).value || null)" />
      </div>
    </div>

    <div class="field">
      <label>自定义 ffmpeg 参数</label>
      <textarea :value="params.custom_args" rows="2" placeholder="例如: -movflags +faststart"
        @input="emit('update', 'custom_args', ($event.target as HTMLTextAreaElement).value || null)"></textarea>
    </div>
  </div>
</template>

<style scoped>
.tab-body { display: flex; flex-direction: column; gap: 10px; }
.field { display: flex; flex-direction: column; gap: 4px; }
.field label { font-size: 11px; color: var(--color-text-muted); font-weight: 500; }
.field select, .field input, .field textarea {
  padding: 6px 8px; border: 1px solid var(--color-input-border); border-radius: 6px;
  background: var(--color-input-bg); color: var(--color-text); font-size: var(--font-size-xs);
  font-family: var(--font-mono);
}
.field textarea { resize: vertical; }
.field-row { display: flex; gap: 12px; }
.field-row .field { flex: 1; }
.hint { font-size: 10px; color: var(--color-text-muted); }
</style>
```

- [ ] **Step 5: 创建 CompressParams（容器）**

```vue
<script setup lang="ts">
import { ref } from 'vue'
import type { CompressParams } from './types'
import CompressVideoTab from './CompressVideoTab.vue'
import CompressAudioTab from './CompressAudioTab.vue'
import CompressFilterTab from './CompressFilterTab.vue'
import CompressAdvancedTab from './CompressAdvancedTab.vue'

defineProps<{ params: CompressParams; enlargeWarning: string | null }>()
const emit = defineEmits<{ update: [field: string, value: any] }>()

const tabs = [
  { key: 'video', label: '视频' },
  { key: 'audio', label: '音频' },
  { key: 'filter', label: '滤镜' },
  { key: 'advanced', label: '高级' },
] as const
type TabKey = typeof tabs[number]['key']
const activeTab = ref<TabKey>('video')
</script>

<template>
  <div class="params-container">
    <div class="tab-bar">
      <button v-for="t in tabs" :key="t.key"
        :class="['tab-btn', { active: activeTab === t.key }]"
        type="button" @click="activeTab = t.key">{{ t.label }}</button>
    </div>
    <div class="tab-content">
      <CompressVideoTab v-if="activeTab === 'video'" :params="params" @update="(f, v) => emit('update', f, v)" />
      <CompressAudioTab v-if="activeTab === 'audio'" :params="params" @update="(f, v) => emit('update', f, v)" />
      <CompressFilterTab v-if="activeTab === 'filter'" :params="params" @update="(f, v) => emit('update', f, v)" />
      <CompressAdvancedTab v-if="activeTab === 'advanced'" :params="params" @update="(f, v) => emit('update', f, v)" />
    </div>
    <div v-if="enlargeWarning" class="enlarge-warning">
      <span>{{ enlargeWarning }}</span>
    </div>
  </div>
</template>

<style scoped>
.params-container {
  border: 1px solid var(--color-border);
  border-radius: var(--radius-lg);
  overflow: hidden;
}
.tab-bar {
  display: flex;
  gap: 0;
  border-bottom: 1px solid var(--color-border);
  background: var(--color-dialog-header-bg);
  padding: 0 8px;
}
.tab-btn {
  padding: 8px 14px;
  border: none;
  background: transparent;
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  font-weight: 500;
  cursor: pointer;
  border-bottom: 2px solid transparent;
  transition: all 0.15s;
}
.tab-btn:hover { color: var(--color-text); }
.tab-btn.active { color: var(--color-primary); border-bottom-color: var(--color-primary); font-weight: 600; }
.tab-content { padding: 12px 14px; }
.enlarge-warning {
  padding: 8px 14px;
  background: rgba(234, 179, 8, 0.1);
  border-top: 1px solid rgba(234, 179, 8, 0.3);
  color: #eab308;
  font-size: 11px;
}
</style>
```

- [ ] **Step 6: Commit**

```bash
git add src/components/compress/
git commit -m "feat: add 4 parameter tabs and CompressParams container"
```

---

### Task 7: 创建 CompressFileList 组件

**Files:**
- Create: `src/components/compress/CompressFileList.vue`

- [ ] **Step 1: 创建 CompressFileList.vue**

从现有 `CompressWindow.vue:413-461` 的文件列表模板 + 样式提取，适配新 props：

```vue
<script setup lang="ts">
import type { CompressTask } from './types'

defineProps<{ tasks: CompressTask[] }>()
const emit = defineEmits<{
  start: [taskId: number]
  cancel: [taskId: number]
  delete: [task: CompressTask]
}>()

function formatSize(bytes: number) {
  if (!bytes || bytes <= 0) return '-'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = bytes; let i = 0
  while (size >= 1024 && i < units.length - 1) { size /= 1024; i++ }
  return `${size.toFixed(size >= 100 || i === 0 ? 0 : 1)} ${units[i]}`
}

function progressClass(task: CompressTask) {
  if (task.status === 'compressing') return 'fill fill-active'
  if (task.status === 'completed') return 'fill fill-done'
  if (task.status === 'failed') return 'fill fill-failed'
  return 'fill'
}

function statusLabel(task: CompressTask) {
  const s = task.status
  const m = task.params?.mode
  if (s === 'pending') return '等待中'
  if (s === 'compressing') return m === 'convert' ? '转换中' : m === 'extract_audio' ? '提取中' : '压缩中'
  if (s === 'completed') return m === 'convert' ? '已转换' : m === 'extract_audio' ? '已提取' : '已压缩'
  if (s === 'failed') return task.error_message?.slice(0, 20) || '失败'
  return s
}

function badgeClass(status: string) {
  if (status === 'compressing') return 'compressing'
  if (status === 'completed') return 'completed'
  if (status === 'failed') return 'failed'
  return ''
}
</script>

<template>
  <div class="file-list">
    <div v-if="tasks.length === 0" class="empty-state">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
        <polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
      </svg>
      <span>拖拽文件到此处，或点击「选择文件」添加</span>
    </div>
    <div v-else class="task-table">
      <div class="table-header">
        <span class="col-name">文件名</span>
        <span class="col-size">大小</span>
        <span class="col-progress">进度</span>
        <span class="col-status">状态</span>
        <span class="col-action"></span>
      </div>
      <div v-for="task in tasks" :key="task.id" class="table-row">
        <span class="col-name" :title="task.filename">{{ task.filename }}</span>
        <span class="col-size">{{ formatSize(task.file_size) }}</span>
        <span class="col-progress">
          <div class="progress-bar"><span :class="progressClass(task)" :style="{ width: `${task.progress}%` }"></span></div>
          <span class="progress-text">{{ Math.round(task.progress) }}%</span>
        </span>
        <span class="col-status"><span class="status-badge" :class="badgeClass(task.status)">{{ statusLabel(task) }}</span></span>
        <span class="col-action">
          <button v-if="task.status==='pending'" class="icon-btn success" title="开始" @click="emit('start', task.id)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="5 3 19 12 5 21 5 3"/></svg>
          </button>
          <button v-if="task.status==='compressing'" class="icon-btn warning" title="取消" @click="emit('cancel', task.id)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="6" y="6" width="12" height="12" rx="1"/></svg>
          </button>
          <button class="icon-btn danger" title="删除" @click="emit('delete', task)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>
          </button>
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.file-list { flex: 1; min-height: 0; overflow: auto; }
.empty-state {
  display: flex; flex-direction: column; align-items: center; justify-content: center;
  height: 100%; gap: 12px; color: var(--color-text-muted); font-size: var(--font-size-sm);
}
.empty-state svg { width: 40px; height: 40px; opacity: 0.3; }
.task-table { display: flex; flex-direction: column; }
.table-header {
  display: flex; align-items: center; padding: 6px 14px;
  border-bottom: 1px solid var(--color-border); background: var(--color-dialog-header-bg);
  font-size: var(--font-size-xs); font-weight: 600; color: var(--color-text-secondary);
}
.table-row {
  display: flex; align-items: center; padding: 8px 14px;
  border-bottom: 1px solid var(--color-border); transition: background 0.12s;
}
.table-row:hover { background: var(--color-panel-hover); }
.col-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--font-size-xs); }
.col-size { flex: 0 0 80px; text-align: right; font-size: var(--font-size-xs); font-family: var(--font-mono); color: var(--color-text-secondary); }
.col-progress { flex: 0 0 160px; display: flex; align-items: center; gap: 8px; padding: 0 12px; }
.progress-bar { flex: 1; height: 8px; border-radius: 999px; background: var(--color-panel-active); overflow: hidden; }
.fill { display: block; height: 100%; border-radius: inherit; transition: width 0.3s ease; }
.fill-active { background: var(--color-progress-fill); background-size: 200% 100%; animation: shimmer 2s ease-in-out infinite; }
@keyframes shimmer { 0%{background-position:0% 50%} 50%{background-position:100% 50%} 100%{background-position:0% 50%} }
.fill-done { background: var(--color-progress-fill); }
.fill-failed { background: var(--color-status-failed); }
.progress-text { flex: 0 0 36px; font-family: var(--font-mono); font-size: 11px; color: var(--color-text-secondary); text-align: right; }
.col-status { flex: 0 0 90px; }
.status-badge {
  display: inline-flex; align-items: center; gap: 5px; padding: 0 8px;
  border-radius: 999px; font-size: 11px; font-weight: 600;
  color: var(--color-text-secondary); background: var(--color-panel);
}
.status-badge::before { content:''; width:6px; height:6px; border-radius:50%; background: var(--color-text-muted); }
.status-badge.compressing { color: var(--color-status-downloading); background: var(--color-status-downloading-bg); }
.status-badge.compressing::before { background: var(--color-status-downloading); animation: pulse 2s infinite; }
.status-badge.completed { color: var(--color-status-completed); background: var(--color-status-completed-bg); }
.status-badge.completed::before { background: var(--color-status-completed); }
.status-badge.failed { color: var(--color-status-failed); background: var(--color-status-failed-bg); }
.status-badge.failed::before { background: var(--color-status-failed); }
@keyframes pulse { 0%,100%{opacity:1} 50%{opacity:.35} }
.col-action { flex: 0 0 auto; display: flex; gap: 4px; }
.icon-btn {
  width: 28px; height: 28px; display: flex; align-items: center; justify-content: center;
  border: none; border-radius: 6px; cursor: pointer; transition: all 0.15s;
  color: var(--color-text-muted); background: var(--color-input-bg);
}
.icon-btn svg { width: 15px; height: 15px; }
.icon-btn:hover { color: var(--color-text); background: var(--color-panel-hover); }
.icon-btn.success { color: var(--color-status-completed); background: var(--color-status-completed-bg); }
.icon-btn.warning { color: var(--color-status-paused); background: var(--color-status-paused-bg); }
.icon-btn.danger { color: var(--color-status-failed); background: var(--color-status-failed-bg); }
</style>
```

- [ ] **Step 2: Commit**

```bash
git add src/components/compress/CompressFileList.vue
git commit -m "feat: add CompressFileList component"
```

---

### Task 8: 重写 CompressWindow 主布局

**Files:**
- Replace: `src/components/compress/CompressWindow.vue`（新建，覆盖旧版）
- Delete: `src/components/CompressWindow.vue`（旧文件）

- [ ] **Step 1: 创建新的 CompressWindow.vue**

将所有子组件整合到一个主布局中：

```vue
<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { listen } from '@tauri-apps/api/event'
import { defaultParams, applyPreset, PRESETS, TARGET_FORMATS } from './types'
import type { CompressParams, CompressTask, VideoProbeInfo, PresetKey } from './types'
import CompressModeTabs from './CompressModeTabs.vue'
import CompressPresets from './CompressPresets.vue'
import CompressParamsPanel from './CompressParams.vue'
import CompressFileList from './CompressFileList.vue'

const params = ref<CompressParams>(defaultParams())
const currentMode = ref('compress')
const activePreset = ref<string | null>('balanced')
const showParams = ref(false)
const tasks = ref<CompressTask[]>([])
const probeInfo = ref<VideoProbeInfo | null>(null)
const enlargeWarning = ref<string | null>(null)
const busy = ref(false)
const targetFormat = ref('mp4')

const isCompressMode = computed(() => currentMode.value === 'compress')

const modeVerb = computed(() => {
  return currentMode.value === 'compress' ? '压缩'
    : currentMode.value === 'convert' ? '转换' : '提取'
})

const pendingCount = computed(() => tasks.value.filter(t => t.status === 'pending').length)
const statusSummary = computed(() => {
  const c = tasks.value.filter(t => t.status === 'compressing').length
  const p = pendingCount.value
  const parts: string[] = []
  if (c > 0) parts.push(`${modeVerb.value}中 ${c}/${tasks.value.length}`)
  if (p > 0) parts.push(`等待 ${p}`)
  if (parts.length === 0 && tasks.value.length > 0) {
    const done = tasks.value.filter(t => t.status === 'completed').length
    const failed = tasks.value.filter(t => t.status === 'failed').length
    parts.push(`完成 ${done}`)
    if (failed > 0) parts.push(`失败 ${failed}`)
  }
  return parts.join(' | ') || '空闲'
})

function handleModeChange(mode: string) {
  currentMode.value = mode
  params.value = { ...params.value, mode }
  if (mode === 'convert') {
    params.value = { ...params.value, mode: 'convert', encoder: null, crf: null, preset: null }
  } else if (mode === 'extract_audio') {
    params.value = { ...params.value, mode: 'extract_audio', encoder: 'libmp3lame', audio_codec: 'libmp3lame', audio_bitrate: '192k' }
  } else {
    params.value = { ...params.value, mode: 'compress' }
  }
  probeInfo.value = null
}

function handlePresetSelect(key: string) {
  params.value = applyPreset(key as PresetKey, params.value)
  activePreset.value = key
}

function handleParamUpdate(field: string, value: any) {
  ;(params.value as any)[field] = value
  activePreset.value = null // 已修改
}

async function selectFiles() {
  const selected = await open({
    multiple: true,
    filters: [{ name: '视频/音频', extensions: ['mp4','mkv','avi','mov','webm','flv','wmv','ts','m4v','mp3','wav','flac','aac','ogg'] }],
  })
  if (!selected) return
  const files = Array.isArray(selected) ? selected : [selected]
  busy.value = true
  try {
    if (files.length === 1 && isCompressMode.value) await probeFile(files[0])
    await invoke<number[]>('add_compress_tasks', { files, params: params.value })
    await loadTasks()
  } finally { busy.value = false }
}

async function selectFolder() {
  const selected = await open({ directory: true })
  if (!selected) return
  await invoke<number[]>('add_compress_tasks', { files: [selected], params: params.value })
  await loadTasks()
}

async function probeFile(path: string) {
  try {
    const info = await invoke<VideoProbeInfo>('probe_video', { path })
    probeInfo.value = info
    // 文件增大保护检测（CRF 模式粗略估算）
    if (params.value.mode === 'compress' && params.value.encoding_mode === 'crf' && params.value.crf != null) {
      const srcCodec = info.video_codec
      const targetCodec = params.value.encoder
      let ratio = 1.0
      if (srcCodec === 'hevc' && targetCodec === 'libx264') ratio = 1.4
      else if (srcCodec === 'av1' && targetCodec !== 'libsvtav1') ratio = 1.6
      else if (srcCodec === 'h264' && targetCodec === 'libx265') ratio = 0.65
      if (params.value.crf < 22) ratio *= 0.7
      else if (params.value.crf > 28) ratio *= 1.3
      if (info.duration && info.bitrate && ratio > 1.05) {
        enlargeWarning.value = `⚠ 预估输出可能比源文件更大（编码/参数变更可能导致体积增大）`
      } else {
        enlargeWarning.value = null
      }
    } else {
      enlargeWarning.value = null
    }
  } catch { probeInfo.value = null; enlargeWarning.value = null }
}

async function loadTasks() {
  try { tasks.value = await invoke<CompressTask[]>('list_compress_tasks') }
  catch { tasks.value = [] }
}

async function startAll() {
  const ids = tasks.value.filter(t => t.status === 'pending').map(t => t.id)
  if (ids.length === 0) return
  busy.value = true
  try {
    const extra = currentMode.value === 'convert' ? { targetFormat: targetFormat.value } : {}
    await invoke('start_compress', { taskIds: ids, params: params.value, ...extra })
    await loadTasks()
  } finally { busy.value = false }
}

async function cancelTask(taskId: number) {
  busy.value = true
  try { await invoke('cancel_compress', { taskId }); await loadTasks() }
  finally { busy.value = false }
}

async function deleteTask(task: CompressTask) {
  if (task.status === 'compressing') await invoke('cancel_compress', { taskId: task.id })
  await invoke('delete_compress_task', { taskId: task.id })
  await loadTasks()
}

async function clearDone() {
  busy.value = true
  try { await invoke('cleanup_compress_tasks'); await loadTasks() }
  finally { busy.value = false }
}

const hasPending = computed(() => pendingCount.value > 0)
const hasDone = computed(() => tasks.value.some(t => t.status === 'completed' || t.status === 'failed'))

let unlisten: (() => void) | null = null
onMounted(async () => {
  await loadTasks()
  unlisten = await listen('compress-tasks-changed', () => void loadTasks())
})
onBeforeUnmount(() => { unlisten?.() })
</script>

<template>
  <main class="compress-window">
    <!-- 工具栏 -->
    <header class="header glass">
      <div class="header-left">
        <div class="header-mark" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <polygon points="23 7 16 12 23 17 23 7"/>
            <rect x="1" y="5" width="15" height="14" rx="2"/>
          </svg>
        </div>
        <span class="app-title">Koru 视频压缩</span>
      </div>
      <div class="header-right">
        <button class="btn" type="button" @click="selectFiles" :disabled="busy">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 5v14"/><path d="M5 12h14"/></svg>
          <span>选择文件</span>
        </button>
        <button class="btn" type="button" @click="selectFolder" :disabled="busy">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
          <span>添加文件夹</span>
        </button>
        <div class="header-spacer"></div>
        <button class="btn primary" type="button" @click="startAll" :disabled="busy || !hasPending">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="5 3 19 12 5 21 5 3"/></svg>
          <span>开始{{ modeVerb }}</span>
        </button>
        <button class="btn" type="button" @click="clearDone" :disabled="busy || !hasDone">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
          <span>清空已完成</span>
        </button>
      </div>
    </header>

    <!-- 模式 Tab -->
    <section class="glass section-pad">
      <CompressModeTabs :mode="currentMode" @update:mode="handleModeChange" />
    </section>

    <!-- 格式转换：目标格式选择 -->
    <section v-if="currentMode === 'convert'" class="glass section-pad">
      <div class="format-select">
        <label>目标格式</label>
        <select v-model="targetFormat">
          <option v-for="f in TARGET_FORMATS" :key="f.ext" :value="f.ext">{{ f.label }} — {{ f.desc }}</option>
        </select>
      </div>
    </section>

    <!-- 提取音频：音频参数 -->
    <section v-if="currentMode === 'extract_audio'" class="glass section-pad">
      <div class="extract-audio-bar">
        <div class="field">
          <label>音频编码</label>
          <select :value="params.audio_codec" @change="handleParamUpdate('audio_codec', ($event.target as HTMLSelectElement).value)">
            <option value="libmp3lame">MP3</option>
            <option value="aac">AAC</option>
            <option value="libopus">Opus</option>
            <option value="flac">FLAC (无损)</option>
            <option value="copy">不转换</option>
          </select>
        </div>
        <div class="field">
          <label>码率</label>
          <select :value="params.audio_bitrate" @change="handleParamUpdate('audio_bitrate', ($event.target as HTMLSelectElement).value)">
            <option v-for="b in ['96k','128k','160k','192k','256k','320k']" :key="b" :value="b">{{ b }}</option>
          </select>
        </div>
      </div>
    </section>

    <!-- 预设栏（仅压缩模式显示） -->
    <section v-if="isCompressMode" class="glass section-pad">
      <CompressPresets :params="params" :active-preset="activePreset" @select="handlePresetSelect" />
      <button class="toggle-params" type="button" @click="showParams = !showParams">
        自定义参数 {{ showParams ? '▲' : '▼' }}
      </button>
      <CompressParamsPanel v-if="showParams" :params="params" :enlarge-warning="enlargeWarning"
        @update="handleParamUpdate" />
    </section>

    <!-- 源文件信息 -->
    <div v-if="probeInfo" class="probe-info glass section-pad">
      <span>源: {{ probeInfo.width }}x{{ probeInfo.height }}</span>
      <span v-if="probeInfo.video_codec">编码: {{ probeInfo.video_codec }}</span>
      <span v-if="probeInfo.bitrate">码率: {{ Math.round(probeInfo.bitrate / 1000) }} kbps</span>
      <span v-if="probeInfo.duration">时长: {{ Math.round(probeInfo.duration) }}s</span>
    </div>

    <!-- 文件列表 -->
    <section class="task-list glass">
      <CompressFileList :tasks="tasks"
        @start="id => invoke('start_compress', { taskIds: [id], params: params.value }).then(loadTasks)"
        @cancel="cancelTask"
        @delete="deleteTask" />
    </section>

    <!-- 状态栏 -->
    <footer class="status-bar glass">
      <span class="status-text">{{ statusSummary }}</span>
    </footer>
  </main>
</template>

<style scoped>
.compress-window, .compress-window * { box-sizing: border-box; }
.compress-window {
  width: 100vw; height: 100vh; display: flex; flex-direction: column;
  gap: 6px; padding: 6px; overflow: hidden;
  color: var(--color-text); background: var(--bg-gradient);
  font-family: var(--font-sans); font-size: var(--font-size-base);
  -webkit-font-smoothing: antialiased;
}
.compress-window::before {
  content: ''; position: fixed; inset: 0; pointer-events: none;
  background: radial-gradient(ellipse 80% 60% at 20% 10%, var(--color-primary-glow) 0%, transparent 60%);
  z-index: 0;
}
.compress-window > * { position: relative; z-index: 1; }
.glass { border-radius: var(--radius-lg); }
.section-pad { padding: 8px 14px; }

/* 工具栏 */
.header {
  flex: 0 0 auto; display: flex; align-items: center; gap: 8px;
  padding: 0 12px; border-radius: var(--radius-lg); min-height: 48px;
}
.header-left { display: flex; align-items: center; gap: 8px; }
.app-title { font-size: var(--font-size-md); font-weight: 600; }
.header-mark {
  width: 36px; height: 36px; display: grid; place-items: center;
  border-radius: 8px; color: var(--color-primary-text); background: var(--color-primary-gradient);
}
.header-mark svg { width: 20px; height: 20px; }
.header-right { display: flex; align-items: center; gap: 4px; margin-left: auto; }
.header-spacer { width: 1px; height: 20px; background: var(--color-border); margin: 0 4px; }

.btn {
  height: 32px; display: inline-flex; align-items: center; gap: 5px; padding: 0 10px;
  border: 1px solid var(--color-input-border); border-radius: var(--radius-sm);
  color: var(--color-text-secondary); background: var(--color-input-bg);
  cursor: pointer; font-size: var(--font-size-xs); font-weight: 500; transition: all 0.15s; white-space: nowrap;
}
.btn svg { width: 15px; height: 15px; opacity: 0.7; }
.btn:hover:not(:disabled) { color: var(--color-text); border-color: var(--color-primary); }
.btn:disabled { cursor: not-allowed; opacity: 0.45; }
.btn.primary { color: var(--color-primary-text); background: var(--color-primary-gradient); border-color: transparent; font-weight: 600; }
.btn.primary:hover:not(:disabled) { filter: brightness(1.1); box-shadow: var(--shadow-glow-primary); }

/* 预设栏内切换按钮 */
.toggle-params {
  background: none; border: none; color: var(--color-text-muted);
  font-size: 11px; cursor: pointer; padding: 4px 0; margin-top: 4px;
}
.toggle-params:hover { color: var(--color-text-secondary); }

/* 格式选择 */
.format-select { display: flex; align-items: center; gap: 10px; }
.format-select label { font-size: 11px; color: var(--color-text-muted); font-weight: 500; white-space: nowrap; }
.format-select select {
  height: 30px; padding: 0 8px; flex: 1;
  border: 1px solid var(--color-input-border); border-radius: 6px;
  background: var(--color-input-bg); color: var(--color-text); font-size: var(--font-size-xs);
}

/* 提取音频参数 */
.extract-audio-bar { display: flex; gap: 12px; }
.extract-audio-bar .field { display: flex; flex-direction: column; gap: 4px; flex: 1; }
.extract-audio-bar .field label { font-size: 11px; color: var(--color-text-muted); font-weight: 500; }
.extract-audio-bar .field select {
  height: 30px; padding: 0 8px;
  border: 1px solid var(--color-input-border); border-radius: 6px;
  background: var(--color-input-bg); color: var(--color-text); font-size: var(--font-size-xs);
}

/* 源文件信息 */
.probe-info {
  display: flex; gap: 12px; font-size: 11px; color: var(--color-text-muted);
  font-family: var(--font-mono); flex-wrap: wrap;
}

/* 文件列表 */
.task-list { flex: 1; min-height: 0; overflow: hidden; border-radius: var(--radius-lg); }

/* 状态栏 */
.status-bar { flex: 0 0 auto; display: flex; align-items: center; padding: 0 14px; border-radius: var(--radius-lg); min-height: 32px; }
.status-text { color: var(--color-text-muted); font-size: var(--font-size-xs); }
</style>
```

- [ ] **Step 2: 删除旧的 CompressWindow.vue**

```bash
rm src/components/CompressWindow.vue
```

- [ ] **Step 3: 验证前端编译**

```bash
npx vue-tsc --noEmit 2>&1 | grep -E "^src" | head -20
```

- [ ] **Step 4: Commit**

```bash
git add src/components/compress/ src/components/CompressWindow.vue
git commit -m "feat: rewrite CompressWindow as layout composing all sub-components"
```

---

### Task 9: 末端到端测试

**Files:**
- Modify: 无（仅测试）

- [ ] **Step 1: Rust 后端编译检查**

```bash
cd src-tauri && cargo check 2>&1 | grep -E "^error" | head -10
```

预期：无错误（dead_code 警告正常）

- [ ] **Step 2: 前端类型检查**

```bash
npx vue-tsc --noEmit 2>&1 | head -20
```

预期：无错误

- [ ] **Step 3: 启动开发环境测试**

```bash
pnpm tauri dev
```

测试流程：
1. 点击工具栏"压缩"按钮 → 新窗口打开，标题"Koru 视频压缩"
2. 点击"选择文件" → 选择视频文件 → 列表显示，源信息显示
3. 选预设"均衡" → 参数摘要显示 H.264 CRF 22
4. 展开参数面板 → 修改 CRF 到 18 → 预设标签显示"（已修改）"
5. 点击"开始压缩" → 进度条开始移动
6. 完成 → 状态变"已压缩"

- [ ] **Step 4: 最终 Commit**

```bash
git add -A
git commit -m "feat: video compression v2 complete (HandBrake-style CRF mode)"
```
