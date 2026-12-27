use proxy_helper_core::config;
use proxy_helper_core::models::{
    AppProbe, CheckItem, CheckLevel, OpResult, PlatformKind, PortDetection, Settings,
    StatusReport, TargetId,
};
use proxy_helper_core::ops::{self, LaunchOptions};
use proxy_helper_core::platform::{current_platform, PlatformAdapter, SystemPlatform};
use proxy_helper_core::profile::{profile_for, supported_targets};
use proxy_helper_core::proxy::{detect_port_from_inputs, is_valid_host, DEFAULT_HOST, DEFAULT_PORT};
use proxy_helper_core::status;
use proxy_helper_core::strings::{fmt, resolve_lang, t};
use serde::Serialize;
use std::sync::mpsc;
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Clone, Serialize)]
pub struct TargetPathsDto {
    pub gemini: Option<String>,
    pub antigravity: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BootstrapStateDto {
    pub version: String,
    pub platform: PlatformKind,
    pub available_targets: Vec<TargetId>,
    pub settings: Settings,
    pub data_dir: String,
    pub target_paths: TargetPathsDto,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckItemDto {
    pub key: String,
    pub name: String,
    pub detail: String,
    pub level: CheckLevel,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbeDto {
    pub running: bool,
    pub process_count: usize,
    pub non_loopback_udp_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusReportDto {
    pub target: TargetId,
    pub host: String,
    pub port: u16,
    pub target_url: String,
    pub checked_at: String,
    pub listening: bool,
    pub tun_on: bool,
    pub ready: bool,
    pub udp_warning: bool,
    pub not_ready_count: usize,
    pub probe: ProbeDto,
    pub items: Vec<CheckItemDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusBundleDto {
    pub report: StatusReportDto,
    pub target_running: bool,
    pub resolved_exe_path: Option<String>,
}

impl From<CheckItem> for CheckItemDto {
    fn from(item: CheckItem) -> Self {
        Self {
            key: item.key,
            name: item.label,
            detail: item.detail,
            level: item.level,
        }
    }
}

impl From<AppProbe> for ProbeDto {
    fn from(p: AppProbe) -> Self {
        Self {
            running: p.process_count > 0,
            process_count: p.process_count,
            non_loopback_udp_count: p.non_loopback_udp_count,
        }
    }
}

impl From<StatusReport> for StatusReportDto {
    fn from(r: StatusReport) -> Self {
        Self {
            target: r.target,
            host: r.host,
            port: r.port,
            target_url: r.proxy_url,
            checked_at: r.checked_at,
            listening: r.port_listening,
            tun_on: r.tun_on,
            ready: r.ready,
            udp_warning: r.udp_warning,
            not_ready_count: r.not_ready_count,
            probe: ProbeDto::from(r.probe),
            items: r.items.into_iter().map(CheckItemDto::from).collect(),
        }
    }
}

fn load_current_settings(platform: PlatformKind) -> Settings {
    let settings_path = config::settings_file();
    let legacy_path = config::legacy_windows_settings_file();
    config::load_settings(&settings_path, legacy_path.as_deref(), platform)
}

fn resolve_exe_for(target: TargetId, platform: PlatformKind, settings: &Settings) -> Option<String> {
    if !supported_targets(platform).contains(&target) {
        return None;
    }
    let profile = profile_for(target);
    let custom = settings.custom_app_paths.get(target);
    let custom_opt = if custom.trim().is_empty() {
        None
    } else {
        Some(custom)
    };
    ops::find_target_exe(profile, platform, custom_opt)
        .map(|p| p.to_string_lossy().into_owned())
}

fn ensure_supported_target(target: TargetId, platform: PlatformKind) -> Result<(), String> {
    if supported_targets(platform).contains(&target) {
        Ok(())
    } else {
        Err(format!(
            "target '{}' is not supported on {}",
            target.as_str(),
            platform.as_str()
        ))
    }
}

#[tauri::command]
pub async fn get_bootstrap_state() -> Result<BootstrapStateDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let platform = current_platform();
        let settings = load_current_settings(platform);
        let available_targets = supported_targets(platform);
        let target_paths = TargetPathsDto {
            gemini: resolve_exe_for(TargetId::Gemini, platform, &settings),
            antigravity: resolve_exe_for(TargetId::Antigravity, platform, &settings),
        };
        BootstrapStateDto {
            version: env!("CARGO_PKG_VERSION").to_string(),
            platform,
            available_targets,
            settings,
            data_dir: config::data_dir().to_string_lossy().into_owned(),
            target_paths,
        }
    })
    .await
    .map_err(|e| format!("bootstrap task failed: {e}"))
}

#[tauri::command]
pub async fn detect_port(target: TargetId) -> Result<PortDetection, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let platform = current_platform();
        ensure_supported_target(target, platform)?;
        let settings = load_current_settings(platform);
        let adapter = SystemPlatform;
        let sys_proxy = adapter.read_system_proxy();
        let clash_dir = config::clash_dirs().into_iter().find(|d| d.is_dir());
        Ok(detect_port_from_inputs(
            &settings,
            settings.loaded_from_file,
            &sys_proxy,
            clash_dir.as_deref(),
        ))
    })
    .await
    .map_err(|e| format!("detect_port task failed: {e}"))?
}

#[tauri::command]
pub async fn collect_status(
    target: TargetId,
    host: String,
    port: u16,
) -> Result<StatusBundleDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let platform = current_platform();
        ensure_supported_target(target, platform)?;
        let settings = load_current_settings(platform);
        let lang = resolve_lang(&settings.language);
        let profile = profile_for(target);
        let adapter = SystemPlatform;

        let report = status::collect_status(&adapter, profile, lang, &host, port);
        let target_running = report.probe.process_count > 0;
        let resolved_exe_path = resolve_exe_for(target, platform, &settings);

        Ok(StatusBundleDto {
            report: StatusReportDto::from(report),
            target_running,
            resolved_exe_path,
        })
    })
    .await
    .map_err(|e| format!("collect_status task failed: {e}"))?
}

#[tauri::command]
pub async fn apply_config(
    target: TargetId,
    host: String,
    port: u16,
) -> Result<OpResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let platform = current_platform();
        ensure_supported_target(target, platform)?;
        let mut settings = load_current_settings(platform);
        let lang = resolve_lang(&settings.language);
        let profile = profile_for(target);
        let adapter = SystemPlatform;
        let settings_path = config::settings_file();

        Ok(ops::apply(
            &adapter,
            profile,
            &mut settings,
            &settings_path,
            lang,
            &host,
            port,
            true,
        ))
    })
    .await
    .map_err(|e| format!("apply_config task failed: {e}"))?
}

#[tauri::command]
pub async fn rollback_config(target: TargetId) -> Result<OpResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let platform = current_platform();
        ensure_supported_target(target, platform)?;
        let settings = load_current_settings(platform);
        let lang = resolve_lang(&settings.language);
        let profile = profile_for(target);
        let adapter = SystemPlatform;

        Ok(ops::rollback(&adapter, profile, lang))
    })
    .await
    .map_err(|e| format!("rollback_config task failed: {e}"))?
}

#[tauri::command]
pub async fn launch_target(
    target: TargetId,
    host: String,
    port: u16,
    inject_proxy: bool,
    force_http1: bool,
    disable_quic: bool,
) -> Result<OpResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let platform = current_platform();
        ensure_supported_target(target, platform)?;
        let mut settings = load_current_settings(platform);
        let lang = resolve_lang(&settings.language);
        let profile = profile_for(target);
        let adapter = SystemPlatform;

        if inject_proxy {
            if let Err(err_msg) = ops::auto_prepare_for_launch(&adapter, profile) {
                return Ok(OpResult::failure(fmt(
                    t(lang, "MsgApplyFailed"),
                    &[&err_msg],
                )));
            }
            if is_valid_host(&host) && port > 0 {
                settings.host = host.trim().to_string();
                settings.port = port;
                settings.selected_target = target;
                settings.antigravity_force_http1 = force_http1;
                settings.antigravity_disable_quic = disable_quic;
                if let Err(err) = config::save_settings(&config::settings_file(), &settings) {
                    config::log_line(&format!("save_settings during launch failed: {err}"));
                }
            }
        }

        let custom = settings.custom_app_paths.get(target).trim();
        let app_path_override = if custom.is_empty() {
            None
        } else {
            Some(custom.to_string())
        };

        let opts = LaunchOptions {
            force_http1,
            disable_quic,
            app_path_override,
            inject_proxy,
        };

        Ok(ops::launch_target(
            &adapter, profile, lang, &host, port, &opts,
        ))
    })
    .await
    .map_err(|e| format!("launch_target task failed: {e}"))?
}

#[tauri::command]
pub async fn save_settings(mut settings: Settings) -> Result<Settings, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let platform = current_platform();
        if is_valid_host(&settings.host) {
            settings.host = settings.host.trim().to_string();
        } else {
            settings.host = DEFAULT_HOST.to_string();
        }
        if settings.port == 0 {
            settings.port = DEFAULT_PORT;
        }
        settings.auto_refresh_seconds =
            config::normalize_auto_refresh_seconds(settings.auto_refresh_seconds);
        let lang_norm = settings.language.trim().to_ascii_lowercase();
        settings.language = match lang_norm.as_str() {
            "zh" | "en" | "auto" => lang_norm,
            _ => "auto".to_string(),
        };
        if platform == PlatformKind::Linux {
            settings.selected_target = TargetId::Antigravity;
        }
        let path = config::settings_file();
        config::save_settings(&path, &settings).map_err(|e| e.to_string())?;
        settings.loaded_from_file = true;
        Ok(settings)
    })
    .await
    .map_err(|e| format!("save_settings task failed: {e}"))?
}

#[tauri::command]
pub async fn pick_executable_path(
    app: tauri::AppHandle,
    target: TargetId,
) -> Result<Option<String>, String> {
    let platform = current_platform();
    ensure_supported_target(target, platform)?;
    let display = profile_for(target).display_name;

    let mut builder = app.dialog().file().set_title(format!("Select {display}"));
    #[cfg(windows)]
    {
        builder = builder.add_filter("Executable", &["exe"]);
    }
    #[cfg(target_os = "macos")]
    {
        builder = builder.add_filter("Application", &["app"]);
    }

    let (tx, rx) = mpsc::sync_channel::<Option<String>>(1);
    builder.pick_file(move |picked| {
        let path_str = picked.and_then(|fp| fp.into_path().ok()).map(|p| {
            p.to_string_lossy().into_owned()
        });
        let _ = tx.send(path_str);
    });

    tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(None))
        .await
        .map_err(|e| format!("pick_executable_path failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proxy_helper_core::models::{ArgoState, SystemProxyInfo, TunState};
    use proxy_helper_core::status::build_report;
    use proxy_helper_core::strings::Lang;

    #[test]
    fn test_status_report_dto_matches_ui_schema() {
        let agy = profile_for(TargetId::Antigravity);
        let probe = AppProbe {
            process_count: 2,
            has_sidecar: true,
            sidecar_process_names: vec!["language_server".to_string()],
            launched_by_helper: true,
            launched_with_proxy: true,
            launched_proxy_url: "http://127.0.0.1:7897".to_string(),
            launched_proxy_matches: true,
            tcp_table_ok: true,
            sidecar_established: 1,
            public_established: 0,
            udp_table_ok: true,
            non_loopback_udp_count: 1,
        };
        let report = build_report(
            PlatformKind::Windows,
            agy,
            Lang::En,
            "127.0.0.1",
            7897,
            SystemProxyInfo::enabled("127.0.0.1:7897", "127.0.0.1", 7897),
            true,
            TunState::Off,
            ArgoState::default(),
            vec![],
            probe,
        );

        let dto = StatusReportDto::from(report);
        assert!(dto.listening);
        assert_eq!(dto.target_url, "http://127.0.0.1:7897");
        assert!(dto.ready);
        assert!(dto.udp_warning);
        assert!(dto.probe.running);
        assert_eq!(dto.probe.non_loopback_udp_count, 1);
        assert_eq!(dto.items.len(), 7);
        assert!(!dto.items[0].name.is_empty());
    }
}
