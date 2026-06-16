# CCTV/CNTV h5e 地址反查普通 HLS 方案

**日期**: 2026-06-16
**状态**: 设计中

## 背景

浏览器插件可以抓到央视网 / CNTV 的 h5e m3u8 地址，例如：

```
https://dh5wswx02.v.cntv.cn/asp/h5e/hls/main/0303000a/3/default/9d45f3a07d864772a9d28dd69d50da6f/main.m3u8?maxbr=2048&contentid=15120519184043
```

h5e 地址的 TS 分片是加密的，直接下载会花屏。但路径中的 32 位 GUID 可以作为 CNTV 接口的 `pid`，反查普通 `hls_url`：

```
https://vdn.apps.cntv.cn/api/getHttpVideoInfo.do?pid=9d45f3a07d864772a9d28dd69d50da6f&client=flash&im=0&tsp=时间戳&vn=2049&uid=&wlan=
```

接口返回的普通 `hls_url` 才可以交给现有 HLS 下载流程。

## 目标

1. 识别央视网 URL（网页 / h5e / enc / enc2）
2. 从 URL 提取 PID（VIDEO pid 或 32 位 GUID）
3. 调用 CNTV 接口反查普通 `hls_url`
4. 用反查后的 URL + 标题替换原始任务数据，再进入正常下载流程
5. 反查失败时提示暂不支持，不生成花屏文件

## 核心原则

```
h5e/enc/enc2 URL ≠ 下载地址，而是线索地址
处理方式：提取 GUID → API 反查 → 普通 hls_url → 正常 HLS 下载
反查不到 → 不下载，提示暂不支持
```

## 修改文件

| 文件 | 改动 |
|------|------|
| `src-tauri/src/download/cntv.rs` | 新增：CNTV 识别、PID 提取、API 请求、URL 选择 |
| `src-tauri/src/download/mod.rs` | 导出 `cntv` 模块 |
| `src-tauri/src/lib.rs` | `create_download_task` 中增加 CNTV 预处理 |

不改 DB schema，不改 engine.rs，不改 HLS 核心逻辑，不改 ffmpeg。

---

## 1. 预处理位置：create_download_task

**文件**: `src-tauri/src/lib.rs`

在 `create_download_task` 函数中，`normalize_media_url` 之后、HEAD 请求之前插入 CNTV 预处理。CNTV 标题作为 filename 的 fallback：

```rust
// 现有代码 (line 560)
let url = normalize_media_url(&url);

// --- 新增：CNTV 预处理 ---
let (url, cntv_title) = match cntv::resolve_cntv_url(&url, extras.referer.as_deref()).await {
    Ok(resolved) => {
        eprintln!("[CNTV] resolved: {} → {}", url, resolved.url);
        (resolved.url, resolved.title)
    }
    Err(e) => return Err(e),
};
// --- CNTV 预处理结束 ---

// 现有代码 (line 595) — filename 推断时用 CNTV 标题作 fallback
let filename = filename
    .filter(|value| !value.trim().is_empty())
    .or(cntv_title)  // ← 新增：用户没指定文件名时用 CNTV 标题
    .unwrap_or_else(|| infer_filename_from_url(&url));
```

CNTV 标题经过现有的 `sanitize_filename` + `normalize_download_filename` 处理（自动补扩展名、去非法字符），不需要额外处理。

**为什么在这里而不是 engine.rs：**

- h5e URL 做 HEAD 探测返回小文本（m3u8 manifest），size ≈ 1KB，不是视频大小
- 文件名会从 h5e URL 路径推断，得到 GUID 乱码
- DB 里存的是解析后的普通 hls_url，resume 时不需要再调 API
- `run_download_task` 看到的是普通 HLS URL，正常走 HLS 路由

---

## 2. CNTV 模块

**文件**: `src-tauri/src/download/cntv.rs`

顶部引入：

```rust
use crate::download::http::media_http_client;
```

`media_http_client` 已在 `http.rs` 中定义为 `pub(crate)`，同 crate 内可直接引入。

### 2.1 URL 识别

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CntvStreamKind {
    PlainHls,
    H5eEncrypted,
    EncEncrypted,
    Enc2Encrypted,
    Unknown,
}

pub(crate) fn classify_cntv_stream_url(url: &str) -> CntvStreamKind {
    let lower = url.to_ascii_lowercase();
    if lower.contains("/asp/hls/main/") {
        CntvStreamKind::PlainHls
    } else if lower.contains("/asp/h5e/hls/") {
        CntvStreamKind::H5eEncrypted
    } else if lower.contains("/asp/enc/hls/") {
        CntvStreamKind::EncEncrypted
    } else if lower.contains("/asp/enc2/hls/") {
        CntvStreamKind::Enc2Encrypted
    } else {
        CntvStreamKind::Unknown
    }
}

/// 判断是否为央视网 / CNTV 域名
pub(crate) fn is_cctv_or_cntv_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("v.cctv.com")
        || lower.contains("tv.cctv.com")
        || lower.contains("cntv.cn")
        || lower.contains("cntv.com")
}
```

不使用 `cctv.com/` 这种过于宽泛的匹配。`cntv.cn` 已经能命中 `dh5wswx02.v.cntv.cn` 等 CDN 子域名。先转小写再匹配，避免大小写变体。

### 2.2 PID 提取

```rust
use regex::Regex;
use std::sync::OnceLock;

fn re_video_pid() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"/(VIDEO[^/\.]+)\.shtml").unwrap())
}

fn re_guid_default() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)/default/([0-9a-f]{32})/").unwrap())
}

fn re_guid_any() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)([0-9a-f]{32})").unwrap())
}

/// 从 URL 提取 CNTV pid
/// - 页面 URL：提取 VIDEOxxx
/// - h5e/enc/enc2 URL：提取 32 位 GUID
pub(crate) fn extract_cntv_pid(url: &str) -> Option<String> {
    // 1. 页面 VIDEO pid
    if let Some(m) = re_video_pid().captures(url) {
        return Some(m[1].to_string());
    }
    // 2. 优先匹配 /default/{guid}/
    if let Some(m) = re_guid_default().captures(url) {
        return Some(m[1].to_lowercase());
    }
    // 3. 兜底：任意 32 位 hex
    re_guid_any().captures(url).map(|m| m[1].to_lowercase())
}
```

**注意**：项目已有 `regex = "1"` 依赖，无需新增。用 `std::sync::OnceLock` 编译正则，避免每次调用重新编译。

### 2.3 API 请求

```rust
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct CntvVideoInfo {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub hls_url: Option<String>,
}

/// 调用 CNTV getHttpVideoInfo.do 接口
pub(crate) async fn fetch_cntv_video_info(
    client: &reqwest::Client,
    pid: &str,
    referer: Option<&str>,
) -> Result<CntvVideoInfo, String> {
    let tsp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let tsp_string = tsp.to_string();

    let resp = client
        .get("https://vdn.apps.cntv.cn/api/getHttpVideoInfo.do")
        .query(&[
            ("pid", pid),
            ("client", "flash"),
            ("im", "0"),
            ("tsp", tsp_string.as_str()),
            ("vn", "2049"),
            ("uid", ""),
            ("wlan", ""),
        ])
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .header("Referer", referer.unwrap_or("https://v.cctv.com/"))
        .send()
        .await
        .map_err(|e| format!("请求 CNTV 接口失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("CNTV 接口返回 HTTP {}", resp.status()));
    }

    let info: CntvVideoInfo = resp
        .json()
        .await
        .map_err(|e| format!("解析 CNTV 接口响应失败: {e}"))?;

    Ok(info)
}
```

用 reqwest 的 `.query()` 方法构建 URL 参数，避免手动拼接和编码问题。

### 2.4 URL 选择

```rust
pub(crate) struct CntvResolved {
    pub url: String,
    pub title: Option<String>,
}

/// 从 CNTV API 响应中选择可用的普通 hls_url
pub(crate) fn select_cntv_hls_url(info: CntvVideoInfo) -> Result<CntvResolved, String> {
    // 优先使用接口返回的普通 hls_url
    if let Some(ref hls_url) = info.hls_url {
        if classify_cntv_stream_url(hls_url) == CntvStreamKind::PlainHls {
            eprintln!(
                "[CNTV] selected hls_url = {} (title = {:?})",
                hls_url, info.title
            );
            return Ok(CntvResolved {
                url: hls_url.clone(),
                title: info.title,
            });
        }
    }

    // 没有可用的普通 hls_url
    Err("检测到央视网保护流（h5e/enc/enc2），普通下载会花屏，且未能反查到普通 HLS 地址".to_string())
}
```

---

## 3. 统一入口：resolve_cntv_url

**文件**: `src-tauri/src/download/cntv.rs`

```rust
/// CNTV 预处理入口。
/// 按路径分类优先，不依赖域名判断（cntv.qcloudcdn.com 等 CDN 域名也要命中）。
pub(crate) async fn resolve_cntv_url(
    url: &str,
    referer: Option<&str>,
) -> Result<CntvResolved, String> {
    let kind = classify_cntv_stream_url(url);

    // 普通 CNTV HLS 已经是可下载地址，直接返回
    if kind == CntvStreamKind::PlainHls {
        return Ok(CntvResolved {
            url: url.to_string(),
            title: None,
        });
    }

    // h5e / enc / enc2：即使域名不是 cntv.cn/cntv.com，也必须走反查
    if matches!(
        kind,
        CntvStreamKind::H5eEncrypted
            | CntvStreamKind::EncEncrypted
            | CntvStreamKind::Enc2Encrypted
    ) {
        eprintln!("[CNTV] protected stream url = {url}");
        let pid = extract_cntv_pid(url)
            .ok_or_else(|| "央视网保护流无法提取 GUID，无法反查普通 HLS".to_string())?;
        eprintln!("[CNTV] extracted pid = {pid}");
        let client = media_http_client()?;
        let info = fetch_cntv_video_info(&client, &pid, referer).await?;
        return select_cntv_hls_url(info);
    }

    // 非 CNTV 页面 / 非 CNTV 保护流 → 跳过
    if !is_cctv_or_cntv_url(url) {
        return Ok(CntvResolved {
            url: url.to_string(),
            title: None,
        });
    }

    // CNTV 页面 URL → 提取 VIDEO pid 反查
    eprintln!("[CNTV] input url = {url}");
    let pid = extract_cntv_pid(url)
        .ok_or_else(|| "央视网视频无法提取 PID".to_string())?;
    eprintln!("[CNTV] extracted pid = {pid}");
    let client = media_http_client()?;
    let info = fetch_cntv_video_info(&client, &pid, referer).await?;
    eprintln!(
        "[CNTV] api hls_url = {:?}, title = {:?}",
        info.hls_url, info.title
    );
    select_cntv_hls_url(info)
}
```

判断顺序变为：

```
/asp/hls/main/      → 直接返回（不调 API）
/asp/h5e/hls/      → 提取 GUID → API 反查（任何域名）
/asp/enc/hls/      → 提取 GUID → API 反查（任何域名）
/asp/enc2/hls/     → 提取 GUID → API 反查（任何域名）
CCTV 页面 URL       → 提取 VIDEO pid → API 反查
其他 URL            → 跳过
```

这个函数做了所有 CNTV 特殊逻辑。`lib.rs` 的 `create_download_task` 只需调用它一次。

---

## 4. 处理流程

```
create_download_task(url)
  │
  ├─ normalize_media_url(url)
  │
  ├─ cntv::resolve_cntv_url(url)     ← 新增
  │   ├─ /asp/hls/main/ → 返回原始 url（不调 API）
  │   ├─ /asp/h5e|enc|enc2/hls/ → 提取 GUID → API → 普通 hls_url
  │   ├─ CCTV 页面 URL → 提取 VIDEO pid → API → hls_url
  │   ├─ 非 CNTV → 返回原始 url
  │   └─ 反查失败 → 返回 Err（任务不创建）
  │
  ├─ 用 resolved.url 替换 url
  ├─ 如果 resolved.title 存在且 filename 未指定 → 用 title 作文件名
  │
  ├─ HEAD 请求（探测 size/mime）
  ├─ 文件名推断
  ├─ DB insert
  └─ spawn_download
        │
        └─ run_download_task
             └─ is_hls_task(url) → true（普通 hls_url）
                  └─ 进入现有 HLS 下载流程
                      ├─ is_simple_ts → Rust 自适应并发下载
                      └─ 非 simple TS → ffmpeg 兼容模式
```

---

## 5. 依赖

| 依赖 | 状态 | 说明 |
|------|------|------|
| `regex` | 已有 | 正则提取 PID |
| `serde` / `serde_json` | 已有 | API 响应反序列化 |
| `reqwest` | 已有 | HTTP 请求 |
| `std::sync::OnceLock` | 标准库 | 正则编译一次（无需额外依赖） |

---

## 6. 测试用例

| 输入 | 预期 |
|------|------|
| h5e URL（`/asp/h5e/hls/`） | 提取 GUID → API → 普通 hls_url → 正常下载 |
| 央视网页（`v.cctv.com/...VIDEOxxx.shtml`） | 提取 VIDEO pid → API → hls_url |
| enc/enc2 URL | 提取 GUID → API → 尝试反查 |
| 普通 CNTV hls_url（`/asp/hls/main/`） | 直接返回，不调 API |
| 非 CNTV URL | 跳过预处理，直接下载 |
| API 返回无 hls_url | 报错，不创建任务 |

---

## 不做的事

- 不下载 h5e/enc/enc2 的 TS 分片
- 不尝试破解 h5e/enc/enc2 加密
- 不让 h5e URL 进入 HLS 下载器
- 不改 engine.rs 路由逻辑
- 不改 DB schema
