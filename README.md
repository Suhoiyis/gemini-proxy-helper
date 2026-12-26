<p align="left">
  <img src="assets/logo.png" alt="Gemini Proxy Helper Logo" width="72" height="72" />
</p>

# Gemini Proxy Helper

**让 Gemini 桌面端（Windows）在关闭 TUN 的情况下，所有组件都经系统 HTTP 代理出站。**

[![CI](https://github.com/Suhoiyis/gemini-proxy-helper/actions/workflows/ci.yml/badge.svg)](https://github.com/Suhoiyis/gemini-proxy-helper/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white)](#系统要求)
[![.NET](https://img.shields.io/badge/.NET%20Framework-4.x-512BD4?logo=dotnet&logoColor=white)](#从源码构建)
[![Version](https://img.shields.io/badge/version-0.1.0-2ea44f)](https://github.com/Suhoiyis/gemini-proxy-helper/releases/tag/v0.1.0)
[![License](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Dependencies](https://img.shields.io/badge/dependencies-none-lightgrey)](#隐私与安全)
[![Telemetry](https://img.shields.io/badge/telemetry-none-lightgrey)](#隐私与安全)

一个免安装、免管理员权限、按需运行的 Windows 小工具：检查 Gemini 桌面端各组件是否真的走了你的系统代理，**仅在启动 Gemini 时向其子进程注入代理环境变量（不污染全局 `HKCU\Environment`）**，并同步原生开关，在 Clash 换端口或关闭 Clash 时互不干扰，也能一键干净回滚。不修改 Gemini 任何程序文件，不注入，不做二进制补丁。

> **English TL;DR** — A tiny Windows utility that makes the Gemini desktop app (GUI, native Argo, and the Go-sidecar Connector) route all traffic through your existing system HTTP proxy (e.g. Clash Verge on `127.0.0.1:7897`) **without TUN mode** and **without polluting global `HTTP_PROXY`/`HTTPS_PROXY`**. Proxy environment variables are injected per-process when launching Gemini via this tool (GUI button or `--launch`).

---

## 目录

- [为什么需要它](#为什么需要它)
- [功能特性](#功能特性)
- [系统要求](#系统要求)
- [快速开始](#快速开始)
- [界面一览](#界面一览)
- [命令行](#命令行)
- [工作原理](#工作原理)
- [端口识别顺序](#端口识别顺序)
- [数据文件与回滚](#数据文件与回滚)
- [常见问题 FAQ](#常见问题-faq)
- [隐私与安全](#隐私与安全)
- [已知限制](#已知限制)
- [从源码构建](#从源码构建)
- [项目结构](#项目结构)
- [参与贡献](#参与贡献)
- [免责声明](#免责声明)
- [许可](#许可)

---

## 为什么需要它

Gemini 桌面端并不是一个单一进程，它至少有三类会联网的组件，而它们走代理的机制各不相同：

| 组件 | 作用 | 如何走代理 |
|---|---|---|
| 界面层（Electron / Chromium） | 主窗口、页面渲染、普通请求 | 原生读取 Windows 系统代理（WinINET） |
| 原生 Argo（`gemini_native.node`） | OAuth、登录、API 请求 | 也读系统代理，但需要 `%LOCALAPPDATA%\Google\Gemini\Config\sys_preferences.json` 里 `"EnableProxyResolver": true` 打开开关 |
| `GeminiConnector.exe`（Go 侧车） | 文件夹附件、MCP / 远程工具、语音等增强功能 | **不读系统代理**，而是读取用户级环境变量 `HTTP_PROXY` / `HTTPS_PROXY`（`NO_PROXY` 排除本机回环） |

所以只开系统代理时，常见现象是：聊天能用，但 Connector 相关功能悄悄走了直连；或者只有开 TUN 才一切正常。

这个工具把“让它们都走系统代理”变成三件事：**检查状态、一键应用 / 同步、一键回滚**，并且全部只用用户级配置完成。

```mermaid
flowchart LR
    subgraph Desktop["Gemini 桌面端 (Windows)"]
        UI["Electron / Chromium"]
        Argo["原生 Argo (gemini_native.node)"]
        Conn["GeminiConnector.exe (Go)"]
    end

    subgraph Config["仅用户级配置"]
        WinINET["系统代理 (WinINET)"]
        Prefs["sys_preferences.json\nEnableProxyResolver=true"]
        Env["HKCU\\Environment\nHTTP_PROXY / HTTPS_PROXY / NO_PROXY"]
    end

    Proxy["本地 HTTP 代理\n例如 Clash Verge 127.0.0.1:7897"]
    Helper["Gemini Proxy Helper"]

    UI -->|原生读取| WinINET
    Argo -->|读取| WinINET
    Argo -.->|开关控制| Prefs
    Conn -->|读取| Env
    WinINET --> Proxy
    Env --> Proxy
    Helper -->|写入并备份| Prefs
    Helper -->|写入并广播| Env
    Helper -.->|只读检查一致| WinINET
```

## 功能特性

- **一眼看清现状**：一次性检查端口监听、系统代理、TUN 状态（识别 Clash Verge）、原生 Argo 开关、**代理环境隔离（全局环境变量是否干净 + Gemini 进程是否注入启动）**、Gemini 进程、Connector 出站与 UDP / WebRTC 活动；窗口打开期间支持定时自动刷新（默认每 30 秒，可切换关闭 / 15 秒 / 30 秒 / 1 分钟）。
- **一键应用 / 修复**：启用 `sys_preferences.json` 的 `EnableProxyResolver`（保留其它键，写前自动备份），并自动清理旧版残留的全局 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`，避免关闭 Clash 后影响其它软件上网。
- **进程级代理启动（不污染整机）**：通过「启动 / 重启 Gemini」或 CLI `--launch` 启动 Gemini 时，仅在代理端口监听且 TUN 关闭的情况下，向 Gemini 子进程环境块注入 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`；Clash 未运行时则以干净环境启动。
- **端口自动跟进**：Clash 换端口后，打开工具即可看到状态提示，点「自动识别」→「应用 / 修复」并重启 Gemini 即可。
- **一键回滚**：删除 `EnableProxyResolver` 键（保留其它键，写前自动备份）、清除全局残留代理环境变量与进程启动记录 `launch.json`。
- **中英双语界面**：默认跟随系统语言，可随时切换并记住。
- **CLI 模式**：`--status`、`--apply`、`--sync-port`、`--launch`、`--rollback`，便于脚本或快捷方式使用。
- **克制且可审计**：单个小 EXE、零第三方依赖、不联网、无遥测、不开机自启、不常驻托盘。

## 系统要求

| 项目 | 要求 |
|---|---|
| 操作系统 | Windows 10 / Windows 11 |
| 运行时 | .NET Framework 4.x（Windows 10/11 已自带，无需安装） |
| 权限 | 普通用户即可，**无需管理员** |
| 代理软件 | 任意能开启“系统代理”的客户端（优先适配 Clash Verge / Mihomo） |
| Gemini | 已验证于 Gemini 桌面端 1.29.2 / 1.29.3；其它版本大概率可用，详见[已知限制](#已知限制) |

## 快速开始

### 方式一：使用预编译 EXE（推荐）

1. 从 [Releases](https://github.com/Suhoiyis/gemini-proxy-helper/releases) 下载 `GeminiProxyHelper.exe`，并核对发布页给出的 SHA-256。
2. 双击运行。工具会自动识别当前系统代理端口并完成状态检查。
3. 若顶部不是绿色“已就绪”，点击 **「应用 / 修复」**。
4. 若 Gemini 正在运行，按弹窗提示点击“是”让工具重启 Gemini；新启动的 Gemini 才会继承新的环境变量。
5. 之后如需确认，再打开工具看一眼即可；平时不需要让它常驻后台。

> **SmartScreen 提示**：EXE 未做代码签名，首次运行 Windows 可能显示“已保护你的电脑”。点击“更多信息 → 仍要运行”，并核对 SHA-256 即可。

### 方式二：从源码构建

见[从源码构建](#从源码构建)。

### 验证是否生效

在 Gemini 运行状态下打开工具或执行 `GeminiProxyHelper.exe --status`，看到类似输出即为正常：

```text
Gemini Proxy Helper v0.1.0
端口来源：系统代理（127.0.0.1:7897）
[ OK ] 端口监听: 127.0.0.1:7897 有监听
[ OK ] 系统代理: 已开启：127.0.0.1:7897
[ OK ] TUN 模式: 已关闭（Clash Verge）
[ OK ] 原生 Argo 开关: 已启用（EnableProxyResolver=true）
[ OK ] 用户环境变量: 已同步：http://127.0.0.1:7897
[INFO] Gemini 进程: 9 个进程
[ OK ] Connector 出站: Connector 当前无活动连接；公网直连 0 条（无直连泄漏）
[ OK ] UDP / WebRTC 活动: 非回环 UDP 套接字 0 个（未检测到 WebRTC/QUIC 活动）
总体 / Overall: 已就绪 / READY
```

判断标准：**没有出现 `[FAIL]` 行**，且未出现 TUN 开启或 TCP 连接表读取失败等阻塞性 `[WARN]`（此时总体为 `READY`，退出码 `0`）。若 `UDP / WebRTC 活动` 项出现 `[WARN]`，它属于**提示性告警**：TCP 仍判定为 `READY`（退出码仍为 `0`），但会输出 `READY (UDP WARNING)` 提醒按需切换 TUN。

## 界面一览

窗口为一页式布局，自上而下依次是：

| 区域 | 说明 |
|---|---|
| 状态横幅 | 绿色：已就绪；红色：有项目待处理；黄色/琥珀色：检测到 TUN 已开启（此时由 TUN 接管，本工具设置不生效），或 TCP 已就绪但检测到非回环 UDP / WebRTC 活动（建议按需切 TUN） |
| 状态清单 | 8 项检查，每项带 `●` 颜色标记与具体细节（端口、地址、进程数、UDP/WebRTC 活动等）；标题栏显示最近更新时间戳，右侧可切换自动刷新间隔（关闭 / 15s / 30s / 1m，默认 30s） |
| 代理端口 | 自动识别出的端口，可手动修改；右侧显示端口来源（系统代理 / Clash 配置 / 上次使用 / 默认 / 手动） |
| 操作按钮 | 「应用 / 修复」「回滚 / 关闭」「刷新状态」「重启 Gemini」（未运行时显示“启动 Gemini”） |
| 操作记录 | 界面显示带时间戳的状态与操作事件；应用 / 同步 / 回滚 / 重启及异常会写入 `helper.log` |
| 底栏 | 版本、数据目录说明，以及中 / 英语言切换 |

关闭窗口即退出进程：不驻留托盘、不后台运行、不开机自启。

## 命令行

无参数启动图形界面；带参数时以 CLI 模式运行（不弹窗）。

```text
GeminiProxyHelper.exe                               打开窗口
GeminiProxyHelper.exe --help                        显示用法
GeminiProxyHelper.exe --status    [--port N] [--host H] [--lang zh|en] [--out FILE]
GeminiProxyHelper.exe --apply     [--port N] [--host H] [--lang zh|en] [--out FILE]
GeminiProxyHelper.exe --sync-port [--port N] [--host H] [--lang zh|en] [--out FILE]
GeminiProxyHelper.exe --launch    [--port N] [--host H] [--lang zh|en] [--out FILE]
GeminiProxyHelper.exe --rollback  [--lang zh|en] [--out FILE]
```

| 参数 | 说明 |
|---|---|
| `--status` | 只读检查并输出状态报告；TCP 就绪返回 `0`（含提示性 UDP 告警），未就绪 / TUN 开启返回 `1` |
| `--apply` | 启用原生开关、清理旧版残留全局代理环境变量并保存目标端口；成功返回 `0` |
| `--sync-port` | 按当前识别或指定的端口重新应用（更新目标端口、确保原生开关启用且全局环境变量干净） |
| `--launch` | 自动检测端口与 TUN：若端口在监听且 TUN 关闭，则确保原生开关启用与全局干净后，仅向 Gemini 进程注入代理并重启；否则以干净环境启动 |
| `--rollback` | 移除原生开关、全局残留代理环境变量与启动记录 `launch.json` |
| `--port N` | 指定端口（1–65535），不填则自动识别 |
| `--host H` | 指定代理主机，默认取系统代理中的主机，否则 `127.0.0.1` |
| `--lang zh\|en` | 输出语言（不写回设置） |
| `--out FILE` | 同时把输出以 UTF-8 写入文件（适合在无控制台环境或脚本中获取结果） |
| `--help` / `-h` | 显示用法；参数错误返回 `2` |

示例：

```powershell
# 查看状态，返回码可用于脚本判断
.\GeminiProxyHelper.exe --status

# 把端口同步到 7898（例如 Clash 本次占用了 7898）
.\GeminiProxyHelper.exe --sync-port --port 7898

# 状态写入文件，便于提交问题反馈
.\GeminiProxyHelper.exe --status --out "$env:TEMP\gph-status.txt"
```

> 提示：交互式控制台使用 `WriteConsoleW` 直接输出 Unicode（中文 GBK 控制台下不乱码），管道或重定向时直接写入 UTF-8；在无控制台的脚本或计划任务中可使用 `--out FILE`。

## 工作原理

本工具**不污染全局用户环境变量**，不触碰 Gemini 程序文件、快捷方式或系统代理设置：

1. **进程级代理注入**（启动 Gemini 时生效）
   - 在启动 `app-*\Gemini.exe` 时，通过 `ProcessStartInfo.EnvironmentVariables` 仅向该子进程注入：
     - `HTTP_PROXY = http://<host>:<port>`
     - `HTTPS_PROXY = http://<host>:<port>`
     - `NO_PROXY = localhost,127.0.0.1,::1`
   - 其子进程 `GeminiConnector.exe` 自动继承，而整台电脑的 `HKCU\Environment` 保持干净，关闭 Clash Verge 时不会再让 git / curl / npm / Steam++ 等软件撞死端口。
   - 若旧版或其它工具曾在 `HKCU\Environment` 写入 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`，「应用 / 修复」与「回滚 / 关闭」会一并清除（不影响 `AGENT_BROWSER_PROXY` 等其它变量）。
2. **原生开关**（`%LOCALAPPDATA%\Google\Gemini\Config\sys_preferences.json`）
   - 合并写入 `"EnableProxyResolver": true`，保留文件中其它已有键；写前把原文件备份到工具数据目录，并通过临时文件原子替换。
3. **工具设置与启动记录**（`%LOCALAPPDATA%\GeminiProxyHelper\`）
   - `settings.json`：记录上次使用的 host、port、界面语言与自动刷新间隔（`AutoRefreshSeconds`）。
   - `launch.json`：记录由本工具启动的 Gemini 主进程 PID、启动时间戳与注入的代理地址（用于防 PID 复用的只读状态判断，不使用 `ReadProcessMemory` 等易触发杀软误报的 API）。

界面层（Chromium）与原生 Argo 本来就会读取 Windows 系统代理；系统代理本身由 Clash 等客户端管理，本工具不会修改它。

**为什么不直接改程序或注入？** 那会破坏签名、自更新与安全边界，且更容易被安全软件拦截；而以上两处都是官方支持的持久化配置，Gemini 小版本更新一般不会覆盖它们。

## 端口识别顺序

工具按以下优先级自动确定端口：

1. **系统代理**：读取 `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings` 的 `ProxyEnable` / `ProxyServer`（支持 `host:port`、`http://host:port`、`http=...;https=...` 等格式）。
2. **Clash Verge 配置**：依次查找 `%APPDATA%\io.github.clash-verge-rev.clash-verge-rev\` 下 `config.yaml`、`clash-verge.yaml`、`clash-verge-manual.yaml` 的 `mixed-port`。
3. **上次使用的端口**。
4. 默认值 `7897`。

界面会显示端口来源，也可以手动填写任意 1–65535 的端口。系统代理关闭时，第 1 步会自动跳过。

## 数据文件与回滚

所有数据都位于 `%LOCALAPPDATA%\GeminiProxyHelper\`，不会写入 Gemini 安装目录：

| 路径 | 内容 |
|---|---|
| `settings.json` | `{"Host":"127.0.0.1","Port":7897,"Language":"auto","AutoRefreshSeconds":30}` |
| `launch.json` | 最近一次通过本工具启动 Gemini 的 PID、启动时间与注入代理地址（用于状态检测） |
| `helper.log` | 每次应用 / 同步 / 回滚 / 重启的时间戳日志 |
| `backups\sys_preferences.<时间戳>.json` | 每次修改 `sys_preferences.json` 前的原始内容备份 |

**回滚**会从 `sys_preferences.json` 中移除 `EnableProxyResolver` 键（若移除后为空则删除该文件，否则保留其它键写回），清除任何旧版残留的全局 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`，并删除 `launch.json`。回滚后以干净环境重启 Gemini 即恢复原状。

**完全卸载**：先点「回滚 / 关闭」（或运行 `--rollback`），重启 Gemini，然后删除 `GeminiProxyHelper.exe` 与 `%LOCALAPPDATA%\GeminiProxyHelper\` 整个目录即可；不残留服务、计划任务或注册表项。

## 常见问题 FAQ

**Q：Clash 下次启动时 7897 被占用，自动换了端口，会怎样？**
打开工具就会看到「用户环境变量: 未同步」变为红色，端口来源也会显示新的系统代理端口。点击「自动识别」→「应用 / 修复」，再按提示重启 Gemini 即可。如系统代理没有跟着变，可手动填入 Clash 实际使用的端口。

**Q：为什么还需要重启 Gemini？**
环境变量只会被新启动的进程继承；已在运行的 Gemini 不会中途更新。工具可以代你完成重启。

**Q：为什么只关掉系统代理，或只删掉环境变量，会有一部分功能失效？**
两类组件的代理来源不同：界面层和原生 Argo 跟随系统代理，Connector 跟随用户环境变量。要全部走代理，两处都要保持有效；如果只想要其中一个，工具的状态页会如实指出哪一项未同步。

**Q：会影响到其它程序吗？**
不会。新版不再写入全局用户环境变量 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY`，代理只注入给由本工具启动的 Gemini 进程；关闭 Clash Verge 后，命令行、开发工具和其它软件仍可正常直连。若你之前用过旧版，「应用 / 修复」会自动清理残留的全局三项。

**Q：电脑重启后，开机自启的 Gemini 怎么办？**
由于 Windows 开机自启（`GeminiAppLauncher.exe`）不经过本工具，重启电脑后若在 TUN 关闭的情况下需要 Connector 也走代理，请打开本工具点一次「重启 Gemini」，或使用 `GeminiProxyHelper.exe --launch` 拉起即可（未通过本工具启动时，界面层和原生 Argo 仍可正常走系统代理）。

**Q：会有 DNS 或 WebRTC 泄露吗？实时语音怎么处理？**
常规聊天、附件与 Connector 的 HTTPS / gRPC 流量经 `HTTP CONNECT` 直接把域名交给代理客户端解析与转发，一般不会触发本地 DNS 解析（但代理规则若含未加 `no-resolve` 的 `GEOIP` / `IP-CIDR`，代理自身仍可能解析本地 DNS）。而 Windows 系统 HTTP 代理只能代理 TCP、无法接管原生 UDP：如果实时语音等功能启动了 WebRTC UDP 通道，工具会在「UDP / WebRTC 活动」项给出 `[WARN]` 与琥珀色横幅提醒，此时建议按需临时切换 Clash Verge 的 TUN 模式（或搭配防火墙出站白名单）。

**Q：用 TUN 模式不是更省事吗？**
TUN 能接管全部流量，但会影响整机网络、可能与其它 VPN / 虚拟网卡冲突；本工具面向只想用普通系统代理的场景。如果检测到 Clash Verge 的 TUN 已开启，工具会提示“由 TUN 接管，本工具设置当前未生效”，不会假装成功。

**Q：Gemini 更新后还能用吗？**
配置位于用户目录，不在安装目录内，小版本更新一般不受影响。若未来版本改变了配置格式或移除了 Connector 对代理环境变量的支持，状态页会如实显示未就绪或出现公网直连，不会误报成功。

**Q：支持 Antigravity、其它桌面应用或其它代理客户端吗？**
当前只针对 Gemini 桌面端设计。端口识别不限于 Clash Verge：任何开启了系统代理的客户端都能被第 1 步识别；Clash Verge 配置读取仅作为兜底。

**Q：为什么报“未找到 Gemini 安装目录”？**
工具按 `%LOCALAPPDATA%\Google\Gemini\app-*\Gemini.exe` 查找 Gemini。仅“重启 Gemini”按钮需要它，状态检查与配置写入不依赖该路径。另外不要把 Gemini 安装目录用目录联接（junction）搬到其它盘，否则 Gemini 自带的 IPC 鉴权会失败。

## 隐私与安全

- **不联网**：工具自身不发起任何网络请求，没有更新检查、没有统计、没有遥测。
- **最小权限**：只写当前用户的 `HKCU\Environment`、`sys_preferences.json` 与 `%LOCALAPPDATA%\GeminiProxyHelper\`；不请求管理员权限。
- **不碰程序文件**：不修改、不替换、不注入任何 Gemini 可执行文件或 DLL，不改快捷方式，不安装服务、驱动或计划任务。
- **可回滚、可审计**：写入前备份 `sys_preferences.json`；全部源码在 `src\` 下，可自行审阅并用 `build\build.ps1` 从源码构建。
- **反馈问题时**：请用 `--status --out` 导出状态文本，并先检查其中是否包含你不希望公开的端口或主机信息。

## 已知限制

- **仅 Windows**，且未签名，分发时可能触发 SmartScreen。
- **仅在 Gemini 桌面端 1.29.2 / 1.29.3 + Clash Verge / Mihomo（`127.0.0.1:7897`）上完成实测**；其它版本或代理客户端理论可用但未逐一验证。
- **Connector 走代理依赖其内置的 gRPC-Go 代理链路**；若 Google 未来改用 QUIC 或移除此能力，环境变量将不再生效，工具会如实报未就绪。
- **HTTP 代理无法接管 UDP / QUIC / WebRTC 流量**：工具已通过 Windows 原生 `GetExtendedUdpTable`（IPv4 + IPv6）检测非回环 UDP 套接字活动；若使用实时语音等功能触发 UDP/WebRTC，状态页会给出琥珀色提醒，建议按需切换 Clash TUN 模式。
- **启用 TUN 时**本工具的配置不生效（由 TUN 接管），状态页会给出提示。
- **关闭窗口后不后台监测**：自动刷新仅在主窗口打开期间运行；关闭窗口即彻底退出，无托盘常驻或后台守护。

## 从源码构建

构建只需 Windows 10/11 自带的 .NET Framework 4.x，无需安装 Visual Studio 或 .NET SDK。在仓库根目录执行：

```powershell
powershell -ExecutionPolicy Bypass -File build\build.ps1
```

运行零依赖单元测试套件：

```powershell
powershell -ExecutionPolicy Bypass -File build\test.ps1
```

脚本会调用系统自带的 C# 编译器编译 `src\*.cs`，输出 `dist\GeminiProxyHelper.exe` 并打印文件大小与 SHA-256。当前构建产物约 255 KB（含内嵌多尺寸图标与头部 Logo；`v0.1.0` 发布包约 64 KB）。

> 仓库不提交二进制文件（`.gitignore` 已忽略 `dist/`），正式发布时在 [Releases](https://github.com/Suhoiyis/gemini-proxy-helper/releases) 中附上 EXE 与对应 SHA-256。

## 项目结构

```text
gemini-proxy-helper/
├─ .github/workflows/
│  └─ ci.yml                Windows CI：自动测试、构建与 CLI 冒烟验证
├─ src/                     C# 源码（WinForms，零第三方依赖）
│  ├─ Program.cs            入口：无参数进 GUI，带参数走 CLI（含全局异常日志）
│  ├─ MainForm.cs           主窗口与异步交互（HiDPI 自适应、控件池复用、定时自动刷新）
│  ├─ Cli.cs                命令行解析与 Unicode / UTF-8 输出
│  ├─ Ops.cs                应用 / 回滚 / 重启 Gemini
│  ├─ ConfigOps.cs          环境变量与 sys_preferences.json 读写、备份
│  ├─ ProxyCore.cs          系统代理读取、端口识别、TUN 状态、IPv4/IPv6 监听探测
│  ├─ StatusCollector.cs    状态检查项汇总与总体判定
│  ├─ GeminiProbe.cs        进程与 Windows TCP / UDP 表分析（IPv4 + IPv6）
│  ├─ Strings.cs            中英双语文案
│  ├─ Models.cs             数据模型、设置与日志
│  └─ AssemblyInfo.cs       程序集信息
├─ tests/
│  └─ Tests.cs              零依赖单元测试套件
├─ assets/
│  ├─ logo.svg              应用图标矢量源文件（透明底）
│  └─ logo.png              256×256 透明图标（用于窗口头部与 README）
├─ build/
│  ├─ build.ps1             一键构建脚本
│  ├─ test.ps1              单元测试编译运行脚本（/warn:4 /warnaserror）
│  ├─ app.ico               多尺寸透明 Windows 图标（16–256px）
│  └─ app.manifest          DPI 感知与执行级别清单（asInvoker）
├─ docs/
│  └─ DESIGN.md             设计说明：状态判定规则、操作语义、验证记录
├─ dist/                    构建输出（已 gitignore）
├─ .gitignore
├─ LICENSE
└─ README.md
```

## 参与贡献

欢迎 Issue 与 Pull Request：

- **反馈问题**：请附上 `GeminiProxyHelper.exe --status --out status.txt` 的输出、Windows 版本、Gemini 版本与代理客户端版本；提交前请自行移除不希望公开的信息。
- **修改代码**：保持零第三方依赖与只写用户级配置的边界；改动状态判定或操作语义时，请同步更新 `docs/DESIGN.md` 与 `README.md`。
- **构建与测试**：提交前请至少运行 `build\test.ps1` 与 `build\build.ps1`，并在本机确认 `--status` 与 GUI 正常。

## 免责声明

本项目是独立的社区工具，与 Google、Clash Verge、Mihomo 及其关联方无任何关系，也未获其背书。Gemini 及相关名称为其各自所有者的商标。请自行确认使用本工具符合你所在地区及你所用服务条款的要求。

## 许可

本项目采用 [MIT License](LICENSE) 开源。
