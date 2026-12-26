use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::IpAddr;

pub const AUTO_REFRESH_OPTIONS: [u32; 4] = [0, 15, 30, 60];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetId {
    Gemini,
    Antigravity,
}

impl TargetId {
    pub fn as_str(self) -> &'static str {
        match self {
            TargetId::Gemini => "gemini",
            TargetId::Antigravity => "antigravity",
        }
    }

    pub fn from_str_id(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "gemini" => Some(TargetId::Gemini),
            "antigravity" => Some(TargetId::Antigravity),
            _ => None,
        }
    }
}

impl fmt::Display for TargetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Default for TargetId {
    fn default() -> Self {
        TargetId::Gemini
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlatformKind {
    Windows,
    MacOs,
    Linux,
}

impl PlatformKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PlatformKind::Windows => "windows",
            PlatformKind::MacOs => "macos",
            PlatformKind::Linux => "linux",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomAppPaths {
    pub gemini: String,
    pub antigravity: String,
}

impl CustomAppPaths {
    pub fn get(&self, target: TargetId) -> &str {
        match target {
            TargetId::Gemini => &self.gemini,
            TargetId::Antigravity => &self.antigravity,
        }
    }

    pub fn set(&mut self, target: TargetId, path: String) {
        match target {
            TargetId::Gemini => self.gemini = path,
            TargetId::Antigravity => self.antigravity = path,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub host: String,
    pub port: u16,
    pub language: String,
    pub auto_refresh_seconds: u32,
    pub selected_target: TargetId,
    pub antigravity_force_http1: bool,
    pub antigravity_disable_quic: bool,
    pub custom_app_paths: CustomAppPaths,
    #[serde(skip)]
    pub loaded_from_file: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 7897,
            language: "auto".to_string(),
            auto_refresh_seconds: 30,
            selected_target: TargetId::Gemini,
            antigravity_force_http1: true,
            antigravity_disable_quic: false,
            custom_app_paths: CustomAppPaths::default(),
            loaded_from_file: false,
        }
    }
}

impl Settings {
    pub fn default_for_platform(platform: PlatformKind) -> Self {
        let mut s = Self::default();
        if platform == PlatformKind::Linux {
            s.selected_target = TargetId::Antigravity;
        }
        s
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchState {
    pub pid: u32,
    pub start_time_unix_ms: i64,
    pub injected: bool,
    pub proxy_url: String,
    pub force_http1: bool,
    pub disable_quic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortDetection {
    pub host: String,
    pub port: u16,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemProxyStatus {
    Enabled,
    Disabled,
    Unparsable,
    UnsupportedDesktop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemProxyInfo {
    pub status: SystemProxyStatus,
    pub raw: String,
    pub host: String,
    pub port: u16,
}

impl Default for SystemProxyInfo {
    fn default() -> Self {
        Self::disabled()
    }
}

impl SystemProxyInfo {
    pub fn disabled() -> Self {
        Self {
            status: SystemProxyStatus::Disabled,
            raw: String::new(),
            host: String::new(),
            port: 0,
        }
    }

    pub fn enabled(raw: impl Into<String>, host: impl Into<String>, port: u16) -> Self {
        Self {
            status: SystemProxyStatus::Enabled,
            raw: raw.into(),
            host: host.into(),
            port,
        }
    }

    pub fn unparsable(raw: impl Into<String>) -> Self {
        Self {
            status: SystemProxyStatus::Unparsable,
            raw: raw.into(),
            host: String::new(),
            port: 0,
        }
    }

    pub fn unsupported_desktop() -> Self {
        Self {
            status: SystemProxyStatus::UnsupportedDesktop,
            raw: String::new(),
            host: String::new(),
            port: 0,
        }
    }

    pub fn has_endpoint(&self) -> bool {
        self.status == SystemProxyStatus::Enabled && !self.host.is_empty() && self.port > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TunState {
    On,
    Off,
    Unknown,
}

impl Default for TunState {
    fn default() -> Self {
        TunState::Unknown
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArgoState {
    pub exists: bool,
    pub valid: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckLevel {
    Ok,
    Warn,
    Fail,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckItem {
    pub key: String,
    pub label: String,
    pub detail: String,
    pub level: CheckLevel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TcpConnectionInfo {
    pub pid: u32,
    pub local_addr: IpAddr,
    pub local_port: u16,
    pub remote_addr: IpAddr,
    pub remote_port: u16,
    pub state: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UdpEndpointInfo {
    pub pid: u32,
    pub local_addr: IpAddr,
    pub local_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub start_time_unix_ms: Option<i64>,
    pub exe_path: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppProbe {
    pub process_count: usize,
    pub has_sidecar: bool,
    pub sidecar_process_names: Vec<String>,
    pub launched_by_helper: bool,
    pub launched_with_proxy: bool,
    pub launched_proxy_url: String,
    pub launched_proxy_matches: bool,
    pub tcp_table_ok: bool,
    pub sidecar_established: usize,
    pub public_established: usize,
    pub udp_table_ok: bool,
    pub non_loopback_udp_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusReport {
    pub target: TargetId,
    pub host: String,
    pub port: u16,
    pub proxy_url: String,
    pub checked_at: String,
    pub ready: bool,
    pub tun_on: bool,
    pub udp_warning: bool,
    pub not_ready_count: usize,
    pub items: Vec<CheckItem>,
    pub probe: AppProbe,
    pub sys_proxy: SystemProxyInfo,
    pub tun_state: TunState,
    pub port_listening: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpResult {
    pub ok: bool,
    pub message: String,
}

impl OpResult {
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: message.into(),
        }
    }

    pub fn failure(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_serialization_snake_case() {
        let s = Settings::default();
        let json = serde_json::to_string(&s).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["host"], "127.0.0.1");
        assert_eq!(v["port"], 7897);
        assert_eq!(v["language"], "auto");
        assert_eq!(v["auto_refresh_seconds"], 30);
        assert_eq!(v["selected_target"], "gemini");
        assert_eq!(v["antigravity_force_http1"], true);
        assert_eq!(v["antigravity_disable_quic"], false);
        assert_eq!(v["custom_app_paths"]["gemini"], "");
        assert_eq!(v["custom_app_paths"]["antigravity"], "");
        assert!(v.get("loaded_from_file").is_none());
    }

    #[test]
    fn test_settings_default_for_linux() {
        let s = Settings::default_for_platform(PlatformKind::Linux);
        assert_eq!(s.selected_target, TargetId::Antigravity);
        assert_eq!(AUTO_REFRESH_OPTIONS, [0, 15, 30, 60]);
    }

    #[test]
    fn test_target_id_parsing() {
        assert_eq!(TargetId::from_str_id("gemini"), Some(TargetId::Gemini));
        assert_eq!(TargetId::from_str_id("ANTIGRAVITY"), Some(TargetId::Antigravity));
        assert_eq!(TargetId::from_str_id("other"), None);
    }
}
