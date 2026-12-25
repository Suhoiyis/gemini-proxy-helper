using System;
using System.Collections.Generic;

namespace GeminiProxyHelper
{
    public static class L
    {
        public static bool Zh = true;

        private static readonly Dictionary<string, string> ZhMap = new Dictionary<string, string>
        {
            { "Title", "Gemini 代理助手" },
            { "Subtitle", "让 Gemini 桌面端在 TUN 关闭时也经系统 HTTP 代理出站；只改用户级配置，不碰 Gemini 程序文件。" },
            { "SecStatus", "状态检查" },
            { "PortLabel", "代理端口" },
            { "Detect", "自动识别" },
            { "Apply", "应用 / 修复" },
            { "Rollback", "回滚 / 关闭" },
            { "Refresh", "刷新状态" },
            { "Restart", "重启 Gemini" },
            { "Start", "启动 Gemini" },
            { "LogLabel", "操作记录" },
            { "LangLabel", "语言" },
            { "BannerReady", "已就绪：Gemini 全部经 {0} 出站" },
            { "BannerNotReady", "未就绪：有 {0} 项需要处理" },
            { "BannerTun", "TUN 已开启：流量由 TUN 接管，本工具的设置当前未生效" },
            { "CheckPort", "端口监听" },
            { "CheckSysProxy", "系统代理" },
            { "CheckTun", "TUN 模式" },
            { "CheckArgo", "原生 Argo 开关" },
            { "CheckEnv", "用户环境变量" },
            { "CheckGemini", "Gemini 进程" },
            { "CheckConnector", "Connector 出站" },
            { "DetailPortOk", "{0} 有监听" },
            { "DetailPortNo", "{0} 无监听" },
            { "DetailSysOn", "已开启：{0}" },
            { "DetailSysOff", "未开启" },
            { "DetailSysBad", "已开启但无法解析：{0}" },
            { "DetailSysMismatch", "已开启，但指向 {0}（与当前目标 {1} 不一致）" },
            { "DetailTunOn", "已开启（流量走 TUN）" },
            { "DetailTunOff", "已关闭（Clash Verge）" },
            { "DetailTunUnknown", "未知（可能不是 Clash Verge）" },
            { "DetailArgoOn", "已启用（EnableProxyResolver=true）" },
            { "DetailArgoOff", "未启用" },
            { "DetailArgoMissing", "配置文件不存在" },
            { "DetailArgoInvalid", "文件不是合法 JSON，未改动" },
            { "DetailEnvOk", "已同步：{0}" },
            { "DetailEnvBad", "未同步：HTTP_PROXY={0}，目标 {1}" },
            { "DetailEnvBadVar", "未同步：{0}={1}，目标 {2}" },
            { "DetailEnvBadNoProxy", "NO_PROXY 缺少本机回环地址" },
            { "Unset", "未设置" },
            { "DetailGeminiNone", "未运行" },
            { "DetailGeminiRun", "{0} 个进程" },
            { "DetailConnIdle", "Gemini 未运行，无需检查" },
            { "DetailConnOk", "Connector 已连到 {0}；公网直连 {1} 条" },
            { "DetailConnIdleOk", "Connector 当前无活动连接；公网直连 0 条（无直连泄漏）" },
            { "DetailConnNot", "检测到公网直连 {1} 条（Connector 可能未走 {0}）" },
            { "DetailConnUnknown", "无法读取 TCP 连接表" },
            { "SrcSystem", "系统代理" },
            { "SrcClash", "Clash 配置" },
            { "SrcSaved", "上次使用" },
            { "SrcDefault", "默认值" },
            { "SrcManual", "手动输入" },
            { "SrcFormat", "端口来源：{0}（{1}:{2}）" },
            { "Footer", "v0.1.0 · 数据保存在 %LOCALAPPDATA%\\GeminiProxyHelper · 不写入 Gemini 安装目录 · 无联网、无遥测" },
            { "ConfirmNotListening", "端口 {0} 当前没有监听。仍要继续吗？" },
            { "ConfirmRollback", "将删除用户级环境变量 HTTP_PROXY / HTTPS_PROXY / NO_PROXY，并移除 sys_preferences.json 中的 EnableProxyResolver 开关（保留其它键，有备份）。\n\n继续回滚吗？" },
            { "ConfirmRestart", "将结束所有 Gemini 进程并重新启动；未发送的输入可能丢失。\n\n继续吗？" },
            { "MsgInvalidPort", "端口必须是 1-65535 的整数。" },
            { "MsgInvalidHost", "代理主机格式无效。" },
            { "MsgApplied", "已应用：环境变量与原生开关已更新。" },
            { "MsgApplyFailed", "应用失败：{0}" },
            { "MsgRolledBack", "已回滚：环境变量与原生开关已移除。" },
            { "MsgRollbackFailed", "回滚失败：{0}" },
            { "MsgRestarted", "Gemini 已重新启动。" },
            { "MsgRestartFailed", "重启失败：{0}" },
            { "MsgAskRestartApply", "已应用。\n\nGemini 需要重启才能继承新的环境变量。现在重启 Gemini 吗？" },
            { "MsgAskRestartRollback", "已回滚。\n\n重启 Gemini 后生效。现在重启 Gemini 吗？" },
            { "MsgGeminiNotInstalled", "未找到 Gemini 安装目录（%LOCALAPPDATA%\\Google\\Gemini\\app-*\\Gemini.exe）。" },
            { "LogApplied", "应用：env -> {0}，sys_preferences EnableProxyResolver=true" },
            { "LogSynced", "同步端口：env -> {0}" },
            { "LogRollback", "回滚：已移除 env 三项与 EnableProxyResolver" },
            { "LogRestart", "重启 Gemini（结束旧进程并通过资源管理器启动）" },
            { "LogDetect", "自动识别端口：{0}（来源：{1}）" },
            { "LogReady", "状态：已就绪（{0}）" },
            { "LogNotReady", "状态：未就绪（{0} 项待处理）" },
            { "LogTunOn", "状态：TUN 已开启，本工具设置未生效" },
            { "CliUsage", "用法 / Usage:\n  GeminiProxyHelper.exe                      打开窗口 / open GUI\n  GeminiProxyHelper.exe --help               显示帮助 / show help\n  GeminiProxyHelper.exe --status    [--port N] [--host H] [--lang zh|en] [--out FILE]\n  GeminiProxyHelper.exe --apply     [--port N] [--host H] [--lang zh|en] [--out FILE]\n  GeminiProxyHelper.exe --sync-port [--port N] [--host H] [--lang zh|en] [--out FILE]\n  GeminiProxyHelper.exe --rollback  [--lang zh|en] [--out FILE]\n" },
            { "CliOutFailed", "写入输出文件失败：{0}" },
            { "CliOverallReady", "总体 / Overall: 已就绪 / READY" },
            { "CliOverallNotReady", "总体 / Overall: 未就绪 / NOT READY" },
            { "CliOverallTun", "总体 / Overall: TUN 已开启 / TUN ON" },
            { "CliPortNotListening", "警告：端口 {0} 无监听" },
            { "AppliedShort", "已应用" },
            { "Unknown", "未知" }
        };

        private static readonly Dictionary<string, string> EnMap = new Dictionary<string, string>
        {
            { "Title", "Gemini Proxy Helper" },
            { "Subtitle", "Route Gemini desktop through the system HTTP proxy even with TUN off. Only user-level config is touched; Gemini files are never modified." },
            { "SecStatus", "Status checks" },
            { "PortLabel", "Proxy port" },
            { "Detect", "Auto-detect" },
            { "Apply", "Apply / Repair" },
            { "Rollback", "Rollback / Off" },
            { "Refresh", "Refresh" },
            { "Restart", "Restart Gemini" },
            { "Start", "Start Gemini" },
            { "LogLabel", "Activity log" },
            { "LangLabel", "Language" },
            { "BannerReady", "Ready: all Gemini traffic goes through {0}" },
            { "BannerNotReady", "Not ready: {0} item(s) need attention" },
            { "BannerTun", "TUN is on: traffic is handled by TUN; this tool's settings are not in effect" },
            { "CheckPort", "Port listening" },
            { "CheckSysProxy", "System proxy" },
            { "CheckTun", "TUN mode" },
            { "CheckArgo", "Native Argo switch" },
            { "CheckEnv", "User environment" },
            { "CheckGemini", "Gemini processes" },
            { "CheckConnector", "Connector egress" },
            { "DetailPortOk", "{0} is listening" },
            { "DetailPortNo", "{0} is NOT listening" },
            { "DetailSysOn", "On: {0}" },
            { "DetailSysOff", "Off" },
            { "DetailSysBad", "On but unparsable: {0}" },
            { "DetailSysMismatch", "On, but points to {0} (does not match target {1})" },
            { "DetailTunOn", "On (traffic goes through TUN)" },
            { "DetailTunOff", "Off (Clash Verge)" },
            { "DetailTunUnknown", "Unknown (not Clash Verge?)" },
            { "DetailArgoOn", "Enabled (EnableProxyResolver=true)" },
            { "DetailArgoOff", "Disabled" },
            { "DetailArgoMissing", "Config file not found" },
            { "DetailArgoInvalid", "Invalid JSON; left untouched" },
            { "DetailEnvOk", "Synced: {0}" },
            { "DetailEnvBad", "Not synced: HTTP_PROXY={0}, expected {1}" },
            { "DetailEnvBadVar", "Not synced: {0}={1}, expected {2}" },
            { "DetailEnvBadNoProxy", "NO_PROXY is missing loopback entries" },
            { "Unset", "(unset)" },
            { "DetailGeminiNone", "Not running" },
            { "DetailGeminiRun", "{0} process(es)" },
            { "DetailConnIdle", "Gemini is not running; nothing to check" },
            { "DetailConnOk", "Connector connected to {0}; direct public TCP: {1}" },
            { "DetailConnIdleOk", "Connector has no active connection; direct public TCP: 0 (no leak)" },
            { "DetailConnNot", "Detected {1} direct public TCP connection(s); Connector may bypass {0}" },
            { "DetailConnUnknown", "Unable to read TCP table" },
            { "SrcSystem", "system proxy" },
            { "SrcClash", "Clash config" },
            { "SrcSaved", "last used" },
            { "SrcDefault", "default" },
            { "SrcManual", "manual" },
            { "SrcFormat", "Port source: {0} ({1}:{2})" },
            { "Footer", "v0.1.0 · Data: %LOCALAPPDATA%\\GeminiProxyHelper · Never writes to the Gemini install folder · No network, no telemetry" },
            { "ConfirmNotListening", "Port {0} is not listening right now. Continue anyway?" },
            { "ConfirmRollback", "This removes user-level env vars HTTP_PROXY / HTTPS_PROXY / NO_PROXY and the EnableProxyResolver switch from sys_preferences.json (other keys preserved, backup created).\n\nRoll back?" },
            { "ConfirmRestart", "This will end all Gemini processes and start Gemini again; unsent input may be lost.\n\nContinue?" },
            { "MsgInvalidPort", "Port must be an integer between 1 and 65535." },
            { "MsgInvalidHost", "Invalid proxy host." },
            { "MsgApplied", "Applied: environment variables and native switch updated." },
            { "MsgApplyFailed", "Apply failed: {0}" },
            { "MsgRolledBack", "Rolled back: environment variables and native switch removed." },
            { "MsgRollbackFailed", "Rollback failed: {0}" },
            { "MsgRestarted", "Gemini restarted." },
            { "MsgRestartFailed", "Restart failed: {0}" },
            { "MsgAskRestartApply", "Applied.\n\nGemini must be restarted to inherit the new environment variables. Restart now?" },
            { "MsgAskRestartRollback", "Rolled back.\n\nRestart Gemini to apply. Restart now?" },
            { "MsgGeminiNotInstalled", "Gemini install folder not found (%LOCALAPPDATA%\\Google\\Gemini\\app-*\\Gemini.exe)." },
            { "LogApplied", "Applied: env -> {0}, sys_preferences EnableProxyResolver=true" },
            { "LogSynced", "Synced port: env -> {0}" },
            { "LogRollback", "Rolled back: removed the three env vars and EnableProxyResolver" },
            { "LogRestart", "Restarting Gemini (killing old processes, launching via Explorer)" },
            { "LogDetect", "Detected port: {0} (source: {1})" },
            { "LogReady", "Status: ready ({0})" },
            { "LogNotReady", "Status: not ready ({0} item(s))" },
            { "LogTunOn", "Status: TUN is on; this tool's settings are not in effect" },
            { "CliUsage", "Usage:\n  GeminiProxyHelper.exe                      open the window\n  GeminiProxyHelper.exe --help               show help\n  GeminiProxyHelper.exe --status    [--port N] [--host H] [--lang zh|en] [--out FILE]\n  GeminiProxyHelper.exe --apply     [--port N] [--host H] [--lang zh|en] [--out FILE]\n  GeminiProxyHelper.exe --sync-port [--port N] [--host H] [--lang zh|en] [--out FILE]\n  GeminiProxyHelper.exe --rollback  [--lang zh|en] [--out FILE]\n" },
            { "CliOutFailed", "Failed to write output file: {0}" },
            { "CliOverallReady", "Overall: READY" },
            { "CliOverallNotReady", "Overall: NOT READY" },
            { "CliOverallTun", "Overall: TUN ON" },
            { "CliPortNotListening", "Warning: port {0} is not listening" },
            { "AppliedShort", "Applied" },
            { "Unknown", "Unknown" }
        };

        public static string SourceLabel(string source)
        {
            if (source == "system") return T("SrcSystem");
            if (source == "clash") return T("SrcClash");
            if (source == "saved") return T("SrcSaved");
            if (source == "manual") return T("SrcManual");
            return T("SrcDefault");
        }

        public static string T(string key)
        {
            Dictionary<string, string> map = Zh ? ZhMap : EnMap;
            string v;
            if (map.TryGetValue(key, out v)) return v;
            return key;
        }

        public static string F(string key, params object[] args)
        {
            return string.Format(T(key), args);
        }
    }
}
