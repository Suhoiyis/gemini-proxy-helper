<p align="left">
  <img src="assets/logo.png" alt="Google AI Proxy Helper Logo" width="72" height="72" />
</p>

# Google AI Proxy Helper

> **需要旧版纯 Windows 轻量单文件（~255 KB、零第三方依赖、仅需系统 .NET Framework 4.x `csc.exe` 构建）？**
> 完整保留在长期分支 [`legacy/winforms`](../../tree/legacy/winforms) 与归档标签 [`v0.1.1-winforms-legacy`](../../releases/tag/v0.1.1-winforms-legacy) 中（仅覆盖 Windows Gemini 桌面端）。

**让 Gemini 桌面端与 Antigravity 在关闭 TUN 的情况下，主进程与全部侧车组件经本地 HTTP 代理出站，不污染全局环境变量。**

[![CI](https://github.com/Suhoiyis/gemini-proxy-helper/actions/workflows/ci.yml/badge.svg)](https://github.com/Suhoiyis/gemini-proxy-helper/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-0078D6)](#平台与目标支持矩阵)
[![Stack](https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%20v2-orange)](#从源码构建)
[![Version](https://img.shields.io/badge/version-2.0.0-2ea44f)](#快速开始)
[![License](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Telemetry](https://img.shields.io/badge/telemetry-none-lightgrey)](#隐私与安全)

一个按需运行、免管理员/root 权限的跨平台桌面代理助手：统一由单一纯 Rust 核心（`proxy-helper-core`）驱动 **纯 GUI（`google-ai-proxy-helper`，Tauri v2 + 零 `node_modules` 原生前端）** 与 **纯控制台 CLI（`google-ai-proxy-helper-cli`，Linux 零 `webkit2gtk`/`gtk3` 共享库依赖、Windows 原生阻塞控制台与准确退出码）** 双二进制。不篡改目标程序文件、不注入 DLL、不修改系统代理或 shell dotfiles（`.bashrc`/`.zshrc`/`.profile`）、不污染全局环境变量，并支持一键干净回滚。

> **English TL;DR** — A cross-platform (Windows, macOS, Linux) Rust + Tauri v2 utility and companion pure-CLI binary that routes **Gemini desktop** and **Antigravity** (Electron/Chromium shell + Go/native sidecars such as `GeminiConnector`, `language_server*`, `agy-desktop-helper`, `agy-desktop-rtc`) through your existing local HTTP proxy (e.g. Clash Verge on `127.0.0.1:7897`) **without TUN mode** and **without polluting global proxy env vars**.

---

## 平台与目标支持矩阵

| 平台 | 架构（默认发布） | Gemini 桌面端 | Antigravity | GUI 安装包 | 纯 CLI 伴生二进制 |
|---|---|---|---|---|---|
| **Windows** | `x86_64` | 支持（默认） | 支持 | `.exe` (NSIS) / `.msi` / 便携 `.exe` | `google-ai-proxy-helper-cli.exe`（原生阻塞控制台） |
| **macOS** | `arm64` | 支持（默认） | 支持 | `.dmg` | `google-ai-proxy-helper-cli` |
| **Linux** | `x86_64` | 不支持（GUI 隐藏，CLI 返回退出码 `2`） | 支持（默认） | `.AppImage` / `.deb` | `google-ai-proxy-helper-cli`（**零 `webkit2gtk`/`libgtk` 依赖**） |

> 仅面向 **HTTP 代理**（`http://<host>:<port>`，Clash Verge `mixed-port` 原生支持 HTTP）。

---

## 为什么需要它

Gemini 桌面端与 Antigravity 均采用**双网络栈架构**：

| 层级 | 组件 | 代理行为 |
|---|---|---|
| 前端壳层 | Electron / Chromium | 读取系统 HTTP 代理或 `--proxy-server` 启动参数 |
| 后端侧车 | Go / 原生子进程（`GeminiConnector`、`language_server*`、`agy-desktop-helper`、`agy-desktop-rtc`） | 依赖 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY` 环境变量；冷启动竞态或代理切换时易漏读系统代理导致直连卡死，HTTP/2 长连接偶发假死 |

本工具按目标应用配置（`AppProfile`）提供进程级代理注入启动、一键修复与回滚：

- **Gemini**：读写 `sys_preferences.json` 的 `EnableProxyResolver`（写前强制备份并原子替换），启动时仅向子进程注入 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`（Unix 含小写变体）。
- **Antigravity**：不触碰 `sys_preferences.json`；启动时传入 `--proxy-server`、`--proxy-bypass-list=localhost;127.0.0.1;::1`（可选 `--disable-quic`），并注入 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY`（Unix 含小写变体），默认合并注入 `GODEBUG=http2client=0`（强制 Go 侧车 HTTP/1.1，保留父环境已有 `GODEBUG` token）。重启前弹出醒目的工作区 / 运行中 Agent 中断确认。

---

## 快速开始

### 安装与首次运行说明（未签名 / Ad-hoc 签名）

从 [Releases](https://github.com/Suhoiyis/gemini-proxy-helper/releases) 下载对应平台产物，并核对同目录 `.sha256` 校验文件：

- **Windows (`x86_64`)**：
  - 安装 `.exe` (NSIS) / `.msi`，或直接双击免安装便携版 `google-ai-proxy-helper-portable-windows-x86_64.exe`；命令行工具使用 `google-ai-proxy-helper-cli.exe`。
  - 首次运行若触发 Windows SmartScreen，点击 **更多信息 → 仍要运行**。
  - 若此前使用过旧版 `GeminiProxyHelper`（v0.1.x），首次启动会**只读**迁移 `%LOCALAPPDATA%\GeminiProxyHelper\settings.json` 中的端口、语言与自动刷新设置（绝不修改或删除旧目录文件）。
- **macOS (`arm64`)**：
  - 打开 `.dmg` 将 `Google AI Proxy Helper.app` 拖入 `/Applications`，首次运行前清除隔离属性：
    ```bash
    xattr -cr "/Applications/Google AI Proxy Helper.app"
    ```
  - 详见 [macOS 与 Linux 真机验收清单](docs/MACOS_ACCEPTANCE_CHECKLIST.md)。
- **Linux (`x86_64`)**：
  - 使用 `.AppImage`（`chmod +x` 后运行）或 `.deb`（`sudo apt install ./<file>.deb`）；命令行或最小化环境可直接使用 `google-ai-proxy-helper-cli`（零 `libwebkit2gtk` / `libgtk` 动态库依赖）。
  - 在 Hyprland / Sway / i3 / XFCE 等无 GNOME `gsettings` / KDE `kioslaverc` 系统代理后端的桌面环境中，系统代理检查项显示为非阻塞 `Info`（不阻碍 Antigravity 判定为 `READY`）。

---

## 纯 GUI 与纯 CLI 使用方式

### 1. 纯 GUI（`google-ai-proxy-helper`）

双击打开一页式窗口（不解析 CLI 子命令、不驻留托盘、关闭窗口即退出）：

- 顶部切换目标应用（`Gemini` / `Antigravity`；Linux 仅展示 `Antigravity`）。
- 自动识别代理端口（优先级：系统代理 → Clash Verge `mixed-port` → 上次保存 → 默认 `7897`），支持输入纯端口（如 `7897`）或 `host:port`（如 `192.168.1.10:7897`）以及「自动识别」。
- 状态清单实时展示 8 项检查（Antigravity 自动隐藏原生 Argo 项，显示 7 项），支持自动刷新（关闭 / 15s / 30s / 60s，操作或弹窗期间自动暂停）、一键「复制诊断」报告与中/英实时切换。
- Antigravity 专属选项：`强制 HTTP/1.1`（`GODEBUG=http2client=0`，默认开启）、`禁用 QUIC`（`--disable-quic`，默认关闭）；切换到 Antigravity 时突出「启动 / 重启 Antigravity」为主按钮，启动时自动保存代理地址并清理 Windows 全局残留变量。
- 程序路径栏常驻展示当前识别到的目标可执行文件，随时支持「更改…」手动指定与「恢复自动」重置。

### 2. 纯控制台 CLI（`google-ai-proxy-helper-cli`）

三端统一标准 UTF-8 stdout/stderr；Windows 原生控制台子系统同步阻塞返回精确 `$LASTEXITCODE` / `%ERRORLEVEL%`：

```text
google-ai-proxy-helper-cli --help | -h                  显示帮助
google-ai-proxy-helper-cli --status    [options]
google-ai-proxy-helper-cli --apply     [options]
google-ai-proxy-helper-cli --sync-port [options]
google-ai-proxy-helper-cli --launch    [options]
google-ai-proxy-helper-cli --rollback  [options]

Options:
  --target gemini|antigravity   目标应用（Win/macOS 默认 gemini，Linux 默认 antigravity）
  --port N                      指定端口（1-65535）
  --host H                      指定代理主机
  --app-path PATH               手动覆盖目标可执行文件路径
  --http1 / --no-http1          Antigravity：本次启动是否注入 GODEBUG=http2client=0（不写回 settings.json）
  --disable-quic / --allow-quic Antigravity：本次启动是否追加 --disable-quic（不写回 settings.json）
  --lang auto|zh|en             输出语言（不写回设置）
  --out FILE                    同时将输出以 UTF-8 写入文件
```

**退出码**：
- `0`：操作成功 / 状态 `READY`（含提示性 `READY (UDP WARNING)`） / `--help`
- `1`：状态 `NOT READY` / `TUN ON` / 执行失败 / 写入 `--out` 失败
- `2`：参数错误 / 空参数 / 冲突子命令 / Linux 上指定 `--target gemini`

示例：

```powershell
# 查看 Antigravity 代理状态
.\google-ai-proxy-helper-cli.exe --status --target antigravity

# 同步端口到 7898 并应用（不写回 --lang）
.\google-ai-proxy-helper-cli.exe --sync-port --target gemini --port 7898 --lang zh

# 以进程级代理注入立即重启 Antigravity（本次临时禁用 QUIC）
.\google-ai-proxy-helper-cli.exe --launch --target antigravity --disable-quic
```

---

## 数据目录与回滚

工具绝不写入目标应用安装目录；所有运行时数据按平台存放在用户目录：

| 平台 | 数据目录 |
|---|---|
| Windows | `%LOCALAPPDATA%\GoogleAIProxyHelper\` |
| macOS | `~/Library/Application Support/GoogleAIProxyHelper/` |
| Linux | `$XDG_DATA_HOME/google-ai-proxy-helper/`（兜底 `~/.local/share/google-ai-proxy-helper/`） |

目录内容：
- `settings.json`：主机、端口、语言、自动刷新间隔、当前目标、Antigravity 选项与 `custom_app_paths`。
- `launch.gemini.json` / `launch.antigravity.json`：按目标隔离的启动 PID、启动时间戳（防 PID 复用）与注入代理 URL。
- `backups/sys_preferences.<timestamp>.json`：修改 Gemini `sys_preferences.json` 前的强制原文件备份。
- `helper.log`：时间戳操作日志。

**Windows 旧版兼容迁移**：当新 `settings.json` 尚不存在且 `%LOCALAPPDATA%\GeminiProxyHelper\settings.json` 存在时，自动只读导入旧版 `Host`、`Port`、`Language`、`AutoRefreshSeconds`（非法端口或未知刷新间隔安全兜底，绝不修改或删除旧文件）。

**回滚**：执行「回滚 / 关闭」或 `--rollback` 会移除对应目标的 `launch.<target>.json`；对 Gemini 会备份并移除 `EnableProxyResolver`（若对象变空则删除 `sys_preferences.json`）；Windows 上按大小写不敏感清理 `HKCU\Environment` 残留的 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY`（macOS / Linux 永不修改 shell dotfiles）。

---

## 从源码构建

前置依赖：Rust stable 工具链（`rustc` / `cargo`）；Linux 构建 GUI 需安装 Tauri v2 系统依赖（`libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libssl-dev libgtk-3-dev`）。`ui/` 为零依赖纯原生静态文件，**无需安装 Node.js 或 `npm install`**。

```bash
# 1. 运行全部工作区单元测试（含跨平台解析夹具与核心状态机）
cargo test --workspace

# 2. 构建纯控制台 CLI 二进制
cargo build --release -p proxy-helper-cli
# 产物: target/release/google-ai-proxy-helper-cli(.exe)

# 3. 构建纯 GUI 二进制
cargo build --release -p google-ai-proxy-helper
# 产物: target/release/google-ai-proxy-helper(.exe)

# 4. 可选：使用 Tauri CLI 生成平台安装包（.exe/.msi/.dmg/.AppImage/.deb）
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

### Windows 本机验证记录（2026-12-27）

- **单元测试**：`cargo test --workspace` — **42/42 通过**（41 个 `proxy-helper-core` 测试含实机 `iphlpapi` TCP/UDP 冒烟 + 1 个 `src-tauri` DTO 契约测试），0 警告。
- **发布产物体积**：
  - `google-ai-proxy-helper.exe`（纯 GUI）：**9.48 MB**（`9,945,088` 字节）
  - `google-ai-proxy-helper-cli.exe`（纯 CLI）：**648 KB**（`663,552` 字节）
- **实机验证**：
  - CLI `--help` 退出码 `0`，`--status --port 99999` 与 `--help --unknown` 退出码 `2`，`--out` UTF-8 写文件退出码 `0`。
  - CLI `--status --target gemini` 识别系统代理 `127.0.0.1:7897`、Clash Verge TUN 关闭、Argo 已启用及 11 个 Gemini 进程（含 `GeminiConnector`）。
  - CLI `--status --target antigravity` 跳过 Argo 项（7 项检查）、识别 14 个 Antigravity 进程（含 `language_server`）及 7 条经 `127.0.0.1:7897` 的活跃侧车 TCP 连接、0 公网直连泄漏、0 非回环 UDP，输出 `Overall: READY`（退出码 `0`）。
  - GUI `google-ai-proxy-helper.exe` 正常拉起 WebView2 窗口（标题 `Google AI Proxy Helper`）并干净退出。

---

## 隐私与安全

- **零联网 / 零遥测**：前端启用严格 CSP（`default-src 'self'`），后端零外联、零更新检查、零埋点。
- **零程序篡改**：绝不写入目标安装目录、不修改 `.asar`/二进制/快捷方式、不注入 DLL、不请求管理员/root。
- **零全局污染**：不写入全局代理环境变量，不修改 macOS/Linux 用户的 `.bashrc`/`.zshrc`/`.profile`。
- **可回滚 / 可审计**：修改 `sys_preferences.json` 前强制备份并原子替换；前端零 `node_modules` 与打包产物，全部源码直接可读。

---

## 项目结构

```text
google-ai-proxy-helper/
├─ Cargo.toml                     # Cargo Workspace（v2.0.0）
├─ crates/
│  ├─ proxy-helper-core/          # 纯 Rust 核心库（零 GUI/Tauri 依赖）
│  └─ proxy-helper-cli/           # 纯控制台 CLI 伴生二进制（google-ai-proxy-helper-cli）
├─ src-tauri/                     # Tauri v2 纯 GUI 入口与 8 个 IPC 命令（google-ai-proxy-helper）
├─ ui/                            # 纯原生 HTML/CSS/ES Module 前端（零 node_modules）
├─ assets/                        # 应用图标源文件（logo.svg / logo.png）
├─ docs/
│  ├─ DESIGN.md                   # v2.0.0 架构与状态判定设计说明
│  ├─ MACOS_ACCEPTANCE_CHECKLIST.md  # macOS & Linux 真机验收清单
│  └─ ANTIGRAVITY_RESEARCH.md     # Antigravity 网络栈调研记录
└─ .github/workflows/
   ├─ ci.yml                      # 三端测试、CLI 冒烟（含 Linux ldd 检查）与 GUI 构建
   └─ release.yml                 # Tag v2.* 三端打包、SHA-256 校验与 Release 发布
```

## 免责声明与许可

本项目是独立的社区工具，与 Google、Clash Verge、Mihomo 及其关联方无任何关系。项目采用 [MIT License](LICENSE) 开源。
