# Google AI Proxy Helper · 架构与设计说明（v2.0.0）

> 对应设计规范：`docs/superpowers/specs/2026-12-27-google-ai-proxy-helper-design.md`
> 历史 Windows-only WinForms v0.1.x 代码已归档于分支 `legacy/winforms` 与标签 `v0.1.1-winforms-legacy`。

---

## 1. 目标与边界

**目标**：在不开启 TUN、不污染全局环境变量、不篡改目标程序文件、不请求管理员/root 权限的前提下，为 **Gemini 桌面端**（Windows / macOS）与 **Antigravity**（Windows / macOS / Linux）提供一致的一页式状态检查、进程级代理注入启动、同步端口与一键回滚能力。

**严格反目标**：
- 托盘常驻、后台守护进程、开机自启。
- 修改目标安装目录、`.asar`、可执行文件、快捷方式或注入 DLL。
- 修改系统代理设置、Clash 配置文件或 macOS / Linux shell dotfiles（`.bashrc` / `.zshrc` / `.profile`）。
- 联网、更新检查、统计、遥测，或引入 `node_modules` / 前端打包链。
- 在 GUI 进程中混入 `AttachConsole` / `WriteConsoleW` 双输出路径，或在 Linux CLI 中动态链接 `libwebkit2gtk` / `libgtk`。

---

## 2. Workspace 架构与双二进制分离

```text
Cargo.toml (workspace, v2.0.0)
├─ crates/proxy-helper-core/   # 纯 Rust 核心库（零 Tauri/GUI 依赖）
│  ├─ models.rs                # Settings, LaunchState, StatusReport, CheckItem, AppProbe 等
│  ├─ profile.rs               # 数据驱动 AppProfile（gemini / antigravity）、GODEBUG 合并、参数与 env 构建
│  ├─ proxy.rs                 # 代理 URL 归一化、Clash mixed-port / TUN YAML 解析、端口监听探测
│  ├─ config.rs                # 3-OS 数据路径、原子替换写文件、Argo 写前备份/回滚、Win 旧版只读迁移
│  ├─ probe.rs                 # IPv4-mapped IPv6 归一化、TCP/UDP 泄漏分析、launch.<target>.json 匹配
│  ├─ platform/
│  │  ├─ mod.rs                # PlatformAdapter trait + 跨平台纯文本解析器（全平台可单测）
│  │  ├─ windows.rs            # 注册表、HKCU\Environment、iphlpapi、Toolhelp32、GetProcessTimes
│  │  ├─ macos.rs              # scutil --proxy、sysinfo、lsof -F pPnT、SIGTERM/SIGKILL+waitpid
│  │  └─ linux.rs              # gsettings/kioslaverc、/proc/<pid>、/proc/net/*、setsid+PID 对账
│  ├─ status.rs                # 纯函数 build_report 状态判定矩阵 + collect_status
│  ├─ ops.rs                   # find_target_exe、apply、rollback、auto_prepare_for_launch、launch_target
│  ├─ strings.rs               # 中英双语文案与单遍安全格式化 fmt
│  └─ cli.rs                   # 参数解析、状态报告格式化、退出码与 UTF-8 输出
├─ crates/proxy-helper-cli/    # 纯控制台 CLI 伴生二进制（google-ai-proxy-helper-cli）
├─ src-tauri/                  # Tauri v2 纯 GUI 入口（google-ai-proxy-helper，8 个 async IPC 命令）
└─ ui/                         # 纯原生 HTML + CSS + ES Module JS（withGlobalTauri: true）
```

**双二进制职责分离**：
- **`google-ai-proxy-helper`（`src-tauri/`）**：纯 GUI 入口（Windows 使用 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`），零 CLI 参数解析、零 `AttachConsole`。通过 `tauri::async_runtime::spawn_blocking` 调用 `proxy-helper-core`，将核心结构映射为 `ui/app.js` 的轻量 DTO（`CheckItem.label -> name`、`StatusReport.port_listening -> listening`、`proxy_url -> target_url`、`process_count > 0 -> probe.running`），启用最小权限（`core:default` + `dialog:default`）与严格 CSP（`default-src 'self'`）。
- **`google-ai-proxy-helper-cli`（`crates/proxy-helper-cli/`）**：5 行入口直调 `proxy_helper_core::cli::run_cli`，三端统一使用标准 UTF-8 stdout/stderr；Windows 原生控制台阻塞等待并返回准确退出码，Linux 零 `webkit2gtk`/`gtk3` 共享库依赖。

---

## 3. 数据驱动目标抽象：`AppProfile`

`crates/proxy-helper-core/src/profile.rs` 集中声明目标特性，业务逻辑不散落目标特判：

| 属性 | `gemini` | `antigravity` |
|---|---|---|
| 支持平台 | Windows, macOS（Linux 不可用，CLI 返回 `2`） | Windows, macOS, Linux |
| `has_argo_switch` | `true`（`sys_preferences.json` `EnableProxyResolver`） | `false`（状态清单跳过 Argo 项） |
| 监控进程 | `Gemini`, `GeminiConnector`, `GeminiAppLauncher`, `GeminiCrashpadHandler` | `Antigravity`, `language_server*`, `agy-desktop-helper`, `agy-desktop-rtc` |
| 侧车集合 | `GeminiConnector` | `language_server*` 前缀、`agy-desktop-helper`、`agy-desktop-rtc` |
| Chromium 参数 | 无 | `--proxy-server=<url>`（保留 `socks5h://` -> `socks5://` 映射辅助）、`--proxy-bypass-list=localhost;127.0.0.1;::1`、可选 `--disable-quic` |
| 注入环境变量 | Windows 大写 `HTTP_PROXY`/`HTTPS_PROXY`/`NO_PROXY`；Unix 大小写全套 | 同左 + `ALL_PROXY`（Unix 含 `all_proxy`）；强制 HTTP/1.1 时合并注入 `GODEBUG=http2client=0` |
| 启动状态文件 | `launch.gemini.json` | `launch.antigravity.json` |
| 重启确认策略 | 常规重启确认 | 醒目的工作区 / 运行中 Agent 中断风险二次确认 |

**`GODEBUG` 合并规则**：按逗号拆分父进程已有 `GODEBUG`，去除空 token 与多余空白，将已有的 `http2client=*`（如 `http2client=1`）就地覆盖为 `http2client=0` 并去重，保留其它无关 token（如 `madvdontneed=1`），不产生多余逗号。

---

## 4. 跨平台适配层：`PlatformAdapter` 与关键不变量

所有 OS 相关文本解析（`scutil --proxy`、`gsettings`、`kioslaverc`、Clash YAML、`/proc/net/{tcp,tcp6,udp,udp6}`、`/proc/<pid>/stat`、`lsof -F pPnT`）均为无副作用的纯 Rust 函数，在任意平台上均可由 `cargo test` 完整回归。

### 关键跨平台工程细节

1. **IPv4-mapped IPv6 统一归一化（`probe.rs`）**：
   - 在执行回环判断、非公网 IP 过滤（RFC1918 / 链路本地 / ULA / CGNAT）、目标代理匹配和非回环 UDP 统计**之前**，先将 `::ffff:a.b.c.d` 映射为 IPv4。
   - Linux `/proc/net/tcp6` 按 4 个小端 32-bit 字解码（例如 `0000000000000000FFFF00000100007F:1ED9` -> `127.0.0.1:7897`），并将 Linux 状态字节显式映射为统一常量（`01 -> ESTABLISHED`、`02 -> SYN_SENT`、其余 `-> 0`，防止 Linux `05` `FIN_WAIT2` 与 Windows `5` `ESTABLISHED` 冲突）。
   - macOS `lsof -F pPnT` 支持 `[::ffff:127.0.0.1]:7897`、未绑定 UDP `*:*`（映射为 `0.0.0.0:0`）与带 zone 后缀的链路本地 IPv6（如 `[fe80::1%en0]:5353`）。
2. **Windows 注册表大小写不敏感清理**：
   - 枚举 `HKCU\Environment` 实际值名，按大小写不敏感匹配 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY`（检查脏状态）与 `NO_PROXY`（Apply / Rollback / Launch 清理），删除真实存在的键名，仅在确有删除时广播一次 `WM_SETTINGCHANGE("Environment")`；不触碰 `AGENT_BROWSER_PROXY` 等其它变量。
   - `GetExtendedTcpTable` / `GetExtendedUdpTable`（IPv4 + IPv6）带缓冲区边界检查与 3 次 `ERROR_INSUFFICIENT_BUFFER` 重试上限检查。
3. **Linux `/proc` 15 字节截断与包装脚本 PID 对账**：
   - 进程名识别严格按 `/proc/<pid>/cmdline`（`argv[0]` basename）→ `/proc/<pid>/exe` 目标文件名（去 ` (deleted)`）→ `/proc/<pid>/comm` 顺序兜底，避免内核 15 字节 `comm` 截断导致漏识别 `language_server_linux_x64` 或 `agy-desktop-helper`。
   - `/proc/<pid>/stat` 从最后一个 `)` 后解析第 22 字段 `starttime`，兼容含空格与嵌套括号的进程名；遇到无权限或瞬时退出进程（`EACCES`/`ENOENT`）优雅跳过。
   - 启动目标应用使用 `setsid()` 脱离进程会话；仅读取文件头 2 字节检测 `#!` Shell 包装脚本，若是包装脚本或初始 PID 退出，则在最长 2 秒内扫描 `start_time >= launch_time - 1s` 的真实目标主进程并记录至 `launch.<target>.json`。
4. **Linux 桌面系统代理检测**：
   - GNOME `gsettings` 必须先验证 `org.gnome.system.proxy mode == 'manual'` 才读取 host/port，避免残留键值误报。
   - KDE `~/.config/kioslaverc` 仅在启用或 `XDG_CURRENT_DESKTOP` 属于 KDE/Plasma 时返回 `Disabled`；Hyprland / Sway / i3 / XFCE 等无受支持后端的 WM 统一返回 `SystemProxyStatus::UnsupportedDesktop`。
5. **Unix 子进程僵尸回收**：
   - `kill_process_and_wait` 在等待 `SIGTERM` 退出循环及 `SIGKILL` 后调用 `libc::waitpid(pid, null_mut(), WNOHANG)`，确保 GUI 常驻期间重启由其直接拉起的子进程时立即回收，避免 3 秒超时卡顿与僵尸进程残留。
6. **macOS 直启 `.app/Contents/MacOS/<Binary>`**：
   - 不使用 `open -a`，直接脱离执行真实可执行文件，保证命令行参数与进程级环境变量稳定传递给主进程和 Go 侧车。

---

## 5. 状态判定矩阵与操作语义

### 状态检查项（Gemini 8 项 / Antigravity 7 项）

| 序号 | 检查项 | 判定逻辑 | 是否阻塞 `READY` |
|---|---|---|---|
| 1 | `CheckPort` | TCP connect `host:port`（300ms 超时，`0.0.0.0`->`127.0.0.1`、`::`->`::1`） | 是 |
| 2 | `CheckSysProxy` | 启用且等价于目标 `host:port` 为 `Ok`；Linux + Antigravity 且 `UnsupportedDesktop` 为 `Info`（非阻塞）；其余为 `Fail` | 除 Linux Antigravity `UnsupportedDesktop` 外阻塞 |
| 3 | `CheckTun` | Clash Verge `verge.yaml` `enable_tun_mode` 优先，兜底 `clash-verge.yaml`/`config.yaml` `tun.enable` | `On` 触发总体 `TUN ON`（退出码 `1`） |
| 4 | `CheckArgo` | 仅 `has_argo_switch == true` 显示：`EnableProxyResolver == true` 为 `Ok`，缺失/无效 JSON/非对象/为 `false` 为 `Fail` | 是（Antigravity 跳过） |
| 5 | `CheckEnv` | Windows：`HKCU\Environment` 有 `HTTP_PROXY`/`HTTPS_PROXY`/`ALL_PROXY` 为 `Fail`；Unix：会话继承全局代理且空闲或已注入匹配为非阻塞 `Warn`；运行中未匹配 `launch.<target>.json`（按归一化 URL 等价 + ±2s 启动时间窗）且无已验证侧车代理连接时为 `Fail` | `Fail` 阻塞；Unix `Warn` 不阻塞 |
| 6 | `CheckTarget` | 进程数与侧车进程名 | 否（`Info`） |
| 7 | `CheckSidecar` | 未运行 `Info`；TCP 表读取失败 `Warn`（**阻塞**）；公网活跃 `ESTABLISHED`/`SYN_SENT` > 0 为 `Fail`；否则 `Ok` | TCP 表失败与公网直连均阻塞 |
| 8 | `CheckUdp` | 未运行 `Info`；非回环 UDP == 0 为 `Ok`；> 0 且 TUN 开为 `Info`；> 0 且 TUN 关为提示性 `Warn`（`udp_warning = true`） | 否（仍判 `READY`，输出 `READY (UDP WARNING)`，退出码 `0`） |

### 写前安全与容错

- `sys_preferences.json` 写入前强制校验原内容为合法 JSON 对象（损坏或非对象直接返回错误，绝不覆盖原文件），先备份至 `backups/sys_preferences.<timestamp>.json`（备份失败即中止），再通过临时文件原子替换（Windows `MoveFileExW` + `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH`，Unix `rename`）。
- `settings.json` 损坏或为非对象 JSON 时静默回退至平台默认值，不 panic。
- 启动目标应用前先校验主机/端口并定位可执行文件，定位失败时绝不终止正在运行的目标进程。

---

## 6. Windows 实机验证记录（2026-12-27）

环境：Windows 11 (`x86_64`)，Rust `1.101.0`，Clash Verge Rev (`127.0.0.1:7897`，TUN 关闭)，本机已安装 Gemini 桌面端与 Antigravity。

1. **工作区单元测试**：`cargo test --workspace --offline` — **42/42 通过**（41 个 `proxy-helper-core` 测试 + 1 个 `src-tauri` DTO 映射测试），0 编译警告；包含 Review Focus #1–#5 全覆盖及本机 `GetExtendedTcpTable` / `GetExtendedUdpTable` 实机冒烟。
2. **双二进制发布构建**：
   - `cargo build --release -p proxy-helper-cli --offline` -> `target/release/google-ai-proxy-helper-cli.exe`（`663,552` 字节 / `648 KB`）
   - `cargo build --release -p google-ai-proxy-helper --offline` -> `target/release/google-ai-proxy-helper.exe`（`9,945,088` 字节 / `9.48 MB`）
3. **CLI 冒烟与退出码验证**：
   - `--help --lang en` -> `0`；`--help --lang en --out <tmp>` -> `0` 且 UTF-8 文件写入成功；
   - `--status --port 99999` -> `2`；`--help --unknown` -> `2`；空参数 -> `2`；
   - `--status --target gemini --lang en` -> 8 项检查正确识别系统代理 `127.0.0.1:7897`、Clash TUN 关闭、Argo 已启用及 11 个 Gemini 进程（含 `GeminiConnector`），因未由 v2 助手注入启动正确判定 `Overall: NOT READY`（退出码 `1`）；
   - `--status --target antigravity --lang en` -> 7 项检查（跳过 Argo），正确识别 14 个 Antigravity 进程（含 `language_server`）、7 条经 `127.0.0.1:7897` 的侧车 TCP 连接、0 公网直连泄漏、0 非回环 UDP，判定 `Overall: READY`（退出码 `0`）。
4. **GUI 启动验证**：
   - 直接运行 `target/release/google-ai-proxy-helper.exe`，WebView2 窗口正常创建（`ALIVE=True`，窗口标题 `Google AI Proxy Helper`），通过 `CloseMainWindow()` 干净退出。
5. **macOS 与 Linux 后续验收**：见 [`docs/MACOS_ACCEPTANCE_CHECKLIST.md`](MACOS_ACCEPTANCE_CHECKLIST.md) 与 `.github/workflows/{ci.yml,release.yml}` 三端矩阵。
