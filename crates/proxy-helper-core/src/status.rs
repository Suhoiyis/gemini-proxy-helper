use crate::config;
use crate::models::{
    AppProbe, ArgoState, CheckItem, CheckLevel, PlatformKind, StatusReport, SystemProxyInfo,
    SystemProxyStatus, TargetId, TunState,
};
use crate::platform::PlatformAdapter;
use crate::probe;
use crate::profile::AppProfile;
use crate::proxy::{
    format_endpoint, hosts_equivalent, is_listening, proxy_url, read_tun_state_in_dir,
};
use crate::strings::{fmt, t, Lang};

pub fn detect_tun_state() -> TunState {
    for dir in config::clash_dirs() {
        let state = read_tun_state_in_dir(&dir);
        if state != TunState::Unknown {
            return state;
        }
    }
    TunState::Unknown
}

pub fn collect_status(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
    lang: Lang,
    host: &str,
    port: u16,
) -> StatusReport {
    let sys_proxy = adapter.read_system_proxy();
    let listening = is_listening(host, port);
    let tun_state = detect_tun_state();
    let argo = if profile.has_argo_switch {
        config::sys_prefs_file(profile.id)
            .map(|p| config::read_argo_state(&p))
            .unwrap_or_default()
    } else {
        ArgoState::default()
    };
    let global_env_dirty = adapter.read_global_proxy_env();
    let launch_state = config::read_launch_state(&config::launch_state_file(profile.id));
    let probe_res = probe::run_probe(adapter, profile, launch_state.as_ref(), host, port);

    build_report(
        adapter.platform_kind(),
        profile,
        lang,
        host,
        port,
        sys_proxy,
        listening,
        tun_state,
        argo,
        global_env_dirty,
        probe_res,
    )
}

fn push_item(items: &mut Vec<CheckItem>, lang: Lang, key: &str, detail: String, level: CheckLevel) {
    items.push(CheckItem {
        key: key.to_string(),
        label: t(lang, key).to_string(),
        detail,
        level,
    });
}

fn format_dirty_env_keys(dirty: &[(String, String)]) -> String {
    let mut keys: Vec<&str> = Vec::new();
    for (k, _) in dirty {
        if !keys.iter().any(|existing| existing.eq_ignore_ascii_case(k)) {
            keys.push(k.as_str());
        }
    }
    keys.join(", ")
}

#[allow(clippy::too_many_arguments)]
pub fn build_report(
    platform: PlatformKind,
    profile: &AppProfile,
    lang: Lang,
    host: &str,
    port: u16,
    sys_proxy: SystemProxyInfo,
    listening: bool,
    tun_state: TunState,
    argo: ArgoState,
    global_env_dirty: Vec<(String, String)>,
    probe: AppProbe,
) -> StatusReport {
    let endpoint = format_endpoint(host, port);
    let target_url = proxy_url(host, port);
    let mut items = Vec::with_capacity(8);
    let mut not_ready_count = 0usize;

    // 1. Proxy port listening
    if listening {
        push_item(
            &mut items,
            lang,
            "CheckPort",
            fmt(t(lang, "PortOk"), &[&endpoint]),
            CheckLevel::Ok,
        );
    } else {
        push_item(
            &mut items,
            lang,
            "CheckPort",
            fmt(t(lang, "PortFail"), &[&endpoint]),
            CheckLevel::Fail,
        );
        not_ready_count += 1;
    }

    // 2. System proxy
    let sys_proxy_ok;
    match sys_proxy.status {
        SystemProxyStatus::UnsupportedDesktop => {
            if platform == PlatformKind::Linux && profile.id == TargetId::Antigravity {
                push_item(
                    &mut items,
                    lang,
                    "CheckSysProxy",
                    t(lang, "SysProxyUnsupportedDesktop").to_string(),
                    CheckLevel::Info,
                );
                sys_proxy_ok = true;
            } else {
                push_item(
                    &mut items,
                    lang,
                    "CheckSysProxy",
                    t(lang, "SysProxyOff").to_string(),
                    CheckLevel::Fail,
                );
                sys_proxy_ok = false;
                not_ready_count += 1;
            }
        }
        SystemProxyStatus::Disabled => {
            push_item(
                &mut items,
                lang,
                "CheckSysProxy",
                t(lang, "SysProxyOff").to_string(),
                CheckLevel::Fail,
            );
            sys_proxy_ok = false;
            not_ready_count += 1;
        }
        SystemProxyStatus::Unparsable => {
            push_item(
                &mut items,
                lang,
                "CheckSysProxy",
                fmt(t(lang, "SysProxyBad"), &[&sys_proxy.raw]),
                CheckLevel::Fail,
            );
            sys_proxy_ok = false;
            not_ready_count += 1;
        }
        SystemProxyStatus::Enabled => {
            let sys_ep = format_endpoint(&sys_proxy.host, sys_proxy.port);
            if hosts_equivalent(&sys_proxy.host, host) && sys_proxy.port == port {
                push_item(
                    &mut items,
                    lang,
                    "CheckSysProxy",
                    fmt(t(lang, "SysProxyOk"), &[&sys_ep]),
                    CheckLevel::Ok,
                );
                sys_proxy_ok = true;
            } else {
                push_item(
                    &mut items,
                    lang,
                    "CheckSysProxy",
                    fmt(t(lang, "SysProxyMismatch"), &[&sys_ep, &endpoint]),
                    CheckLevel::Fail,
                );
                sys_proxy_ok = false;
                not_ready_count += 1;
            }
        }
    }

    // 3. TUN mode
    let tun_on = tun_state == TunState::On;
    match tun_state {
        TunState::On => push_item(
            &mut items,
            lang,
            "CheckTun",
            t(lang, "TunOn").to_string(),
            CheckLevel::Warn,
        ),
        TunState::Off => push_item(
            &mut items,
            lang,
            "CheckTun",
            t(lang, "TunOff").to_string(),
            CheckLevel::Ok,
        ),
        TunState::Unknown => push_item(
            &mut items,
            lang,
            "CheckTun",
            t(lang, "TunUnknown").to_string(),
            CheckLevel::Info,
        ),
    }

    // 4. Native Argo switch (only when profile.has_argo_switch == true)
    let argo_ok;
    if profile.has_argo_switch {
        if !argo.exists {
            push_item(
                &mut items,
                lang,
                "CheckArgo",
                t(lang, "ArgoMissing").to_string(),
                CheckLevel::Fail,
            );
            argo_ok = false;
            not_ready_count += 1;
        } else if !argo.valid {
            push_item(
                &mut items,
                lang,
                "CheckArgo",
                t(lang, "ArgoBad").to_string(),
                CheckLevel::Fail,
            );
            argo_ok = false;
            not_ready_count += 1;
        } else if !argo.enabled {
            push_item(
                &mut items,
                lang,
                "CheckArgo",
                t(lang, "ArgoOff").to_string(),
                CheckLevel::Fail,
            );
            argo_ok = false;
            not_ready_count += 1;
        } else {
            push_item(
                &mut items,
                lang,
                "CheckArgo",
                t(lang, "ArgoOk").to_string(),
                CheckLevel::Ok,
            );
            argo_ok = true;
        }
    } else {
        argo_ok = true;
    }

    // 5. Proxy env isolation
    let running = probe.process_count > 0;
    let verified_sidecar =
        probe.tcp_table_ok && probe.sidecar_established > 0 && probe.public_established == 0;
    let injected_ok = probe.launched_proxy_matches || verified_sidecar;
    let has_dirty_env = !global_env_dirty.is_empty();
    let dirty_keys = format_dirty_env_keys(&global_env_dirty);

    let env_ok;
    if platform == PlatformKind::Windows {
        if has_dirty_env {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                fmt(t(lang, "EnvDirtyGlobal"), &[&dirty_keys]),
                CheckLevel::Fail,
            );
            env_ok = false;
            not_ready_count += 1;
        } else if !running {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                t(lang, "EnvCleanIdle").to_string(),
                CheckLevel::Ok,
            );
            env_ok = true;
        } else if probe.launched_proxy_matches {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                fmt(t(lang, "EnvCleanInjected"), &[&probe.launched_proxy_url]),
                CheckLevel::Ok,
            );
            env_ok = true;
        } else if verified_sidecar {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                t(lang, "EnvCleanVerified").to_string(),
                CheckLevel::Ok,
            );
            env_ok = true;
        } else if probe.launched_by_helper
            && probe.launched_with_proxy
            && !probe.launched_proxy_url.is_empty()
        {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                fmt(
                    t(lang, "EnvProxyMismatch"),
                    &[&probe.launched_proxy_url, &target_url],
                ),
                CheckLevel::Fail,
            );
            env_ok = false;
            not_ready_count += 1;
        } else {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                t(lang, "EnvNotInjected").to_string(),
                CheckLevel::Fail,
            );
            env_ok = false;
            not_ready_count += 1;
        }
    } else if !running {
        if has_dirty_env {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                fmt(t(lang, "EnvInheritedIdle"), &[&dirty_keys]),
                CheckLevel::Warn,
            );
        } else {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                t(lang, "EnvCleanIdle").to_string(),
                CheckLevel::Ok,
            );
        }
        env_ok = true;
    } else if injected_ok {
        if has_dirty_env {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                fmt(t(lang, "EnvInheritedInjected"), &[&dirty_keys]),
                CheckLevel::Warn,
            );
        } else if probe.launched_proxy_matches {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                fmt(t(lang, "EnvCleanInjected"), &[&probe.launched_proxy_url]),
                CheckLevel::Ok,
            );
        } else {
            push_item(
                &mut items,
                lang,
                "CheckEnv",
                t(lang, "EnvCleanVerified").to_string(),
                CheckLevel::Ok,
            );
        }
        env_ok = true;
    } else if probe.launched_by_helper
        && probe.launched_with_proxy
        && !probe.launched_proxy_url.is_empty()
    {
        push_item(
            &mut items,
            lang,
            "CheckEnv",
            fmt(
                t(lang, "EnvProxyMismatch"),
                &[&probe.launched_proxy_url, &target_url],
            ),
            CheckLevel::Fail,
        );
        env_ok = false;
        not_ready_count += 1;
    } else {
        push_item(
            &mut items,
            lang,
            "CheckEnv",
            t(lang, "EnvNotInjected").to_string(),
            CheckLevel::Fail,
        );
        env_ok = false;
        not_ready_count += 1;
    }

    // 6. Target processes (Info)
    if !running {
        push_item(
            &mut items,
            lang,
            "CheckTarget",
            fmt(t(lang, "TargetNotRunning"), &[profile.display_name]),
            CheckLevel::Info,
        );
    } else if probe.has_sidecar {
        let count_s = probe.process_count.to_string();
        let sidecars = if probe.sidecar_process_names.is_empty() {
            "sidecar".to_string()
        } else {
            probe.sidecar_process_names.join(", ")
        };
        push_item(
            &mut items,
            lang,
            "CheckTarget",
            fmt(
                t(lang, "TargetRunningWithSidecar"),
                &[profile.display_name, &count_s, &sidecars],
            ),
            CheckLevel::Info,
        );
    } else {
        let count_s = probe.process_count.to_string();
        push_item(
            &mut items,
            lang,
            "CheckTarget",
            fmt(t(lang, "TargetRunning"), &[profile.display_name, &count_s]),
            CheckLevel::Info,
        );
    }

    // 7. Sidecar outbound
    let sidecar_ok;
    if !running {
        push_item(
            &mut items,
            lang,
            "CheckSidecar",
            t(lang, "SidecarNotRunning").to_string(),
            CheckLevel::Info,
        );
        sidecar_ok = true;
    } else if !probe.tcp_table_ok {
        push_item(
            &mut items,
            lang,
            "CheckSidecar",
            t(lang, "SidecarTableFail").to_string(),
            CheckLevel::Warn,
        );
        sidecar_ok = false;
        not_ready_count += 1;
    } else if probe.public_established > 0 {
        let leak_s = probe.public_established.to_string();
        push_item(
            &mut items,
            lang,
            "CheckSidecar",
            fmt(t(lang, "SidecarDirectLeak"), &[&leak_s]),
            CheckLevel::Fail,
        );
        sidecar_ok = false;
        not_ready_count += 1;
    } else if probe.sidecar_established > 0 {
        let conn_s = probe.sidecar_established.to_string();
        push_item(
            &mut items,
            lang,
            "CheckSidecar",
            fmt(t(lang, "SidecarConnected"), &[&conn_s]),
            CheckLevel::Ok,
        );
        sidecar_ok = true;
    } else {
        push_item(
            &mut items,
            lang,
            "CheckSidecar",
            t(lang, "SidecarNoLeak").to_string(),
            CheckLevel::Ok,
        );
        sidecar_ok = true;
    }

    // 8. UDP / WebRTC / QUIC activity (advisory)
    let mut udp_warning = false;
    if !running {
        push_item(
            &mut items,
            lang,
            "CheckUdp",
            t(lang, "UdpNotRunning").to_string(),
            CheckLevel::Info,
        );
    } else if !probe.udp_table_ok {
        push_item(
            &mut items,
            lang,
            "CheckUdp",
            t(lang, "UdpTableFail").to_string(),
            CheckLevel::Warn,
        );
    } else if probe.non_loopback_udp_count == 0 {
        push_item(
            &mut items,
            lang,
            "CheckUdp",
            t(lang, "UdpClean").to_string(),
            CheckLevel::Ok,
        );
    } else if tun_on {
        let udp_s = probe.non_loopback_udp_count.to_string();
        push_item(
            &mut items,
            lang,
            "CheckUdp",
            fmt(t(lang, "UdpTunCovered"), &[&udp_s]),
            CheckLevel::Info,
        );
    } else {
        let udp_s = probe.non_loopback_udp_count.to_string();
        push_item(
            &mut items,
            lang,
            "CheckUdp",
            fmt(t(lang, "UdpWarning"), &[&udp_s]),
            CheckLevel::Warn,
        );
        udp_warning = true;
    }

    let ready = !tun_on && listening && sys_proxy_ok && argo_ok && env_ok && sidecar_ok;

    StatusReport {
        target: profile.id,
        host: host.trim().to_string(),
        port,
        proxy_url: target_url,
        checked_at: config::format_hms_now(),
        ready,
        tun_on,
        udp_warning,
        not_ready_count,
        items,
        probe,
        sys_proxy,
        tun_state,
        port_listening: listening,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CheckLevel, TargetId};
    use crate::profile::profile_for;

    fn ready_argo() -> ArgoState {
        ArgoState {
            exists: true,
            valid: true,
            enabled: true,
        }
    }

    fn sys_on(port: u16) -> SystemProxyInfo {
        SystemProxyInfo::enabled(format!("127.0.0.1:{port}"), "127.0.0.1", port)
    }

    fn running_injected_probe() -> AppProbe {
        AppProbe {
            process_count: 3,
            has_sidecar: true,
            sidecar_process_names: vec!["GeminiConnector".to_string()],
            launched_by_helper: true,
            launched_with_proxy: true,
            launched_proxy_url: "http://127.0.0.1:7897".to_string(),
            launched_proxy_matches: true,
            tcp_table_ok: true,
            sidecar_established: 2,
            public_established: 0,
            udp_table_ok: true,
            non_loopback_udp_count: 0,
        }
    }

    #[test]
    fn test_status_matrix_gemini_windows() {
        let gem = profile_for(TargetId::Gemini);

        // 1. All Ok -> READY, 8 items
        let r_ok = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::Off,
            ready_argo(),
            vec![],
            running_injected_probe(),
        );
        assert!(r_ok.ready);
        assert!(!r_ok.tun_on);
        assert!(!r_ok.udp_warning);
        assert_eq!(r_ok.not_ready_count, 0);
        assert_eq!(r_ok.items.len(), 8);
        assert!(r_ok
            .items
            .iter()
            .any(|i| i.key == "CheckArgo" && i.level == CheckLevel::Ok));

        // 2. TUN on -> tun_on=true, ready=false
        let r_tun = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::On,
            ready_argo(),
            vec![],
            running_injected_probe(),
        );
        assert!(r_tun.tun_on);
        assert!(!r_tun.ready);

        // 3. Port not listening -> NOT READY
        let r_port = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            false,
            TunState::Off,
            ready_argo(),
            vec![],
            AppProbe::default(),
        );
        assert!(!r_port.ready);
        assert_eq!(r_port.not_ready_count, 1);

        // 4. Sys proxy mismatch -> NOT READY
        let r_sys = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7898),
            true,
            TunState::Off,
            ready_argo(),
            vec![],
            AppProbe::default(),
        );
        assert!(!r_sys.ready);
        assert_eq!(r_sys.not_ready_count, 1);

        // 5. Argo missing / off / invalid -> NOT READY
        for argo in [
            ArgoState {
                exists: false,
                valid: false,
                enabled: false,
            },
            ArgoState {
                exists: true,
                valid: false,
                enabled: false,
            },
            ArgoState {
                exists: true,
                valid: true,
                enabled: false,
            },
        ] {
            let r_argo = build_report(
                PlatformKind::Windows,
                gem,
                Lang::En,
                "127.0.0.1",
                7897,
                sys_on(7897),
                true,
                TunState::Off,
                argo,
                vec![],
                AppProbe::default(),
            );
            assert!(!r_argo.ready);
            assert!(r_argo
                .items
                .iter()
                .any(|i| i.key == "CheckArgo" && i.level == CheckLevel::Fail));
        }

        // 6. Windows global ALL_PROXY dirty -> Fail & blocks ready
        let r_env = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::Off,
            ready_argo(),
            vec![("ALL_PROXY".to_string(), "http://127.0.0.1:7897".to_string())],
            AppProbe::default(),
        );
        assert!(!r_env.ready);
        assert!(r_env
            .items
            .iter()
            .any(|i| i.key == "CheckEnv" && i.level == CheckLevel::Fail));

        // 7. Running uninjected -> Fail
        let mut uninjected = running_injected_probe();
        uninjected.launched_by_helper = false;
        uninjected.launched_with_proxy = false;
        uninjected.launched_proxy_matches = false;
        uninjected.sidecar_established = 0;
        let r_uninj = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::Off,
            ready_argo(),
            vec![],
            uninjected,
        );
        assert!(!r_uninj.ready);
        assert!(r_uninj
            .items
            .iter()
            .any(|i| i.key == "CheckEnv" && i.level == CheckLevel::Fail));

        // 8. Public direct TCP > 0 -> Fail
        let mut leak = running_injected_probe();
        leak.public_established = 2;
        let r_leak = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::Off,
            ready_argo(),
            vec![],
            leak,
        );
        assert!(!r_leak.ready);
        assert!(r_leak
            .items
            .iter()
            .any(|i| i.key == "CheckSidecar" && i.level == CheckLevel::Fail));

        // 9. TCP table failed -> Warn AND blocks ready
        let mut tcp_fail = running_injected_probe();
        tcp_fail.tcp_table_ok = false;
        let r_tcp = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::Off,
            ready_argo(),
            vec![],
            tcp_fail,
        );
        assert!(!r_tcp.ready);
        assert!(r_tcp
            .items
            .iter()
            .any(|i| i.key == "CheckSidecar" && i.level == CheckLevel::Warn));

        // 10. Non-loopback UDP > 0 with TUN off -> READY + udp_warning=true
        let mut udp_probe = running_injected_probe();
        udp_probe.non_loopback_udp_count = 3;
        let r_udp = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::Off,
            ready_argo(),
            vec![],
            udp_probe.clone(),
        );
        assert!(r_udp.ready);
        assert!(r_udp.udp_warning);
        assert!(r_udp
            .items
            .iter()
            .any(|i| i.key == "CheckUdp" && i.level == CheckLevel::Warn));

        // 11. UDP > 0 with TUN on -> Info + udp_warning=false
        let r_udp_tun = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::On,
            ready_argo(),
            vec![],
            udp_probe,
        );
        assert!(r_udp_tun.tun_on);
        assert!(!r_udp_tun.udp_warning);
        assert!(r_udp_tun
            .items
            .iter()
            .any(|i| i.key == "CheckUdp" && i.level == CheckLevel::Info));
    }

    #[test]
    fn test_status_matrix_antigravity_skips_argo() {
        let agy = profile_for(TargetId::Antigravity);
        let r = build_report(
            PlatformKind::Windows,
            agy,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::Off,
            ArgoState::default(),
            vec![],
            AppProbe::default(),
        );
        assert!(r.ready);
        assert_eq!(r.items.len(), 7);
        assert!(!r.items.iter().any(|i| i.key == "CheckArgo"));
    }

    #[test]
    fn test_status_matrix_linux_unsupported_desktop() {
        let agy = profile_for(TargetId::Antigravity);
        let r = build_report(
            PlatformKind::Linux,
            agy,
            Lang::En,
            "127.0.0.1",
            7897,
            SystemProxyInfo::unsupported_desktop(),
            true,
            TunState::Off,
            ArgoState::default(),
            vec![],
            AppProbe::default(),
        );
        assert!(r.ready);
        assert_eq!(r.not_ready_count, 0);
        assert!(r
            .items
            .iter()
            .any(|i| i.key == "CheckSysProxy" && i.level == CheckLevel::Info));
    }

    #[test]
    fn test_status_matrix_unix_inherited_env_non_blocking() {
        let agy = profile_for(TargetId::Antigravity);
        let inherited = vec![("http_proxy".to_string(), "http://127.0.0.1:7897".to_string())];

        // Idle + inherited env -> Warn, READY
        let r_idle = build_report(
            PlatformKind::MacOs,
            agy,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_on(7897),
            true,
            TunState::Off,
            ArgoState::default(),
            inherited.clone(),
            AppProbe::default(),
        );
        assert!(r_idle.ready);
        assert!(r_idle
            .items
            .iter()
            .any(|i| i.key == "CheckEnv" && i.level == CheckLevel::Warn));

        // Running + matched launch state + inherited env -> Warn, READY
        let r_matched = build_report(
            PlatformKind::Linux,
            agy,
            Lang::En,
            "127.0.0.1",
            7897,
            SystemProxyInfo::unsupported_desktop(),
            true,
            TunState::Off,
            ArgoState::default(),
            inherited.clone(),
            running_injected_probe(),
        );
        assert!(r_matched.ready);
        assert!(r_matched
            .items
            .iter()
            .any(|i| i.key == "CheckEnv" && i.level == CheckLevel::Warn));

        // Running + unmatched + inherited env -> Fail, NOT READY
        let mut unmatched = running_injected_probe();
        unmatched.launched_by_helper = false;
        unmatched.launched_with_proxy = false;
        unmatched.launched_proxy_matches = false;
        unmatched.sidecar_established = 0;
        let r_unmatched = build_report(
            PlatformKind::Linux,
            agy,
            Lang::En,
            "127.0.0.1",
            7897,
            SystemProxyInfo::unsupported_desktop(),
            true,
            TunState::Off,
            ArgoState::default(),
            inherited,
            unmatched,
        );
        assert!(!r_unmatched.ready);
        assert!(r_unmatched
            .items
            .iter()
            .any(|i| i.key == "CheckEnv" && i.level == CheckLevel::Fail));
    }
}
