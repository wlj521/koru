# 浏览器扩展自动加载方案

## 目标

Koru 安装桌面端后，用户在「浏览器集成」对话框里勾选支持的浏览器，Koru 写入对应注册表项，浏览器下次启动时**自动加载 Koru 扩展**，无需用户手动开启开发者模式并加载已解压扩展。这是 IDM 采用的机制。

## 背景：Chromium 外部扩展加载机制

Chromium 系浏览器启动时会扫描厂商专属的注册表项 `Software\<Vendor>\<Browser>\Extensions\<extension-id>`：

- 若该键下有 `path`（指向含 `manifest.json` 的目录或 `.crx` 文件）和 `version`（与 manifest 的 version 一致），浏览器会自动加载该扩展。
- 首次加载会弹一次提示条"已添加 Koru 扩展"，用户点 Enable 后即启用，之后每次启动自动加载。

要点：**机制同类，但每家浏览器扫描的注册表根键不同，需逐家各写一条**。不存在一套万能注册表。

## 支持范围

本方案首期支持四家接近原生 Chromium 的浏览器：

| 浏览器 | 注册表路径（HKCU 下） | 备注 |
|--------|----------------------|------|
| Edge | `Software\Microsoft\Edge\Extensions\<id>` | |
| Chrome | `Software\Google\Chrome\Extensions\<id>` | 行为需实测（见风险） |
| Brave | `Software\BraveSoftware\Brave-Browser\Extensions\<id>` | |
| Vivaldi | `Software\Vivaldi\Vivaldi\Extensions\<id>` | 需实测确认路径 |

不在首期范围：

- **Firefox**：完全另一套机制（全局扩展目录放 `.xpi` + Mozilla 注册表），需独立构建一份扩展，暂不做。
- **Opera**：不走外部扩展注册表，有自己的扩展目录机制，暂不做。
- **360 / QQ / 搜狗等国产浏览器**：魔改 Chromium，多数不扫描此注册表项，不保证生效，暂不做。

> 类比 IDM：IDM 的"浏览器选择"UI 本质就是让用户勾选浏览器，然后往各厂商注册表根键各写一条外部扩展加载记录。本方案复用同样的思路。

## 现状

- 扩展 manifest 已固定 `key`，扩展 ID 稳定为 `neiphjlhlemoegdnabobibnbkghhdpnl`（见 `src-tauri/src/utils/browser_config.generated.rs` 的 `SIDELOAD_EXTENSION_ID`）。
- Koru 启动时已把扩展同步到 `%LOCALAPPDATA%\Koru\Extension\`（见 `src-tauri/src/utils/browser.rs` 的 `auto_update_extension` 及 `installed_extension_dir`）。
- Native Messaging 的注册表写入与检测（`chrome_registered` / `edge_registered`）已实现，在 `build_browser_integration_info` 里。
- 目前缺的是：把扩展 ID 注册到各浏览器的"外部扩展加载"注册表项。

## 方案

### 1. 浏览器 → 注册表路径映射

新增一张映射表（建议放 `browser_config` 模块或 `browser.rs`）：

| key | 注册表子路径（HKCU 下） |
|-----|----------------------|
| `edge` | `Software\Microsoft\Edge\Extensions\<id>` |
| `chrome` | `Software\Google\Chrome\Extensions\<id>` |
| `brave` | `Software\BraveSoftware\Brave-Browser\Extensions\<id>` |
| `vivaldi` | `Software\Vivaldi\Vivaldi\Extensions\<id>` |

每项的值结构相同：

```
"path"    = "%LOCALAPPDATA%\Koru\Extension"   (REG_SZ)
"version" = "1.0.0"                            (REG_SZ)
```

### 2. 注册表写入

- 写 `HKCU`，无需管理员权限，普通用户进程即可。
- `path` 指向**已解压的扩展目录**（含 `manifest.json` 的 `%LOCALAPPDATA%\Koru\Extension\`），不是 `.crx`。
- `version` 必须与 `manifest.json` 的 `version` 字段**完全一致**，否则浏览器忽略该记录。扩展版本更新时需同步刷新。
- 写入应幂等：每次启动对已勾选的浏览器各执行一次，覆盖写 `path`/`version` 为当前值。

### 3. 用户选择（IDM 式）

前端「浏览器集成」对话框列出四家浏览器复选框：

- 用户勾选某浏览器 → 调用新 IPC 命令写入该浏览器对应的注册表项。
- 用户取消勾选 → 调用 IPC 命令删除该注册表项（含 `path`/`version` 值，以及空的 `<id>` 子键）。
- 启动时对已勾选的浏览器自动幂等刷新（保证扩展更新后 version 同步）。

用户选择持久化在哪：可与现有 Native Messaging 注册状态同存储（或直接读注册表当前状态作为真相源）。

### 4. 写入时机

复用现有启动流程 `src-tauri/src/lib.rs:822` 附近的 `auto_update_extension` 调用点。扩展文件同步完成后，对用户已勾选的浏览器逐个写入/刷新注册表项。逻辑顺序：

1. 同步扩展文件到 `%LOCALAPPDATA%\Koru\Extension\`（已有）。
2. 读取该目录 `manifest.json` 的 `version`。
3. 对每个已勾选浏览器，写 `HKCU\<厂商路径>\Extensions\<id>` 的 `path` + `version`。

### 5. 版本同步

扩展更新时 `version.txt` 与 `manifest.json` 的 version 会变化（见 `auto_update_extension` 的比对逻辑）。每次启动检测到版本不一致而重新同步扩展后，必须**同步刷新所有已勾选浏览器注册表中的 `version` 值**，否则浏览器因版本不匹配而拒绝加载新版本。这已包含在第 4 步的幂等刷新里。

## 用户体验

- Koru 装好并首次运行后，用户在「浏览器集成」对话框勾选想集成的浏览器。
- 勾选的浏览器下次启动时自动加载 Koru 扩展，顶部弹出"已添加 Koru 扩展，是否启用"提示条。
- 用户点一次 Enable，扩展即启用，之后每次启动浏览器自动加载，无需再操作。
- 用户仍可在 `edge://extensions` / `chrome://extensions` 等里禁用/删除该扩展（与强制安装的企业策略不同，不会锁死）。
- 取消勾选某浏览器 → 删除注册表项 → 该浏览器下次启动不再加载（已装的实例用户需自行移除，或扩展因 path 失效自动卸载）。

## 与现有代码的对接

| 现有结构 | 位置 | 关系 |
|---------|------|------|
| 扩展 ID 常量 | `src-tauri/src/utils/browser_config.generated.rs` `SIDELOAD_EXTENSION_ID` | 注册表键名用此值 |
| 扩展安装目录 | `src-tauri/src/utils/path.rs` `installed_extension_dir()` | `path` 值用此 |
| 启动同步入口 | `src-tauri/src/lib.rs:822` `auto_update_extension` 调用处 | 在其后追加注册表写入 |
| 注册表工具 | `src-tauri/src/utils/browser.rs` 已 `use winreg::{RegKey, enums::HKEY_CURRENT_USER}` | 复用 winreg 依赖 |
| 集成状态检测 | `BrowserIntegrationInfo.chrome_registered` / `edge_registered` | 现仅检测 Native Messaging；可新增字段反馈"外部扩展加载"注册状态 |
| 前端对话框 | 「浏览器集成」对话框（见 `open_browser_extensions` IPC） | 增加浏览器勾选 UI |

需新增：

- 浏览器→注册表子路径映射表。
- IPC 命令：`set_browser_auto_load(browser: String, enabled: bool)` —— 写入或删除对应注册表项。
- IPC 命令返回值扩展：在 `BrowserIntegrationInfo` 增加各浏览器"外部扩展已注册"状态，供前端显示勾选态。

## 非目标

- 不上架任何浏览器商店（本方案绕过商店加载）。
- 不使用企业策略 `ExtensionInstallForcelist` / `ExtensionSettings`（需 HKLM 管理员权限，且语义为企业管控、会锁死扩展）。
- 不支持 Firefox / Opera / 国产浏览器（机制不同或不通用，以后再考虑）。

## 风险与注意

- **无需开发者模式**：外部扩展加载属于"外部安装的扩展"，与开发者模式 load-unpacked 无关。用户全程不需要在 `chrome://extensions` 开启开发者模式开关，也不会每次启动弹"禁用开发者模式扩展"提示（那条专针对 load-unpacked 的扩展）。本方案相比 dev mode 的关键优势就在此。
- **Chrome 行为需实测**：Chrome 近年对非商店来源扩展的限制逐年加强，现行版本对外部加载扩展的确切提示/默认启用行为不 100% 确定，需在目标 Chrome 版本上实测确认。Edge/Brave/Vivaldi 相对宽松，但同样建议实测。
- **绕过商店**：此机制不经过浏览器商店审核。若后续某浏览器希望走商店分发，该浏览器需改用企业策略或引导打开商店页方案，与本方案对该浏览器互斥。
- **首次确认**：浏览器不会完全静默启用，必弹一次 Enable 提示条。这是 Chromium 的安全策略，无法绕过（除非走企业策略 `force_installed`，但需 HKLM 权限）。
- **version 必须同步**：扩展更新后若忘了刷新注册表 version，浏览器会拒绝加载。务必在扩展同步流程内对已勾选浏览器一并刷新。
- **卸载残留**：Koru 卸载时应清理所有已写入的注册表项，否则浏览器会因 path 失效报"无法加载扩展"错误。卸载脚本需补清理逻辑。
- **国产浏览器不保证**：360/QQ/搜狗等魔改 Chromium 多数不扫描此注册表，即便写入也不生效，文档/UI 里应避免承诺支持。
