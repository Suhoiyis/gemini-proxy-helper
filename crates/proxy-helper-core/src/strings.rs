#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

#[cfg(windows)]
fn detect_system_lang() -> Lang {
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    // Primary language ID 0x04 = LANG_CHINESE
    if (lang_id & 0x03ff) == 0x04 {
        Lang::Zh
    } else {
        Lang::En
    }
}

#[cfg(not(windows))]
fn detect_system_lang() -> Lang {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                if trimmed.to_ascii_lowercase().starts_with("zh") {
                    return Lang::Zh;
                }
                return Lang::En;
            }
        }
    }
    Lang::En
}

pub fn resolve_lang(setting: &str) -> Lang {
    match setting.trim().to_ascii_lowercase().as_str() {
        "zh" => Lang::Zh,
        "en" => Lang::En,
        _ => detect_system_lang(),
    }
}

const ZH_MAP: &[(&str, &str)] = &[
    // Check item labels
    ("CheckPort", "端口监听"),
    ("CheckSysProxy", "系统代理"),
    ("CheckTun", "TUN 模式"),
    ("CheckArgo", "原生 Argo 开关"),
    ("CheckEnv", "代理环境隔离"),
    ("CheckTarget", "目标进程"),
    ("CheckSidecar", "侧车出站"),
    ("CheckUdp", "UDP / QUIC"),
    // Port
    ("PortOk", "{0} 有监听"),
    ("PortFail", "{0} 未监听（请确认代理客户端已运行且端口正确）"),
    // System proxy
    ("SysProxyOk", "已开启：{0}"),
    ("SysProxyOff", "未开启系统代理"),
    ("SysProxyBad", "系统代理已开启但地址无法解析：{0}"),
    ("SysProxyMismatch", "系统代理为 {0}，与目标 {1} 不一致"),
    (
        "SysProxyUnsupportedDesktop",
        "未检测到受支持的桌面系统代理（Antigravity 直接使用进程级参数与环境变量）",
    ),
    // TUN
    ("TunOn", "已开启（Clash Verge TUN 正在接管流量）"),
    ("TunOff", "已关闭（Clash Verge）"),
    ("TunUnknown", "未检测到 Clash Verge TUN 配置"),
    // Argo
    ("ArgoOk", "已启用（sys_preferences.json EnableProxyResolver=true）"),
    ("ArgoMissing", "未配置（缺少 sys_preferences.json）"),
    ("ArgoBad", "sys_preferences.json 内容无效，请检查后重试"),
    ("ArgoOff", "未启用（EnableProxyResolver 未设为 true）"),
    // Env isolation
    (
        "EnvDirtyGlobal",
        "检测到全局用户环境变量残留：{0}（可能污染其它工具，请点击应用或回滚清理）",
    ),
    ("EnvCleanIdle", "全局干净；目标未运行，将在启动时仅向目标进程注入代理"),
    ("EnvCleanInjected", "全局干净；已仅向目标进程注入 {0}"),
    ("EnvCleanVerified", "全局干净；侧车已连到目标代理且无公网直连泄漏"),
    (
        "EnvProxyMismatch",
        "全局干净；但当前目标进程注入的代理为 {0}，与目标 {1} 不一致，请重启",
    ),
    (
        "EnvNotInjected",
        "全局干净；但当前目标进程非由本工具注入启动，请点击重启以注入代理",
    ),
    (
        "EnvInheritedIdle",
        "检测到当前会话继承全局代理变量（{0}），建议检查 shell 配置；本工具不修改 dotfiles",
    ),
    (
        "EnvInheritedInjected",
        "已向目标进程注入代理；另检测到会话继承全局代理变量（{0}），建议检查 shell 配置",
    ),
    // Target processes
    ("TargetNotRunning", "{0} 未运行"),
    ("TargetRunning", "{0} 运行中（{1} 个进程）"),
    ("TargetRunningWithSidecar", "{0} 运行中（{1} 个进程，含 {2}）"),
    // Sidecar outbound
    ("SidecarNotRunning", "目标未运行"),
    ("SidecarTableFail", "无法读取系统 TCP 连接表（为防漏报直连，不判定为就绪）"),
    ("SidecarConnected", "已连到目标代理（{0} 条连接），无公网直连泄漏"),
    ("SidecarNoLeak", "当前无活动公网直连泄漏"),
    ("SidecarDirectLeak", "检测到 {0} 条公网活跃 TCP 直连泄漏，请重启目标以注入代理"),
    // UDP / WebRTC / QUIC
    ("UdpNotRunning", "目标未运行"),
    ("UdpTableFail", "无法读取系统 UDP 端点表（提示性）"),
    ("UdpClean", "非回环 UDP 套接字 0 个"),
    ("UdpTunCovered", "检测到 {0} 个非回环 UDP 套接字（当前已由 TUN 接管）"),
    (
        "UdpWarning",
        "检测到 {0} 个非回环 UDP 套接字（HTTP 代理不转发 UDP/WebRTC/QUIC，可能直连）",
    ),
    // Port source labels
    ("SrcSystem", "系统代理"),
    ("SrcClash", "Clash Verge 配置"),
    ("SrcSaved", "上次保存"),
    ("SrcManual", "手动指定"),
    ("SrcDefault", "默认端口"),
    ("SrcFormat", "端口来源：{0}（{1}）"),
    // Operations
    ("MsgInvalidPort", "端口必须是 1 到 65535 之间的整数。"),
    ("MsgInvalidHost", "代理主机地址无效。"),
    (
        "MsgAppliedArgo",
        "已应用：已启用原生 Argo 开关并清理残留全局代理环境变量（仅在启动目标时进程级注入）。",
    ),
    (
        "MsgAppliedNoArgo",
        "已应用：已保存代理配置并保持全局环境变量干净（仅在启动目标时进程级注入）。",
    ),
    ("MsgApplyFailed", "应用失败：{0}"),
    (
        "MsgRolledBackArgo",
        "已回滚：已移除 EnableProxyResolver、清理残留全局代理环境变量并清除启动记录。",
    ),
    (
        "MsgRolledBackNoArgo",
        "已回滚：已清理残留全局代理环境变量并清除启动记录。",
    ),
    ("MsgRollbackFailed", "回滚失败：{0}"),
    ("MsgLaunchedProxy", "已启动 {0}（进程级注入代理 {1}）。"),
    ("MsgLaunchedDirect", "已启动 {0}（干净环境，未注入代理）。"),
    ("MsgLaunchFailed", "启动 {0} 失败：{1}"),
    ("MsgTargetNotInstalled", "未找到 {0} 可执行文件，请使用 --app-path 或界面浏览指定路径。"),
    // CLI
    (
        "CliUsage",
        "用法：\n  google-ai-proxy-helper-cli --help | -h\n  google-ai-proxy-helper-cli --status    [选项]\n  google-ai-proxy-helper-cli --apply     [选项]\n  google-ai-proxy-helper-cli --sync-port [选项]\n  google-ai-proxy-helper-cli --launch    [选项]\n  google-ai-proxy-helper-cli --rollback  [选项]\n\n选项：\n  --target gemini|antigravity   目标应用（Win/macOS 默认 gemini，Linux 默认 antigravity）\n  --port N                      指定端口（1-65535）\n  --host H                      指定代理主机\n  --app-path PATH               手动覆盖目标可执行文件路径\n  --http1 / --no-http1          Antigravity：本次启动是否注入 GODEBUG=http2client=0\n  --disable-quic / --allow-quic Antigravity：本次启动是否追加 --disable-quic\n  --lang auto|zh|en             输出语言（不写回设置）\n  --out FILE                    同时将输出以 UTF-8 写入文件\n",
    ),
    ("CliOutFailed", "写入输出文件失败：{0}"),
    ("CliOverallReady", "总体状态：READY（已就绪）"),
    ("CliOverallReadyUdpWarn", "总体状态：READY (UDP WARNING)（TCP 已就绪，存在 UDP 告警）"),
    ("CliOverallNotReady", "总体状态：NOT READY（未就绪）"),
    ("CliOverallTun", "总体状态：TUN ON（TUN 模式接管中）"),
    ("CliPortNotListening", "警告：端口 {0} 当前未监听"),
    ("CliLaunchDirectNoProxy", "提示：端口 {0} 未监听，将以干净环境启动 {1}（不注入代理）"),
    ("CliLaunchDirectTun", "提示：TUN 模式已开启，将以干净环境启动 {0}（不注入代理）"),
    ("CliTargetHeader", "目标应用：{0} | 代理：{1}"),
    ("CliSourceHeader", "端口来源：{0}"),
    ("CliCheckedAtHeader", "检查时间：{0}"),
];

const EN_MAP: &[(&str, &str)] = &[
    // Check item labels
    ("CheckPort", "Proxy Port"),
    ("CheckSysProxy", "System Proxy"),
    ("CheckTun", "TUN Mode"),
    ("CheckArgo", "Native Argo Switch"),
    ("CheckEnv", "Proxy Env Isolation"),
    ("CheckTarget", "Target Processes"),
    ("CheckSidecar", "Sidecar Outbound"),
    ("CheckUdp", "UDP / QUIC"),
    // Port
    ("PortOk", "{0} is listening"),
    (
        "PortFail",
        "{0} is not listening (verify your proxy client is running on this port)",
    ),
    // System proxy
    ("SysProxyOk", "Enabled: {0}"),
    ("SysProxyOff", "System proxy is off"),
    ("SysProxyBad", "System proxy enabled but unparsable: {0}"),
    ("SysProxyMismatch", "System proxy is {0}, expected {1}"),
    (
        "SysProxyUnsupportedDesktop",
        "No supported desktop system proxy backend detected (Antigravity uses process-scoped flags and env vars directly)",
    ),
    // TUN
    ("TunOn", "On (Clash Verge TUN is handling traffic)"),
    ("TunOff", "Off (Clash Verge)"),
    ("TunUnknown", "Clash Verge TUN state unknown"),
    // Argo
    ("ArgoOk", "Enabled (sys_preferences.json EnableProxyResolver=true)"),
    ("ArgoMissing", "Missing (sys_preferences.json not found)"),
    ("ArgoBad", "Invalid sys_preferences.json; please inspect before retrying"),
    ("ArgoOff", "Disabled (EnableProxyResolver is not true)"),
    // Env isolation
    (
        "EnvDirtyGlobal",
        "Stale global user env vars detected: {0} (may affect other tools; run Apply or Rollback to clear)",
    ),
    (
        "EnvCleanIdle",
        "Global env clean; target not running (proxy will be injected on launch only)",
    ),
    ("EnvCleanInjected", "Global env clean; target launched with process-scoped {0}"),
    (
        "EnvCleanVerified",
        "Global env clean; sidecar connected to target proxy with zero public direct leaks",
    ),
    (
        "EnvProxyMismatch",
        "Global env clean; target was launched with {0}, expected {1} — restart to update",
    ),
    (
        "EnvNotInjected",
        "Global env clean; target was not launched by this helper — restart to inject proxy",
    ),
    (
        "EnvInheritedIdle",
        "Inherited global proxy env detected ({0}); check your shell profile (helper never edits dotfiles)",
    ),
    (
        "EnvInheritedInjected",
        "Process-scoped proxy active; inherited global proxy env also detected ({0}) — check your shell profile",
    ),
    // Target processes
    ("TargetNotRunning", "{0} is not running"),
    ("TargetRunning", "{0} running ({1} process(es))"),
    ("TargetRunningWithSidecar", "{0} running ({1} process(es), incl. {2})"),
    // Sidecar outbound
    ("SidecarNotRunning", "Target not running"),
    (
        "SidecarTableFail",
        "Failed to read OS TCP table (blocking Ready to avoid hiding direct leaks)",
    ),
    (
        "SidecarConnected",
        "Connected to target proxy ({0} conn(s)), zero public direct leaks",
    ),
    ("SidecarNoLeak", "Zero active public direct TCP leaks"),
    (
        "SidecarDirectLeak",
        "Detected {0} active public direct TCP connection(s); restart target via helper",
    ),
    // UDP / WebRTC / QUIC
    ("UdpNotRunning", "Target not running"),
    ("UdpTableFail", "Failed to read OS UDP table (advisory)"),
    ("UdpClean", "0 non-loopback UDP sockets"),
    ("UdpTunCovered", "{0} non-loopback UDP socket(s) (covered by TUN)"),
    (
        "UdpWarning",
        "{0} non-loopback UDP socket(s) detected (HTTP proxies do not carry UDP/WebRTC/QUIC)",
    ),
    // Port source labels
    ("SrcSystem", "system proxy"),
    ("SrcClash", "Clash Verge config"),
    ("SrcSaved", "last saved"),
    ("SrcManual", "manual"),
    ("SrcDefault", "default"),
    ("SrcFormat", "Port source: {0} ({1})"),
    // Operations
    ("MsgInvalidPort", "Port must be an integer between 1 and 65535."),
    ("MsgInvalidHost", "Invalid proxy host."),
    (
        "MsgAppliedArgo",
        "Applied: native Argo switch enabled and stale global proxy env vars cleared (process-scoped injection on launch only).",
    ),
    (
        "MsgAppliedNoArgo",
        "Applied: settings saved and global proxy env vars kept clean (process-scoped injection on launch only).",
    ),
    ("MsgApplyFailed", "Apply failed: {0}"),
    (
        "MsgRolledBackArgo",
        "Rolled back: removed EnableProxyResolver, cleared stale global proxy env vars, and removed launch state.",
    ),
    (
        "MsgRolledBackNoArgo",
        "Rolled back: cleared stale global proxy env vars and removed launch state.",
    ),
    ("MsgRollbackFailed", "Rollback failed: {0}"),
    ("MsgLaunchedProxy", "Launched {0} (process-scoped proxy {1})."),
    ("MsgLaunchedDirect", "Launched {0} (clean environment, no proxy injected)."),
    ("MsgLaunchFailed", "Failed to launch {0}: {1}"),
    (
        "MsgTargetNotInstalled",
        "{0} executable not found; specify --app-path or browse for it in the GUI.",
    ),
    // CLI
    (
        "CliUsage",
        "Usage:\n  google-ai-proxy-helper-cli --help | -h\n  google-ai-proxy-helper-cli --status    [options]\n  google-ai-proxy-helper-cli --apply     [options]\n  google-ai-proxy-helper-cli --sync-port [options]\n  google-ai-proxy-helper-cli --launch    [options]\n  google-ai-proxy-helper-cli --rollback  [options]\n\nOptions:\n  --target gemini|antigravity   Target app (Win/macOS default: gemini, Linux: antigravity)\n  --port N                      Proxy port (1-65535)\n  --host H                      Proxy host\n  --app-path PATH               Override target executable path\n  --http1 / --no-http1          Antigravity: inject GODEBUG=http2client=0 for this run\n  --disable-quic / --allow-quic Antigravity: pass --disable-quic for this run\n  --lang auto|zh|en             Output language (not persisted)\n  --out FILE                    Also write UTF-8 output to file\n",
    ),
    ("CliOutFailed", "Failed to write output file: {0}"),
    ("CliOverallReady", "Overall: READY"),
    ("CliOverallReadyUdpWarn", "Overall: READY (UDP WARNING)"),
    ("CliOverallNotReady", "Overall: NOT READY"),
    ("CliOverallTun", "Overall: TUN ON"),
    ("CliPortNotListening", "Warning: port {0} is not listening"),
    (
        "CliLaunchDirectNoProxy",
        "Note: port {0} is not listening; launching {1} cleanly without proxy env",
    ),
    (
        "CliLaunchDirectTun",
        "Note: TUN is on; launching {0} cleanly without proxy env",
    ),
    ("CliTargetHeader", "Target: {0} | Proxy: {1}"),
    ("CliSourceHeader", "Port source: {0}"),
    ("CliCheckedAtHeader", "Checked at: {0}"),
];

pub fn t(lang: Lang, key: &str) -> &'static str {
    let table = match lang {
        Lang::Zh => ZH_MAP,
        Lang::En => EN_MAP,
    };
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .unwrap_or("")
}

pub fn source_label(lang: Lang, source: &str) -> &'static str {
    match source.trim().to_ascii_lowercase().as_str() {
        "system" | "sysproxy" => t(lang, "SrcSystem"),
        "clash" => t(lang, "SrcClash"),
        "saved" => t(lang, "SrcSaved"),
        "manual" => t(lang, "SrcManual"),
        _ => t(lang, "SrcDefault"),
    }
}

pub fn fmt(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open + 1..];
        if let Some(close) = rest.find('}') {
            let token = &rest[..close];
            if let Ok(idx) = token.parse::<usize>() {
                if let Some(val) = args.get(idx) {
                    out.push_str(val);
                    rest = &rest[close + 1..];
                    continue;
                }
            }
        }
        out.push('{');
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_strings_zh_en_completeness() {
        assert_eq!(resolve_lang("zh"), Lang::Zh);
        assert_eq!(resolve_lang("EN"), Lang::En);

        assert_eq!(source_label(Lang::En, "system"), t(Lang::En, "SrcSystem"));
        assert_eq!(source_label(Lang::Zh, "system"), t(Lang::Zh, "SrcSystem"));
        assert_eq!(source_label(Lang::En, "sysproxy"), t(Lang::En, "SrcSystem"));
        assert_eq!(source_label(Lang::En, "clash"), t(Lang::En, "SrcClash"));
        assert_eq!(source_label(Lang::En, "saved"), t(Lang::En, "SrcSaved"));
        assert_eq!(source_label(Lang::En, "manual"), t(Lang::En, "SrcManual"));
        assert_eq!(source_label(Lang::En, "default"), t(Lang::En, "SrcDefault"));

        let mut zh_keys = HashSet::new();
        for (k, v) in ZH_MAP {
            assert!(zh_keys.insert(*k), "duplicate key in ZH_MAP: {k}");
            assert!(!v.is_empty(), "empty value in ZH_MAP for key: {k}");
        }

        let mut en_keys = HashSet::new();
        for (k, v) in EN_MAP {
            assert!(en_keys.insert(*k), "duplicate key in EN_MAP: {k}");
            assert!(!v.is_empty(), "empty value in EN_MAP for key: {k}");
        }

        for k in &zh_keys {
            assert!(en_keys.contains(k), "key {k} missing from EN_MAP");
        }
        for k in &en_keys {
            assert!(zh_keys.contains(k), "key {k} missing from ZH_MAP");
        }

        assert_eq!(
            fmt("Target {0} on {1}", &["Antigravity", "7897"]),
            "Target Antigravity on 7897"
        );
    }
}
