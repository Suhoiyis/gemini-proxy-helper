# Google AI Proxy Helper（v2.0.0）设计文档

> 日期：2026-12-27
> 状态：已批准（2026-12-27）
> 前身：`gemini-proxy-helper` v0.1.x（纯 Windows / .NET Framework 4.x / WinForms）

---

## 1. 背景与意图（Intent & Why）

`gemini-proxy-helper` v0.1 解决了 Windows 上 Gemini 桌面端在关闭 TUN 时侧车组件直连泄漏的问题。随着用户需求扩展，项目需要完成两项大升级并更名为 **`google-ai-proxy-helper`**（展示名：**Google AI Proxy Helper**，中文：**Google AI 代理助手**，版本 `2.0.0`）：

1. **多目标代理支持**：在 **Gemini 桌面端** 之外，新增对 **Antigravity** 的免 TUN 进程级代理支持，并通过数据驱动的 `AppProfile` 抽象统一核心逻辑，便于未来扩展。
2. **全平台桌面支持**：从 Windows 单平台扩展到 **Windows、macOS、Linux** 三端，全部提供 **GUI + CLI**（在 Linux/macOS 上使用本工具的用户均处于带桌面环境/WM 且运行图形代理客户端的场景，纯 CLI 无法解决核心痛点；Linux 侧当前仅覆盖 Antigravity，Windows 与 macOS 覆盖两者）。

### 底层痛点

Gemini 桌面端与 Antigravity 均采用**双网络栈架构**：

| 层级 | 组件 | 代理行为 |
|---|---|---|
| 前端壳层 | Electron / Chromium | 读取系统 HTTP 代理或 `--proxy-server` 启动参数 |
| 后端侧车 | Go / 原生子进程（`GeminiConnector`、`language_server*`、`agy-desktop-helper`、`agy-desktop-rtc` 等） | 依赖 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY` 环境变量；冷启动竞态或代理切换下可能漏读系统代理导致直连卡死，HTTP/2 长连接偶发假死 |

本工具坚持**免 TUN、免管理员/root、零程序篡改、不污染全局环境**的原则，提供按需打开的一页式状态检查与进程级注入启动/救场能力。

---

## 2. 目标、非目标与反目标（Goals / Non-Goals / Anti-Goals）

### Goals

- **保留旧版纯 Windows 轻量分支**：动工重写前，基于当前 `main` 打 tag `v0.1.x-winforms-legacy` 并切出长期分支 `legacy/winforms`，完整保留原 ~255 KB 零依赖、仅依赖系统 `csc.exe` 构建的 WinForms 版本；在主分支 `README.md` 顶部保留旧版入口与对应 Release 说明。
- **单一 Rust 核心驱动纯 GUI 与纯 CLI 双二进制**：`crates/proxy-helper-core` 统一承载配置、`AppProfile`、端口探测、状态机、进程/网络表分析与启动/回滚逻辑（零 Tauri/GUI 依赖）；主二进制 `google-ai-proxy-helper`（`src-tauri/`）保持**纯 GUI**（双击或直接运行打开 Tauri v2 窗口）；伴生二进制 `google-ai-proxy-helper-cli`（`crates/proxy-helper-cli/`）承载全部 CLI 逻辑（Windows 原生控制台子系统阻塞等待并准确返回退出码，Linux 零 `webkit2gtk`/`gtk3` 共享库依赖，三端统一标准 UTF-8 stdout/stderr）。
- **零重型前端依赖**：`ui/` 使用纯原生 HTML + CSS + ES Module JS（经 Tauri v2 `frontendDist` + `withGlobalTauri: true` 调用 Rust 命令），**零 `node_modules`、零前端打包器**，保持代码清爽、易审计。
- **功能与严谨度不倒退**：完整保留 v0.1 的状态判定矩阵、中英双语、自动刷新、写前强制备份与原子替换、时间戳日志、IPv4/IPv6 TCP 直连泄漏检测、非回环 UDP/WebRTC/QUIC 告警，以及单元测试覆盖。
- **第一期验收标准**：**Windows + Linux 真机实测验收** + **GitHub Actions 三端（Windows / macOS / Linux）自动测试、编译、CLI 冒烟与发布打包**（另附 macOS 真机验收清单）。

### Non-Goals

- 托盘常驻、后台守护进程、开机自启。
- 修改目标应用安装目录、`.asar`、可执行文件、快捷方式或注入 DLL。
- 内核驱动透明代理或自建 TUN 虚拟网卡。
- 修改系统代理设置或 Clash Verge 配置文件。
- 自动修改 macOS / Linux 用户的 shell dotfiles（`.bashrc`、`.zshrc`、`.profile` 等）。
- 联网、更新检查、统计或遥测。

### Anti-Goals

- 污染全局用户环境变量（导致关闭代理客户端后 `git` / `curl` / `npm` 等其它软件断网）。
- 在无二次确认的情况下强杀 Antigravity（导致用户正在运行的代码工作区或 Agent 任务丢失）。
- 引入 Electron 级包体积（150 MB+）或复杂的 npm/bundler 依赖链。
- 在 GUI 进程中混入 `AttachConsole` / 双终端输出路径，或在 Linux CLI 中动态链接 GTK / WebKit / X11 / Wayland 共享库。
- 在 TUN 开启、TCP 表读取失败或存在公网直连泄漏时误报“已就绪”。

---

## 3. 技术路线对比与选型（Approaches）

在明确“三端均需要桌面 GUI + 保留 CLI”后，预先排除了体积过重的 Electron（150 MB+）和分发体验差的 Python 打包方案，重点对比以下三条路线：

| 方案 | 优势 | 取舍 / 局限 |
|---|---|---|
| **方案 1：Rust + Tauri v2（已选定）** | 与 Clash Verge Rev 同技术栈；本机 `rustc 1.101` / `cargo` 已就绪；单包体积克制（约 5–10 MB）；纯静态原生前端无 `node_modules`；GitHub Actions 三端原生打包生态成熟 | 需将原约 2000 行 C# 逻辑迁至 Rust（有 19 组单测对照，边界清晰）；Linux 依赖系统 `webkit2gtk`（通过 `.AppImage` / `.deb` 打包兜底） |
| **方案 2：C# / .NET 8+ + Avalonia UI** | C# 业务代码与单测复用率高；Skia 自绘不依赖系统 WebView，Linux 无 WebKitGTK 碎片化问题 | 本机仅装 .NET 5 SDK 需升级；自包含包体积大（约 35–60 MB，开裁剪/AOT 仍约 25–35 MB 且与 XAML 配合易踩坑） |
| **方案 3：Go + Wails v2** | 系统层代码直白、编译快、包体轻（约 8–12 MB） | 本机未安装 Go；Linux 同样依赖 `webkit2gtk`；三端原生安装包打包生态不如 Tauri v2 省心 |

**已拍板决策**：采用 **方案 1（Rust + Tauri v2）**，并将现有纯 Windows WinForms 版本归档保留至 `legacy/winforms` 分支与 `v0.1.x-winforms-legacy` tag。

---

## 4. 命名、数据目录与旧版迁移

### 产品标识

| 项目 | 值 |
|---|---|
| 包名 / 纯 GUI 二进制 | `google-ai-proxy-helper`（Windows 为 `google-ai-proxy-helper.exe`） |
| 纯 CLI 伴生二进制 | `google-ai-proxy-helper-cli`（Windows 为 `google-ai-proxy-helper-cli.exe`） |
| 展示名（EN / ZH） | `Google AI Proxy Helper` / `Google AI 代理助手` |
| Tauri Bundle ID | `io.github.suhoiyis.google-ai-proxy-helper` |
| 版本号 | `2.0.0` |

### 数据目录（绝不写入目标应用安装目录）

| 平台 | 路径 |
|---|---|
| Windows | `%LOCALAPPDATA%\GoogleAIProxyHelper\` |
| macOS | `~/Library/Application Support/GoogleAIProxyHelper/` |
| Linux | `$XDG_DATA_HOME/google-ai-proxy-helper/`（未设置时兜底 `~/.local/share/google-ai-proxy-helper/`） |

- **数据文件**：
  - `settings.json`：
    ```json
    {
      "host": "127.0.0.1",
      "port": 7897,
      "language": "auto",
      "auto_refresh_seconds": 30,
      "selected_target": "gemini",
      "antigravity_force_http1": true,
      "antigravity_disable_quic": false,
      "custom_app_paths": {
        "gemini": "",
        "antigravity": ""
      }
    }
    ```
    - `language`：`auto` | `zh` | `en`。
    - `auto_refresh_seconds`：`0` | `15` | `30` | `60`。
    - `selected_target`：Windows/macOS 默认 `gemini`；Linux 默认且仅允许 `antigravity`。
    - **代理协议范围 `[默认决策]`**：v2.0.0 与 v0.1 保持一致，仅面向 **HTTP 代理**（`http://<host>:<port>`，Clash Verge `mixed-port` 原生支持 HTTP）；配置与 CLI 维持 `host` + `port` 结构，暂不新增 SOCKS5 配置项与系统代理 SOCKS 键解析（`normalize_chromium_proxy_url` 辅助函数保留 `socks5h://` → `socks5://` 映射逻辑与单测，便于未来按需开启）。
- `launch.<target>.json`（按目标隔离，互不覆盖：`launch.gemini.json`、`launch.antigravity.json`）：
  ```json
  {
    "pid": 12345,
    "start_time_unix_ms": 1766780000000,
    "injected": true,
    "proxy_url": "http://127.0.0.1:7897",
    "force_http1": true,
    "disable_quic": false
  }
  ```
- `backups/sys_preferences.<timestamp>.json`：每次修改 Gemini `sys_preferences.json` 前的原文件备份。
- `helper.log`：时间戳操作与异常日志。

### Windows 单向兼容迁移

首次启动时，若新 `settings.json` 不存在，且旧目录 `%LOCALAPPDATA%\GeminiProxyHelper\settings.json` 存在，则**只读**读取其中的 `Host`、`Port`、`Language`、`AutoRefreshSeconds` 作为新 `settings.json` 的初始默认值（**绝不删除或修改**旧目录中的任何文件）。

---

## 5. 数据驱动多目标抽象：`AppProfile`

通过静态描述结构 `AppProfile` 驱动探测、状态检查、启动参数组装、环境变量注入与回滚，避免在业务代码中散落 `if (is_antigravity)` 判断：

| 维度 | `gemini` | `antigravity` |
|---|---|---|
| 支持平台 | Windows、macOS（Linux 界面隐藏；CLI 指定时返回退出码 `2`） | Windows、macOS、Linux |
| 原生 Argo 开关 (`has_argo_switch`) | `true`（读写 `sys_preferences.json` 的 `EnableProxyResolver`，写前强制备份并原子替换） | `false`（状态清单跳过 Argo 项；Apply/Rollback 不触碰 `sys_preferences.json`） |
| `sys_preferences.json` 路径 | Win: `%LOCALAPPDATA%\Google\Gemini\Config\sys_preferences.json`<br>macOS: `~/Library/Application Support/Google/Gemini/Config/sys_preferences.json` | 无 |
| 自动探测路径（可被 `custom_app_paths.<target>` 或 `--app-path` 覆盖） | Win: `%LOCALAPPDATA%\Google\Gemini\app-*\Gemini.exe`（取最大版本号）<br>macOS: `/Applications/Gemini.app/Contents/MacOS/Gemini`（次选 `~/Applications/...`） | Win: `%LOCALAPPDATA%\Programs\Antigravity\Antigravity.exe`（本机实测确认），兜底 `%LOCALAPPDATA%\Antigravity\Antigravity.exe`、`%ProgramFiles%\Antigravity\Antigravity.exe`<br>macOS: `/Applications/Antigravity.app/Contents/MacOS/Antigravity`（次选 `~/Applications/...`）<br>Linux: `PATH` 中的 `antigravity`，及 `/usr/bin/antigravity`、`/usr/share/antigravity/antigravity`、`/opt/Antigravity/antigravity`、`~/.local/bin/antigravity` |
| 监控进程名（去扩展名、忽略大小写匹配） | `Gemini`, `GeminiConnector`, `GeminiAppLauncher`, `GeminiCrashpadHandler` | `Antigravity`, `language_server`, `language_server_windows_x64`, `language_server_macos_arm`, `language_server_macos_x64`, `language_server_linux_x64`, `language_server_linux_arm`, `agy-desktop-helper`, `agy-desktop-rtc` |
| 侧车进程名 | `GeminiConnector` | `language_server*`（前缀匹配或完整列表）、`agy-desktop-helper`、`agy-desktop-rtc` |
| 启动命令行参数 | 无 | `--proxy-server=<normalized_url>`（若为 `socks5h://` 则转为 `socks5://`）；`--proxy-bypass-list=localhost;127.0.0.1;::1`；勾选禁用 QUIC 时追加 `--disable-quic` |
| 注入环境变量 | Windows（环境块大小写不敏感）：注入大写 `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`（`NO_PROXY=localhost,127.0.0.1,::1`）；macOS/Linux（大小写敏感）：注入大小写全套 `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY` 与 `http_proxy`, `https_proxy`, `no_proxy` | Windows：注入大写 `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, `NO_PROXY`；macOS/Linux：注入大小写全套（含 `ALL_PROXY` / `all_proxy`）。勾选强制 HTTP/1.1（默认 `true`）时合并注入 `GODEBUG=http2client=0`（若父环境已有 `GODEBUG`，则按逗号解析合并，不覆盖其它 token，也不重复添加） |
| 启动记录隔离 | `launch.gemini.json` | `launch.antigravity.json` |
| 重启确认策略 | 常规确认弹窗 | 醒目的工作区 / 运行中 Agent 中断警告二次确认弹窗 |

> **本机实测说明（Windows Antigravity）**：已确认安装路径为 `%LOCALAPPDATA%\Programs\Antigravity\Antigravity.exe`，`resources\bin\` 下包含 `language_server.exe`、`agy-desktop-helper.exe`、`agy-desktop-rtc.exe`。因此将三者全部纳入进程监控与侧车集合（其中 `agy-desktop-rtc` 预计对应实时语音/WebRTC 通道，可被 UDP 告警检测覆盖）。

### 跨平台脱离启动原则

启动目标应用时，三端均直接通过 `std::process::Command` 执行真实二进制路径（**macOS 使用 `.app/Contents/MacOS/<Binary>`，不使用 `open -a`**），以确保命令行参数与定制环境变量块能可靠传递给主进程并被侧车子进程继承，同时配置 stdio 为 null 并脱离进程组/会话（macOS/Linux `setsid` 或脱离父进程生命周期），保证关闭本工具后目标应用继续正常运行。

**Linux 启动包装脚本 PID 对账**：包管理器安装的 Electron 应用（如 `/usr/bin/antigravity`）常为 Shell 包装脚本；若脚本未用 `exec` 替换自身，`spawn()` 返回的 PID 会是短命 Shell 进程。实现时优先解析常见真实 ELF 路径（或检测 shebang 后在启动完成后进行最长约 2 秒的短暂反查扫描，匹配 `start_time >= launch_time - 1s` 的新启动目标主进程），确保 `launch.<target>.json` 记录真实目标主进程 PID 与启动时间。

---

## 6. 跨平台适配层：`PlatformAdapter`

将所有 OS 差异收敛在 `crates/proxy-helper-core/src/platform/` 下，各平台输出统一数据结构；所有文本解析逻辑（代理地址、`scutil`、`gsettings`、`kioslaverc`、Clash YAML、`/proc/net/*`、`lsof -F`）均写成无副作用的纯 Rust 函数，便于在任意平台上通过单元测试验证。

| 能力 | Windows | macOS | Linux |
|---|---|---|---|
| **系统代理读取** | 注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`（`ProxyEnable` / `ProxyServer`） | 执行 `scutil --proxy`，解析 `HTTPEnable`/`HTTPProxy`/`HTTPPort`（兜底 `HTTPS*`） | 依次尝试 GNOME `gsettings`（`org.gnome.system.proxy`）与 KDE `~/.config/kioslaverc`；使用 `gsettings` 时**必须先校验** `org.gnome.system.proxy mode` 为 `'manual'`（否则忽略残留的 host/port 键值）；若当前桌面/WM（如 Hyprland/Sway/i3/XFCE）无受支持后端，返回 `SystemProxyStatus::UnsupportedDesktop`（对 Antigravity 不阻塞就绪，显示 `Info`） |
| **Clash Verge 配置目录** | `%APPDATA%\io.github.clash-verge-rev.clash-verge-rev` | `~/Library/Application Support/io.github.clash-verge-rev.clash-verge-rev` | 依次查 `~/.local/share/io.github.clash-verge-rev.clash-verge-rev`、`~/.config/io.github.clash-verge-rev.clash-verge-rev` |
| **端口识别顺序** | 1. 系统代理 → 2. Clash `mixed-port`（`config.yaml` / `clash-verge.yaml` / `clash-verge-manual.yaml`）→ 3. 已保存端口 → 4. 默认 `7897` | 同左 | 同左 |
| **TUN 状态识别** | `verge.yaml` 的 `enable_tun_mode`，兜底 `clash-verge.yaml` / `config.yaml` 的 `tun.enable` | 同左 | 同左 |
| **全局代理 env 隔离检查** | Windows 注册表值名**大小写不敏感**：枚举 `HKCU\Environment` 现有值名，按大小写不敏感匹配 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY`；Apply/Rollback 删除匹配到的真实键名，仅在确有删除时广播一次 `WM_SETTINGCHANGE("Environment")` | 只读检查当前会话继承的 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` 及对应小写变体；**不自动修改** shell dotfiles，若存在残留则以 `Warn`（不阻塞）提示用户自行检查，不阻塞 Apply | 同 macOS |
| **进程枚举与启动时间** | `windows-sys`（Toolhelp32 + `GetProcessTimes`） | `sysinfo` / `libproc` | 纯 Rust 读取 `/proc/<pid>/cmdline`（`argv[0]` 文件名）、`/proc/<pid>/exe` 目标文件名与 `/proc/<pid>/stat`（`starttime` 换算时间戳防 PID 复用）。**注意**：内核将 `/proc/<pid>/comm` 硬性截断为 **15 字节**（会截断 `language_server_linux_x64`、`agy-desktop-helper` 等），因此进程匹配**必须以 `cmdline`/`exe` 为主**，`comm` 仅作不可读时的兜底 |
| **按 PID TCP / UDP 表** | `windows-sys` 调用 `iphlpapi.dll`（`GetExtendedTcpTable` / `GetExtendedUdpTable`，IPv4 + IPv6） | `lsof -nP -a -p <pids> -iTCP -iUDP -F pPnT`（仅过滤目标 PID 列表，避免全系统扫描） | 纯 Rust 读取 `/proc/<pid>/fd`（提取 `socket:[inode]`）并匹配 `/proc/net/{tcp,tcp6,udp,udp6}`，**零外部命令依赖** |
| **结束目标进程** | `TerminateProcess` + 等待最多 3 秒 | `SIGTERM` → 等待最多 3 秒 → 超时 `SIGKILL` | 同 macOS |
| **端口监听探测** | 短超时（300ms）TCP connect（支持 IPv4 / IPv6 / `0.0.0.0` / `::` 映射） | 同左 | 同左 |

> **跨平台地址归一化约束（`probe.rs`）**：Go 侧车与 Electron 在双栈套接字下常将 `127.0.0.1:port` 表现为 IPv4-mapped IPv6（`::ffff:127.0.0.1:port`）。`probe.rs` 在执行回环判断、非公网地址过滤、目标代理匹配与非回环 UDP 计数**之前**，必须先把所有 IPv4-mapped IPv6 统一归一化为 IPv4，防止误报公网直连泄漏或非回环 UDP。

---

## 7. 状态判定规则、操作语义与 CLI 契约

### 7.1 状态检查项与判定矩阵

检查项（按顺序展示）：

1. **端口监听**（`CheckPort`）：目标 `host:port` 可 TCP 连通为 `Ok`，否则 `Fail`（计入 `NotReadyCount`）。
2. **系统代理**（`CheckSysProxy`）：
   - Windows / macOS（以及 Linux 检测到受支持桌面后端时）：开启、可解析且与目标 `host:port` 等价为 `Ok`；关闭/无法解析/端口不一致为 `Fail`（计入 `NotReadyCount`）。
   - Linux 且 `SystemProxyStatus::UnsupportedDesktop`：对于 `antigravity`，显示 `Info`（说明“未检测到桌面系统代理，Antigravity 直接使用进程级参数与环境变量”），**不计入** `NotReadyCount`。
3. **TUN 模式**（`CheckTun`）：`on` 为 `Warn`（顶部横幅提示由 TUN 接管）；`off` 为 `Ok`；`unknown` 为 `Info`。
4. **原生 Argo 开关**（`CheckArgo`）：**仅当 `profile.has_argo_switch == true` 时显示**。`EnableProxyResolver == true` 为 `Ok`，缺失/无效 JSON/为 `false` 为 `Fail`（计入 `NotReadyCount`）。
5. **代理环境隔离**（`CheckEnv`）`[默认决策]`：
   - **Windows**：按大小写不敏感匹配 `HKCU\Environment` 中的 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY`（Windows 注册表值名本身大小写不敏感，无需按大小写分别硬编码）。若存在残留 → `Fail`（计入 `NotReadyCount`）；否则进入下方运行态判定。
   - **macOS / Linux**：定义 `has_inherited_global_env` = 当前会话继承了非空 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY`（含小写变体）。
     - 目标**未运行** → 若 `has_inherited_global_env` 为真则为 `Warn`（不阻塞，提示用户检查 shell 配置），否则 `Ok`。
     - 目标**运行中**且匹配 `launch.<target>.json`（PID 相同、启动时间差 ≤ 2s 且归一化后的目标端点等价）或侧车已连到目标代理且公网直连为 0 → 若 `has_inherited_global_env` 为真则为 `Warn`（不阻塞，详情同时说明进程已注入并提示存在继承的全局代理变量），否则 `Ok`。
     - 目标**运行中**且**未**匹配 `launch.<target>.json`（也无已验证的侧车代理连接）→ `Fail`（计入 `NotReadyCount`，提示通过本工具重启注入）。
   - **Windows 全局干净时的运行态判定**：目标未运行 → `Ok`；目标运行中匹配 `launch.<target>.json` 或侧车已连到目标代理且公网直连为 0 → `Ok`；注入代理 URL 与当前目标不一致或未由本工具注入启动 → `Fail`（计入 `NotReadyCount`）。
   - **`proxy_url` 等价比较规则**：校验 `launch.<target>.json` 记录的 `proxy_url` 与当前目标时，必须按归一化后的 `scheme + host + port` 等价比较（`localhost` 与 `127.0.0.1` 等价、`[::1]` 与 `::1` 等价、协议名大小写不敏感），避免主机名写法差异导致误判。
6. **目标进程**（`CheckTarget`）：`Info`，显示进程数（及是否包含侧车进程）。
7. **侧车出站**（`CheckSidecar`）：
   - 目标未运行 → `Info`。
   - TCP 表查询失败 → `Warn`（**阻塞就绪**，计入 `NotReadyCount`）。
   - 公网活跃 TCP 直连（`ESTABLISHED` / `SYN_SENT`）== 0 → `Ok`（区分“已连到目标代理”与“当前无活动连接、无直连泄漏”）。
   - 公网活跃 TCP 直连 > 0 → `Fail`（计入 `NotReadyCount`）。
8. **UDP / WebRTC / QUIC 活动**（`CheckUdp`）：
   - 目标未运行 → `Info`。
   - UDP 表查询失败 → `Warn`（提示性，不阻塞就绪）。
   - 非回环 UDP 套接字 == 0 → `Ok`。
   - 非回环 UDP 套接字 > 0 且 TUN 开启 → `Info`（说明已由 TUN 接管）。
   - 非回环 UDP 套接字 > 0 且 TUN 关闭 → `Warn`（提示性告警，`udp_warning = true`，顶部横幅为琥珀色，不改变 TCP 就绪判定与 CLI 退出码 `0`）。

总体状态判定：
- `tun_on == true` → `TUN ON`（CLI 退出码 `1`）。
- 否则若 `port_listening && sys_proxy_ok_or_unsupported_for_agy && argo_ok_or_skipped && env_ok && (not_running || (tcp_table_ok && public_direct == 0))` → `READY`（有 UDP 告警时输出 `READY (UDP WARNING)`，CLI 退出码均为 `0`）。
- 否则 → `NOT READY`（CLI 退出码 `1`）。

### 7.2 操作语义

- **Apply（应用 / 修复）**：
  - 校验 `host` 与 `port`（1–65535）；若端口未监听，GUI 弹确认框（允许继续）。
  - 若 `profile.has_argo_switch == true`：合并写入 `sys_preferences.json` 的 `EnableProxyResolver = true`（写前强制备份至 `backups/`，备份失败则中止；临时文件原子替换）。
  - Windows 上按大小写不敏感枚举并清理 `HKCU\Environment` 残留的 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY`（删除真实值名，确有删除时广播一次 `WM_SETTINGCHANGE("Environment")`）；macOS/Linux 不修改用户 dotfiles。
  - 保存设置；GUI 中若目标进程正在运行，提示是否立即由本工具带代理重启。
- **Sync Port（同步端口）**：等价于 Apply 并更新目标端口。
- **Launch / Restart（启动 / 重启目标）**：
  - GUI 中先弹出确认（Antigravity 使用强调工作区/Agent 任务中断风险的二次确认文案）；CLI `--launch` 为脚本化直接执行（无交互确认提示，与 v0.1 一致）`[默认决策]`。
  - 当目标端口在监听且 TUN 未开启时，与 v0.1 `src/Cli.cs` 行为保持一致：先自动确保 `profile.has_argo_switch == true` 的 `sys_preferences.json` 已启用，并在 Windows 上按大小写不敏感清理 `HKCU\Environment` 残留的 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY`，再启动目标 `[默认决策]`。
  - 定位可执行文件（优先 `custom_app_paths.<target>` / `--app-path`，否则自动探测）。
  - 结束该 `AppProfile` 关联的全部进程。
  - 若目标端口在监听且 TUN 未开启，注入该 Profile 定义的命令行参数与环境变量块；否则以干净环境启动（先移除继承的代理变量再拉起）。
  - 将启动结果写入 `launch.<target>.json`。
- **Rollback（回滚 / 关闭）**：
  - 若 `profile.has_argo_switch == true`：从 `sys_preferences.json` 移除 `EnableProxyResolver`（写前备份，若文件对象变空则删除文件，否则原子写回）。
  - Windows 上按大小写不敏感枚举并清理 `HKCU\Environment` 残留的 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY`（确有删除时广播一次 `WM_SETTINGCHANGE("Environment")`）。
  - 删除对应目标的 `launch.<target>.json`（保留用户 `settings.json` 与历史备份）。

### 7.3 CLI 契约（`google-ai-proxy-helper-cli`）

全部 CLI 逻辑统一收敛至纯 Rust 控制台伴生二进制 `google-ai-proxy-helper-cli`（`crates/proxy-helper-cli/`，仅十几行胶水代码直接调用 `proxy_helper_core::cli`）；主二进制 `google-ai-proxy-helper` 保持**纯 GUI**，不解析 CLI 子命令，也不维护 Windows `AttachConsole(-1)` / `WriteConsoleW` 双终端输出路径。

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
  --http1 / --no-http1          Antigravity：是否注入 GODEBUG=http2client=0（仅本次运行覆盖，不写回 settings.json）
  --disable-quic / --allow-quic Antigravity：是否追加 --disable-quic（仅本次运行覆盖，不写回 settings.json）
  --lang auto|zh|en             输出语言（不写回设置）
  --out FILE                    同时将输出以 UTF-8 写入文件
```

- **退出码**：`0` 成功 / 就绪（含提示性 UDP 告警） / `--help`；`1` 未就绪 / TUN 开启 / 执行失败 / 写入 `--out` 失败；`2` 参数错误（含在 Linux 上指定 `--target gemini`、冲突子命令、非法端口/主机/语言、无子命令参数）。
- **跨平台终端与共享库优势（选项 B 最终方案）**：
  - **Windows**：原生控制台子系统，PowerShell / CMD 直接执行即阻塞等待并准确返回 `$LASTEXITCODE` / `%ERRORLEVEL%`，无需 `Start-Process -Wait`。
  - **Linux**：纯 Rust 零 `libwebkit2gtk-4.1` / `libgtk-3` 动态链接依赖，可在最小化/无头环境直接运行。
  - **三端统一输出**：标准 UTF-8 `stdout` / `stderr` 单一路径，不再维护双终端输出逻辑。

---

## 8. 前端界面与交互设计（`ui/`）

- **技术选型**：纯原生 HTML + CSS + ES Module JS，零框架、零构建步骤、零 `node_modules`；通过 CSS 变量支持浅色 / 深色模式（`prefers-color-scheme` 跟随系统）与三端系统字体栈，高 DPI 自动锐利渲染。
- **Tauri IPC**：启用 `app.withGlobalTauri: true`，最小权限配置位于 `src-tauri/capabilities/default.json`；暴露精简的异步命令集：
  - `get_bootstrap_state`（平台信息、可用目标列表、当前设置、应用版本、数据目录路径）
  - `detect_port(target)`
  - `collect_status(target, host, port)`
  - `apply_config(target, host, port)`
  - `rollback_config(target)`
  - `launch_target(target, host, port, inject_proxy, options)`
  - `save_settings(patch)`
  - `pick_executable_path(target)`（调用 Tauri dialog 插件手动选择目标可执行文件，避免引入额外权限）
- **一页式布局草图**：

```text
┌──────────────────────────────────────────────────────────┐
│ [Logo] Google AI Proxy Helper   [ Gemini | Antigravity ] │
│        免 TUN 代理助手 · 进程级注入、不污染全局环境       │
├──────────────────────────────────────────────────────────┤
│ ● 已就绪：Antigravity 全部经 http://127.0.0.1:7897 出站   │
├──────────────────────────────────────────────────────────┤
│ 状态检查（更新于 04:55:10）          自动刷新: [每 30 秒▾] │
│ ● 端口监听        127.0.0.1:7897 有监听                  │
│ ● 系统代理        已开启：127.0.0.1:7897                 │
│ ● TUN 模式        已关闭（Clash Verge）                  │
│ ● 代理环境隔离    全局干净；已仅向目标进程注入代理        │
│ ● 目标进程        4 个进程（含 language_server）         │
│ ● 侧车出站        无公网直连泄漏                         │
│ ● UDP / QUIC      非回环 UDP 套接字 0 个                 │
│   (切换到 Gemini 时自动显示「原生 Argo 开关」检查项)      │
├──────────────────────────────────────────────────────────┤
│ 代理端口: [ 7897 ]  来源：系统代理        [ 自动识别 ]    │
│ (Antigravity 选项)  [✓] 强制 HTTP/1.1    [ ] 禁用 QUIC   │
│ (未探测到应用路径时显示) 程序路径: [浏览...]              │
├──────────────────────────────────────────────────────────┤
│ [应用 / 修复] [回滚 / 关闭] [刷新状态] [重启 Antigravity] │
├──────────────────────────────────────────────────────────┤
│ 操作记录                                                 │
│ 04:55:10  状态：已就绪（http://127.0.0.1:7897）          │
├──────────────────────────────────────────────────────────┤
│ v2.0.0 · 数据目录 · 无联网、无遥测         语言: [中文 ▾] │
└──────────────────────────────────────────────────────────┘
```

- **交互细节**：
  - Linux 上顶部目标切换仅展示 `Antigravity`（隐藏不可用的 `Gemini` 按钮）。
  - Antigravity 执行「重启」前弹出明确的二次确认（提醒工作区与运行中 Agent 任务会中断）。
  - 自动刷新（默认 30 秒，可选关闭 / 15s / 30s / 60s）在操作或弹窗打开期间自动跳过，关闭窗口即退出进程。
  - 若目标应用未能自动探测到安装路径，界面内联提供「浏览…」按钮选择可执行文件并持久化到 `custom_app_paths.<target>`。

---

## 9. 仓库布局、里程碑与验收标准

### 9.1 仓库布局（`main` 分支，v2）

```text
google-ai-proxy-helper/
├─ Cargo.toml                     # Workspace（crates/proxy-helper-core, crates/proxy-helper-cli, src-tauri）
├─ crates/
│  ├─ proxy-helper-core/          # 纯核心库：零 Tauri/GUI 依赖，可独立单测
│  │  ├─ Cargo.toml
│  │  └─ src/
│  │     ├─ lib.rs
│  │     ├─ profile.rs            # AppProfile（gemini / antigravity）
│  │     ├─ models.rs             # Settings / LaunchState / StatusReport / CheckItem
│  │     ├─ proxy.rs              # 代理地址解析、Clash mixed-port & TUN YAML 解析、端口监听探测
│  │     ├─ config.rs             # Argo JSON 原子读写备份、settings 与 launch.<target>.json、Win 旧版迁移
│  │     ├─ probe.rs              # 跨平台 TCP/UDP 泄漏分析（含 IPv4-mapped IPv6 归一化）与 launch 状态匹配
│  │     ├─ status.rs             # StatusCollector 判定矩阵
│  │     ├─ ops.rs                # Apply / Rollback / Launch（参数与环境变量构建、GODEBUG 合并）
│  │     ├─ strings.rs            # 中英双语文案
│  │     ├─ cli.rs                # 参数解析、报告格式化与退出码
│  │     └─ platform/
│  │        ├─ mod.rs
│  │        ├─ windows.rs         # 注册表、HKCU\Environment、iphlpapi、Toolhelp32
│  │        ├─ macos.rs           # scutil、sysinfo、lsof -F、SIGTERM/SIGKILL
│  │        └─ linux.rs           # gsettings、kioslaverc、/proc/<pid> 与 /proc/net/*、SIGTERM/SIGKILL
│  └─ proxy-helper-cli/           # 纯控制台 CLI 伴生二进制（零 WebKitGTK 依赖，直接调用 core::cli）
│     ├─ Cargo.toml
│     └─ src/main.rs
├─ src-tauri/                     # Tauri v2 纯 GUI 入口（双击/直跑打开窗口，不含 CLI 分发）
│  ├─ Cargo.toml
│  ├─ build.rs
│  ├─ tauri.conf.json
│  ├─ capabilities/default.json
│  ├─ icons/                      # 从现有 assets/logo.png 生成三端图标
│  └─ src/
│     ├─ main.rs
│     └─ commands.rs
├─ ui/                            # 纯静态原生前端（零 node_modules）
│  ├─ index.html
│  ├─ styles.css
│  └─ app.js
├─ assets/                        # 现有 logo.svg / logo.png
├─ docs/
│  ├─ DESIGN.md
│  ├─ ANTIGRAVITY_RESEARCH.md
│  ├─ MACOS_ACCEPTANCE_CHECKLIST.md
│  └─ superpowers/
│     ├─ specs/
│     └─ plans/
└─ .github/workflows/
   ├─ ci.yml                      # Win/macOS/Linux 三端 test + build GUI/CLI + CLI smoke
   └─ release.yml                 # Tag 触发三端 GUI 安装包 + CLI 二进制 + SHA-256 发布
```

### 9.2 分阶段实施顺序（Milestones）

- **M0：归档旧版（动手前必做）**
  - 基于当前 `HEAD`（不含未跟踪的 `docs/ANTIGRAVITY_RESEARCH.md` 与 `docs/superpowers/`，新文档仅保留在 `main`）`[默认决策]`，打 tag `v0.1.x-winforms-legacy` 并创建分支 `legacy/winforms`。
  - 确认旧版分支随时可切回并用 `build/build.ps1` 构建。
- **M1：`crates/proxy-helper-core` 核心与单测**
  - 迁移并泛化原 v0.1 全部逻辑与 19 组测试覆盖场景。
  - 新增测试：`AppProfile` 参数/环境变量构建（含 `socks5h` → `socks5` 辅助函数、`GODEBUG` 合并）、按目标隔离的 `launch.<target>.json`、归一化 `proxy_url` 等价匹配（`localhost` vs `127.0.0.1`、`[::1]` vs `::1`）、IPv4-mapped IPv6（`::ffff:127.0.0.1`）在 TCP/UDP 探测中的归一化、Windows 旧版 `settings.json` 只读迁移、Windows 注册表大小写不敏感清理（含 `ALL_PROXY`）、Linux `/proc/net/{tcp,tcp6,udp,udp6}` 与 `/proc/<pid>/cmdline`/`exe`（覆盖 15 字节 `comm` 截断）及 `/proc/<pid>/stat` 解析夹具、macOS `scutil --proxy` 与 `lsof -F` 解析夹具、KDE `kioslaverc` 与 GNOME `gsettings`（含 `mode != 'manual'` 忽略残留键值）解析夹具。
- **M2：`proxy-helper-cli` + `src-tauri` 纯 GUI 壳 + `ui/` 原生前端 + Windows 双目标实机验证**
  - 在 Windows 本机完成 `cargo test`、`google-ai-proxy-helper-cli.exe` 编译验证与 `google-ai-proxy-helper.exe`（Tauri v2 GUI）构建。
  - 实机验证：`google-ai-proxy-helper-cli` 全子命令（`--help`/`--status`/`--apply`/`--rollback`/`--launch` 及真实控制台等待与退出码）、双目标 GUI 切换、Gemini 正常链路、Antigravity 断 TUN 启动后 `language_server` 与主程序无公网直连泄漏、UDP 告警行为。
- **M3：Linux 真机验收 + 三端 CI / Release 打包**
  - 配置 GitHub Actions 三端矩阵 `[默认决策]`：延续 v0.1 开源分发方式，先采用**单架构/runner 原生架构 + 未签名/ad-hoc 签名**（`windows-latest` x86_64 `.exe`/`.msi` + CLI `.exe`、`macos-latest` arm64 `.dmg` + CLI、`ubuntu-22.04` x86_64 `.AppImage`/`.deb` + 零 WebKitGTK CLI），并在 README 中注明 Windows SmartScreen 与 macOS `xattr -cr` 指引；每端均执行 `cargo test`、针对 `google-ai-proxy-helper-cli` 的冒烟测试与产物上传。
  - 在用户的 Linux 真机上完成 GUI + 零 WebKitGTK CLI + `/proc/net` 探测 + Antigravity 断 TUN 实机验收（含桌面系统代理检测及无受支持后端的 WM 兜底场景）。
- **M4：文档更新**
  - 更新 `README.md`（新名称、双目标说明、三端下载/构建指引、顶部旧版 WinForms 分支链接）、`docs/DESIGN.md`（v2 架构），并附一份 **macOS 真机验收清单**供后续验证。

### 9.3 留给实现者的细节（What's Left to the Builder）

- 具体 crate 版本号选择（如 `tauri` v2、`tauri-plugin-dialog`、`serde` / `serde_json`、`windows-sys`、`sysinfo` / `libc`），确保 `Cargo.lock` 可复现且避免冗余重量依赖。
- `tauri-cli` 的安装/运行方式（本机目前未安装 `cargo-tauri`，可在 CI 中通过官方 action 或安装脚本执行，本机按需安装或先用 `cargo build` + `tauri::Builder` 联调）。
- `ui/` 的具体视觉配色微调、间距与深色模式色板（保持与 v0.1 清爽克制的一页式工具风格一致）。
- `GODEBUG` 与环境变量合并的具体辅助函数拆分方式及测试夹具文件组织。
- `git tag` 的具体补丁版本号（若仅含现有 v0.1 代码，也可直接参考已有 `v0.1.0` 命名惯例）。
