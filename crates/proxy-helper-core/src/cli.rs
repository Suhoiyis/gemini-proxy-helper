use crate::config;
use crate::models::{CheckLevel, PlatformKind, Settings, StatusReport, TargetId, TunState};
use crate::ops::{self, LaunchOptions};
use crate::platform::{current_platform, PlatformAdapter, SystemPlatform};
use crate::profile::{default_target, profile_for, supported_targets};
use crate::proxy::{detect_port_from_inputs, format_endpoint, is_listening, is_valid_host};
use crate::status;
use crate::strings::{fmt, resolve_lang, source_label, t, Lang};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    Status,
    Apply,
    SyncPort,
    Launch,
    Rollback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    pub command: CliCommand,
    pub target: TargetId,
    pub target_explicit: bool,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub app_path: Option<String>,
    pub force_http1_override: Option<bool>,
    pub disable_quic_override: Option<bool>,
    pub lang: Option<String>,
    pub out_file: Option<String>,
}

fn set_command(slot: &mut Option<CliCommand>, cmd: CliCommand) -> Result<(), String> {
    if slot.is_some() {
        return Err("conflicting commands specified".to_string());
    }
    *slot = Some(cmd);
    Ok(())
}

fn next_flag_value<'a>(
    args: &'a [String],
    idx: &mut usize,
    inline_val: Option<&'a str>,
    flag: &str,
) -> Result<&'a str, String> {
    if let Some(v) = inline_val {
        return Ok(v);
    }
    if *idx + 1 >= args.len() {
        return Err(format!("missing value for {flag}"));
    }
    *idx += 1;
    Ok(args[*idx].as_str())
}

pub fn parse_args(args: &[String], platform: PlatformKind) -> Result<CliOptions, String> {
    if args.is_empty() {
        return Err("missing command; use --help for usage".to_string());
    }

    let mut command: Option<CliCommand> = None;
    let mut target: Option<TargetId> = None;
    let mut host: Option<String> = None;
    let mut port: Option<u16> = None;
    let mut app_path: Option<String> = None;
    let mut force_http1_override: Option<bool> = None;
    let mut disable_quic_override: Option<bool> = None;
    let mut lang: Option<String> = None;
    let mut out_file: Option<String> = None;

    let mut i = 0usize;
    while i < args.len() {
        let raw = args[i].as_str();
        let (flag_part, inline_val) = match raw.split_once('=') {
            Some((k, v)) if k.starts_with('-') => (k, Some(v)),
            _ => (raw, None),
        };
        let lower = flag_part.to_ascii_lowercase();

        match lower.as_str() {
            "--help" | "-h" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                set_command(&mut command, CliCommand::Help)?;
            }
            "--status" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                set_command(&mut command, CliCommand::Status)?;
            }
            "--apply" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                set_command(&mut command, CliCommand::Apply)?;
            }
            "--sync-port" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                set_command(&mut command, CliCommand::SyncPort)?;
            }
            "--launch" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                set_command(&mut command, CliCommand::Launch)?;
            }
            "--rollback" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                set_command(&mut command, CliCommand::Rollback)?;
            }
            "--target" => {
                let v = next_flag_value(args, &mut i, inline_val, "--target")?;
                let parsed = TargetId::from_str_id(v)
                    .ok_or_else(|| format!("unknown target: {v} (expected gemini or antigravity)"))?;
                if !supported_targets(platform).contains(&parsed) {
                    return Err(format!(
                        "target '{}' is not supported on {}",
                        parsed.as_str(),
                        platform.as_str()
                    ));
                }
                target = Some(parsed);
            }
            "--port" => {
                let v = next_flag_value(args, &mut i, inline_val, "--port")?;
                let p: u16 = v
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid port: {v} (expected 1-65535)"))?;
                if p == 0 {
                    return Err("invalid port: 0 (expected 1-65535)".to_string());
                }
                port = Some(p);
            }
            "--host" => {
                let v = next_flag_value(args, &mut i, inline_val, "--host")?;
                if !is_valid_host(v) {
                    return Err(format!("invalid host: {v}"));
                }
                host = Some(v.trim().to_string());
            }
            "--app-path" => {
                let v = next_flag_value(args, &mut i, inline_val, "--app-path")?;
                let trimmed = v.trim();
                if trimmed.is_empty() {
                    return Err("empty value for --app-path".to_string());
                }
                app_path = Some(trimmed.to_string());
            }
            "--http1" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                if force_http1_override == Some(false) {
                    return Err("conflicting flags: --http1 and --no-http1".to_string());
                }
                force_http1_override = Some(true);
            }
            "--no-http1" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                if force_http1_override == Some(true) {
                    return Err("conflicting flags: --http1 and --no-http1".to_string());
                }
                force_http1_override = Some(false);
            }
            "--disable-quic" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                if disable_quic_override == Some(false) {
                    return Err("conflicting flags: --disable-quic and --allow-quic".to_string());
                }
                disable_quic_override = Some(true);
            }
            "--allow-quic" => {
                if inline_val.is_some() {
                    return Err(format!("unexpected value for {flag_part}"));
                }
                if disable_quic_override == Some(true) {
                    return Err("conflicting flags: --disable-quic and --allow-quic".to_string());
                }
                disable_quic_override = Some(false);
            }
            "--lang" => {
                let v = next_flag_value(args, &mut i, inline_val, "--lang")?;
                let norm = v.trim().to_ascii_lowercase();
                if norm != "auto" && norm != "zh" && norm != "en" {
                    return Err(format!("invalid language: {v} (expected auto, zh, or en)"));
                }
                lang = Some(norm);
            }
            "--out" => {
                let v = next_flag_value(args, &mut i, inline_val, "--out")?;
                let trimmed = v.trim();
                if trimmed.is_empty() {
                    return Err("empty value for --out".to_string());
                }
                out_file = Some(trimmed.to_string());
            }
            _ => {
                return Err(format!("unknown option: {raw}"));
            }
        }
        i += 1;
    }

    let Some(cmd) = command else {
        return Err(
            "missing command; specify --status, --apply, --sync-port, --launch, --rollback, or --help"
                .to_string(),
        );
    };

    let target_explicit = target.is_some();
    let resolved_target = target.unwrap_or_else(|| default_target(platform));

    Ok(CliOptions {
        command: cmd,
        target: resolved_target,
        target_explicit,
        host,
        port,
        app_path,
        force_http1_override,
        disable_quic_override,
        lang,
        out_file,
    })
}

pub fn build_launch_options(
    opts: &CliOptions,
    settings: &Settings,
    inject_proxy: bool,
) -> LaunchOptions {
    let app_path_override = opts.app_path.clone().or_else(|| {
        let saved = settings.custom_app_paths.get(opts.target).trim();
        if saved.is_empty() {
            None
        } else {
            Some(saved.to_string())
        }
    });

    LaunchOptions {
        force_http1: opts
            .force_http1_override
            .unwrap_or(settings.antigravity_force_http1),
        disable_quic: opts
            .disable_quic_override
            .unwrap_or(settings.antigravity_disable_quic),
        app_path_override,
        inject_proxy,
    }
}

fn level_tag(level: CheckLevel) -> &'static str {
    match level {
        CheckLevel::Ok => "[ OK ]",
        CheckLevel::Fail => "[FAIL]",
        CheckLevel::Warn => "[WARN]",
        CheckLevel::Info => "[INFO]",
    }
}

pub fn format_status_report(report: &StatusReport, source: &str, lang: Lang) -> String {
    let mut lines = Vec::with_capacity(report.items.len() + 5);
    let target_name = profile_for(report.target).display_name;
    lines.push(fmt(
        t(lang, "CliTargetHeader"),
        &[target_name, &report.proxy_url],
    ));
    lines.push(fmt(
        t(lang, "CliSourceHeader"),
        &[source_label(lang, source)],
    ));
    lines.push(fmt(t(lang, "CliCheckedAtHeader"), &[&report.checked_at]));

    for item in &report.items {
        lines.push(format!(
            "  {} {}: {}",
            level_tag(item.level),
            item.label,
            item.detail
        ));
    }

    let overall_key = if report.tun_on {
        "CliOverallTun"
    } else if report.ready && report.udp_warning {
        "CliOverallReadyUdpWarn"
    } else if report.ready {
        "CliOverallReady"
    } else {
        "CliOverallNotReady"
    };
    lines.push(t(lang, overall_key).to_string());

    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn emit_output(text: &str, out_file: Option<&str>, lang: Lang) -> bool {
    let normalized = if text.ends_with('\n') {
        text.to_string()
    } else {
        format!("{text}\n")
    };

    print!("{normalized}");

    if let Some(path_str) = out_file {
        let path = Path::new(path_str);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                if let Err(e) = fs::create_dir_all(parent) {
                    eprintln!("{}", fmt(t(lang, "CliOutFailed"), &[&e.to_string()]));
                    return false;
                }
            }
        }
        if let Err(e) = fs::write(path, normalized.as_bytes()) {
            eprintln!("{}", fmt(t(lang, "CliOutFailed"), &[&e.to_string()]));
            return false;
        }
    }

    true
}

pub fn run_cli(args: &[String]) -> i32 {
    let platform = current_platform();
    let settings_path = config::settings_file();
    let legacy_path = config::legacy_windows_settings_file();
    let mut settings = config::load_settings(&settings_path, legacy_path.as_deref(), platform);

    let opts = match parse_args(args, platform) {
        Ok(o) => o,
        Err(msg) => {
            let lang = resolve_lang(&settings.language);
            eprintln!("Error: {msg}\n\n{}", t(lang, "CliUsage"));
            return 2;
        }
    };

    // --lang overrides output language for this invocation only (not persisted)
    let lang = resolve_lang(opts.lang.as_deref().unwrap_or(&settings.language));

    if opts.command == CliCommand::Help {
        let ok = emit_output(t(lang, "CliUsage"), opts.out_file.as_deref(), lang);
        return if ok { 0 } else { 1 };
    }

    let adapter = SystemPlatform;
    let profile = profile_for(opts.target);
    let sys_proxy = adapter.read_system_proxy();
    let clash_dir = config::clash_dirs().into_iter().find(|d| d.is_dir());
    let detected = detect_port_from_inputs(
        &settings,
        settings.loaded_from_file,
        &sys_proxy,
        clash_dir.as_deref(),
    );

    let host = opts.host.clone().unwrap_or(detected.host);
    let port = opts.port.unwrap_or(detected.port);
    let source = if opts.host.is_some() || opts.port.is_some() {
        "manual".to_string()
    } else {
        detected.source
    };

    match opts.command {
        CliCommand::Help => 0,
        CliCommand::Status => {
            let report = status::collect_status(&adapter, profile, lang, &host, port);
            let text = format_status_report(&report, &source, lang);
            let wrote = emit_output(&text, opts.out_file.as_deref(), lang);
            if wrote && report.ready && !report.tun_on {
                0
            } else {
                1
            }
        }
        CliCommand::Apply | CliCommand::SyncPort => {
            let mut lines = Vec::new();
            if !is_listening(&host, port) {
                let ep = format_endpoint(&host, port);
                lines.push(fmt(t(lang, "CliPortNotListening"), &[&ep]));
            }
            let res = ops::apply(
                &adapter,
                profile,
                &mut settings,
                &settings_path,
                lang,
                &host,
                port,
                true,
            );
            lines.push(res.message);
            let wrote = emit_output(&lines.join("\n"), opts.out_file.as_deref(), lang);
            if wrote && res.ok {
                0
            } else {
                1
            }
        }
        CliCommand::Rollback => {
            let res = ops::rollback(&adapter, profile, lang);
            let wrote = emit_output(&res.message, opts.out_file.as_deref(), lang);
            if wrote && res.ok {
                0
            } else {
                1
            }
        }
        CliCommand::Launch => {
            let listening = is_listening(&host, port);
            let tun_on = status::detect_tun_state() == TunState::On;
            let inject_proxy = listening && !tun_on;

            let mut lines = Vec::new();
            if tun_on {
                lines.push(fmt(t(lang, "CliLaunchDirectTun"), &[profile.display_name]));
            } else if !listening {
                let port_s = port.to_string();
                lines.push(fmt(
                    t(lang, "CliLaunchDirectNoProxy"),
                    &[&port_s, profile.display_name],
                ));
            } else if let Err(err_msg) = ops::auto_prepare_for_launch(&adapter, profile) {
                lines.push(fmt(t(lang, "MsgApplyFailed"), &[&err_msg]));
                let _ = emit_output(&lines.join("\n"), opts.out_file.as_deref(), lang);
                return 1;
            }

            let launch_opts = build_launch_options(&opts, &settings, inject_proxy);
            let res = ops::launch_target(&adapter, profile, lang, &host, port, &launch_opts);
            lines.push(res.message);
            let wrote = emit_output(&lines.join("\n"), opts.out_file.as_deref(), lang);
            if wrote && res.ok {
                0
            } else {
                1
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppProbe, ArgoState, SystemProxyInfo, TunState};
    use crate::profile::profile_for;
    use crate::status::build_report;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn test_parse_args_all_commands_and_flags() {
        let h = parse_args(&vec_s(&["--help"]), PlatformKind::Windows).unwrap();
        assert_eq!(h.command, CliCommand::Help);

        let h2 = parse_args(&vec_s(&["-h"]), PlatformKind::Linux).unwrap();
        assert_eq!(h2.command, CliCommand::Help);

        let st = parse_args(
            &vec_s(&[
                "--status",
                "--target",
                "antigravity",
                "--port",
                "7898",
                "--host",
                "127.0.0.1",
                "--lang",
                "zh",
                "--out",
                "report.txt",
            ]),
            PlatformKind::Windows,
        )
        .unwrap();
        assert_eq!(st.command, CliCommand::Status);
        assert_eq!(st.target, TargetId::Antigravity);
        assert!(st.target_explicit);
        assert_eq!(st.port, Some(7898));
        assert_eq!(st.host.as_deref(), Some("127.0.0.1"));
        assert_eq!(st.lang.as_deref(), Some("zh"));
        assert_eq!(st.out_file.as_deref(), Some("report.txt"));

        let ln = parse_args(
            &vec_s(&[
                "--launch",
                "--target=antigravity",
                "--app-path",
                "/opt/Antigravity/antigravity",
                "--no-http1",
                "--disable-quic",
                "--lang",
                "auto",
            ]),
            PlatformKind::Linux,
        )
        .unwrap();
        assert_eq!(ln.command, CliCommand::Launch);
        assert_eq!(ln.app_path.as_deref(), Some("/opt/Antigravity/antigravity"));
        assert_eq!(ln.force_http1_override, Some(false));
        assert_eq!(ln.disable_quic_override, Some(true));

        let ap = parse_args(
            &vec_s(&["--apply", "--http1", "--allow-quic"]),
            PlatformKind::MacOs,
        )
        .unwrap();
        assert_eq!(ap.command, CliCommand::Apply);
        assert_eq!(ap.force_http1_override, Some(true));
        assert_eq!(ap.disable_quic_override, Some(false));

        let sp = parse_args(&vec_s(&["--sync-port"]), PlatformKind::Windows).unwrap();
        assert_eq!(sp.command, CliCommand::SyncPort);

        let rb = parse_args(&vec_s(&["--rollback"]), PlatformKind::Windows).unwrap();
        assert_eq!(rb.command, CliCommand::Rollback);
    }

    #[test]
    fn test_parse_args_os_defaults_and_rejections() {
        let lin = parse_args(&vec_s(&["--status"]), PlatformKind::Linux).unwrap();
        assert_eq!(lin.target, TargetId::Antigravity);

        let win = parse_args(&vec_s(&["--status"]), PlatformKind::Windows).unwrap();
        assert_eq!(win.target, TargetId::Gemini);

        let mac = parse_args(&vec_s(&["--status"]), PlatformKind::MacOs).unwrap();
        assert_eq!(mac.target, TargetId::Gemini);

        // Linux rejects --target gemini
        assert!(parse_args(&vec_s(&["--status", "--target", "gemini"]), PlatformKind::Linux).is_err());

        for bad in [
            vec_s(&[]),
            vec_s(&["--status", "--apply"]),
            vec_s(&["--help", "--unknown"]),
            vec_s(&["--status", "--port", "0"]),
            vec_s(&["--status", "--port", "99999"]),
            vec_s(&["--status", "--port"]),
            vec_s(&["--status", "--host", "bad host"]),
            vec_s(&["--status", "--lang", "fr"]),
            vec_s(&["--launch", "--http1", "--no-http1"]),
            vec_s(&["--launch", "--disable-quic", "--allow-quic"]),
            vec_s(&["--port", "7897"]),
        ] {
            assert!(
                parse_args(&bad, PlatformKind::Windows).is_err(),
                "expected error for args: {bad:?}"
            );
        }
    }

    #[test]
    fn test_single_run_override_flags_do_not_mutate_settings() {
        let settings = Settings::default();
        assert!(settings.antigravity_force_http1);
        assert!(!settings.antigravity_disable_quic);

        let opts = parse_args(
            &vec_s(&[
                "--launch",
                "--target",
                "antigravity",
                "--no-http1",
                "--disable-quic",
                "--lang",
                "en",
            ]),
            PlatformKind::Windows,
        )
        .unwrap();

        let launch_opts = build_launch_options(&opts, &settings, true);
        assert!(!launch_opts.force_http1);
        assert!(launch_opts.disable_quic);
        assert!(launch_opts.inject_proxy);
        assert!(settings.antigravity_force_http1);
        assert!(!settings.antigravity_disable_quic);
        assert_eq!(settings.language, "auto");
    }

    #[test]
    fn test_format_status_report_tags_and_overall() {
        let gem = profile_for(TargetId::Gemini);
        let argo_ok = ArgoState {
            exists: true,
            valid: true,
            enabled: true,
        };
        let sys_ok = SystemProxyInfo::enabled("127.0.0.1:7897", "127.0.0.1", 7897);

        let r_ready = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_ok.clone(),
            true,
            TunState::Off,
            argo_ok,
            vec![],
            AppProbe::default(),
        );
        let out_ready = format_status_report(&r_ready, "system", Lang::En);
        assert!(out_ready.contains("[ OK ]"));
        assert!(out_ready.contains("[INFO]"));
        assert!(out_ready.contains("Overall: READY"));

        let mut udp_probe = AppProbe {
            process_count: 2,
            has_sidecar: true,
            launched_by_helper: true,
            launched_with_proxy: true,
            launched_proxy_url: "http://127.0.0.1:7897".to_string(),
            launched_proxy_matches: true,
            tcp_table_ok: true,
            sidecar_established: 1,
            public_established: 0,
            udp_table_ok: true,
            non_loopback_udp_count: 2,
            sidecar_process_names: vec!["GeminiConnector".to_string()],
        };
        let r_udp = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_ok.clone(),
            true,
            TunState::Off,
            argo_ok,
            vec![],
            udp_probe.clone(),
        );
        let out_udp = format_status_report(&r_udp, "system", Lang::En);
        assert!(out_udp.contains("[WARN]"));
        assert!(out_udp.contains("Overall: READY (UDP WARNING)"));

        let r_tun = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_ok.clone(),
            true,
            TunState::On,
            argo_ok,
            vec![],
            udp_probe.clone(),
        );
        assert!(format_status_report(&r_tun, "clash", Lang::En).contains("Overall: TUN ON"));

        udp_probe.public_established = 1;
        let r_fail = build_report(
            PlatformKind::Windows,
            gem,
            Lang::En,
            "127.0.0.1",
            7897,
            sys_ok,
            false,
            TunState::Off,
            argo_ok,
            vec![],
            udp_probe,
        );
        let out_fail = format_status_report(&r_fail, "default", Lang::En);
        assert!(out_fail.contains("[FAIL]"));
        assert!(out_fail.contains("Overall: NOT READY"));
    }
}
