use crate::models::{PlatformKind, TargetId};
use crate::proxy::{normalize_chromium_proxy_url, NO_PROXY_BYPASS_CHROMIUM, NO_PROXY_DEFAULT};

#[derive(Debug, Clone)]
pub struct AppProfile {
    pub id: TargetId,
    pub display_name: &'static str,
    pub supported_platforms: &'static [PlatformKind],
    pub has_argo_switch: bool,
    pub process_names: &'static [&'static str],
    pub sidecar_names: &'static [&'static str],
    pub sidecar_prefixes: &'static [&'static str],
    pub chromium_proxy_flags: bool,
    pub inject_all_proxy: bool,
    pub supports_force_http1: bool,
    pub supports_disable_quic: bool,
    pub launch_state_filename: &'static str,
    pub warn_workspace_interrupt: bool,
}

static PROFILES: [AppProfile; 2] = [
    AppProfile {
        id: TargetId::Gemini,
        display_name: "Gemini",
        supported_platforms: &[PlatformKind::Windows, PlatformKind::MacOs],
        has_argo_switch: true,
        process_names: &[
            "Gemini",
            "GeminiConnector",
            "GeminiAppLauncher",
            "GeminiCrashpadHandler",
        ],
        sidecar_names: &["GeminiConnector"],
        sidecar_prefixes: &[],
        chromium_proxy_flags: false,
        inject_all_proxy: false,
        supports_force_http1: false,
        supports_disable_quic: false,
        launch_state_filename: "launch.gemini.json",
        warn_workspace_interrupt: false,
    },
    AppProfile {
        id: TargetId::Antigravity,
        display_name: "Antigravity",
        supported_platforms: &[
            PlatformKind::Windows,
            PlatformKind::MacOs,
            PlatformKind::Linux,
        ],
        has_argo_switch: false,
        process_names: &[
            "Antigravity",
            "language_server",
            "language_server_windows_x64",
            "language_server_macos_arm",
            "language_server_macos_x64",
            "language_server_linux_x64",
            "language_server_linux_arm",
            "agy-desktop-helper",
            "agy-desktop-rtc",
        ],
        sidecar_names: &[
            "language_server",
            "language_server_windows_x64",
            "language_server_macos_arm",
            "language_server_macos_x64",
            "language_server_linux_x64",
            "language_server_linux_arm",
            "agy-desktop-helper",
            "agy-desktop-rtc",
        ],
        sidecar_prefixes: &["language_server"],
        chromium_proxy_flags: true,
        inject_all_proxy: true,
        supports_force_http1: true,
        supports_disable_quic: true,
        launch_state_filename: "launch.antigravity.json",
        warn_workspace_interrupt: true,
    },
];

pub fn profiles() -> &'static [AppProfile] {
    &PROFILES
}

pub fn profile_for(target: TargetId) -> &'static AppProfile {
    match target {
        TargetId::Gemini => &PROFILES[0],
        TargetId::Antigravity => &PROFILES[1],
    }
}

pub fn supported_targets(platform: PlatformKind) -> Vec<TargetId> {
    PROFILES
        .iter()
        .filter(|p| p.supported_platforms.contains(&platform))
        .map(|p| p.id)
        .collect()
}

pub fn default_target(platform: PlatformKind) -> TargetId {
    match platform {
        PlatformKind::Linux => TargetId::Antigravity,
        PlatformKind::Windows | PlatformKind::MacOs => TargetId::Gemini,
    }
}

/// Merges `http2client=0` into an optional parent `GODEBUG` environment string.
///
/// Preserves unrelated tokens in order, overrides any existing `http2client=*`
/// token to `http2client=0` without leaving duplicates, and strips empty or
/// whitespace-only tokens so the output never contains malformed commas.
pub fn merge_godebug(existing: Option<&str>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut http2_inserted = false;

    if let Some(raw) = existing {
        for part in raw.split(',') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((key, _value)) = trimmed.split_once('=') {
                if key.trim().eq_ignore_ascii_case("http2client") {
                    if !http2_inserted {
                        out.push("http2client=0".to_string());
                        http2_inserted = true;
                    }
                    continue;
                }
            } else if trimmed.eq_ignore_ascii_case("http2client") {
                if !http2_inserted {
                    out.push("http2client=0".to_string());
                    http2_inserted = true;
                }
                continue;
            }

            let token = trimmed.to_string();
            if !out.iter().any(|existing_tok| existing_tok == &token) {
                out.push(token);
            }
        }
    }

    if !http2_inserted {
        out.push("http2client=0".to_string());
    }

    out.join(",")
}

pub fn build_launch_args(
    profile: &AppProfile,
    proxy_url: &str,
    disable_quic: bool,
) -> Vec<String> {
    if !profile.chromium_proxy_flags {
        return Vec::new();
    }

    let normalized = normalize_chromium_proxy_url(proxy_url);
    let mut args = vec![
        format!("--proxy-server={normalized}"),
        format!("--proxy-bypass-list={NO_PROXY_BYPASS_CHROMIUM}"),
    ];
    if disable_quic && profile.supports_disable_quic {
        args.push("--disable-quic".to_string());
    }
    args
}

pub fn build_proxy_env(
    profile: &AppProfile,
    platform: PlatformKind,
    proxy_url: &str,
    force_http1: bool,
    existing_godebug: Option<&str>,
) -> Vec<(String, String)> {
    let mut env = Vec::new();
    let url = proxy_url.trim().to_string();
    let no_proxy = NO_PROXY_DEFAULT.to_string();

    env.push(("HTTP_PROXY".to_string(), url.clone()));
    env.push(("HTTPS_PROXY".to_string(), url.clone()));
    if profile.inject_all_proxy {
        env.push(("ALL_PROXY".to_string(), url.clone()));
    }
    env.push(("NO_PROXY".to_string(), no_proxy.clone()));

    if platform != PlatformKind::Windows {
        env.push(("http_proxy".to_string(), url.clone()));
        env.push(("https_proxy".to_string(), url.clone()));
        if profile.inject_all_proxy {
            env.push(("all_proxy".to_string(), url));
        }
        env.push(("no_proxy".to_string(), no_proxy));
    }

    if profile.supports_force_http1 && force_http1 {
        env.push(("GODEBUG".to_string(), merge_godebug(existing_godebug)));
    }

    env
}

pub fn proxy_env_keys_to_clear() -> &'static [&'static str] {
    &[
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
        "no_proxy",
    ]
}

fn normalize_proc_basename(name: &str) -> String {
    let trimmed = name.trim();
    let basename = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed);
    let lower = basename.to_ascii_lowercase();
    if let Some(stripped) = lower.strip_suffix(".exe") {
        stripped.to_string()
    } else {
        lower
    }
}

fn matches_prefix_list(normalized: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| {
        let p = prefix.to_ascii_lowercase();
        if normalized == p {
            return true;
        }
        if let Some(rest) = normalized.strip_prefix(&p) {
            return rest.starts_with('_') || rest.starts_with('-');
        }
        false
    })
}

pub fn matches_process_name(profile: &AppProfile, name: &str) -> bool {
    let normalized = normalize_proc_basename(name);
    if normalized.is_empty() {
        return false;
    }
    profile
        .process_names
        .iter()
        .any(|candidate| normalized.eq_ignore_ascii_case(candidate))
        || matches_prefix_list(&normalized, profile.sidecar_prefixes)
}

pub fn matches_sidecar_name(profile: &AppProfile, name: &str) -> bool {
    let normalized = normalize_proc_basename(name);
    if normalized.is_empty() {
        return false;
    }
    profile
        .sidecar_names
        .iter()
        .any(|candidate| normalized.eq_ignore_ascii_case(candidate))
        || matches_prefix_list(&normalized, profile.sidecar_prefixes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_profile_supported_targets() {
        assert_eq!(
            supported_targets(PlatformKind::Linux),
            vec![TargetId::Antigravity]
        );
        assert_eq!(default_target(PlatformKind::Linux), TargetId::Antigravity);

        assert_eq!(
            supported_targets(PlatformKind::Windows),
            vec![TargetId::Gemini, TargetId::Antigravity]
        );
        assert_eq!(default_target(PlatformKind::Windows), TargetId::Gemini);

        assert_eq!(
            supported_targets(PlatformKind::MacOs),
            vec![TargetId::Gemini, TargetId::Antigravity]
        );
        assert_eq!(default_target(PlatformKind::MacOs), TargetId::Gemini);
    }

    #[test]
    fn test_profile_process_and_sidecar_matching() {
        let agy = profile_for(TargetId::Antigravity);
        for name in [
            "Antigravity",
            "Antigravity.exe",
            "antigravity.EXE",
            "C:\\Users\\demo\\Programs\\Antigravity\\Antigravity.exe",
            "language_server",
            "language_server.exe",
            "language_server_windows_x64.exe",
            "language_server_linux_x64",
            "language_server_linux_arm64",
            "agy-desktop-helper",
            "agy-desktop-helper.exe",
            "agy-desktop-rtc.exe",
        ] {
            assert!(matches_process_name(agy, name), "expected match for {name}");
        }
        assert!(!matches_process_name(agy, "Gemini.exe"));
        assert!(!matches_process_name(agy, "chrome"));
        assert!(!matches_process_name(agy, "my_language_server"));

        assert!(!matches_sidecar_name(agy, "Antigravity.exe"));
        assert!(matches_sidecar_name(agy, "language_server.exe"));
        assert!(matches_sidecar_name(agy, "language_server_linux_x64"));
        assert!(matches_sidecar_name(agy, "language_server_macos_arm"));
        assert!(matches_sidecar_name(agy, "agy-desktop-helper"));
        assert!(matches_sidecar_name(agy, "agy-desktop-rtc.exe"));

        let gem = profile_for(TargetId::Gemini);
        for name in [
            "Gemini",
            "Gemini.exe",
            "GeminiConnector.exe",
            "GeminiAppLauncher",
            "GeminiCrashpadHandler.exe",
        ] {
            assert!(matches_process_name(gem, name), "expected match for {name}");
        }
        assert!(!matches_process_name(gem, "Antigravity.exe"));
        assert!(matches_sidecar_name(gem, "GeminiConnector.exe"));
        assert!(!matches_sidecar_name(gem, "Gemini.exe"));
    }

    #[test]
    fn test_build_launch_args() {
        let gem = profile_for(TargetId::Gemini);
        assert!(build_launch_args(gem, "http://127.0.0.1:7897", true).is_empty());

        let agy = profile_for(TargetId::Antigravity);
        assert_eq!(
            build_launch_args(agy, "http://127.0.0.1:7897", false),
            vec![
                "--proxy-server=http://127.0.0.1:7897".to_string(),
                "--proxy-bypass-list=localhost;127.0.0.1;::1".to_string(),
            ]
        );
        assert_eq!(
            build_launch_args(agy, "http://127.0.0.1:7897", true),
            vec![
                "--proxy-server=http://127.0.0.1:7897".to_string(),
                "--proxy-bypass-list=localhost;127.0.0.1;::1".to_string(),
                "--disable-quic".to_string(),
            ]
        );
        assert_eq!(
            build_launch_args(agy, "socks5h://127.0.0.1:7897", false),
            vec![
                "--proxy-server=socks5://127.0.0.1:7897".to_string(),
                "--proxy-bypass-list=localhost;127.0.0.1;::1".to_string(),
            ]
        );
    }

    #[test]
    fn test_build_proxy_env_os_casing() {
        let gem = profile_for(TargetId::Gemini);
        let agy = profile_for(TargetId::Antigravity);

        let win_gem: HashMap<String, String> =
            build_proxy_env(gem, PlatformKind::Windows, "http://127.0.0.1:7897", true, None)
                .into_iter()
                .collect();
        assert_eq!(
            win_gem.get("HTTP_PROXY").map(String::as_str),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            win_gem.get("HTTPS_PROXY").map(String::as_str),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            win_gem.get("NO_PROXY").map(String::as_str),
            Some("localhost,127.0.0.1,::1")
        );
        assert!(!win_gem.contains_key("ALL_PROXY"));
        assert!(!win_gem.contains_key("http_proxy"));
        assert!(!win_gem.contains_key("GODEBUG"));

        let win_agy: HashMap<String, String> = build_proxy_env(
            agy,
            PlatformKind::Windows,
            "http://127.0.0.1:7897",
            true,
            Some("madvdontneed=1"),
        )
        .into_iter()
        .collect();
        assert_eq!(
            win_agy.get("ALL_PROXY").map(String::as_str),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            win_agy.get("GODEBUG").map(String::as_str),
            Some("madvdontneed=1,http2client=0")
        );
        assert!(!win_agy.contains_key("all_proxy"));

        let linux_agy: HashMap<String, String> = build_proxy_env(
            agy,
            PlatformKind::Linux,
            "http://127.0.0.1:7897",
            false,
            None,
        )
        .into_iter()
        .collect();
        for key in [
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
        ] {
            assert_eq!(
                linux_agy.get(key).map(String::as_str),
                Some("http://127.0.0.1:7897")
            );
        }
        assert_eq!(
            linux_agy.get("NO_PROXY").map(String::as_str),
            Some("localhost,127.0.0.1,::1")
        );
        assert_eq!(
            linux_agy.get("no_proxy").map(String::as_str),
            Some("localhost,127.0.0.1,::1")
        );
        assert!(!linux_agy.contains_key("GODEBUG"));

        let mac_gem: HashMap<String, String> =
            build_proxy_env(gem, PlatformKind::MacOs, "http://127.0.0.1:7897", false, None)
                .into_iter()
                .collect();
        assert!(mac_gem.contains_key("HTTP_PROXY"));
        assert!(mac_gem.contains_key("http_proxy"));
        assert!(!mac_gem.contains_key("ALL_PROXY"));
        assert!(!mac_gem.contains_key("all_proxy"));
    }

    #[test]
    fn test_merge_godebug_edge_cases() {
        // Review Focus #4
        assert_eq!(merge_godebug(None), "http2client=0");
        assert_eq!(merge_godebug(Some("")), "http2client=0");
        assert_eq!(merge_godebug(Some(" , , ")), "http2client=0");
        assert_eq!(
            merge_godebug(Some("madvdontneed=1")),
            "madvdontneed=1,http2client=0"
        );
        let overridden = merge_godebug(Some("http2client=1,foo=bar"));
        assert!(!overridden.contains("http2client=1"));
        assert_eq!(overridden, "http2client=0,foo=bar");

        assert_eq!(
            merge_godebug(Some(" , http2client=0 , , madvdontneed=1 , ")),
            "http2client=0,madvdontneed=1"
        );
        assert_eq!(
            merge_godebug(Some("foo=1, http2client = 1, http2client=0, foo=1, bar=2")),
            "foo=1,http2client=0,bar=2"
        );
        assert_eq!(
            merge_godebug(Some("HTTP2CLIENT=1,netdns=go")),
            "http2client=0,netdns=go"
        );
    }
}
