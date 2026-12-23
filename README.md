# Gemini Proxy Helper

一个轻量、按需运行的 Windows 小工具：让 **Gemini 桌面端（Windows）** 在不开启 TUN 的情况下，所有组件都经系统 HTTP 代理（如 Clash Verge 的 `127.0.0.1:7897`）出站，并提供状态检查、端口同步与一键回滚。

> 状态：开发中（v1）。设计见 [docs/DESIGN.md](docs/DESIGN.md)。

## 它解决什么

Gemini 桌面端有三类网络组件，行为不同：

| 组件 | 如何走代理 |
|---|---|
| 界面层（Electron/Chromium） | 原生读取 Windows 系统代理 |
| 原生 Argo（`gemini_native.node`，OAuth/API） | 读取系统代理，但需在 `Config\sys_preferences.json` 写入 `{"EnableProxyResolver": true}` 打开开关 |
| `GeminiConnector.exe`（Go 侧车） | 不读系统代理；通过用户级环境变量 `HTTP_PROXY` / `HTTPS_PROXY` 走同一代理 |

本工具只做三件事：检查上述状态、把当前代理端口同步到用户级环境变量与配置文件、以及可恢复地回滚。

## 明确不做

- 不做托盘常驻、不开机自启、不驻留后台（关窗口即退出）
- 不改 Gemini 任何程序文件、不改快捷方式、不注入、不做二进制补丁
- 不接管/修改系统代理（由 Clash 等代理客户端管理）
- 不联网、无遥测

## 使用（计划）

1. 运行 `dist\GeminiProxyHelper.exe`
2. 确认端口（自动从系统代理识别，可手动改）
3. 点「应用 / 修复」
4. 如 Gemini 正在运行，按提示重启 Gemini 即可

## 构建

见 [docs/DESIGN.md](docs/DESIGN.md)。构建产物在 `dist/`，不提交二进制到仓库。

## 许可

待定（发布前补充）。
