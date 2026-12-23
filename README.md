# Gemini Proxy Helper

一个轻量、按需运行的 Windows 小工具：让 **Gemini 桌面端（Windows）** 在不开启 TUN 的情况下，所有组件都经系统 HTTP 代理（如 Clash Verge 的 `127.0.0.1:7897`）出站，并提供状态检查、端口同步与一键回滚。

> 状态：v1.0 可用。设计说明见 [docs/DESIGN.md](docs/DESIGN.md)。

## 它解决什么

Gemini 桌面端有三类网络组件，走代理的方式各不相同：

| 组件 | 如何走代理 |
|---|---|
| 界面层（Electron/Chromium） | 原生读取 Windows 系统代理 |
| 原生 Argo（`gemini_native.node`，OAuth/API） | 读取系统代理，但需在 `%LOCALAPPDATA%\Google\Gemini\Config\sys_preferences.json` 写入 `{"EnableProxyResolver": true}` 打开原生开关 |
| `GeminiConnector.exe`（Go 侧车：文件夹、MCP/远程工具、语音等） | 不读系统代理；读取用户级环境变量 `HTTP_PROXY` / `HTTPS_PROXY` 指向同一代理，`NO_PROXY` 排除本机回环 |

本工具只做三件事：检查上述状态、把当前代理端口同步到用户级环境变量与配置文件、以及可恢复地回滚。

## 明确不做

- 不做托盘常驻、不开机自启、不驻留后台（关窗口即退出）
- 不改 Gemini 任何程序文件、不改快捷方式、不注入、不做二进制补丁
- 不接管、不修改系统代理（由 Clash 等代理客户端管理）
- 不联网、无遥测
- 只写用户级配置：`HKCU\Environment` 与 `%LOCALAPPDATA%\Google\Gemini\Config\sys_preferences.json`

## 使用

1. 运行 `dist\GeminiProxyHelper.exe`（免安装，单文件）
2. 端口会自动从当前系统代理识别；Clash 换了端口时，打开工具能看到“用户环境变量未同步”，改端口或点「自动识别」后同步即可
3. 点「应用 / 修复」
4. 若 Gemini 正在运行，按提示重启 Gemini（工具可代劳），新进程才会继承新环境变量
5. 想关闭时点「回滚 / 关闭」，再按提示重启 Gemini

> 每次应用/同步/回滚都会写日志到 `%LOCALAPPDATA%\GeminiProxyHelper\helper.log`，修改 `sys_preferences.json` 前会把原文件备份到 `%LOCALAPPDATA%\GeminiProxyHelper\backups\`。

### 命令行（便于脚本或以后接计划任务）

```
GeminiProxyHelper.exe                      打开窗口
GeminiProxyHelper.exe --status [--port N] [--lang zh|en] [--out FILE]
GeminiProxyHelper.exe --apply  [--port N] [--host H] [--out FILE]
GeminiProxyHelper.exe --sync-port [--port N] [--out FILE]
GeminiProxyHelper.exe --rollback [--out FILE]
```

`--status` 就绪时退出码 0，未就绪 1；参数错误 2。

## 构建

需要 Windows 10/11 自带的 .NET Framework 4.x（无需安装 SDK），在仓库根目录执行：

```powershell
powershell -ExecutionPolicy Bypass -File build\build.ps1
```

产物为 `dist\GeminiProxyHelper.exe`，脚本会打印 SHA-256。源码在 `src\`（C# / WinForms / 纯系统库，无第三方依赖）。

## 已知限制与注意

- Connector 走环境变量依赖其内置的 gRPC-Go 代理解析；若未来 Gemini 版本移除该能力或改用 QUIC，工具会在状态里如实显示“未就绪/存在公网直连”，不会假装成功。
- 用户级 `HTTP_PROXY` / `HTTPS_PROXY` 也会被之后启动的 curl、git、Python、Go 等程序读取并走该端口；Clash 未运行时这些程序访问外网可能失败。`NO_PROXY` 已包含 `localhost,127.0.0.1,::1`。
- 修改的是用户级配置，免管理员权限；不要用目录联接（junction）把 Gemini 安装目录搬到其他盘，那会导致其自带的 IPC 鉴权失败。
- 未签名 EXE 首次运行可能触发 SmartScreen 提示，可核对 Release 中的 SHA-256。
- 端口来源识别顺序：系统代理 → Clash Verge 配置 `mixed-port` → 上次使用的端口 → 默认 7897；也支持手动填写。

## 许可

待定（首次公开发布前补充）。
