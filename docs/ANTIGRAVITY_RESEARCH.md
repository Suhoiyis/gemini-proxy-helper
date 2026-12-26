# Antigravity 免 TUN 代理调研与后续复用计划

> 记录日期：2026-12-27
> 状态：调研完成，待实机核对进程与实施

## 1. 背景与目标

虽然 Google 后续更新已让 Antigravity 支持读取系统代理，但在实际使用中仍会“偶尔抽风”——有时只开系统代理无法正常联网，必须临时开启代理软件的虚拟网卡（TUN）模式才能恢复。

本项目后续希望扩展支持 Antigravity，核心诉求如下：

- **按需临时救场**：平时仍依赖官方系统代理；仅在偶发断流/直连时通过本工具一键强制带代理重启并检查状态。
- **不引入重型侵入**：坚持免 TUN、免管理员、不修改程序文件、不注入 DLL、不污染全局 `HKCU\Environment` 的原则。
- **复用现有架构**：尽可能复用 `gemini-proxy-helper` 现有基础设施，通过简洁的抽象支持多目标，避免复制两套冗余代码。

---

## 2. 偶发抽风的底层原因

与 Gemini 桌面端相同，Antigravity 采用**双网络栈架构**，各组件读取代理的机制并不一致：

| 层级 | 组件 | 代理读取与行为 |
|---|---|---|
| 前端壳层 | Electron / Chromium | 读取 Windows 系统代理（WinINET）或 `--proxy-server` 启动参数 |
| 后端服务 | Go 编写的 `language_server`（如 `language_server_windows_x64.exe` / `language_server.exe`）及派生的 Node/MCP 子进程 | 主要读取 `HTTP_PROXY` / `HTTPS_PROXY` 等环境变量，部分版本或冷启动场景下会忽略/漏读系统代理 |

常见“抽风”诱因：

1. **冷启动或代理切换竞态**：Go 后端未及时拿到或缓存了旧的系统代理状态，直接发起公网直连，卡在 `SYN_SENT` / 超时，表现为无限加载或无法连接。
2. **HTTP/2 长连接假死**：经本地代理转发的 HTTP/2 连接偶发断流或卡死，强制退回 HTTP/1.1 通常更稳定。
3. **UDP / QUIC 绕过**：Windows HTTP 系统代理只能接管 TCP，无法代理原生 UDP / QUIC 流量；触发相关通道时容易绕过代理（仅 TUN 模式能兜住）。

---

## 3. 社区成熟方案调研与对比

### 方案 A：进程级启动参数 + 环境变量注入（推荐）

- **代表项目**：[`WhiteBr1ck/agy-powertools`](https://github.com/WhiteBr1ck/agy-powertools)（**MIT 协议**）
- **核心机制**（基于仓库调研核实，主要位于 `lib/proxy.mjs`、`lib/launcher.mjs`、`lib/native-host.mjs`）：
  - 属于**应用级代理**，不修改客户端安装目录与用户常规快捷方式，不使用代理 DLL，不污染全局系统环境。
  - 重启拉起 Antigravity 时，同时注入三类配置：
    1. **Chromium 启动参数**：`--proxy-server=<url>`（`socks5h://` 转为 `socks5://`）与 `--proxy-bypass-list=<list>`（分号分隔，默认保留回环地址）。
    2. **子进程环境变量块**：`HTTP_PROXY`、`HTTPS_PROXY`、`ALL_PROXY`（及对应小写形式）、`NO_PROXY` / `no_proxy`，让 Go `language_server` 及其派生的子进程统一继承。
    3. **稳定性开关（强制 HTTP/1.1）**：可选注入 `GODEBUG=http2client=0`，禁用 Go 客户端 HTTP/2，缓解代理链路下的长连接假死。
  - **注**：该插件本身还使用 `--remote-debugging-port=0` 及临时 `.ps1` / `.lnk` 辅助自身重启；本工具作为外部 C# 启动器，可直接通过 `ProcessStartInfo` 注入，无需这些插件侧重启技巧。
- **优势**：零侵入、不怕软件自动更新、不触发杀软误报、免管理员，且外部工具可在客户端启动卡死时直接一键救场。

### 方案 B：DLL 劫持 + MinHook 拦截 Winsock（备选/不优先）

- **代表项目**：[`yuaotian/antigravity-proxy`](https://github.com/yuaotian/antigravity-proxy)（**BSD-2-Clause**）
- **核心机制**：
  - 在 `Antigravity.exe` 同目录放置定制 `version.dll` 垫片与 `config.json`，转发原系统 `version.dll` 导出函数并加载 MinHook。
  - Hook 底层 Winsock 与 DNS API（`getaddrinfo`、`GetAddrInfoW`、`gethostbyname`、`connect`、`WSAConnect`、`WSAConnectByNameA/W`、`ConnectEx`、`WSAIoctl`、`send`/`recv`/`sendto`/`recvfrom` 等）以及 `CreateProcessA/W`。
  - 通过 FakeIP 映射域名并在创建子进程（如 `language_server_windows_x64.exe`、`node.exe`）时挂起注入同一 DLL，默认阻断非回环 UDP（`udp_mode` 支持 `block` / `direct` / `proxy`）。
- **局限与风险**：
  - 需向安装目录写入 DLL，客户端自动更新可能覆盖或失效。
  - DLL 劫持 + 挂起注入子进程易被安全软件（如 Windows Defender、360 等）拦截或误报（其 README 也提到 LSP 注入干扰问题）。
  - 与本项目“不碰程序文件、不注入 DLL、零第三方依赖”的边界冲突。

### 方案 C：内核驱动透明代理（偏重，不采纳）

- **代表项目**：Proxifier（商业软件）、`kaixin1995/AntigravityTool`（基于 `netfilter2` 内核驱动）。
- **局限**：需要管理员权限与安装内核驱动，体量接近 TUN 虚拟网卡，不适合“偶尔抽风临时救场”的轻量定位。

### 方案对比汇总

| 维度 | 方案 A（参数 + 环境变量注入） | 方案 B（`version.dll` + MinHook） | 方案 C（内核驱动） |
|---|---|---|---|
| 修改安装目录 | 否 | 是（放 `version.dll` / `config.json`） | 否（装系统驱动） |
| 管理员权限 | 否 | 否（但易被杀软拦截） | 是 |
| 抗客户端自动更新 | 高 | 中/低（更新可能覆盖或需重放） | 高 |
| 强制接管彻底度 | 高（覆盖遵循参数/环境变量的组件） | 极高（Hook Winsock） | 极高 |
| 安全软件误报风险 | 极低 | 高 | 低（依赖驱动签名） |
| 与本项目契合度 | **高（约 80%–85% 代码可直接复用）** | 低 | 低 |

**结论**：首选 **方案 A** 整合进现有项目；仅在后续实测确认存在完全忽略系统代理、启动参数和环境变量的极端组件时，再评估是否以独立可选方式参考方案 B。

---

## 4. 与现有 `gemini-proxy-helper` 的复用与精简架构

两者核心原理高度一致，现有 `src/` 中绝大部分逻辑可直接复用，无需复制出另一套 `Antigravity*` 文件：

### 4.1 可直接复用（几乎无需改动）

- [ProxyCore.cs](../src/ProxyCore.cs)：系统代理读取、Clash Verge 端口识别、TUN 状态探测、端口监听检测。
- [GeminiProbe.cs](../src/GeminiProbe.cs) 中的通用网络表引擎：`TryQueryTcpConnections`、`TryQueryUdpEndpoints`、`AnalyzeConnections`、`AnalyzeUdpEndpoints`、`MatchLaunchState`——底层均按 PID 集合做分析，仅进程名列表与侧车名耦合了 Gemini。
- [ConfigOps.cs](../src/ConfigOps.cs)：原子写文件、全局残留 `HKCU\Environment` 清理、`launch` 状态文件读写。

### 4.2 数据驱动抽象：`AppProfile`

引入轻量的 `AppProfile` 对象描述不同目标的差异，消除复制粘贴与散落的 `if (isAntigravity)` 判断：

| 差异维度 | Gemini Profile | Antigravity Profile |
|---|---|---|
| 可执行文件定位 | `%LOCALAPPDATA%\Google\Gemini\app-*\Gemini.exe` | 常见安装路径自动探测（如 `%LOCALAPPDATA%\Programs\Antigravity\Antigravity.exe`，具体待实测确认） |
| 关联进程名 | `Gemini`, `GeminiConnector`, `GeminiAppLauncher`, `GeminiCrashpadHandler` | `Antigravity`, `language_server_windows_x64`, `language_server`（待本机实测确认） |
| 侧车进程名 | `GeminiConnector` | `language_server_windows_x64`, `language_server`（待本机实测确认） |
| 额外本地开关 | 有（`sys_preferences.json` 的 `EnableProxyResolver`） | 无（状态清单自动跳过该项） |
| 启动命令行参数 | 无 | `--proxy-server=<url>`、`--proxy-bypass-list=<list>`（可选 `--disable-quic`） |
| 注入环境变量 | `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY` | 大小写全套 `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY` + 可选 `GODEBUG=http2client=0` |
| 启动记录隔离 | 独立的 LaunchState（按目标分键或分文件） | 同上，与 Gemini 互不覆盖 |

### 4.3 模块泛化方向

- `GeminiProbe.cs` → 泛化为通用 `AppProbe`，按传入的 `AppProfile` 执行进程采集、TCP 直连泄漏与 UDP/QUIC 检测。
- `Ops.cs` → 统一 `Launch(profile, ...)`：结束目标进程 → 组装该 `profile` 对应的启动参数与环境变量 → 启动并记录 `LaunchState`。
- `StatusCollector.cs` → 统一 `Collect(profile, ...)`：仅在 `profile.HasArgoSwitch` 为真时检查 Argo 开关，其余检查项完全共用。
- GUI / CLI：
  - GUI 顶部增加轻量的目标切换（`Gemini` / `Antigravity`）。
  - CLI 增加可选参数 `--target gemini|antigravity`（默认 `gemini`，完全向后兼容现有命令）。

---

## 5. 后续大致实施计划（Roadmap）

1. **Phase 1：本机实测核对（只读）**
   - 核实本机 Antigravity 的实际安装路径、主程序及守护进程名（IDE vs 桌面端、`language_server*` 确切名称）。
   - 观察未开 TUN 仅开系统代理时，各进程是否出现公网直连或 `SYN_SENT`。
2. **Phase 2：核心抽离与泛化**
   - 引入 `AppProfile`，将 `GeminiProbe`、`Ops`、`StatusCollector` 与 `LaunchState` 存储改为基于 `AppProfile` 运行。
   - 保持 Gemini 现有行为不变，确保既有单元测试全部通过。
3. **Phase 3：接入 Antigravity 与交互保护**
   - 新增 Antigravity Profile，支持 `--proxy-server` / `--proxy-bypass-list` 与大小写全套代理环境变量注入。
   - 提供可选开关：强制 HTTP/1.1（`GODEBUG=http2client=0`）与禁用 QUIC（`--disable-quic`）。
   - GUI 增加目标切换，并对 Antigravity 重启操作增加明确的二次确认（避免误杀正在运行的工作区/Agent）。
   - CLI 增加 `--target gemini|antigravity` 支持。
4. **Phase 4：测试、验证与文档更新**
   - 在 `tests/Tests.cs` 中补充多 Profile、`AppProfile` 启动参数/环境变量构建与状态判定相关单测。
   - 运行 `build/test.ps1` 与 `build/build.ps1`。
   - 实机断 TUN 场景验证 Antigravity 及其 `language_server` 经本工具启动后公网直连为 0。
   - 同步更新 `docs/DESIGN.md` 与 `README.md`。

---

## 6. 注意事项与边界

- **无侵入边界**：继续坚持零第三方依赖、不修改目标程序文件、不注入 DLL、不请求管理员权限、不污染全局 `HKCU\Environment`。
- **重启破坏性**：Antigravity 通常承载打开的代码工作区和运行中的 Agent 任务，强杀重启影响高于 Gemini 桌面端，交互上需明确提示并经用户确认。
- **方案边界**：环境变量与 Chromium 参数注入无法接管完全无视它们的组件或原生 UDP/QUIC；若实测遇到此类极端情况，状态页会如实报告公网直连或 UDP 告警，由用户决定是否临时切 TUN，或再单独评估是否引入外置兜底方案。
- **合规与风控提示**：社区方案仅讨论本地代理链路转发；本工具不涉及任何逆向网关、凭据抓取或自动配额刷新行为。
