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
- 只有 Connector 需要环境变量：`HTTP_PROXY`、`HTTPS_PROXY` = `http://<host>:<port>`，`NO_PROXY=localhost,127.0.0.1,::1`（用户级，`HKCU\Environment`）。
- 环境变量是持久化的，但不会热更新到已运行的进程：应用或同步端口后需重启 Gemini。
- 用户级环境变量写入后需广播 `WM_SETTINGCHANGE("Environment")`，资源管理器才会给新启动的进程新环境。
- Connector 走环境变量依赖其内置的 gRPC-Go 代理链路；若未来版本移除或改用 QUIC，工具只能如实显示“未生效”。

## 3. 状态检查项

| 检查 | 来源 | 判定 |
|---|---|---|
| 系统代理 | `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings` 的 `ProxyEnable` / `ProxyServer` | 开启且可解析出 host:port |
| 有效端口 | 见第 4 节 | 1-65535 |
| 端口监听 | TCP connect 127.0.0.1:port（短超时） | 能连上 |
| TUN（可选，Clash Verge） | `verge.yaml` 的 `enable_tun_mode`，兜底 `clash-verge.yaml` 的 `tun.enable` | On / Off / Unknown |
| 原生 Argo 开关 | `%LOCALAPPDATA%\Google\Gemini\Config\sys_preferences.json` | `EnableProxyResolver == true` |
| 环境变量 | 用户级 `HTTP_PROXY` / `HTTPS_PROXY` / `NO_PROXY` | 与有效端口一致且 `NO_PROXY` 含本机回环 |
| Gemini 进程 | `Gemini*` 进程 | 运行中 / 未运行 |
| Connector 连接 | `netstat -ano -p tcp` 按 PID 过滤 | Connector 到代理端口的 Established 数；Gemini 公网 TCP 直连数 |

总体状态：TUN 开启时提示“由 TUN 接管，无需本工具”；否则当系统代理开启、端口有监听、Argo 开关开启、环境变量与端口一致（且 Gemini 运行时 Connector 已连到该端口、公网直连为 0）时判为“已就绪”。

## 4. 端口识别顺序

1. 系统代理 `ProxyServer`（支持 `host:port`、`http://host:port`、`http=...;https=...` 形式；优先 http/https 项）。
2. Clash Verge 配置目录（`%APPDATA%\io.github.clash-verge-rev.clash-verge-rev\`）依次查 `config.yaml`、`clash-verge.yaml`、`clash-verge-manual.yaml` 的 `mixed-port`。
3. 本工具上次保存的端口；仍无则默认 `7897`。

界面显示端口来源；端口可手动修改（1-65535）。host 优先取系统代理里的 host，其次 `127.0.0.1`。手动改端口不改系统代理，只把该端口当作环境变量目标。

## 5. 操作语义

- **应用 / 修复**：
  1. 校验端口；若端口未监听，弹确认提示（允许继续）。
  2. 首次写入前记录原始状态到 `%LOCALAPPDATA%\GeminiProxyHelper\state.json`（原 env 三个变量的存在性与值；原 `sys_preferences.json` 是否存在及内容）。
  3. 写用户级 `HTTP_PROXY`、`HTTPS_PROXY`、`NO_PROXY`；广播环境变量变更。
  4. 合并写 `sys_preferences.json`：确保 `EnableProxyResolver=true`，保留其它已有键；写入前把原文件复制到备份目录。
  5. 保存端口设置；刷新状态；提示重启 Gemini（如正在运行）。
- **同步端口**：仅更新两条环境变量到当前识别的端口，并刷新状态；不覆盖 state 备份。
- **重启 Gemini**（可选快捷按钮）：结束 `Gemini*` 进程后用资源管理器方式启动 `app-*\Gemini.exe`（取版本号最大者），使新环境生效。
- **回滚**：确认后优先按 `state.json` 恢复原 env 与 sys_preferences；无 state 时兜底：删除三个 env 变量；若 sys_preferences 仅含本工具写入的 `EnableProxyResolver=true` 则删除文件，否则移除该键或置 false 并保留其它键。广播环境变量；提示重启 Gemini。
- **刷新**：重新执行全部状态检查。

## 6. i18n 与 CLI

- UI：默认跟随系统界面语言（zh-CN 用中文，其它用英文），设置里可手动切换并保存。
- CLI（为将来定时/自动化预留）：`--status`、`--apply`、`--sync-port`、`--rollback`；无参数启动 GUI。GUI 子系统下通过 `AttachConsole` 写标准输出。

## 7. 文件与数据

- 应用目录（发布）：`dist\GeminiProxyHelper.exe`；建议用户放到 `%LOCALAPPDATA%\GeminiProxyHelper\` 并建快捷方式（非必需）。
- 运行时数据：`%LOCALAPPDATA%\GeminiProxyHelper\`
  - `settings.json`：`{ "host": "...", "port": 7897, "language": "auto" }`
  - `state.json`：首次应用前的原始状态
  - `backups\sys_preferences.<时间戳>.json`
  - `helper.log`：操作日志
- 工具不写入 Gemini 安装目录。

## 8. 构建与分发

- 语言：C#（WinForms），目标 .NET Framework 4.8（Win10/11 自带），单文件小 EXE、免安装、无需额外运行时。
- 源码 `src\`；构建脚本 `build.ps1` 输出 `dist\GeminiProxyHelper.exe` 并打印 SHA-256。
- 开源发布：不提交二进制到 git；Release 附 EXE、源码与 SHA-256；提醒未签名 EXE 可能触发 SmartScreen。

## 9. 验证计划

- 无 UI 逻辑：系统代理字符串解析、Clash YAML 端口解析、sys_preferences 合并、回滚恢复。
- 实机：GUI 状态全绿；端口变化时显示不一致；应用后（TUN 关）Connector Established 到 7897、公网 TCP=0；回滚后恢复原状。
- CLI 模式：`--status` 输出预期；`--rollback` 后 env 与 sys_preferences 还原。
