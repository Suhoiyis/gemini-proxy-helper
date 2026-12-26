use crate::models::{
    ArgoState, LaunchState, PlatformKind, Settings, TargetId, AUTO_REFRESH_OPTIONS,
};
use crate::profile::profile_for;
use crate::proxy::{is_valid_host, DEFAULT_HOST, DEFAULT_PORT};
use serde_json::{Map, Value};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(unix)]
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub struct AppPaths;

impl AppPaths {
    pub fn data_dir() -> PathBuf {
        data_dir()
    }
    pub fn settings_file() -> PathBuf {
        settings_file()
    }
    pub fn launch_state_file(target: TargetId) -> PathBuf {
        launch_state_file(target)
    }
    pub fn backup_dir() -> PathBuf {
        backup_dir()
    }
    pub fn log_file() -> PathBuf {
        log_file()
    }
    pub fn legacy_windows_settings_file() -> Option<PathBuf> {
        legacy_windows_settings_file()
    }
    pub fn sys_prefs_file(target: TargetId) -> Option<PathBuf> {
        sys_prefs_file(target)
    }
    pub fn clash_dirs() -> Vec<PathBuf> {
        clash_dirs()
    }
}

fn non_empty_env(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(windows)]
fn local_app_data_dir() -> PathBuf {
    if let Some(p) = non_empty_env("LOCALAPPDATA") {
        return p;
    }
    if let Some(profile) = non_empty_env("USERPROFILE") {
        return profile.join("AppData").join("Local");
    }
    PathBuf::from(".")
}

#[cfg(windows)]
fn roaming_app_data_dir() -> PathBuf {
    if let Some(p) = non_empty_env("APPDATA") {
        return p;
    }
    if let Some(profile) = non_empty_env("USERPROFILE") {
        return profile.join("AppData").join("Roaming");
    }
    PathBuf::from(".")
}

#[cfg(not(windows))]
fn home_dir() -> PathBuf {
    non_empty_env("HOME").unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        local_app_data_dir().join("GoogleAIProxyHelper")
    }
    #[cfg(target_os = "macos")]
    {
        home_dir()
            .join("Library")
            .join("Application Support")
            .join("GoogleAIProxyHelper")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = non_empty_env("XDG_DATA_HOME")
            .unwrap_or_else(|| home_dir().join(".local").join("share"));
        base.join("google-ai-proxy-helper")
    }
}

pub fn settings_file() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn launch_state_file(target: TargetId) -> PathBuf {
    data_dir().join(profile_for(target).launch_state_filename)
}

pub fn backup_dir() -> PathBuf {
    data_dir().join("backups")
}

pub fn log_file() -> PathBuf {
    data_dir().join("helper.log")
}

pub fn legacy_windows_settings_file() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        Some(
            local_app_data_dir()
                .join("GeminiProxyHelper")
                .join("settings.json"),
        )
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn sys_prefs_file(target: TargetId) -> Option<PathBuf> {
    if !profile_for(target).has_argo_switch {
        return None;
    }
    #[cfg(windows)]
    {
        Some(
            local_app_data_dir()
                .join("Google")
                .join("Gemini")
                .join("Config")
                .join("sys_preferences.json"),
        )
    }
    #[cfg(target_os = "macos")]
    {
        Some(
            home_dir()
                .join("Library")
                .join("Application Support")
                .join("Google")
                .join("Gemini")
                .join("Config")
                .join("sys_preferences.json"),
        )
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        None
    }
}

pub fn clash_dirs() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        vec![roaming_app_data_dir().join("io.github.clash-verge-rev.clash-verge-rev")]
    }
    #[cfg(target_os = "macos")]
    {
        vec![home_dir()
            .join("Library")
            .join("Application Support")
            .join("io.github.clash-verge-rev.clash-verge-rev")]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let data_base = non_empty_env("XDG_DATA_HOME")
            .unwrap_or_else(|| home_dir().join(".local").join("share"));
        let config_base = non_empty_env("XDG_CONFIG_HOME")
            .unwrap_or_else(|| home_dir().join(".config"));
        vec![
            data_base.join("io.github.clash-verge-rev.clash-verge-rev"),
            config_base.join("io.github.clash-verge-rev.clash-verge-rev"),
        ]
    }
}

#[derive(Debug, Clone, Copy)]
struct LocalDateTime {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    millis: u32,
}

#[cfg(windows)]
fn now_local() -> LocalDateTime {
    #[repr(C)]
    struct SystemTimeWin {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    }
    let mut st = SystemTimeWin {
        year: 1970,
        month: 1,
        day_of_week: 0,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    LocalDateTime {
        year: st.year as i32,
        month: st.month as u32,
        day: st.day as u32,
        hour: st.hour as u32,
        minute: st.minute as u32,
        second: st.second as u32,
        millis: st.milliseconds as u32,
    }
}

#[cfg(unix)]
fn now_local() -> LocalDateTime {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs() as libc::time_t;
    let millis = dur.subsec_millis();
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if !libc::localtime_r(&secs, &mut tm).is_null() {
            return LocalDateTime {
                year: tm.tm_year + 1900,
                month: (tm.tm_mon + 1) as u32,
                day: tm.tm_mday as u32,
                hour: tm.tm_hour as u32,
                minute: tm.tm_min as u32,
                second: tm.tm_sec as u32,
                millis,
            };
        }
    }
    LocalDateTime {
        year: 1970,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        millis,
    }
}

pub fn format_hms_now() -> String {
    let dt = now_local();
    format!("{:02}:{:02}:{:02}", dt.hour, dt.minute, dt.second)
}

fn format_timestamp_compact() -> String {
    let dt = now_local();
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}{:03}",
        dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second, dt.millis
    )
}

fn format_timestamp_log() -> String {
    let dt = now_local();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        dt.year, dt.month, dt.day, dt.hour, dt.minute, dt.second
    )
}

pub fn log_line(msg: &str) {
    let path = log_file();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "[{}] {}", format_timestamp_log(), msg);
    }
}

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.0.exists() {
            let _ = fs::remove_file(&self.0);
        }
    }
}

#[cfg(windows)]
fn replace_file_atomic(tmp: &Path, dst: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let src_w: Vec<u16> = tmp
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let dst_w: Vec<u16> = dst
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let ok = unsafe {
        MoveFileExW(
            src_w.as_ptr(),
            dst_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(windows))]
fn replace_file_atomic(tmp: &Path, dst: &Path) -> io::Result<()> {
    fs::rename(tmp, dst)
}

pub fn write_text_atomic(path: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let tmp_name = format!("{file_name}.tmp-{}-{seq}", std::process::id());
    let tmp_path = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    };

    let _guard = TempFileGuard(tmp_path.clone());
    {
        let mut f = fs::File::create(&tmp_path)?;
        f.write_all(content.as_bytes())?;
        let _ = f.sync_all();
    }

    replace_file_atomic(&tmp_path, path)
}

fn parse_json_object(raw: &str) -> Option<Map<String, Value>> {
    let clean = raw.trim_start_matches('\u{FEFF}');
    match serde_json::from_str::<Value>(clean).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

pub fn read_argo_state(path: &Path) -> ArgoState {
    if path.as_os_str().is_empty() || !path.exists() {
        return ArgoState::default();
    }
    let mut state = ArgoState {
        exists: true,
        valid: false,
        enabled: false,
    };
    let Ok(text) = fs::read_to_string(path) else {
        return state;
    };
    let Some(map) = parse_json_object(&text) else {
        return state;
    };
    state.valid = true;
    if let Some(Value::Bool(enabled)) = map.get("EnableProxyResolver") {
        state.enabled = *enabled;
    }
    state
}

fn backup_sys_prefs(backup_dir: &Path, content: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(backup_dir)?;
    let ts = format_timestamp_compact();
    let mut candidate = backup_dir.join(format!("sys_preferences.{ts}.json"));
    let mut idx = 1u32;
    while candidate.exists() {
        candidate = backup_dir.join(format!("sys_preferences.{ts}-{idx}.json"));
        idx += 1;
    }
    fs::write(&candidate, content.as_bytes())?;
    Ok(candidate)
}

pub fn apply_argo(path: &Path, backup_dir: &Path) -> io::Result<()> {
    let mut map = if path.exists() {
        let original = fs::read_to_string(path)?;
        let parsed = parse_json_object(&original).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "sys_preferences.json is not a valid JSON object",
            )
        })?;
        backup_sys_prefs(backup_dir, &original)?;
        parsed
    } else {
        Map::new()
    };

    map.insert("EnableProxyResolver".to_string(), Value::Bool(true));
    let serialized = serde_json::to_string_pretty(&Value::Object(map))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write_text_atomic(path, &serialized)
}

pub fn rollback_argo(path: &Path, backup_dir: &Path) -> io::Result<()> {
    if path.as_os_str().is_empty() || !path.exists() {
        return Ok(());
    }
    let original = fs::read_to_string(path)?;
    let mut map = parse_json_object(&original).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "sys_preferences.json is not a valid JSON object",
        )
    })?;
    backup_sys_prefs(backup_dir, &original)?;

    map.remove("EnableProxyResolver");
    if map.is_empty() {
        fs::remove_file(path)
    } else {
        let serialized = serde_json::to_string_pretty(&Value::Object(map))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_text_atomic(path, &serialized)
    }
}

pub fn normalize_auto_refresh_seconds(secs: u32) -> u32 {
    if AUTO_REFRESH_OPTIONS.contains(&secs) {
        secs
    } else {
        30
    }
}

fn normalize_language(lang: &str) -> String {
    match lang.trim().to_ascii_lowercase().as_str() {
        "zh" => "zh".to_string(),
        "en" => "en".to_string(),
        _ => "auto".to_string(),
    }
}

fn sanitize_settings(settings: &mut Settings, platform: PlatformKind) {
    if is_valid_host(&settings.host) {
        settings.host = settings.host.trim().to_string();
    } else {
        settings.host = DEFAULT_HOST.to_string();
    }
    if settings.port == 0 {
        settings.port = DEFAULT_PORT;
    }
    settings.language = normalize_language(&settings.language);
    settings.auto_refresh_seconds = normalize_auto_refresh_seconds(settings.auto_refresh_seconds);
    if platform == PlatformKind::Linux {
        settings.selected_target = TargetId::Antigravity;
    }
}

fn find_case_insensitive<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    map.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v)
}

pub fn migrate_legacy_settings_json(raw: &str) -> Option<Settings> {
    let map = parse_json_object(raw)?;
    let mut settings = Settings::default();

    if let Some(Value::String(host)) = find_case_insensitive(&map, "Host") {
        if is_valid_host(host) {
            settings.host = host.trim().to_string();
        }
    }

    if let Some(port_val) = find_case_insensitive(&map, "Port") {
        if let Some(p) = port_val.as_i64() {
            if (1..=65535).contains(&p) {
                settings.port = p as u16;
            }
        }
    }

    if let Some(Value::String(lang)) = find_case_insensitive(&map, "Language") {
        settings.language = normalize_language(lang);
    }

    if let Some(refresh_val) = find_case_insensitive(&map, "AutoRefreshSeconds") {
        if let Some(r) = refresh_val.as_u64() {
            let secs = u32::try_from(r).unwrap_or(30);
            settings.auto_refresh_seconds = normalize_auto_refresh_seconds(secs);
        }
    }

    Some(settings)
}

pub fn load_settings(
    path: &Path,
    legacy_win_path: Option<&Path>,
    platform: PlatformKind,
) -> Settings {
    if path.exists() {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Some(map) = parse_json_object(&raw) {
                if let Ok(mut settings) = serde_json::from_value::<Settings>(Value::Object(map)) {
                    sanitize_settings(&mut settings, platform);
                    settings.loaded_from_file = true;
                    return settings;
                }
            }
        }
        return Settings::default_for_platform(platform);
    }

    if let Some(legacy_path) = legacy_win_path {
        if legacy_path.exists() {
            if let Ok(raw) = fs::read_to_string(legacy_path) {
                if let Some(mut migrated) = migrate_legacy_settings_json(&raw) {
                    sanitize_settings(&mut migrated, platform);
                    migrated.loaded_from_file = true;
                    return migrated;
                }
            }
        }
    }

    Settings::default_for_platform(platform)
}

pub fn save_settings(path: &Path, settings: &Settings) -> io::Result<()> {
    let serialized = serde_json::to_string_pretty(settings)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write_text_atomic(path, &serialized)
}

pub fn read_launch_state(path: &Path) -> Option<LaunchState> {
    if !path.exists() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    let map = parse_json_object(&raw)?;
    serde_json::from_value::<LaunchState>(Value::Object(map)).ok()
}

pub fn save_launch_state(path: &Path, state: &LaunchState) -> io::Result<()> {
    let serialized = serde_json::to_string_pretty(state)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write_text_atomic(path, &serialized)
}

pub fn clear_launch_state(path: &Path) -> io::Result<()> {
    if path.exists() {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "gaph-cfg-{prefix}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_argo_apply_merge_backup_rollback() {
        let dir = make_temp_dir("argo");
        let prefs = dir.join("Config").join("sys_preferences.json");
        let backups = dir.join("backups");

        // Missing file -> read reports !exists
        let st0 = read_argo_state(&prefs);
        assert!(!st0.exists && !st0.valid && !st0.enabled);

        // Apply creates file with EnableProxyResolver=true
        apply_argo(&prefs, &backups).unwrap();
        let st1 = read_argo_state(&prefs);
        assert!(st1.exists && st1.valid && st1.enabled);

        // Overwrite with another key present -> apply merges & creates backup
        fs::write(&prefs, r#"{"Theme":"dark","EnableProxyResolver":false}"#).unwrap();
        apply_argo(&prefs, &backups).unwrap();
        let st2 = read_argo_state(&prefs);
        assert!(st2.exists && st2.valid && st2.enabled);
        let parsed: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&prefs).unwrap()).unwrap();
        assert_eq!(parsed["Theme"], "dark");
        assert_eq!(parsed["EnableProxyResolver"], true);
        let backup_files: Vec<_> = fs::read_dir(&backups)
            .unwrap()
            .filter_map(Result::ok)
            .collect();
        assert_eq!(backup_files.len(), 1);

        // Rollback removes EnableProxyResolver while keeping Theme
        rollback_argo(&prefs, &backups).unwrap();
        assert!(prefs.exists());
        let st3 = read_argo_state(&prefs);
        assert!(st3.exists && st3.valid && !st3.enabled);
        let parsed3: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&prefs).unwrap()).unwrap();
        assert_eq!(parsed3["Theme"], "dark");
        assert!(parsed3.get("EnableProxyResolver").is_none());

        // Rollback when EnableProxyResolver is the only key deletes the file
        fs::write(&prefs, r#"{"EnableProxyResolver":true}"#).unwrap();
        rollback_argo(&prefs, &backups).unwrap();
        assert!(!prefs.exists());

        // Backup failure (backup_dir points to an existing regular file) aborts apply without modifying prefs
        fs::write(&prefs, r#"{"EnableProxyResolver":false}"#).unwrap();
        let bad_backup = dir.join("not-a-dir");
        fs::write(&bad_backup, "blocker").unwrap();
        assert!(apply_argo(&prefs, &bad_backup).is_err());
        assert_eq!(
            fs::read_to_string(&prefs).unwrap(),
            r#"{"EnableProxyResolver":false}"#
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_argo_corrupt_or_non_object_json() {
        // Review Focus #1
        let dir = make_temp_dir("argo-corrupt");
        let prefs = dir.join("sys_preferences.json");
        let backups = dir.join("backups");

        for bad in ["{invalid", "[1,2,3]", "\"hello\"", "42", "null"] {
            fs::write(&prefs, bad).unwrap();
            let st = read_argo_state(&prefs);
            assert!(st.exists, "expected exists for {bad}");
            assert!(!st.valid, "expected !valid for {bad}");
            assert!(!st.enabled, "expected !enabled for {bad}");

            assert!(apply_argo(&prefs, &backups).is_err());
            assert_eq!(fs::read_to_string(&prefs).unwrap(), bad);

            assert!(rollback_argo(&prefs, &backups).is_err());
            assert_eq!(fs::read_to_string(&prefs).unwrap(), bad);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_settings_round_trip_and_corrupt_fallback() {
        // Review Focus #1
        let dir = make_temp_dir("settings");
        let path = dir.join("settings.json");

        let mut s = Settings::default_for_platform(PlatformKind::Windows);
        s.host = "127.0.0.1".to_string();
        s.port = 7898;
        s.language = "en".to_string();
        s.auto_refresh_seconds = 15;
        s.selected_target = TargetId::Antigravity;
        s.antigravity_force_http1 = false;
        s.antigravity_disable_quic = true;
        s.custom_app_paths.set(
            TargetId::Antigravity,
            "/opt/Antigravity/antigravity".to_string(),
        );

        save_settings(&path, &s).unwrap();
        let loaded = load_settings(&path, None, PlatformKind::Windows);
        assert!(loaded.loaded_from_file);
        assert_eq!(loaded.host, "127.0.0.1");
        assert_eq!(loaded.port, 7898);
        assert_eq!(loaded.language, "en");
        assert_eq!(loaded.auto_refresh_seconds, 15);
        assert_eq!(loaded.selected_target, TargetId::Antigravity);
        assert!(!loaded.antigravity_force_http1);
        assert!(loaded.antigravity_disable_quic);
        assert_eq!(
            loaded.custom_app_paths.get(TargetId::Antigravity),
            "/opt/Antigravity/antigravity"
        );

        // Corrupt JSON and non-object JSON fall back to defaults cleanly
        for bad in ["{not valid json", "[1,2,3]", "null"] {
            fs::write(&path, bad).unwrap();
            let fallback = load_settings(&path, None, PlatformKind::Linux);
            assert!(!fallback.loaded_from_file);
            assert_eq!(fallback.port, 7897);
            assert_eq!(fallback.selected_target, TargetId::Antigravity);
            assert_eq!(fallback.auto_refresh_seconds, 30);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_legacy_windows_settings_migration() {
        // Review Focus #2
        let dir = make_temp_dir("legacy");
        let new_path = dir.join("new").join("settings.json");
        let legacy_path = dir.join("legacy").join("settings.json");
        fs::create_dir_all(legacy_path.parent().unwrap()).unwrap();

        let legacy_raw =
            r#"{"Host":"127.0.0.1","Port":7898,"Language":"en","AutoRefreshSeconds":15}"#;
        fs::write(&legacy_path, legacy_raw).unwrap();
        let mtime_before = fs::metadata(&legacy_path).unwrap().modified().unwrap();

        let loaded = load_settings(&new_path, Some(&legacy_path), PlatformKind::Windows);
        assert_eq!(loaded.host, "127.0.0.1");
        assert_eq!(loaded.port, 7898);
        assert_eq!(loaded.language, "en");
        assert_eq!(loaded.auto_refresh_seconds, 15);
        // Must never modify or delete legacy file, nor auto-create new file on load
        assert!(legacy_path.exists());
        assert_eq!(fs::read_to_string(&legacy_path).unwrap(), legacy_raw);
        assert_eq!(
            fs::metadata(&legacy_path).unwrap().modified().unwrap(),
            mtime_before
        );
        assert!(!new_path.exists());

        // Out-of-range port (99999) and unknown refresh interval (45) clamp/ignore
        let legacy_bad_vals =
            r#"{"Host":"localhost","Port":99999,"Language":"zh","AutoRefreshSeconds":45}"#;
        fs::write(&legacy_path, legacy_bad_vals).unwrap();
        let clamped = load_settings(&new_path, Some(&legacy_path), PlatformKind::Windows);
        assert_eq!(clamped.host, "localhost");
        assert_eq!(clamped.port, 7897);
        assert_eq!(clamped.language, "zh");
        assert_eq!(clamped.auto_refresh_seconds, 30);
        assert_eq!(fs::read_to_string(&legacy_path).unwrap(), legacy_bad_vals);

        // When new settings file already exists, legacy file is ignored
        let mut custom = Settings::default();
        custom.port = 7911;
        save_settings(&new_path, &custom).unwrap();
        let from_new = load_settings(&new_path, Some(&legacy_path), PlatformKind::Windows);
        assert_eq!(from_new.port, 7911);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_launch_state_per_target_isolation() {
        let dir = make_temp_dir("launch");
        let gem_path = dir.join("launch.gemini.json");
        let agy_path = dir.join("launch.antigravity.json");

        assert_ne!(
            launch_state_file(TargetId::Gemini),
            launch_state_file(TargetId::Antigravity)
        );
        assert!(launch_state_file(TargetId::Gemini)
            .to_string_lossy()
            .ends_with("launch.gemini.json"));
        assert!(launch_state_file(TargetId::Antigravity)
            .to_string_lossy()
            .ends_with("launch.antigravity.json"));

        let gem_state = LaunchState {
            pid: 1001,
            start_time_unix_ms: 1766780000000,
            injected: true,
            proxy_url: "http://127.0.0.1:7897".to_string(),
            force_http1: false,
            disable_quic: false,
        };
        let agy_state = LaunchState {
            pid: 2002,
            start_time_unix_ms: 1766780005000,
            injected: true,
            proxy_url: "http://127.0.0.1:7898".to_string(),
            force_http1: true,
            disable_quic: true,
        };

        save_launch_state(&gem_path, &gem_state).unwrap();
        save_launch_state(&agy_path, &agy_state).unwrap();

        assert_eq!(read_launch_state(&gem_path), Some(gem_state.clone()));
        assert_eq!(read_launch_state(&agy_path), Some(agy_state.clone()));

        // Clearing gemini does not affect antigravity
        clear_launch_state(&gem_path).unwrap();
        assert_eq!(read_launch_state(&gem_path), None);
        assert_eq!(read_launch_state(&agy_path), Some(agy_state));

        let _ = fs::remove_dir_all(&dir);
    }
}
