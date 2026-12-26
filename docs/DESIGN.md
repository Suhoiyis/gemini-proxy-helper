# Gemini Proxy Helper · 设计说明（v1）

## 1. 目标与非目标

**目标**：在 TUN 关闭、系统 HTTP 代理开启的前提下，让 Gemini 桌面端全部组件经同一代理端口出站；提供一个按需打开的小窗口，用于查看状态、同步端口（Clash 换端口时）、应用/修复、回滚。

**非目标（v1）**：
- 托盘常驻、后台守护、开机自启（不提供；以后若加必须 opt-in 且默认关闭）
- 插件 / 注入 / 替换 exe / 改快捷方式 / 二进制补丁
- 修改系统代理或 Clash 配置
- 联网、更新检查、遥测

## 2. 关键事实与约束

- `sys_preferences.json` 只有开关 `EnableProxyResolver`（PascalCase），**不含端口**；端口由 Chromium 与原生 Argo 从 Windows 系统代理（WinINET）读取。
- 只有 Connector 需要环境变量：`HTTP_PROXY`、`HTTPS_PROXY` = `http://<host>:<port>`，`NO_PROXY=localhost,127.0.0.1,::1`。**为避免污染整机环境导致关闭 Clash 后其它软件断网，本工具改为在启动 Gemini 时通过 `ProcessStartInfo.EnvironmentVariables` 仅向 Gemini 进程注入**（不写入 `HKCU\Environment`，并主动清除旧版残留的这三项；不影响 `AGENT_BROWSER_PROXY` 等其它变量）。
- 环境变量不会热更新到已运行的进程：应用或同步端口后需通过本工具重启 Gemini。
- 不使用 `ReadProcessMemory` / PEB 读取等高风险跨进程检查；改用 `launch.json`（PID + 启动时间戳防复用）结合官方 `GetExtendedTcpTable` 连接检测确认生效状态。
- Connector 走环境变量依赖其内置的 gRPC-Go 代理链路；若未来版本移除或改用 QUIC，工具只能如实显示“未生效”。

## 3. 状态检查项

| 检查 | 来源 | 判定 |
|---|---|---|
| 系统代理 | `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings` 的 `ProxyEnable` / `ProxyServer` | 开启、可解析出 host:port，且与当前目标 host:port 一致 |
| 有效端口 | 见第 4 节 | 1-65535 |
| 端口监听 | TCP connect 127.0.0.1:port（短超时） | 能连上 |
| TUN（可选，Clash Verge） | `verge.yaml` 的 `enable_tun_mode`，兜底 `clash-verge.yaml` 的 `tun.enable` | On / Off / Unknown |
| 原生 Argo 开关 | `%LOCALAPPDATA%\Google\Gemini\Config\sys_preferences.json` | `EnableProxyResolver == true` |
| 代理环境隔离 | `HKCU\Environment` + `launch.json` + TCP 表 | 全局 `HTTP_PROXY` / `HTTPS_PROXY` 必须为空；Gemini 运行时需匹配本工具注入记录或检测到 Connector 正经目标代理出站 |
| Gemini 进程 | `Gemini` / `GeminiConnector` / `GeminiAppLauncher` / `GeminiCrashpadHandler` | 运行中 / 未运行 |
| Connector 连接 | Windows TCP 连接表（`GetExtendedTcpTable`，IPv4 + IPv6）按 PID 过滤 | Connector 到目标代理的 Established 数；Gemini 公网活跃 TCP 直连数（`ESTABLISHED` / `SYN_SENT`） |
| UDP / WebRTC 活动 | Windows UDP 端口表（`GetExtendedUdpTable`，IPv4 + IPv6）按 PID 过滤 | 非回环 UDP 套接字数（不含 `127.x.x.x` / `::1`）；TUN 关闭且 > 0 时判警告提示 |

Connector 出站判定：Gemini 运行时，若公网活跃 TCP 直连数为 0 即视为正常（Connector 有到目标代理的 Established 时显示“已连到”；空闲无活动连接时显示“无活动连接、无直连泄漏”）；出现公网直连则判失败。TCP 连接表查询失败时判警告并计入待处理项（阻止就绪）。

UDP / WebRTC 告警：HTTP 代理只能代理 TCP，无法接管原生 UDP（例如实时语音的 WebRTC 或 QUIC）。Gemini 运行时检测到非回环 UDP 套接字且 TUN 未开启，状态页显示 `[WARN]` 且顶部横幅改为琥珀色提醒，建议按需切 TUN；该项作为风险提醒，不计入 `NotReadyCount`、不改变 TCP 就绪判定。

总体状态：TUN 开启时提示“由 TUN 接管，无需本工具”；否则当系统代理开启且与目标 host:port 一致、端口有监听、TUN 未开启（off 或 unknown）、Argo 开关开启、环境变量与端口一致（且 Gemini 运行时 TCP 连接表查询成功、公网活跃直连为 0）时判为“已就绪”。

## 4. 端口识别顺序

1. 系统代理 `ProxyServer`（支持 `host:port`、`http://host:port`、`http=...;https=...` 形式；优先 http/https 项）。
2. Clash Verge 配置目录（`%APPDATA%\io.github.clash-verge-rev.clash-verge-rev\`）依次查 `config.yaml`、`clash-verge.yaml`、`clash-verge-manual.yaml` 的 `mixed-port`。
3. 本工具上次保存的端口；仍无则默认 `7897`。

界面显示端口来源；端口可手动修改（1-65535）。host 优先取系统代理里的 host，其次 `127.0.0.1`。手动改端口不改系统代理，只把该端口当作环境变量目标。

## 5. 操作语义

- **应用 / 修复**：
  1. 校验端口（1-65535）与主机格式；若端口未监听，弹确认提示（允许继续）。
  2. 先合并写 `sys_preferences.json`：确保 `EnableProxyResolver=true`，保留其它已有键；写入前强制将原文件复制到备份目录（备份失败中止写入），并通过临时文件原子替换（`finally` 清理临时文件）。
  3. 再清理用户级注册表 `HKCU\Environment` 中可能残留的 `HTTP_PROXY`、`HTTPS_PROXY`、`NO_PROXY`（仅在确实删除了至少一项时广播一次 `WM_SETTINGCHANGE("Environment")`）。不触碰 `AGENT_BROWSER_PROXY` 等其它变量。
  4. 保存端口设置；刷新状态；提示由本工具重启 Gemini（如正在运行）。
- **同步端口**：与“应用”相同。
- **启动 / 重启 Gemini**（单按钮，未运行时为“启动”；CLI `--launch`）：结束 `Gemini` / `GeminiConnector` / `GeminiAppLauncher` / `GeminiCrashpadHandler` 进程后，直接启动 `app-*\Gemini.exe`（取版本号最大者，`UseShellExecute=false`）。若目标端口在监听且 TUN 未开启，则仅往子进程环境块注入 `HTTP_PROXY`、`HTTPS_PROXY`、`NO_PROXY`；否则以干净环境启动。启动结果写入 `launch.json`。
- **回滚**：确认后删除 `sys_preferences.json` 的 `EnableProxyResolver` 键（若文件变空则删除，否则保留其它键写回，写前备份）；清除全局残留的 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY` 与 `launch.json`；提示以干净环境重启 Gemini。
- **刷新**：重新执行全部状态检查；GUI 打开期间默认每 30 秒在后台静默自动刷新一次（可设为关闭 / 15 秒 / 30 秒 / 1 分钟并持久化），操作/弹窗期间自动跳过，关闭窗口即停止定时器。

## 6. i18n 与 CLI

- UI：默认跟随系统界面语言（zh-CN 用中文，其它用英文），设置里可手动切换并保存。
- CLI（为将来定时/自动化预留）：`--status`、`--apply`、`--sync-port`、`--launch`、`--rollback`、`--help`（支持 `--port`、`--host`、`--lang`、`--out`）；无参数启动 GUI。交互控制台通过 `AttachConsole` + `WriteConsoleW`（UTF-16）输出，管道/重定向场景直接写 UTF-8 到标准输出句柄，避免中文 GBK 控制台乱码。

## 7. 文件与数据

- 应用目录（发布）：`dist\GeminiProxyHelper.exe`；建议用户放到 `%LOCALAPPDATA%\GeminiProxyHelper\` 并建快捷方式（非必需）。
- 运行时数据：`%LOCALAPPDATA%\GeminiProxyHelper\`
  - `settings.json`：`{"Host": "127.0.0.1", "Port": 7897, "Language": "auto", "AutoRefreshSeconds": 30}`
  - `backups\sys_preferences.<时间戳>.json`
  - `helper.log`：操作日志
- 工具不写入 Gemini 安装目录。

## 8. 构建与分发

- 语言：C#（WinForms），目标 .NET Framework 4.8（Win10/11 自带），单文件小 EXE、免安装、无需额外运行时。
- 源码 `src\`；构建脚本 `build.ps1` 输出 `dist\GeminiProxyHelper.exe` 并打印 SHA-256。
- 开源发布：不提交二进制到 git；Release 附 EXE、源码与 SHA-256；提醒未签名 EXE 可能触发 SmartScreen。

## 9. 验证记录（2026-12-24，本机 Clash Verge 7897 / TUN 关闭）

- 构建：`build\build.ps1` 通过 `csc.exe` 编译成功，无警告，产物约 48 KB。
- `--status`：应用状态下 7 项全绿、退出码 0；回滚后 Argo 与用户环境变量两项为 FAIL、退出码 1。
- `--rollback` → `--apply` 往返：环境变量三项、`sys_preferences.json` 及备份均正确删除/重建。
- `--sync-port --port 7898`：提示端口无监听并写入 7898；再 `--sync-port --port 7897` 恢复。
- GUI：以无参数启动，主窗口标题“Gemini 代理助手”正常创建，关闭主窗口后进程退出码 0。
- Connector 检查：Connector 空闲（无 Established）且公网直连 0 时判为正常；此前实测 Connector 经 `127.0.0.1:7897` 建连。

### 复审修复验证（2026-12-25）

- 单元测试：`build\test.ps1` 在 `/warn:4 /warnaserror` 下编译通过，14/14 用例通过（含本机 `GetExtendedTcpTable` IPv4/IPv6 冒烟测试）。
- 构建：`build\build.ps1` 编译成功，无警告，产物约 64 KB（`dist\build.rsp` 已移至临时目录并自动清理）。
- CLI：`--help` 返回 `0`；`--status --lang zh/en` 在 stdout 重定向下无乱码且首次无配置文件时正确显示“默认值”；非法端口（`99999`）、非法语言（`fr`）、多子命令冲突、`--help --unknown` 均返回 `2`；`--out` 写入失败返回 `1`。
