use crate::models::{PortDetection, Settings, SystemProxyInfo, TunState};
use std::fs;
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

pub const NO_PROXY_DEFAULT: &str = "localhost,127.0.0.1,::1";
pub const NO_PROXY_BYPASS_CHROMIUM: &str = "localhost;127.0.0.1;::1";
pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 7897;

fn unwrap_brackets(s: &str) -> &str {
    let trimmed = s.trim();
    if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    }
}

pub fn is_valid_host(host: &str) -> bool {
    let h = unwrap_brackets(host);
    if h.is_empty() {
        return false;
    }
    for c in h.chars() {
        if c.is_whitespace() || c.is_control() {
            return false;
        }
        if matches!(c, '/' | '\\' | '@' | '?' | '#' | ';' | '[' | ']') {
            return false;
        }
    }
    if h.contains(':') {
        return h.parse::<IpAddr>().is_ok();
    }
    true
}

pub fn normalize_host(host: &str) -> String {
    let raw = host.trim();
    if raw.is_empty() {
        return DEFAULT_HOST.to_string();
    }
    let h = unwrap_brackets(raw).trim().to_ascii_lowercase();
    if h.is_empty() || h == "localhost" {
        return DEFAULT_HOST.to_string();
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        let normalized = match ip {
            IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
                Some(v4) => IpAddr::V4(v4),
                None => IpAddr::V6(v6),
            },
            IpAddr::V4(v4) => IpAddr::V4(v4),
        };
        return normalized.to_string();
    }
    h
}

pub fn hosts_equivalent(a: &str, b: &str) -> bool {
    normalize_host(a).eq_ignore_ascii_case(&normalize_host(b))
}

pub fn format_endpoint(host: &str, port: u16) -> String {
    let raw = host.trim();
    let h = if raw.is_empty() {
        DEFAULT_HOST
    } else {
        unwrap_brackets(raw)
    };
    if h.contains(':') {
        format!("[{h}]:{port}")
    } else {
        format!("{h}:{port}")
    }
}

pub fn proxy_url(host: &str, port: u16) -> String {
    format!("http://{}", format_endpoint(host, port))
}

fn parse_host_port(authority: &str) -> Option<(String, u16)> {
    let s = authority.trim();
    if s.is_empty() {
        return None;
    }

    let (host_part, port_part) = if let Some(rest) = s.strip_prefix('[') {
        let close = rest.find(']')?;
        let host = &rest[..close];
        let after = &rest[close + 1..];
        let port_str = after.strip_prefix(':')?;
        (host, port_str)
    } else {
        let colon = s.rfind(':')?;
        let host = &s[..colon];
        let port_str = &s[colon + 1..];
        // Reject unbracketed IPv6 like ::1:7897
        if host.contains(':') {
            return None;
        }
        (host, port_str)
    };

    if !is_valid_host(host_part) {
        return None;
    }

    let port: u16 = port_part.trim().parse().ok()?;
    if port == 0 {
        return None;
    }

    Some((host_part.trim().to_string(), port))
}

pub fn normalize_proxy_url(url: &str) -> Option<(String, String, u16)> {
    let s = url.trim().trim_matches('"').trim();
    if s.is_empty() {
        return None;
    }

    let (scheme, rest) = if let Some((sc, after)) = s.split_once("://") {
        let sc_lower = sc.trim().to_ascii_lowercase();
        if sc_lower.is_empty()
            || !sc_lower
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return None;
        }
        (sc_lower, after)
    } else {
        ("http".to_string(), s)
    };

    let authority = match rest.split_once('/') {
        Some((auth, path)) => {
            if !path.is_empty() {
                return None;
            }
            auth
        }
        None => rest,
    };

    let (host, port) = parse_host_port(authority)?;
    Some((scheme, normalize_host(&host), port))
}

pub fn proxy_urls_equivalent(a: &str, b: &str) -> bool {
    match (normalize_proxy_url(a), normalize_proxy_url(b)) {
        (Some(na), Some(nb)) => na == nb,
        _ => false,
    }
}

pub fn normalize_chromium_proxy_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed
        .get(..10)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("socks5h://"))
    {
        format!("socks5://{}", &trimmed[10..])
    } else {
        trimmed.to_string()
    }
}

fn parse_single_http_proxy_entry(raw: &str) -> Option<(String, u16)> {
    let s = raw.trim().trim_matches('"').trim();
    if s.is_empty() {
        return None;
    }

    let rest = if let Some((scheme, after)) = s.split_once("://") {
        let sc = scheme.trim().to_ascii_lowercase();
        if sc != "http" && sc != "https" {
            return None;
        }
        after
    } else {
        s
    };

    let authority = match rest.split_once('/') {
        Some((auth, path)) => {
            if !path.is_empty() {
                return None;
            }
            auth
        }
        None => rest,
    };

    parse_host_port(authority)
}

pub fn try_parse_proxy_server(raw: &str) -> Option<(String, u16)> {
    let s = raw.trim().trim_matches('"').trim();
    if s.is_empty() {
        return None;
    }

    if s.contains('=') {
        let mut http_entry: Option<&str> = None;
        let mut https_entry: Option<&str> = None;

        for part in s.split(';') {
            let Some((k, v)) = part.split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if val.is_empty() {
                continue;
            }
            if key == "http" && http_entry.is_none() {
                http_entry = Some(val);
            } else if key == "https" && https_entry.is_none() {
                https_entry = Some(val);
            }
        }

        if let Some(entry) = http_entry {
            if let Some(parsed) = parse_single_http_proxy_entry(entry) {
                return Some(parsed);
            }
        }
        if let Some(entry) = https_entry {
            if let Some(parsed) = parse_single_http_proxy_entry(entry) {
                return Some(parsed);
            }
        }
        return None;
    }

    parse_single_http_proxy_entry(s)
}

fn strip_yaml_comment_and_quotes(val: &str) -> String {
    let mut in_single = false;
    let mut in_double = false;
    let mut cut_idx = val.len();

    for (idx, ch) in val.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double => {
                cut_idx = idx;
                break;
            }
            _ => {}
        }
    }

    let before_comment = val[..cut_idx].trim();
    let unquoted = if (before_comment.starts_with('"') && before_comment.ends_with('"')
        || before_comment.starts_with('\'') && before_comment.ends_with('\''))
        && before_comment.len() >= 2
    {
        &before_comment[1..before_comment.len() - 1]
    } else {
        before_comment
    };

    unquoted.trim().to_string()
}

pub fn parse_clash_mixed_port(content: &str) -> Option<u16> {
    for line in content.lines() {
        let clean = line.trim_start_matches('\u{FEFF}');
        if clean.trim().is_empty() || clean.trim_start().starts_with('#') {
            continue;
        }
        if let Some(rest) = clean.strip_prefix("mixed-port:") {
            let val = strip_yaml_comment_and_quotes(rest);
            if let Ok(port) = val.parse::<u16>() {
                if port >= 1 {
                    return Some(port);
                }
            }
        }
    }
    None
}

pub fn parse_clash_mixed_port_file(path: &Path) -> Option<u16> {
    let content = fs::read_to_string(path).ok()?;
    parse_clash_mixed_port(&content)
}

pub fn parse_verge_tun_state(content: &str) -> TunState {
    for line in content.lines() {
        let clean = line.trim_start_matches('\u{FEFF}');
        if clean.trim().is_empty() || clean.trim_start().starts_with('#') {
            continue;
        }
        if let Some(rest) = clean.strip_prefix("enable_tun_mode:") {
            let v = strip_yaml_comment_and_quotes(rest).to_ascii_lowercase();
            if v == "true" {
                return TunState::On;
            }
            if v == "false" {
                return TunState::Off;
            }
        }
    }
    TunState::Unknown
}

pub fn parse_runtime_tun_state(content: &str) -> TunState {
    let mut in_tun = false;
    for line in content.lines() {
        let clean = line.trim_start_matches('\u{FEFF}');
        if clean.trim().is_empty() {
            continue;
        }
        let trimmed = clean.trim_start();
        if trimmed.starts_with('#') {
            continue;
        }

        let first_char = clean.chars().next().unwrap_or(' ');
        if !first_char.is_whitespace() {
            if let Some(rest) = clean.strip_prefix("tun:") {
                in_tun = strip_yaml_comment_and_quotes(rest).is_empty();
            } else {
                in_tun = false;
            }
            continue;
        }

        if in_tun {
            if let Some(rest) = trimmed.strip_prefix("enable:") {
                let v = strip_yaml_comment_and_quotes(rest).to_ascii_lowercase();
                if v == "true" {
                    return TunState::On;
                }
                if v == "false" {
                    return TunState::Off;
                }
            }
        }
    }
    TunState::Unknown
}

pub fn read_tun_state_in_dir(clash_dir: &Path) -> TunState {
    let verge = clash_dir.join("verge.yaml");
    if let Ok(content) = fs::read_to_string(&verge) {
        let state = parse_verge_tun_state(&content);
        if state != TunState::Unknown {
            return state;
        }
    }

    for filename in ["clash-verge.yaml", "config.yaml"] {
        let p = clash_dir.join(filename);
        if let Ok(content) = fs::read_to_string(&p) {
            let state = parse_runtime_tun_state(&content);
            if state != TunState::Unknown {
                return state;
            }
        }
    }

    TunState::Unknown
}

pub fn detect_port_from_inputs(
    settings: &Settings,
    settings_loaded: bool,
    sys_proxy: &SystemProxyInfo,
    clash_dir: Option<&Path>,
) -> PortDetection {
    if sys_proxy.has_endpoint() {
        return PortDetection {
            host: sys_proxy.host.clone(),
            port: sys_proxy.port,
            source: "system".to_string(),
        };
    }

    if let Some(dir) = clash_dir {
        for filename in ["config.yaml", "clash-verge.yaml", "clash-verge-manual.yaml"] {
            if let Some(port) = parse_clash_mixed_port_file(&dir.join(filename)) {
                return PortDetection {
                    host: DEFAULT_HOST.to_string(),
                    port,
                    source: "clash".to_string(),
                };
            }
        }
    }

    if settings_loaded && settings.port >= 1 {
        let host = if is_valid_host(&settings.host) {
            settings.host.trim().to_string()
        } else {
            DEFAULT_HOST.to_string()
        };
        return PortDetection {
            host,
            port: settings.port,
            source: "saved".to_string(),
        };
    }

    PortDetection {
        host: DEFAULT_HOST.to_string(),
        port: DEFAULT_PORT,
        source: "default".to_string(),
    }
}

pub fn is_listening(host: &str, port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let raw = host.trim();
    let unwrapped = if raw.is_empty() {
        DEFAULT_HOST
    } else {
        unwrap_brackets(raw)
    };
    let probe = match unwrapped {
        "0.0.0.0" => "127.0.0.1",
        "::" => "::1",
        other => other,
    };

    let timeout = Duration::from_millis(300);

    if let Ok(ip) = probe.parse::<IpAddr>() {
        let addr = SocketAddr::new(ip, port);
        return TcpStream::connect_timeout(&addr, timeout).is_ok();
    }

    let Ok(addrs) = (probe, port).to_socket_addrs() else {
        return false;
    };
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::net::TcpListener;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "gaph-test-{prefix}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_try_parse_proxy_server() {
        assert_eq!(
            try_parse_proxy_server("127.0.0.1:7897"),
            Some(("127.0.0.1".to_string(), 7897))
        );
        assert_eq!(
            try_parse_proxy_server("http://127.0.0.1:8080/"),
            Some(("127.0.0.1".to_string(), 8080))
        );
        assert_eq!(
            try_parse_proxy_server("[::1]:7897"),
            Some(("::1".to_string(), 7897))
        );
        assert_eq!(
            try_parse_proxy_server(
                "http=127.0.0.1:7897;https=127.0.0.1:7898;socks=127.0.0.1:1080"
            ),
            Some(("127.0.0.1".to_string(), 7897))
        );
        assert_eq!(
            try_parse_proxy_server("https=127.0.0.1:7898;socks=127.0.0.1:1080"),
            Some(("127.0.0.1".to_string(), 7898))
        );
        assert_eq!(try_parse_proxy_server("socks=127.0.0.1:1080"), None);
        assert_eq!(try_parse_proxy_server("socks5://127.0.0.1:1080"), None);
        assert_eq!(try_parse_proxy_server("socks4://127.0.0.1:1080"), None);
        assert_eq!(try_parse_proxy_server("127.0.0.1:0"), None);
        assert_eq!(try_parse_proxy_server("127.0.0.1:65536"), None);
        assert_eq!(try_parse_proxy_server("127.0.0.1:abc"), None);
        assert_eq!(try_parse_proxy_server("bad host:7897"), None);
        assert_eq!(try_parse_proxy_server("user@127.0.0.1:7897"), None);
        assert_eq!(try_parse_proxy_server(""), None);
    }

    #[test]
    fn test_host_and_proxy_url_equivalence() {
        assert!(is_valid_host("127.0.0.1"));
        assert!(is_valid_host("localhost"));
        assert!(is_valid_host("[::1]"));
        assert!(is_valid_host("::1"));
        assert!(!is_valid_host(""));
        assert!(!is_valid_host("127.0.0.1/path"));
        assert!(!is_valid_host("not:an:ipv6"));

        assert!(hosts_equivalent("localhost", "127.0.0.1"));
        assert!(hosts_equivalent("[::1]", "::1"));
        assert!(hosts_equivalent("::ffff:127.0.0.1", "127.0.0.1"));
        assert!(!hosts_equivalent("127.0.0.1", "127.0.0.2"));

        assert_eq!(format_endpoint("127.0.0.1", 7897), "127.0.0.1:7897");
        assert_eq!(format_endpoint("::1", 7897), "[::1]:7897");
        assert_eq!(format_endpoint("[::1]", 7897), "[::1]:7897");
        assert_eq!(proxy_url("127.0.0.1", 7897), "http://127.0.0.1:7897");

        assert!(proxy_urls_equivalent(
            "HTTP://LOCALHOST:7897/",
            "http://127.0.0.1:7897"
        ));
        assert!(proxy_urls_equivalent(
            "http://[::1]:7897",
            "HTTP://[::1]:7897/"
        ));
        assert!(!proxy_urls_equivalent(
            "http://127.0.0.1:7897",
            "http://127.0.0.1:7898"
        ));

        assert_eq!(
            normalize_chromium_proxy_url("socks5h://127.0.0.1:7897"),
            "socks5://127.0.0.1:7897"
        );
        assert_eq!(
            normalize_chromium_proxy_url("SOCKS5H://127.0.0.1:7897"),
            "socks5://127.0.0.1:7897"
        );
        assert_eq!(
            normalize_chromium_proxy_url("http://127.0.0.1:7897"),
            "http://127.0.0.1:7897"
        );
        // Multi-byte UTF-8 input must never panic on byte-index slicing
        assert_eq!(
            normalize_chromium_proxy_url("中文中文代理:7897"),
            "中文中文代理:7897"
        );
    }

    #[test]
    fn test_parse_clash_mixed_port_and_tun_state() {
        let yaml_bom = "\u{FEFF}# comment\nmixed-port: \"7899\" # inline comment\n";
        assert_eq!(parse_clash_mixed_port(yaml_bom), Some(7899));
        assert_eq!(parse_clash_mixed_port("  mixed-port: 7899\n"), None);
        assert_eq!(parse_clash_mixed_port("mixed-port: 0\n"), None);

        assert_eq!(
            parse_verge_tun_state("\u{FEFF}enable_tun_mode: true # comment\n"),
            TunState::On
        );
        assert_eq!(
            parse_verge_tun_state("enable_tun_mode: 'false'\n"),
            TunState::Off
        );
        assert_eq!(parse_verge_tun_state("other_key: true\n"), TunState::Unknown);

        let runtime_on = "dns:\n  enable: false\ntun:\n  enable: true # active\n";
        assert_eq!(parse_runtime_tun_state(runtime_on), TunState::On);

        let runtime_only_dns = "dns:\n  enable: true\n";
        assert_eq!(parse_runtime_tun_state(runtime_only_dns), TunState::Unknown);

        let dir = make_temp_dir("tun");
        fs::write(dir.join("clash-verge.yaml"), "tun:\n  enable: true\n").unwrap();
        assert_eq!(read_tun_state_in_dir(&dir), TunState::On);

        // verge.yaml takes precedence over clash-verge.yaml
        fs::write(dir.join("verge.yaml"), "enable_tun_mode: false\n").unwrap();
        assert_eq!(read_tun_state_in_dir(&dir), TunState::Off);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_detect_port_precedence() {
        let dir = make_temp_dir("detect");
        fs::write(dir.join("clash-verge-manual.yaml"), "mixed-port: 7899\n").unwrap();

        let mut settings = Settings::default();
        settings.host = "127.0.0.1".to_string();
        settings.port = 7900;

        let sys_on = SystemProxyInfo::enabled("127.0.0.1:7898", "127.0.0.1", 7898);
        let sys_off = SystemProxyInfo::disabled();

        // 1. system proxy wins
        let d1 = detect_port_from_inputs(&settings, true, &sys_on, Some(&dir));
        assert_eq!(d1.source, "system");
        assert_eq!(d1.port, 7898);

        // 2. clash mixed-port wins when sys proxy off
        let d2 = detect_port_from_inputs(&settings, true, &sys_off, Some(&dir));
        assert_eq!(d2.source, "clash");
        assert_eq!(d2.port, 7899);

        // 3. saved settings wins when no clash dir
        let d3 = detect_port_from_inputs(&settings, true, &sys_off, None);
        assert_eq!(d3.source, "saved");
        assert_eq!(d3.port, 7900);

        // 4. default wins when settings not loaded
        let d4 = detect_port_from_inputs(&settings, false, &sys_off, None);
        assert_eq!(d4.source, "default");
        assert_eq!(d4.port, 7897);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_is_listening_ipv4_ipv6() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(is_listening("127.0.0.1", port));
        assert!(is_listening("0.0.0.0", port));
        drop(listener);
        assert!(!is_listening("127.0.0.1", port));
        assert!(!is_listening("127.0.0.1", 0));

        if let Ok(v6_listener) = TcpListener::bind("[::1]:0") {
            let v6_port = v6_listener.local_addr().unwrap().port();
            assert!(is_listening("::1", v6_port));
            assert!(is_listening("[::1]", v6_port));
            assert!(is_listening("::", v6_port));
            drop(v6_listener);
            assert!(!is_listening("::1", v6_port));
        }
    }
}
