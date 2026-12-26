use crate::models::{AppProbe, LaunchState, ProcessInfo, TcpConnectionInfo, UdpEndpointInfo};
use crate::platform::PlatformAdapter;
use crate::profile::{matches_process_name, matches_sidecar_name, AppProfile};
use crate::proxy::{proxy_url, proxy_urls_equivalent, DEFAULT_HOST};
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};

pub const TCP_STATE_SYN_SENT: u32 = 3;
pub const TCP_STATE_ESTABLISHED: u32 = 5;

/// Normalizes IPv4-mapped IPv6 addresses (`::ffff:a.b.c.d`) to their IPv4 form.
/// Must be called BEFORE loopback, non-public IP, target proxy, and UDP checks.
pub fn normalize_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(v6),
        },
        IpAddr::V4(v4) => IpAddr::V4(v4),
    }
}

pub fn is_non_public_ip(ip: IpAddr) -> bool {
    match normalize_ip(ip) {
        IpAddr::V4(v4) => {
            if v4.is_loopback()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
            {
                return true;
            }
            let o = v4.octets();
            o[0] == 0
                || o[0] == 10
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 169 && o[1] == 254)
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && o[1] == 168)
        }
        IpAddr::V6(v6) => {
            if v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() {
                return true;
            }
            let b = v6.octets();
            // fe80::/10 (link-local), fec0::/10 (deprecated site-local), fc00::/7 (ULA)
            (b[0] == 0xfe && (b[1] & 0xc0) == 0x80)
                || (b[0] == 0xfe && (b[1] & 0xc0) == 0xc0)
                || (b[0] & 0xfe) == 0xfc
        }
    }
}

pub fn resolve_target_addresses(target_host: &str) -> (HashSet<IpAddr>, bool) {
    let mut addrs = HashSet::new();
    let trimmed = target_host.trim();
    let host = if trimmed.is_empty() {
        DEFAULT_HOST
    } else if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    if host.eq_ignore_ascii_case("localhost") || host == "0.0.0.0" || host == "::" {
        addrs.insert(IpAddr::V4(Ipv4Addr::LOCALHOST));
        addrs.insert(IpAddr::V6(Ipv6Addr::LOCALHOST));
        return (addrs, true);
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        let norm = normalize_ip(ip);
        let is_loopback = norm.is_loopback() || norm.is_unspecified();
        if is_loopback {
            addrs.insert(IpAddr::V4(Ipv4Addr::LOCALHOST));
            addrs.insert(IpAddr::V6(Ipv6Addr::LOCALHOST));
        } else {
            addrs.insert(norm);
        }
        return (addrs, is_loopback);
    }

    let mut is_loopback = false;
    if let Ok(iter) = (host, 0u16).to_socket_addrs() {
        for sa in iter {
            let norm = normalize_ip(sa.ip());
            if norm.is_loopback() {
                is_loopback = true;
            }
            addrs.insert(norm);
        }
    }
    (addrs, is_loopback)
}

pub fn analyze_tcp_connections(
    conns: &[TcpConnectionInfo],
    target_pids: &HashSet<u32>,
    sidecar_pids: &HashSet<u32>,
    target_host: &str,
    target_port: u16,
    probe: &mut AppProbe,
) {
    let (target_addrs, target_is_loopback) = resolve_target_addresses(target_host);

    for c in conns {
        if !target_pids.contains(&c.pid) {
            continue;
        }
        if c.state != TCP_STATE_ESTABLISHED && c.state != TCP_STATE_SYN_SENT {
            continue;
        }

        let addr = normalize_ip(c.remote_addr);
        if addr.is_unspecified() {
            continue;
        }

        let is_target_proxy = c.remote_port == target_port
            && (target_addrs.contains(&addr) || (target_is_loopback && addr.is_loopback()));

        if sidecar_pids.contains(&c.pid) && c.state == TCP_STATE_ESTABLISHED && is_target_proxy {
            probe.sidecar_established += 1;
        } else if !is_target_proxy && !is_non_public_ip(addr) {
            probe.public_established += 1;
        }
    }
}

pub fn analyze_udp_endpoints(
    endpoints: &[UdpEndpointInfo],
    target_pids: &HashSet<u32>,
    probe: &mut AppProbe,
) {
    for ep in endpoints {
        if !target_pids.contains(&ep.pid) {
            continue;
        }
        let addr = normalize_ip(ep.local_addr);
        if !addr.is_loopback() {
            probe.non_loopback_udp_count += 1;
        }
    }
}

pub fn match_launch_state(
    state: Option<&LaunchState>,
    procs: &[ProcessInfo],
    target_host: &str,
    target_port: u16,
    probe: &mut AppProbe,
) {
    let Some(st) = state else {
        return;
    };
    if st.pid == 0 {
        return;
    }

    let Some(live) = procs.iter().find(|p| p.pid == st.pid) else {
        return;
    };

    if st.start_time_unix_ms > 0 {
        let Some(live_ms) = live.start_time_unix_ms else {
            return;
        };
        if (live_ms - st.start_time_unix_ms).abs() > 2_000 {
            return;
        }
    }

    probe.launched_by_helper = true;
    probe.launched_with_proxy = st.injected;
    probe.launched_proxy_url = st.proxy_url.clone();
    probe.launched_proxy_matches =
        st.injected && proxy_urls_equivalent(&st.proxy_url, &proxy_url(target_host, target_port));
}

pub fn run_probe(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
    launch_state: Option<&LaunchState>,
    target_host: &str,
    target_port: u16,
) -> AppProbe {
    let mut probe = AppProbe::default();
    let self_pid = std::process::id();

    let Ok(all_procs) = adapter.list_processes() else {
        return probe;
    };

    let mut target_pids = HashSet::new();
    let mut sidecar_pids = HashSet::new();
    let mut matched_procs = Vec::new();
    let mut seen_sidecar_names = HashSet::new();

    for p in all_procs {
        if p.pid == self_pid {
            continue;
        }
        if !matches_process_name(profile, &p.name) {
            continue;
        }
        target_pids.insert(p.pid);
        if matches_sidecar_name(profile, &p.name) {
            sidecar_pids.insert(p.pid);
            let clean_name = p
                .name
                .trim()
                .strip_suffix(".exe")
                .or_else(|| p.name.trim().strip_suffix(".EXE"))
                .unwrap_or(p.name.trim())
                .to_string();
            let lower = clean_name.to_ascii_lowercase();
            if seen_sidecar_names.insert(lower) {
                probe.sidecar_process_names.push(clean_name);
            }
        }
        matched_procs.push(p);
    }

    probe.process_count = target_pids.len();
    probe.has_sidecar = !sidecar_pids.is_empty();
    if target_pids.is_empty() {
        return probe;
    }

    match_launch_state(
        launch_state,
        &matched_procs,
        target_host,
        target_port,
        &mut probe,
    );

    match adapter.query_tcp_connections(&target_pids) {
        Ok(conns) => {
            analyze_tcp_connections(
                &conns,
                &target_pids,
                &sidecar_pids,
                target_host,
                target_port,
                &mut probe,
            );
            probe.tcp_table_ok = true;
        }
        Err(_) => {
            probe.tcp_table_ok = false;
        }
    }

    match adapter.query_udp_endpoints(&target_pids) {
        Ok(eps) => {
            analyze_udp_endpoints(&eps, &target_pids, &mut probe);
            probe.udp_table_ok = true;
        }
        Err(_) => {
            probe.udp_table_ok = false;
        }
    }

    probe
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn test_normalize_ip_and_non_public() {
        let mapped_loopback: IpAddr = "::ffff:127.0.0.1".parse().unwrap();
        assert_eq!(normalize_ip(mapped_loopback), IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert!(is_non_public_ip(mapped_loopback));

        let mapped_private: IpAddr = "::ffff:192.168.1.5".parse().unwrap();
        assert_eq!(
            normalize_ip(mapped_private),
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 5))
        );
        assert!(is_non_public_ip(mapped_private));

        let mapped_public: IpAddr = "::ffff:142.250.1.1".parse().unwrap();
        assert_eq!(
            normalize_ip(mapped_public),
            IpAddr::V4(Ipv4Addr::new(142, 250, 1, 1))
        );
        assert!(!is_non_public_ip(mapped_public));

        for non_pub in [
            "0.0.0.0",
            "10.0.0.1",
            "172.16.5.1",
            "192.168.0.1",
            "169.254.1.2",
            "127.0.0.1",
            "::",
            "::1",
            "fe80::1",
            "fc00::1",
            "fd12:3456::1",
        ] {
            let ip: IpAddr = non_pub.parse().unwrap();
            assert!(is_non_public_ip(ip), "expected non-public: {non_pub}");
        }

        for pub_ip in [
            "142.250.1.1",
            "8.8.8.8",
            "1.1.1.1",
            "2607:f8b0:4005:80b::200e",
        ] {
            let ip: IpAddr = pub_ip.parse().unwrap();
            assert!(!is_non_public_ip(ip), "expected public: {pub_ip}");
        }
    }

    #[test]
    fn test_analyze_tcp_and_udp_ipv4_mapped_ipv6() {
        // Review Focus #5
        let target_pids: HashSet<u32> = [100, 200].into_iter().collect();
        let sidecar_pids: HashSet<u32> = [200].into_iter().collect();

        let conns = vec![
            // Sidecar connected to proxy via IPv4-mapped IPv6
            TcpConnectionInfo {
                pid: 200,
                local_addr: IpAddr::V6(Ipv6Addr::LOCALHOST),
                local_port: 50001,
                remote_addr: "::ffff:127.0.0.1".parse().unwrap(),
                remote_port: 7897,
                state: TCP_STATE_ESTABLISHED,
            },
            // Main process direct public TCP leak (SYN_SENT)
            TcpConnectionInfo {
                pid: 100,
                local_addr: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
                local_port: 50002,
                remote_addr: "::ffff:142.250.1.1".parse().unwrap(),
                remote_port: 443,
                state: TCP_STATE_SYN_SENT,
            },
            // Unrelated PID ignored
            TcpConnectionInfo {
                pid: 999,
                local_addr: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
                local_port: 50003,
                remote_addr: "8.8.8.8".parse().unwrap(),
                remote_port: 443,
                state: TCP_STATE_ESTABLISHED,
            },
        ];

        let mut probe = AppProbe::default();
        analyze_tcp_connections(
            &conns,
            &target_pids,
            &sidecar_pids,
            "127.0.0.1",
            7897,
            &mut probe,
        );
        assert_eq!(probe.sidecar_established, 1);
        assert_eq!(probe.public_established, 1);

        let udp = vec![
            // IPv4-mapped loopback UDP must NOT count as non-loopback
            UdpEndpointInfo {
                pid: 200,
                local_addr: "::ffff:127.0.0.1".parse().unwrap(),
                local_port: 5353,
            },
            // IPv6 loopback must NOT count
            UdpEndpointInfo {
                pid: 200,
                local_addr: IpAddr::V6(Ipv6Addr::LOCALHOST),
                local_port: 5354,
            },
            // Wildcard UDP MUST count as non-loopback
            UdpEndpointInfo {
                pid: 200,
                local_addr: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
                local_port: 54000,
            },
            // Unrelated PID ignored
            UdpEndpointInfo {
                pid: 999,
                local_addr: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
                local_port: 54001,
            },
        ];

        analyze_udp_endpoints(&udp, &target_pids, &mut probe);
        assert_eq!(probe.non_loopback_udp_count, 1);
    }

    #[test]
    fn test_match_launch_state_normalized_url_and_clock_skew() {
        let state = LaunchState {
            pid: 555,
            start_time_unix_ms: 1_766_780_000_000,
            injected: true,
            proxy_url: "HTTP://LOCALHOST:7897/".to_string(),
            force_http1: true,
            disable_quic: false,
        };
        let procs = vec![ProcessInfo {
            pid: 555,
            name: "Antigravity".to_string(),
            start_time_unix_ms: Some(1_766_780_001_500),
            exe_path: None,
        }];
        let mut probe = AppProbe::default();
        match_launch_state(Some(&state), &procs, "127.0.0.1", 7897, &mut probe);
        assert!(probe.launched_by_helper);
        assert!(probe.launched_with_proxy);
        assert!(probe.launched_proxy_matches);

        // >2000ms skew rejected (PID reuse protection)
        let skewed_procs = vec![ProcessInfo {
            pid: 555,
            name: "Antigravity".to_string(),
            start_time_unix_ms: Some(1_766_780_005_000),
            exe_path: None,
        }];
        let mut probe_skew = AppProbe::default();
        match_launch_state(Some(&state), &skewed_procs, "127.0.0.1", 7897, &mut probe_skew);
        assert!(!probe_skew.launched_by_helper);
        assert!(!probe_skew.launched_proxy_matches);
    }
}
