use crate::models::{
    PlatformKind, ProcessInfo, SystemProxyInfo, TcpConnectionInfo, UdpEndpointInfo,
};
use crate::probe::{normalize_ip, TCP_STATE_ESTABLISHED, TCP_STATE_SYN_SENT};
use crate::profile::AppProfile;
use crate::proxy::{format_endpoint, is_valid_host, try_parse_proxy_server};
use std::collections::{HashMap, HashSet};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;

#[cfg(windows)]
pub mod windows;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(all(unix, not(target_os = "macos")))]
pub mod linux;

pub trait PlatformAdapter: Send + Sync {
    fn platform_kind(&self) -> PlatformKind;
    fn read_system_proxy(&self) -> SystemProxyInfo;
    fn read_global_proxy_env(&self) -> Vec<(String, String)>;
    fn clean_global_proxy_env(&self) -> io::Result<usize>;
    fn list_processes(&self) -> io::Result<Vec<ProcessInfo>>;
    fn query_tcp_connections(&self, pids: &HashSet<u32>) -> io::Result<Vec<TcpConnectionInfo>>;
    fn query_udp_endpoints(&self, pids: &HashSet<u32>) -> io::Result<Vec<UdpEndpointInfo>>;
    fn kill_process_and_wait(&self, pid: u32, timeout_ms: u64) -> io::Result<()>;
    fn spawn_detached(
        &self,
        exe: &Path,
        args: &[String],
        set_env: &[(String, String)],
        remove_env: &[&str],
    ) -> io::Result<ProcessInfo>;
    fn reconcile_launched_pid(
        &self,
        _profile: &AppProfile,
        spawned: ProcessInfo,
        _launch_started_ms: i64,
    ) -> ProcessInfo {
        spawned
    }
}

pub struct SystemPlatform;

pub fn current_platform() -> PlatformKind {
    #[cfg(windows)]
    {
        PlatformKind::Windows
    }
    #[cfg(target_os = "macos")]
    {
        PlatformKind::MacOs
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        PlatformKind::Linux
    }
}

pub fn is_env_key_managed(name: &str) -> bool {
    let k = name.trim();
    k.eq_ignore_ascii_case("HTTP_PROXY")
        || k.eq_ignore_ascii_case("HTTPS_PROXY")
        || k.eq_ignore_ascii_case("ALL_PROXY")
        || k.eq_ignore_ascii_case("NO_PROXY")
}

pub fn is_env_key_proxy_only(name: &str) -> bool {
    let k = name.trim();
    k.eq_ignore_ascii_case("HTTP_PROXY")
        || k.eq_ignore_ascii_case("HTTPS_PROXY")
        || k.eq_ignore_ascii_case("ALL_PROXY")
}

fn unquote_trimmed(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('\'') && t.ends_with('\''))
            || (t.starts_with('"') && t.ends_with('"')))
    {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

pub fn parse_scutil_proxy(output: &str) -> SystemProxyInfo {
    let mut map: HashMap<String, String> = HashMap::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }

    let http_enabled = map.get("HTTPEnable").map(String::as_str) == Some("1");
    let https_enabled = map.get("HTTPSEnable").map(String::as_str) == Some("1");

    if http_enabled {
        let host = map.get("HTTPProxy").map(|s| s.trim()).unwrap_or("");
        let port = map
            .get("HTTPPort")
            .and_then(|s| s.trim().parse::<u16>().ok())
            .unwrap_or(0);
        if is_valid_host(host) && port >= 1 {
            let raw = format_endpoint(host, port);
            return SystemProxyInfo::enabled(raw, host, port);
        }
    }

    if https_enabled {
        let host = map.get("HTTPSProxy").map(|s| s.trim()).unwrap_or("");
        let port = map
            .get("HTTPSPort")
            .and_then(|s| s.trim().parse::<u16>().ok())
            .unwrap_or(0);
        if is_valid_host(host) && port >= 1 {
            let raw = format_endpoint(host, port);
            return SystemProxyInfo::enabled(raw, host, port);
        }
    }

    if http_enabled || https_enabled {
        return SystemProxyInfo::unparsable("scutil --proxy");
    }

    SystemProxyInfo::disabled()
}

pub fn parse_gsettings_proxy(
    mode: &str,
    http_host: &str,
    http_port: &str,
    https_host: &str,
    https_port: &str,
) -> SystemProxyInfo {
    let mode_clean = unquote_trimmed(mode);
    if !mode_clean.eq_ignore_ascii_case("manual") {
        return SystemProxyInfo::disabled();
    }

    let h_host = unquote_trimmed(http_host).trim();
    let h_port = http_port.trim().parse::<u16>().unwrap_or(0);
    if is_valid_host(h_host) && h_port >= 1 {
        let raw = format_endpoint(h_host, h_port);
        return SystemProxyInfo::enabled(raw, h_host, h_port);
    }

    let s_host = unquote_trimmed(https_host).trim();
    let s_port = https_port.trim().parse::<u16>().unwrap_or(0);
    if is_valid_host(s_host) && s_port >= 1 {
        let raw = format_endpoint(s_host, s_port);
        return SystemProxyInfo::enabled(raw, s_host, s_port);
    }

    SystemProxyInfo::unparsable(format!("{h_host}:{h_port}"))
}

fn parse_kde_proxy_value(raw: &str) -> Option<(String, u16)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(parsed) = try_parse_proxy_server(trimmed) {
        return Some(parsed);
    }
    // KDE kioslaverc frequently writes "http://127.0.0.1 7897" or "127.0.0.1 7897"
    let mut parts = trimmed.split_whitespace();
    let first = parts.next()?;
    let second = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let port: u16 = second.parse().ok()?;
    if port == 0 {
        return None;
    }
    let joined = if first.ends_with('/') {
        format!("{}:{port}", first.trim_end_matches('/'))
    } else if first.contains("://") {
        format!("{first}:{port}")
    } else if first.contains(':') && !first.starts_with('[') {
        format!("[{first}]:{port}")
    } else {
        format!("{first}:{port}")
    };
    try_parse_proxy_server(&joined)
}

pub fn parse_kioslaverc_proxy(content: &str) -> SystemProxyInfo {
    let mut in_proxy_section = false;
    let mut has_sections = false;
    let mut proxy_type: Option<i32> = None;
    let mut http_proxy: Option<String> = None;
    let mut https_proxy: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            has_sections = true;
            let section = &trimmed[1..trimmed.len() - 1];
            in_proxy_section = section.trim().eq_ignore_ascii_case("Proxy Settings");
            continue;
        }
        if has_sections && !in_proxy_section {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key.eq_ignore_ascii_case("ProxyType") {
            proxy_type = val.parse::<i32>().ok();
        } else if key.eq_ignore_ascii_case("httpProxy") {
            http_proxy = Some(val.to_string());
        } else if key.eq_ignore_ascii_case("httpsProxy") {
            https_proxy = Some(val.to_string());
        }
    }

    if proxy_type != Some(1) {
        return SystemProxyInfo::disabled();
    }

    if let Some(raw) = http_proxy.as_deref() {
        if let Some((host, port)) = parse_kde_proxy_value(raw) {
            return SystemProxyInfo::enabled(raw, host, port);
        }
    }
    if let Some(raw) = https_proxy.as_deref() {
        if let Some((host, port)) = parse_kde_proxy_value(raw) {
            return SystemProxyInfo::enabled(raw, host, port);
        }
    }

    SystemProxyInfo::unparsable(
        http_proxy
            .or(https_proxy)
            .unwrap_or_else(|| "kioslaverc".to_string()),
    )
}

pub fn parse_proc_net_addr_v4(hex: &str) -> Option<(IpAddr, u16)> {
    let (ip_hex, port_hex) = hex.trim().split_once(':')?;
    if ip_hex.len() != 8 {
        return None;
    }
    let ip_word = u32::from_str_radix(ip_hex, 16).ok()?;
    let bytes = ip_word.to_le_bytes();
    let port = u16::from_str_radix(port_hex, 16).ok()?;
    Some((IpAddr::V4(Ipv4Addr::from(bytes)), port))
}

pub fn parse_proc_net_addr_v6(hex: &str) -> Option<(IpAddr, u16)> {
    let (ip_hex, port_hex) = hex.trim().split_once(':')?;
    if ip_hex.len() != 32 || !ip_hex.is_ascii() {
        return None;
    }
    let mut octets = [0u8; 16];
    for word_idx in 0..4 {
        let chunk = ip_hex.get(word_idx * 8..(word_idx + 1) * 8)?;
        let word = u32::from_str_radix(chunk, 16).ok()?;
        let le = word.to_le_bytes();
        octets[word_idx * 4..word_idx * 4 + 4].copy_from_slice(&le);
    }
    let port = u16::from_str_radix(port_hex, 16).ok()?;
    let ip = normalize_ip(IpAddr::V6(Ipv6Addr::from(octets)));
    Some((ip, port))
}

fn map_linux_tcp_state(hex_state: &str) -> u32 {
    match hex_state.trim().to_ascii_uppercase().as_str() {
        "01" => TCP_STATE_ESTABLISHED,
        "02" => TCP_STATE_SYN_SENT,
        _ => 0,
    }
}

pub fn parse_proc_net_tcp_table(
    content: &str,
    is_v6: bool,
    inode_to_pid: &HashMap<u64, u32>,
) -> Vec<TcpConnectionInfo> {
    let mut out = Vec::new();
    for line in content.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 || !cols[0].ends_with(':') {
            continue;
        }
        let Ok(inode) = cols[9].parse::<u64>() else {
            continue;
        };
        let Some(&pid) = inode_to_pid.get(&inode) else {
            continue;
        };
        let local = if is_v6 {
            parse_proc_net_addr_v6(cols[1])
        } else {
            parse_proc_net_addr_v4(cols[1])
        };
        let remote = if is_v6 {
            parse_proc_net_addr_v6(cols[2])
        } else {
            parse_proc_net_addr_v4(cols[2])
        };
        let (Some((local_addr, local_port)), Some((remote_addr, remote_port))) = (local, remote)
        else {
            continue;
        };
        out.push(TcpConnectionInfo {
            pid,
            local_addr,
            local_port,
            remote_addr,
            remote_port,
            state: map_linux_tcp_state(cols[3]),
        });
    }
    out
}

pub fn parse_proc_net_udp_table(
    content: &str,
    is_v6: bool,
    inode_to_pid: &HashMap<u64, u32>,
) -> Vec<UdpEndpointInfo> {
    let mut out = Vec::new();
    for line in content.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 || !cols[0].ends_with(':') {
            continue;
        }
        let Ok(inode) = cols[9].parse::<u64>() else {
            continue;
        };
        let Some(&pid) = inode_to_pid.get(&inode) else {
            continue;
        };
        let local = if is_v6 {
            parse_proc_net_addr_v6(cols[1])
        } else {
            parse_proc_net_addr_v4(cols[1])
        };
        let Some((local_addr, local_port)) = local else {
            continue;
        };
        out.push(UdpEndpointInfo {
            pid,
            local_addr,
            local_port,
        });
    }
    out
}

fn basename_from_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let clean = trimmed
        .strip_suffix(" (deleted)")
        .unwrap_or(trimmed)
        .trim();
    let name = clean.rsplit(['/', '\\']).next().unwrap_or(clean).trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

pub fn extract_linux_process_name(
    cmdline: Option<&[u8]>,
    exe_path: Option<&str>,
    comm: Option<&str>,
) -> Option<String> {
    // Priority 1: argv[0] from /proc/<pid>/cmdline (avoids 15-byte comm truncation)
    if let Some(bytes) = cmdline {
        let argv0 = bytes.split(|&b| b == 0).next().unwrap_or(&[]);
        if !argv0.is_empty() {
            let s = String::from_utf8_lossy(argv0);
            if let Some(name) = basename_from_path(&s) {
                return Some(name);
            }
        }
    }

    // Priority 2: /proc/<pid>/exe symlink target
    if let Some(exe) = exe_path {
        if let Some(name) = basename_from_path(exe) {
            return Some(name);
        }
    }

    // Priority 3: /proc/<pid>/comm fallback (kernel-truncated to 15 bytes)
    if let Some(c) = comm {
        let trimmed = c.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    None
}

pub fn parse_proc_stat_starttime(stat: &str) -> Option<u64> {
    // Process name in field 2 is wrapped in (...) and may contain spaces or nested parens.
    let close_paren = stat.rfind(')')?;
    let after = stat.get(close_paren + 1..)?.trim();
    let fields: Vec<&str> = after.split_whitespace().collect();
    // Field 3 (state) is index 0; field 22 (starttime) is index 19.
    fields.get(19)?.parse::<u64>().ok()
}

fn parse_lsof_endpoint(raw: &str) -> Option<(IpAddr, u16)> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let (host_str, port_str) = if let Some(rest) = s.strip_prefix('[') {
        let close = rest.find(']')?;
        let host = &rest[..close];
        let after = &rest[close + 1..];
        let port = after.strip_prefix(':')?;
        (host, port)
    } else {
        let colon = s.rfind(':')?;
        (&s[..colon], &s[colon + 1..])
    };

    let port_trimmed = port_str.trim();
    let port: u16 = if port_trimmed == "*" {
        0
    } else {
        port_trimmed.parse().ok()?
    };
    let addr = if host_str == "*" {
        IpAddr::V4(Ipv4Addr::UNSPECIFIED)
    } else {
        let host_no_zone = host_str.split('%').next().unwrap_or(host_str);
        normalize_ip(host_no_zone.parse::<IpAddr>().ok()?)
    };
    Some((addr, port))
}

pub fn parse_lsof_network_output(
    output: &str,
) -> (Vec<TcpConnectionInfo>, Vec<UdpEndpointInfo>) {
    let mut tcps = Vec::new();
    let mut udps = Vec::new();

    let mut current_pid: Option<u32> = None;
    let mut proto: Option<String> = None;
    let mut name: Option<String> = None;
    let mut tcp_state: u32 = 0;

    let flush = |pid: Option<u32>,
                 proto: &mut Option<String>,
                 name: &mut Option<String>,
                 tcp_state: &mut u32,
                 tcps: &mut Vec<TcpConnectionInfo>,
                 udps: &mut Vec<UdpEndpointInfo>| {
        let (Some(pid), Some(p), Some(n)) = (pid, proto.take(), name.take()) else {
            *proto = None;
            *name = None;
            *tcp_state = 0;
            return;
        };
        let state = *tcp_state;
        *tcp_state = 0;

        if p.eq_ignore_ascii_case("TCP") {
            if let Some((local_s, remote_s)) = n.split_once("->") {
                if let (Some((la, lp)), Some((ra, rp))) =
                    (parse_lsof_endpoint(local_s), parse_lsof_endpoint(remote_s))
                {
                    tcps.push(TcpConnectionInfo {
                        pid,
                        local_addr: la,
                        local_port: lp,
                        remote_addr: ra,
                        remote_port: rp,
                        state,
                    });
                }
            }
        } else if p.eq_ignore_ascii_case("UDP") {
            let local_s = n.split_once("->").map(|(l, _)| l).unwrap_or(&n);
            if let Some((la, lp)) = parse_lsof_endpoint(local_s) {
                udps.push(UdpEndpointInfo {
                    pid,
                    local_addr: la,
                    local_port: lp,
                });
            }
        }
    };

    for line in output.lines() {
        let Some(first) = line.chars().next() else {
            continue;
        };
        let rest = &line[first.len_utf8()..];
        match first {
            'p' => {
                flush(
                    current_pid,
                    &mut proto,
                    &mut name,
                    &mut tcp_state,
                    &mut tcps,
                    &mut udps,
                );
                current_pid = rest.trim().parse::<u32>().ok();
            }
            'f' => {
                flush(
                    current_pid,
                    &mut proto,
                    &mut name,
                    &mut tcp_state,
                    &mut tcps,
                    &mut udps,
                );
            }
            'P' => {
                if proto.is_some() || name.is_some() {
                    flush(
                        current_pid,
                        &mut proto,
                        &mut name,
                        &mut tcp_state,
                        &mut tcps,
                        &mut udps,
                    );
                }
                proto = Some(rest.trim().to_string());
            }
            'n' => {
                name = Some(rest.trim().to_string());
            }
            'T' => {
                if let Some(st) = rest.strip_prefix("ST=") {
                    tcp_state = match st.trim() {
                        "ESTABLISHED" => TCP_STATE_ESTABLISHED,
                        "SYN_SENT" => TCP_STATE_SYN_SENT,
                        _ => 0,
                    };
                }
            }
            _ => {}
        }
    }

    flush(
        current_pid,
        &mut proto,
        &mut name,
        &mut tcp_state,
        &mut tcps,
        &mut udps,
    );

    (tcps, udps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SystemProxyStatus;
    use crate::probe::{TCP_STATE_ESTABLISHED, TCP_STATE_SYN_SENT};
    use std::net::Ipv4Addr;

    #[test]
    fn test_parse_scutil_proxy() {
        let http_on = "<dictionary> {\n  HTTPEnable : 1\n  HTTPPort : 7897\n  HTTPProxy : 127.0.0.1\n}\n";
        let info = parse_scutil_proxy(http_on);
        assert_eq!(info.status, SystemProxyStatus::Enabled);
        assert_eq!(info.host, "127.0.0.1");
        assert_eq!(info.port, 7897);

        let https_fallback = "<dictionary> {\n  HTTPEnable : 0\n  HTTPSEnable : 1\n  HTTPSPort : 7898\n  HTTPSProxy : 127.0.0.1\n}\n";
        let info2 = parse_scutil_proxy(https_fallback);
        assert_eq!(info2.status, SystemProxyStatus::Enabled);
        assert_eq!(info2.port, 7898);

        let off = "<dictionary> {\n  HTTPEnable : 0\n  HTTPSEnable : 0\n}\n";
        assert_eq!(parse_scutil_proxy(off).status, SystemProxyStatus::Disabled);
    }

    #[test]
    fn test_parse_gsettings_proxy_requires_manual_mode() {
        assert_eq!(
            parse_gsettings_proxy("'none'", "'127.0.0.1'", "7897", "'127.0.0.1'", "7897").status,
            SystemProxyStatus::Disabled
        );
        assert_eq!(
            parse_gsettings_proxy("'auto'", "'127.0.0.1'", "7897", "", "0").status,
            SystemProxyStatus::Disabled
        );

        let manual = parse_gsettings_proxy("'manual'", "'127.0.0.1'", "7897", "", "0");
        assert_eq!(manual.status, SystemProxyStatus::Enabled);
        assert_eq!(manual.host, "127.0.0.1");
        assert_eq!(manual.port, 7897);

        let manual_https = parse_gsettings_proxy("'manual'", "''", "0", "'127.0.0.1'", "7898");
        assert_eq!(manual_https.status, SystemProxyStatus::Enabled);
        assert_eq!(manual_https.port, 7898);
    }

    #[test]
    fn test_parse_kioslaverc_proxy() {
        let kde_space = "[Proxy Settings]\nProxyType=1\nhttpProxy=http://127.0.0.1 7897\n";
        let info = parse_kioslaverc_proxy(kde_space);
        assert_eq!(info.status, SystemProxyStatus::Enabled);
        assert_eq!(info.host, "127.0.0.1");
        assert_eq!(info.port, 7897);

        let kde_colon = "[Proxy Settings]\nProxyType=1\nhttpProxy=127.0.0.1:7898\n";
        let info2 = parse_kioslaverc_proxy(kde_colon);
        assert_eq!(info2.status, SystemProxyStatus::Enabled);
        assert_eq!(info2.port, 7898);

        let kde_off = "[Proxy Settings]\nProxyType=0\nhttpProxy=http://127.0.0.1 7897\n";
        assert_eq!(
            parse_kioslaverc_proxy(kde_off).status,
            SystemProxyStatus::Disabled
        );
    }

    #[test]
    fn test_parse_proc_net_tcp_and_tcp6_little_endian() {
        // Review Focus #5
        assert_eq!(
            parse_proc_net_addr_v4("0100007F:1ED9"),
            Some((IpAddr::V4(Ipv4Addr::LOCALHOST), 7897))
        );
        assert_eq!(
            parse_proc_net_addr_v6("0000000000000000FFFF00000100007F:1ED9"),
            Some((IpAddr::V4(Ipv4Addr::LOCALHOST), 7897))
        );

        let mut inodes = HashMap::new();
        inodes.insert(12345u64, 4242u32);
        inodes.insert(12346u64, 4242u32);
        inodes.insert(12347u64, 4242u32);

        let tcp6 = concat!(
            "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n",
            "   0: 0000000000000000FFFF00000100007F:C350 0000000000000000FFFF00000100007F:1ED9 01 00000000:00000000 00:00000000 00000000  1000        0 12345 1 00000000\n",
            "   1: 0000000000000000FFFF00000100007F:C351 0000000000000000FFFF00000101FA8E:01BB 02 00000000:00000000 00:00000000 00000000  1000        0 12346 1 00000000\n",
            "   2: 0000000000000000FFFF00000100007F:C352 0000000000000000FFFF00000101FA8E:01BB 05 00000000:00000000 00:00000000 00000000  1000        0 12347 1 00000000\n"
        );
        let parsed = parse_proc_net_tcp_table(tcp6, true, &inodes);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].pid, 4242);
        assert_eq!(parsed[0].remote_addr, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(parsed[0].remote_port, 7897);
        assert_eq!(parsed[0].state, TCP_STATE_ESTABLISHED);
        assert_eq!(parsed[1].state, TCP_STATE_SYN_SENT);
        assert_eq!(parsed[1].remote_port, 443);
        // Linux st=05 is FIN_WAIT2, must NOT be misclassified as Windows TCP_STATE_ESTABLISHED (5)
        assert_eq!(parsed[2].state, 0);

        let udp6 = concat!(
            "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n",
            "   0: 0000000000000000FFFF00000100007F:14E9 00000000000000000000000000000000:0000 07 00000000:00000000 00:00000000 00000000  1000        0 12345 2 00000000\n"
        );
        let parsed_udp = parse_proc_net_udp_table(udp6, true, &inodes);
        assert_eq!(parsed_udp.len(), 1);
        assert_eq!(parsed_udp[0].local_addr, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(parsed_udp[0].local_port, 5353);
    }

    #[test]
    fn test_linux_process_name_prefers_cmdline_and_exe_over_comm() {
        // Review Focus #3
        assert_eq!(
            extract_linux_process_name(
                Some(b"/opt/Antigravity/resources/bin/agy-desktop-helper\0--flag\0"),
                Some("/opt/Antigravity/resources/bin/agy-desktop-helper"),
                Some("agy-desktop-hel")
            ),
            Some("agy-desktop-helper".to_string())
        );
        assert_eq!(
            extract_linux_process_name(
                None,
                Some("/usr/share/antigravity/resources/bin/language_server_linux_x64 (deleted)"),
                Some("language_server")
            ),
            Some("language_server_linux_x64".to_string())
        );
        assert_eq!(
            extract_linux_process_name(None, None, Some("Antigravity\n")),
            Some("Antigravity".to_string())
        );
        assert_eq!(extract_linux_process_name(None, None, None), None);

        // /proc/<pid>/stat with spaces and nested parens in comm
        let stat = "12345 (My (App) Worker) S 1 12345 12345 0 -1 4194304 100 0 0 0 10 5 0 0 20 0 4 0 987654 1000 50";
        assert_eq!(parse_proc_stat_starttime(stat), Some(987654));
    }

    #[test]
    fn test_parse_lsof_network_output() {
        // Review Focus #5
        let output = concat!(
            "p700\n",
            "f12\n",
            "PTCP\n",
            "n127.0.0.1:52000->[::ffff:127.0.0.1]:7897\n",
            "TST=ESTABLISHED\n",
            "f13\n",
            "PTCP\n",
            "n192.168.1.5:52001->142.250.1.1:443\n",
            "TST=SYN_SENT\n",
            "f14\n",
            "PUDP\n",
            "n[::ffff:127.0.0.1]:5353\n",
            "f15\n",
            "PUDP\n",
            "n*:54000\n",
            "f16\n",
            "PUDP\n",
            "n*:*\n",
            "f17\n",
            "PUDP\n",
            "n[fe80::1%en0]:5353\n"
        );
        let (tcps, udps) = parse_lsof_network_output(output);
        assert_eq!(tcps.len(), 2);
        assert_eq!(tcps[0].pid, 700);
        assert_eq!(tcps[0].remote_addr, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(tcps[0].remote_port, 7897);
        assert_eq!(tcps[0].state, TCP_STATE_ESTABLISHED);
        assert_eq!(tcps[1].remote_port, 443);
        assert_eq!(tcps[1].state, TCP_STATE_SYN_SENT);

        assert_eq!(udps.len(), 4);
        assert_eq!(udps[0].local_addr, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(udps[0].local_port, 5353);
        assert_eq!(udps[1].local_addr, IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        assert_eq!(udps[1].local_port, 54000);
        assert_eq!(udps[2].local_addr, IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        assert_eq!(udps[2].local_port, 0);
        assert_eq!(udps[3].local_addr, "fe80::1".parse::<IpAddr>().unwrap());
        assert_eq!(udps[3].local_port, 5353);
    }

    #[test]
    fn test_windows_env_key_matching_case_insensitive() {
        for key in [
            "HTTP_PROXY",
            "http_proxy",
            "HTTPS_PROXY",
            "All_Proxy",
            "no_proxy",
            "NO_PROXY",
        ] {
            assert!(is_env_key_managed(key), "expected managed: {key}");
        }
        assert!(is_env_key_proxy_only("All_Proxy"));
        assert!(!is_env_key_proxy_only("NO_PROXY"));
        assert!(!is_env_key_managed("AGENT_BROWSER_PROXY"));
        assert!(!is_env_key_managed("PATH"));
    }

    #[cfg(windows)]
    #[test]
    fn test_windows_live_tcp_udp_smoke() {
        let sys = SystemPlatform;
        let all = HashSet::new();
        assert!(sys.query_tcp_connections(&all).is_ok());
        assert!(sys.query_udp_endpoints(&all).is_ok());
        let procs = sys.list_processes().unwrap();
        assert!(!procs.is_empty());
    }
}
