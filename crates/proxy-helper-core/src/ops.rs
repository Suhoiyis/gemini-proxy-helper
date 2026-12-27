use crate::config;
use crate::models::{LaunchState, OpResult, PlatformKind, Settings, TargetId};
use crate::platform::PlatformAdapter;
use crate::profile::{
    build_launch_args, build_proxy_env, matches_process_name, proxy_env_keys_to_clear, AppProfile,
};
use crate::proxy::{is_valid_host, proxy_url};
use crate::strings::{fmt, t, Lang};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchOptions {
    pub force_http1: bool,
    pub disable_quic: bool,
    pub app_path_override: Option<String>,
    pub inject_proxy: bool,
}

fn parse_version_tuple(suffix: &str) -> Vec<u64> {
    suffix
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

pub fn find_highest_gemini_app_exe(gemini_root: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(gemini_root).ok()?;
    let mut best: Option<(Vec<u64>, PathBuf)> = None;

    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let Some(ver_str) = name
            .strip_prefix("app-")
            .or_else(|| name.strip_prefix("APP-"))
        else {
            continue;
        };
        let exe = path.join("Gemini.exe");
        if !exe.is_file() {
            continue;
        }
        let ver = parse_version_tuple(ver_str);
        if best.as_ref().is_none_or(|(best_v, _)| ver > *best_v) {
            best = Some((ver, exe));
        }
    }

    best.map(|(_, exe)| exe)
}

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path) {
            return (meta.permissions().mode() & 0o111) != 0;
        }
        false
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn resolve_custom_path(profile: &AppProfile, platform: PlatformKind, raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let pb = PathBuf::from(trimmed);
    if pb.is_file() {
        return Some(pb);
    }
    if platform == PlatformKind::MacOs
        && pb.is_dir()
        && trimmed.to_ascii_lowercase().ends_with(".app")
    {
        let bin_name = match profile.id {
            TargetId::Gemini => "Gemini",
            TargetId::Antigravity => "Antigravity",
        };
        let inner = pb.join("Contents").join("MacOS").join(bin_name);
        if inner.is_file() {
            return Some(inner);
        }
    }
    None
}

fn non_empty_env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub fn find_target_exe(
    profile: &AppProfile,
    platform: PlatformKind,
    custom_path: Option<&str>,
) -> Option<PathBuf> {
    if let Some(custom) = custom_path {
        if let Some(resolved) = resolve_custom_path(profile, platform, custom) {
            return Some(resolved);
        }
    }

    match (platform, profile.id) {
        (PlatformKind::Windows, TargetId::Gemini) => {
            let local = non_empty_env_path("LOCALAPPDATA")?;
            find_highest_gemini_app_exe(&local.join("Google").join("Gemini"))
        }
        (PlatformKind::Windows, TargetId::Antigravity) => {
            let mut candidates = Vec::new();
            if let Some(local) = non_empty_env_path("LOCALAPPDATA") {
                candidates.push(local.join("Programs").join("Antigravity").join("Antigravity.exe"));
                candidates.push(local.join("Antigravity").join("Antigravity.exe"));
            }
            if let Some(pf) = non_empty_env_path("ProgramFiles") {
                candidates.push(pf.join("Antigravity").join("Antigravity.exe"));
            }
            candidates.into_iter().find(|p| p.is_file())
        }
        (PlatformKind::MacOs, TargetId::Gemini) => {
            let mut candidates = vec![PathBuf::from("/Applications/Gemini.app/Contents/MacOS/Gemini")];
            if let Some(home) = non_empty_env_path("HOME") {
                candidates.push(home.join("Applications/Gemini.app/Contents/MacOS/Gemini"));
            }
            candidates.into_iter().find(|p| p.is_file())
        }
        (PlatformKind::MacOs, TargetId::Antigravity) => {
            let mut candidates = vec![PathBuf::from(
                "/Applications/Antigravity.app/Contents/MacOS/Antigravity",
            )];
            if let Some(home) = non_empty_env_path("HOME") {
                candidates.push(home.join("Applications/Antigravity.app/Contents/MacOS/Antigravity"));
            }
            candidates.into_iter().find(|p| p.is_file())
        }
        (PlatformKind::Linux, TargetId::Gemini) => None,
        (PlatformKind::Linux, TargetId::Antigravity) => {
            if let Some(path_var) = env::var_os("PATH") {
                for dir in env::split_paths(&path_var) {
                    let cand = dir.join("antigravity");
                    if is_executable_file(&cand) {
                        return Some(cand);
                    }
                }
            }
            let mut candidates = vec![
                PathBuf::from("/usr/bin/antigravity"),
                PathBuf::from("/usr/share/antigravity/antigravity"),
                PathBuf::from("/opt/Antigravity/antigravity"),
                PathBuf::from("/opt/antigravity/antigravity"),
            ];
            if let Some(home) = non_empty_env_path("HOME") {
                candidates.push(home.join(".local/bin/antigravity"));
            }
            candidates.into_iter().find(|p| is_executable_file(p))
        }
    }
}

pub fn is_target_running(adapter: &dyn PlatformAdapter, profile: &AppProfile) -> bool {
    let self_pid = std::process::id();
    let Ok(procs) = adapter.list_processes() else {
        return false;
    };
    procs
        .into_iter()
        .any(|p| p.pid != self_pid && matches_process_name(profile, &p.name))
}

pub(crate) fn auto_prepare_for_launch_with_paths(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
    sys_prefs: Option<&Path>,
    backup_dir: &Path,
) -> Result<(), String> {
    if profile.has_argo_switch {
        let Some(prefs_path) = sys_prefs else {
            return Err("sys_preferences.json path unavailable".to_string());
        };
        let state = config::read_argo_state(prefs_path);
        if !(state.exists && state.valid && state.enabled) {
            config::apply_argo(prefs_path, backup_dir).map_err(|e| e.to_string())?;
        }
    }
    adapter
        .clean_global_proxy_env()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn auto_prepare_for_launch(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
) -> Result<(), String> {
    let sys_prefs = config::sys_prefs_file(profile.id);
    let backups = config::backup_dir();
    auto_prepare_for_launch_with_paths(adapter, profile, sys_prefs.as_deref(), &backups)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_with_paths(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
    settings: &mut Settings,
    settings_path: &Path,
    sys_prefs: Option<&Path>,
    backup_dir: &Path,
    lang: Lang,
    host: &str,
    port: u16,
    save_settings_flag: bool,
) -> OpResult {
    if !is_valid_host(host) {
        return OpResult::failure(t(lang, "MsgInvalidHost"));
    }
    if port == 0 {
        return OpResult::failure(t(lang, "MsgInvalidPort"));
    }

    if profile.has_argo_switch {
        let Some(prefs_path) = sys_prefs else {
            return OpResult::failure(fmt(
                t(lang, "MsgApplyFailed"),
                &["sys_preferences.json path unavailable"],
            ));
        };
        if let Err(e) = config::apply_argo(prefs_path, backup_dir) {
            return OpResult::failure(fmt(t(lang, "MsgApplyFailed"), &[&e.to_string()]));
        }
    }

    if let Err(e) = adapter.clean_global_proxy_env() {
        return OpResult::failure(fmt(t(lang, "MsgApplyFailed"), &[&e.to_string()]));
    }

    settings.host = host.trim().to_string();
    settings.port = port;
    settings.selected_target = profile.id;

    if save_settings_flag {
        if let Err(e) = config::save_settings(settings_path, settings) {
            return OpResult::failure(fmt(t(lang, "MsgApplyFailed"), &[&e.to_string()]));
        }
        settings.loaded_from_file = true;
    }

    let url = proxy_url(host, port);
    config::log_line(&format!(
        "Applied target={} proxy={}",
        profile.id.as_str(),
        url
    ));

    let msg_key = if profile.has_argo_switch {
        "MsgAppliedArgo"
    } else {
        "MsgAppliedNoArgo"
    };
    OpResult::success(t(lang, msg_key))
}

#[allow(clippy::too_many_arguments)]
pub fn apply(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
    settings: &mut Settings,
    settings_path: &Path,
    lang: Lang,
    host: &str,
    port: u16,
    save_settings_flag: bool,
) -> OpResult {
    let sys_prefs = config::sys_prefs_file(profile.id);
    let backups = config::backup_dir();
    apply_with_paths(
        adapter,
        profile,
        settings,
        settings_path,
        sys_prefs.as_deref(),
        &backups,
        lang,
        host,
        port,
        save_settings_flag,
    )
}

pub(crate) fn rollback_with_paths(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
    sys_prefs: Option<&Path>,
    backup_dir: &Path,
    launch_state_path: &Path,
    lang: Lang,
) -> OpResult {
    if profile.has_argo_switch {
        if let Some(prefs_path) = sys_prefs {
            if let Err(e) = config::rollback_argo(prefs_path, backup_dir) {
                return OpResult::failure(fmt(t(lang, "MsgRollbackFailed"), &[&e.to_string()]));
            }
        }
    }

    if let Err(e) = adapter.clean_global_proxy_env() {
        return OpResult::failure(fmt(t(lang, "MsgRollbackFailed"), &[&e.to_string()]));
    }

    if let Err(e) = config::clear_launch_state(launch_state_path) {
        return OpResult::failure(fmt(t(lang, "MsgRollbackFailed"), &[&e.to_string()]));
    }

    config::log_line(&format!("Rolled back target={}", profile.id.as_str()));

    let msg_key = if profile.has_argo_switch {
        "MsgRolledBackArgo"
    } else {
        "MsgRolledBackNoArgo"
    };
    OpResult::success(t(lang, msg_key))
}

pub fn rollback(adapter: &dyn PlatformAdapter, profile: &AppProfile, lang: Lang) -> OpResult {
    let sys_prefs = config::sys_prefs_file(profile.id);
    let backups = config::backup_dir();
    let launch_state = config::launch_state_file(profile.id);
    rollback_with_paths(
        adapter,
        profile,
        sys_prefs.as_deref(),
        &backups,
        &launch_state,
        lang,
    )
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn launch_target_with_paths(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
    launch_state_path: &Path,
    lang: Lang,
    host: &str,
    port: u16,
    options: &LaunchOptions,
    existing_godebug: Option<&str>,
) -> OpResult {
    if options.inject_proxy {
        if !is_valid_host(host) {
            return OpResult::failure(t(lang, "MsgInvalidHost"));
        }
        if port == 0 {
            return OpResult::failure(t(lang, "MsgInvalidPort"));
        }
    }

    let Some(exe) = find_target_exe(
        profile,
        adapter.platform_kind(),
        options.app_path_override.as_deref(),
    ) else {
        return OpResult::failure(fmt(
            t(lang, "MsgTargetNotInstalled"),
            &[profile.display_name],
        ));
    };

    // Terminate existing target processes
    let self_pid = std::process::id();
    if let Ok(procs) = adapter.list_processes() {
        for p in procs {
            if p.pid != self_pid && matches_process_name(profile, &p.name) {
                let _ = adapter.kill_process_and_wait(p.pid, 3_000);
            }
        }
    }

    let remove_env = proxy_env_keys_to_clear();
    let target_url = if options.inject_proxy {
        proxy_url(host, port)
    } else {
        String::new()
    };

    let (args, set_env) = if options.inject_proxy {
        let a = build_launch_args(profile, &target_url, options.disable_quic);
        let e = build_proxy_env(
            profile,
            adapter.platform_kind(),
            &target_url,
            options.force_http1,
            existing_godebug,
        );
        (a, e)
    } else {
        (Vec::new(), Vec::new())
    };

    let launch_started_ms = now_unix_ms();
    let spawned = match adapter.spawn_detached(&exe, &args, &set_env, remove_env) {
        Ok(info) => info,
        Err(e) => {
            return OpResult::failure(fmt(
                t(lang, "MsgLaunchFailed"),
                &[profile.display_name, &e.to_string()],
            ));
        }
    };

    let reconciled = adapter.reconcile_launched_pid(profile, spawned, launch_started_ms);
    let state = LaunchState {
        pid: reconciled.pid,
        start_time_unix_ms: reconciled.start_time_unix_ms.unwrap_or(launch_started_ms),
        injected: options.inject_proxy,
        proxy_url: target_url.clone(),
        force_http1: options.inject_proxy && profile.supports_force_http1 && options.force_http1,
        disable_quic: options.inject_proxy && profile.supports_disable_quic && options.disable_quic,
    };

    if let Err(e) = config::save_launch_state(launch_state_path, &state) {
        config::log_line(&format!("Failed to save launch state: {e}"));
    }

    if options.inject_proxy {
        config::log_line(&format!(
            "Launched target={} pid={} proxy={}",
            profile.id.as_str(),
            state.pid,
            target_url
        ));
        OpResult::success(fmt(
            t(lang, "MsgLaunchedProxy"),
            &[profile.display_name, &target_url],
        ))
    } else {
        config::log_line(&format!(
            "Launched target={} pid={} clean=true",
            profile.id.as_str(),
            state.pid
        ));
        OpResult::success(fmt(t(lang, "MsgLaunchedDirect"), &[profile.display_name]))
    }
}

pub fn launch_target(
    adapter: &dyn PlatformAdapter,
    profile: &AppProfile,
    lang: Lang,
    host: &str,
    port: u16,
    options: &LaunchOptions,
) -> OpResult {
    let launch_state = config::launch_state_file(profile.id);
    let existing_godebug = env::var("GODEBUG").ok();
    launch_target_with_paths(
        adapter,
        profile,
        &launch_state,
        lang,
        host,
        port,
        options,
        existing_godebug.as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{read_argo_state, read_launch_state, save_launch_state};
    use crate::models::{
        LaunchState, ProcessInfo, SystemProxyInfo, TargetId, TcpConnectionInfo, UdpEndpointInfo,
    };
    use crate::profile::profile_for;
    use std::collections::HashSet;
    use std::fs;
    use std::io;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "gaph-ops-{prefix}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[derive(Default)]
    struct MockState {
        clean_env_calls: usize,
        killed_pids: Vec<u32>,
        spawned_exe: Option<PathBuf>,
        spawned_args: Vec<String>,
        spawned_env: Vec<(String, String)>,
        spawned_removed_env: Vec<String>,
        reconcile_calls: usize,
    }

    struct MockAdapter {
        platform: PlatformKind,
        procs: Vec<ProcessInfo>,
        reconciled_pid: Option<u32>,
        state: Mutex<MockState>,
    }

    impl PlatformAdapter for MockAdapter {
        fn platform_kind(&self) -> PlatformKind {
            self.platform
        }
        fn read_system_proxy(&self) -> SystemProxyInfo {
            SystemProxyInfo::disabled()
        }
        fn read_global_proxy_env(&self) -> Vec<(String, String)> {
            vec![]
        }
        fn clean_global_proxy_env(&self) -> io::Result<usize> {
            let mut st = self.state.lock().unwrap();
            st.clean_env_calls += 1;
            Ok(1)
        }
        fn list_processes(&self) -> io::Result<Vec<ProcessInfo>> {
            Ok(self.procs.clone())
        }
        fn query_tcp_connections(
            &self,
            _pids: &HashSet<u32>,
        ) -> io::Result<Vec<TcpConnectionInfo>> {
            Ok(vec![])
        }
        fn query_udp_endpoints(&self, _pids: &HashSet<u32>) -> io::Result<Vec<UdpEndpointInfo>> {
            Ok(vec![])
        }
        fn kill_process_and_wait(&self, pid: u32, _timeout_ms: u64) -> io::Result<()> {
            self.state.lock().unwrap().killed_pids.push(pid);
            Ok(())
        }
        fn spawn_detached(
            &self,
            exe: &Path,
            args: &[String],
            set_env: &[(String, String)],
            remove_env: &[&str],
        ) -> io::Result<ProcessInfo> {
            let mut st = self.state.lock().unwrap();
            st.spawned_exe = Some(exe.to_path_buf());
            st.spawned_args = args.to_vec();
            st.spawned_env = set_env.to_vec();
            st.spawned_removed_env = remove_env.iter().map(|s| (*s).to_string()).collect();
            Ok(ProcessInfo {
                pid: 4000,
                name: "Antigravity".to_string(),
                start_time_unix_ms: Some(1_766_780_000_000),
                exe_path: Some(exe.to_string_lossy().into_owned()),
            })
        }
        fn reconcile_launched_pid(
            &self,
            _profile: &AppProfile,
            mut spawned: ProcessInfo,
            _launch_started_ms: i64,
        ) -> ProcessInfo {
            self.state.lock().unwrap().reconcile_calls += 1;
            if let Some(pid) = self.reconciled_pid {
                spawned.pid = pid;
            }
            spawned
        }
    }

    #[test]
    fn test_ops_apply_and_rollback_with_mock_adapter() {
        let dir = make_temp_dir("apply-rb");
        let settings_path = dir.join("settings.json");
        let backups = dir.join("backups");
        let gem_prefs = dir.join("sys_preferences.json");
        let gem_launch = dir.join("launch.gemini.json");
        let agy_launch = dir.join("launch.antigravity.json");

        let adapter = MockAdapter {
            platform: PlatformKind::Windows,
            procs: vec![],
            reconciled_pid: None,
            state: Mutex::new(MockState::default()),
        };

        // 1. Gemini apply enables Argo, cleans global env, saves settings
        let gem = profile_for(TargetId::Gemini);
        let mut settings = Settings::default();
        let res = apply_with_paths(
            &adapter,
            gem,
            &mut settings,
            &settings_path,
            Some(&gem_prefs),
            &backups,
            Lang::En,
            "127.0.0.1",
            7898,
            true,
        );
        assert!(res.ok, "apply failed: {}", res.message);
        assert!(read_argo_state(&gem_prefs).enabled);
        assert_eq!(adapter.state.lock().unwrap().clean_env_calls, 1);
        assert!(settings_path.exists());
        assert_eq!(settings.port, 7898);

        // Save both launch states to test per-target rollback isolation
        let ls = LaunchState {
            pid: 123,
            start_time_unix_ms: 1000,
            injected: true,
            proxy_url: "http://127.0.0.1:7898".to_string(),
            force_http1: false,
            disable_quic: false,
        };
        save_launch_state(&gem_launch, &ls).unwrap();
        save_launch_state(&agy_launch, &ls).unwrap();

        // 2. Gemini rollback removes Argo, cleans global env, deletes ONLY launch.gemini.json
        let rb = rollback_with_paths(
            &adapter,
            gem,
            Some(&gem_prefs),
            &backups,
            &gem_launch,
            Lang::En,
        );
        assert!(rb.ok);
        assert!(!gem_prefs.exists());
        assert!(!gem_launch.exists());
        assert!(agy_launch.exists());
        assert_eq!(adapter.state.lock().unwrap().clean_env_calls, 2);

        // 3. Antigravity apply NEVER touches sys_preferences.json
        let agy = profile_for(TargetId::Antigravity);
        let res_agy = apply_with_paths(
            &adapter,
            agy,
            &mut settings,
            &settings_path,
            Some(&gem_prefs),
            &backups,
            Lang::En,
            "127.0.0.1",
            7899,
            true,
        );
        assert!(res_agy.ok);
        assert!(!gem_prefs.exists());

        // 4. auto_prepare_for_launch enables Argo for Gemini and cleans env
        auto_prepare_for_launch_with_paths(&adapter, gem, Some(&gem_prefs), &backups).unwrap();
        assert!(read_argo_state(&gem_prefs).enabled);
        assert_eq!(adapter.state.lock().unwrap().clean_env_calls, 4);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_ops_launch_injects_or_cleans_env_and_saves_launch_state() {
        let dir = make_temp_dir("launch");
        let fake_exe = dir.join("Antigravity.exe");
        fs::write(&fake_exe, "dummy").unwrap();
        let launch_path = dir.join("launch.antigravity.json");

        let adapter = MockAdapter {
            platform: PlatformKind::Windows,
            procs: vec![
                ProcessInfo {
                    pid: 111,
                    name: "Antigravity.exe".to_string(),
                    start_time_unix_ms: Some(1000),
                    exe_path: None,
                },
                ProcessInfo {
                    pid: 222,
                    name: "language_server_windows_x64.exe".to_string(),
                    start_time_unix_ms: Some(1000),
                    exe_path: None,
                },
                ProcessInfo {
                    pid: 333,
                    name: "notepad.exe".to_string(),
                    start_time_unix_ms: Some(1000),
                    exe_path: None,
                },
            ],
            reconciled_pid: Some(4001),
            state: Mutex::new(MockState::default()),
        };

        let agy = profile_for(TargetId::Antigravity);
        let opts_inject = LaunchOptions {
            force_http1: true,
            disable_quic: true,
            app_path_override: Some(fake_exe.to_string_lossy().into_owned()),
            inject_proxy: true,
        };
        let res = launch_target_with_paths(
            &adapter,
            agy,
            &launch_path,
            Lang::En,
            "127.0.0.1",
            7897,
            &opts_inject,
            Some("madvdontneed=1"),
        );
        assert!(res.ok, "launch failed: {}", res.message);

        {
            let st = adapter.state.lock().unwrap();
            assert_eq!(st.killed_pids, vec![111, 222]);
            assert_eq!(st.reconcile_calls, 1);
            assert!(st
                .spawned_args
                .contains(&"--proxy-server=http://127.0.0.1:7897".to_string()));
            assert!(st.spawned_args.contains(&"--disable-quic".to_string()));
            assert!(st
                .spawned_env
                .iter()
                .any(|(k, v)| k == "GODEBUG" && v == "madvdontneed=1,http2client=0"));
            assert!(st
                .spawned_env
                .iter()
                .any(|(k, v)| k == "ALL_PROXY" && v == "http://127.0.0.1:7897"));
        }

        let saved = read_launch_state(&launch_path).unwrap();
        assert_eq!(saved.pid, 4001);
        assert!(saved.injected);
        assert_eq!(saved.proxy_url, "http://127.0.0.1:7897");
        assert!(saved.force_http1);
        assert!(saved.disable_quic);

        // Clean launch (inject_proxy = false) omits args & proxy env and saves injected=false
        let opts_clean = LaunchOptions {
            force_http1: true,
            disable_quic: true,
            app_path_override: Some(fake_exe.to_string_lossy().into_owned()),
            inject_proxy: false,
        };
        let res2 = launch_target_with_paths(
            &adapter,
            agy,
            &launch_path,
            Lang::En,
            "127.0.0.1",
            7897,
            &opts_clean,
            None,
        );
        assert!(res2.ok);
        {
            let st = adapter.state.lock().unwrap();
            assert!(st.spawned_args.is_empty());
            assert!(st.spawned_env.is_empty());
            assert!(st.spawned_removed_env.contains(&"HTTP_PROXY".to_string()));
        }
        let saved2 = read_launch_state(&launch_path).unwrap();
        assert!(!saved2.injected);
        assert!(saved2.proxy_url.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_find_highest_gemini_app_exe_semver_order() {
        let dir = make_temp_dir("gemini-ver");
        fs::create_dir_all(dir.join("app-1.9.5")).unwrap();
        fs::write(dir.join("app-1.9.5").join("Gemini.exe"), "old").unwrap();
        fs::create_dir_all(dir.join("app-1.10.0")).unwrap();
        fs::write(dir.join("app-1.10.0").join("Gemini.exe"), "new").unwrap();
        fs::create_dir_all(dir.join("app-2.0.0")).unwrap(); // missing Gemini.exe, ignored

        let found = find_highest_gemini_app_exe(&dir).unwrap();
        assert_eq!(found, dir.join("app-1.10.0").join("Gemini.exe"));

        let _ = fs::remove_dir_all(&dir);
    }
}
