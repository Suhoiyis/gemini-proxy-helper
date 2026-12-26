# Google AI Proxy Helper (v2.0.0) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rewrite `gemini-proxy-helper` (v0.1.x WinForms) into `google-ai-proxy-helper` v2.0.0 — a cross-platform (Windows, macOS, Linux) Rust + Tauri v2 desktop utility and companion pure-CLI binary supporting both **Gemini desktop** and **Antigravity** via process-scoped proxy injection without TUN or global environment pollution, while archiving the legacy WinForms app intact.

**Architecture:** One shared pure-Rust library (`crates/proxy-helper-core`, zero Tauri/GUI dependency) holds `AppProfile`, settings/launch-state/Argo config ops, proxy/YAML detection, cross-platform `PlatformAdapter` trait + pure parsers + OS backends, TCP/UDP leak probe (with IPv4-mapped IPv6 normalization), status state machine, and CLI engine. Two thin binaries consume it: `google-ai-proxy-helper` (`src-tauri/`, pure Tauri v2 GUI + zero-dependency Vanilla HTML/CSS/ES Module `ui/`) and `google-ai-proxy-helper-cli` (`crates/proxy-helper-cli/`, standard console binary with zero `webkit2gtk`/`gtk3` dependency on Linux and true blocking stdout/exit-codes on Windows).

**Tech Stack:** Rust (`rustc 1.101+` / Cargo workspace), `serde` / `serde_json`, `chrono` (or `time`), `windows-sys` (Windows only), `sysinfo` / `libc` (Unix), Tauri v2 + `tauri-plugin-dialog`, Vanilla HTML/CSS/ES Module JS (`withGlobalTauri: true`, zero `node_modules`), GitHub Actions (Windows/macOS/Linux matrix).

**Spec:** `docs/superpowers/specs/2026-12-27-google-ai-proxy-helper-design.md`

## Global Constraints

- **Product naming:** Display name `Google AI Proxy Helper` / `Google AI 代理助手`; pure GUI binary `google-ai-proxy-helper` (`.exe` on Windows); pure CLI binary `google-ai-proxy-helper-cli` (`.exe` on Windows); Tauri Bundle ID `io.github.suhoiyis.google-ai-proxy-helper`; version `2.0.0`.
- **Legacy archive:** Preserve commit `8a37b58` (current WinForms v0.1.x codebase) on branch `legacy/winforms` with tag `v0.1.1-winforms-legacy` before deleting WinForms files from `main`.
- **Two-binary separation:** `google-ai-proxy-helper` is pure GUI only (no CLI argument parsing, no `AttachConsole`/`WriteConsoleW`); `google-ai-proxy-helper-cli` owns all CLI logic and uses standard UTF-8 stdout/stderr across all three OSes with zero `libwebkit2gtk-4.1`/`libgtk-3` linkage on Linux.
- **Zero heavy frontend:** `ui/` uses plain HTML + CSS + ES Module JS with `withGlobalTauri: true`; zero `node_modules`, zero JS bundler.
- **No-intrusion invariants:** Zero network requests, zero telemetry, zero tray/daemon/autostart, never write to target app install directories, never patch executables/`.asar`/shortcuts, never modify macOS/Linux shell dotfiles (`.bashrc`/`.zshrc`/`.profile`), never inject DLLs or require admin/root.
- **Proxy scope (v2.0.0):** HTTP proxy only (`http://<host>:<port>`); keep `normalize_chromium_proxy_url` mapping `socks5h://` -> `socks5://` helper for future expansion.
- **Address normalization:** Normalize IPv4-mapped IPv6 (`::ffff:a.b.c.d`) to IPv4 BEFORE loopback, non-public IP, target proxy, and non-loopback UDP checks in `probe.rs`.
- **Linux process & launch invariants:** Match processes using `/proc/<pid>/cmdline` (`argv[0]` basename) and `/proc/<pid>/exe` target filename BEFORE falling back to 15-byte-truncated `/proc/<pid>/comm`; check `gsettings get org.gnome.system.proxy mode` equals `'manual'` before reading host/port; reconcile real main PID (up to ~2s scan) when launching via shell wrapper script.
- **Windows registry invariant:** Enumerate `HKCU\Environment` case-insensitively for `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, `NO_PROXY` and delete exact existing value names across `CheckEnv`, `Apply`, `Launch`, and `Rollback` (broadcast `WM_SETTINGCHANGE("Environment")` once if anything was deleted).
- **Platform target availability:** Windows & macOS support `gemini` + `antigravity` (default `gemini`); Linux supports `antigravity` only (GUI hides `Gemini`; CLI `--target gemini` returns exit code `2`).
- **CLI exit codes:** `0` = ready/ok/help (including advisory UDP warning); `1` = not ready / TUN on / runtime error / `--out` failure; `2` = invalid args or unsupported target on current OS.
- **Data directories:** Windows `%LOCALAPPDATA%\GoogleAIProxyHelper\`, macOS `~/Library/Application Support/GoogleAIProxyHelper/`, Linux `$XDG_DATA_HOME/google-ai-proxy-helper/` (fallback `~/.local/share/google-ai-proxy-helper/`).
- **Release baseline:** Single native architecture per runner, unsigned/ad-hoc signed (`windows-latest` x86_64 `.exe`/`.msi` + CLI `.exe`; `macos-latest` arm64 `.dmg` + CLI; `ubuntu-22.04` x86_64 `.AppImage`/`.deb` + CLI).

## Review Focus

1. **Corrupt or non-object JSON configs (`sys_preferences.json` / `settings.json`):** `apply_argo` and `rollback_argo` must return an error without overwriting or creating a partial file; `Settings::load` must silently fall back to defaults without panicking (pinned in Task 3).
2. **Windows legacy `GeminiProxyHelper\settings.json` read-only migration:** PascalCase fields (`Host`, `Port`, `Language`, `AutoRefreshSeconds`) with out-of-range port (`99999`) or unknown refresh interval (`45`) must clamp/ignore invalid values and never write/delete the legacy file (pinned in Task 3).
3. **Linux `/proc/<pid>` unreadable entries & 15-byte `comm` truncation:** Missing/EACCES `/proc/<pid>/cmdline` or `/proc/<pid>/exe` must be skipped gracefully without aborting enumeration, and `agy-desktop-helper` / `language_server_linux_x64` must match via `cmdline`/`exe` even when `comm` is truncated to `agy-desktop-hel` / `language_server` (pinned in Task 4).
4. **Antigravity `GODEBUG` merging edge cases:** Merging into empty env, existing unrelated tokens (`madvdontneed=1`), existing `http2client=1` (must override to `http2client=0`), and duplicate/whitespace tokens without producing malformed commas (pinned in Task 2).
5. **Dual-stack network table encoding:** Linux `/proc/net/tcp6` little-endian 32-bit word hex IPv4-mapped IPv6 (`0000000000000000FFFF00000100007F:1ED9` -> `127.0.0.1:7897`) and macOS `lsof -F` `[::ffff:127.0.0.1]:7897` must both decode cleanly and match target proxy `127.0.0.1:7897` without triggering direct-leak false positives (pinned in Task 4).

---

### Task 1: Archive Legacy WinForms & Scaffold Cargo Workspace (M0)

**Files:**
- Create: `Cargo.toml`
- Create: `crates/proxy-helper-core/Cargo.toml`
- Create: `crates/proxy-helper-core/src/lib.rs`
- Create: `crates/proxy-helper-cli/Cargo.toml`
- Create: `crates/proxy-helper-cli/src/main.rs`
- Modify (remove from `main` after archiving to `legacy/winforms`): `src/`, `tests/`, `build/`, `.github/workflows/ci.yml`
- Keep on `main`: `assets/`, `docs/`, `LICENSE`, `README.md`, `.gitignore`

**Interfaces:**
- Produces: Cargo workspace compiling `proxy-helper-core` (lib) and `google-ai-proxy-helper-cli` (bin). Note: `src-tauri` is added to workspace `members` in Task 7 so Tasks 2–6 stay fast and free of Tauri/WebView compilation.

- [ ] **Step 1: Archive commit `8a37b58` to branch `legacy/winforms` and tag `v0.1.1-winforms-legacy`**

Run:
```powershell
git branch legacy/winforms 8a37b58
git tag -a v0.1.1-winforms-legacy 8a37b58 -m "Archive legacy Windows-only WinForms v0.1.x"
git branch -l legacy/winforms; git tag -l v0.1.1-winforms-legacy
```
Expected: Both `legacy/winforms` and `v0.1.1-winforms-legacy` point to `8a37b58` (do NOT push yet unless user asks).

- [ ] **Step 2: Commit v2 research/spec/plan docs on `main` before removing legacy files**

Run:
```powershell
git add docs/ANTIGRAVITY_RESEARCH.md docs/superpowers/
git commit -m "docs: add Antigravity research, v2 design spec, and implementation plan"
```
Expected: Clean commit on `main`; `legacy/winforms` remains untouched at `8a37b58`.

- [ ] **Step 3: Remove legacy WinForms build artifacts/sources from `main` and scaffold Cargo workspace**

Remove `src/`, `tests/`, `build/`, and update `.gitignore` to ignore `target/`, `src-tauri/gen/`, and `dist/`.
Create:
- Root `Cargo.toml`: workspace with `members = ["crates/proxy-helper-core", "crates/proxy-helper-cli"]`, `resolver = "2"`, shared `[workspace.package]` (`version = "2.0.0"`, `edition = "2021"`, `license = "MIT"`).
- `crates/proxy-helper-core/Cargo.toml`: deps `serde` (derive), `serde_json`; target deps `windows-sys` (Win32 features: `Win32_Foundation`, `Win32_System_Registry`, `Win32_System_Threading`, `Win32_System_Diagnostics_ToolHelp`, `Win32_NetworkManagement_IpHelper`, `Win32_Networking_WinSock`, `Win32_UI_WindowsAndMessaging`) on `cfg(windows)`, `libc` on `cfg(unix)`, `sysinfo` on `cfg(target_os = "macos")`.
- `crates/proxy-helper-core/src/lib.rs`: minimal crate root placeholder.
- `crates/proxy-helper-cli/Cargo.toml`: package name `proxy-helper-cli`, `[[bin]] name = "google-ai-proxy-helper-cli"`, dep `proxy-helper-core = { path = "../proxy-helper-core" }`.
- `crates/proxy-helper-cli/src/main.rs`: minimal `fn main() {}` stub.

- [ ] **Step 4: Verify workspace builds cleanly**

Run: `cargo check --workspace`
Expected: PASS with exit code `0`.

- [ ] **Step 5: Commit workspace scaffold**

Run:
```powershell
git add -A
git commit -m "chore: archive legacy WinForms on branch and scaffold Rust workspace"
```

---

### Task 2: Core Models, `AppProfile`, Proxy/YAML Parsing & Port Detection

**Files:**
- Create: `crates/proxy-helper-core/src/models.rs`
- Create: `crates/proxy-helper-core/src/profile.rs`
- Create: `crates/proxy-helper-core/src/proxy.rs`
- Modify: `crates/proxy-helper-core/src/lib.rs` (export `models`, `profile`, `proxy`)

**Interfaces:**
- Produces:
  - `models::{TargetId (Gemini | Antigravity), PlatformKind (Windows | MacOs | Linux), Settings, CustomAppPaths, LaunchState, PortDetection, SystemProxyStatus (Enabled | Disabled | Unparsable | UnsupportedDesktop), SystemProxyInfo, TunState (On | Off | Unknown), ArgoState, CheckLevel (Ok | Warn | Fail | Info), CheckItem, AppProbe, StatusReport, OpResult, TcpConnectionInfo, UdpEndpointInfo, ProcessInfo}` — all `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]` where appropriate (`Settings` fields snake_case matching spec Section 4; `AUTO_REFRESH_OPTIONS: [u32; 4] = [0, 15, 30, 60]`).
  - `profile::{AppProfile, profiles(), profile_for(TargetId) -> &'static AppProfile, supported_targets(PlatformKind) -> Vec<TargetId>, default_target(PlatformKind) -> TargetId, merge_godebug(existing: Option<&str>) -> String, build_launch_args(profile: &AppProfile, proxy_url: &str, disable_quic: bool) -> Vec<String>, build_proxy_env(profile: &AppProfile, platform: PlatformKind, proxy_url: &str, force_http1: bool, existing_godebug: Option<&str>) -> Vec<(String, String)>, proxy_env_keys_to_clear() -> &'static [&'static str], matches_process_name(profile: &AppProfile, name: &str) -> bool, matches_sidecar_name(profile: &AppProfile, name: &str) -> bool}`.
  - `proxy::{NO_PROXY_DEFAULT, NO_PROXY_BYPASS_CHROMIUM, is_valid_host(host: &str) -> bool, normalize_host(host: &str) -> String, hosts_equivalent(a: &str, b: &str) -> bool, format_endpoint(host: &str, port: u16) -> String, proxy_url(host: &str, port: u16) -> String, normalize_proxy_url(url: &str) -> Option<(String, String, u16)>, proxy_urls_equivalent(a: &str, b: &str) -> bool, normalize_chromium_proxy_url(url: &str) -> String, try_parse_proxy_server(raw: &str) -> Option<(String, u16)>, parse_clash_mixed_port(content: &str) -> Option<u16>, parse_clash_mixed_port_file(path: &Path) -> Option<u16>, parse_verge_tun_state(content: &str) -> TunState, parse_runtime_tun_state(content: &str) -> TunState, read_tun_state_in_dir(clash_dir: &Path) -> TunState, detect_port_from_inputs(settings: &Settings, settings_loaded: bool, sys_proxy: &SystemProxyInfo, clash_dir: Option<&Path>) -> PortDetection, is_listening(host: &str, port: u16) -> bool}`.

- [ ] **Step 1: Write failing unit tests in `models.rs`, `profile.rs`, and `proxy.rs`**

Cover:
- `test_try_parse_proxy_server`: plain `127.0.0.1:7897`, `http://127.0.0.1:8080/`, `[::1]:7897`, `http=127.0.0.1:7897;https=127.0.0.1:7898;socks=127.0.0.1:1080` (prefers http), `https=...;socks=...` (fallback https), rejects `socks=...`, `socks5://...`, `socks4://...`, invalid ports (`0`, `65536`, `abc`), malformed hosts.
- `test_host_and_proxy_url_equivalence`: `localhost` == `127.0.0.1`, `[::1]` == `::1`, `HTTP://LOCALHOST:7897/` == `http://127.0.0.1:7897`, `socks5h://127.0.0.1:7897` -> `socks5://127.0.0.1:7897` via `normalize_chromium_proxy_url`.
- `test_parse_clash_mixed_port_and_tun_state`: comments, quotes, BOM, `verge.yaml` `enable_tun_mode: true/false`, fallback `clash-verge.yaml` `tun:\n  enable: true`, non-nested `enable:` ignored.
- `test_detect_port_precedence`: system proxy > clash `mixed-port` > saved (`settings_loaded == true`) > default `7897`.
- `test_is_listening_ipv4_ipv6`: bind ephemeral `TcpListener` on `127.0.0.1:0` and assert true, closed port false.
- `test_profile_supported_targets`: Linux returns `[Antigravity]` (default `Antigravity`); Windows/macOS return `[Gemini, Antigravity]` (default `Gemini`).
- `test_profile_process_and_sidecar_matching`: matches `Antigravity`, `language_server`, `language_server_windows_x64`, `language_server_linux_x64`, `agy-desktop-helper`, `agy-desktop-rtc` (case-insensitive, strips `.exe`); Gemini matches `Gemini`, `GeminiConnector`, `GeminiAppLauncher`, `GeminiCrashpadHandler`.
- `test_build_launch_args`: Gemini empty; Antigravity includes `--proxy-server=http://127.0.0.1:7897`, `--proxy-bypass-list=localhost;127.0.0.1;::1`, and `--disable-quic` only when requested; `socks5h://` normalized to `socks5://`.
- `test_build_proxy_env_os_casing`: Windows emits uppercase only (`HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`, plus `ALL_PROXY` for Antigravity); macOS/Linux emit both uppercase and lowercase.
- `test_merge_godebug_edge_cases` *(Review Focus #4)*: `None` -> `"http2client=0"`; `Some("madvdontneed=1")` -> `"madvdontneed=1,http2client=0"`; `Some("http2client=1,foo=bar")` -> `"foo=bar,http2client=0"` (or `http2client=0` replacing `http2client=1`, no `http2client=1` left); `Some(" , http2client=0 , , madvdontneed=1 , ")` -> `"http2client=0,madvdontneed=1"` (deduplicated, no empty tokens).

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p proxy-helper-core`
Expected: FAIL (modules not defined yet).

- [ ] **Step 3: Implement `models.rs`, `profile.rs`, and `proxy.rs`**

Use clean zero-panic parsing; `NO_PROXY_DEFAULT = "localhost,127.0.0.1,::1"`; `NO_PROXY_BYPASS_CHROMIUM = "localhost;127.0.0.1;::1"`; `is_listening` uses `TcpStream::connect_timeout` with 300ms timeout mapping `0.0.0.0` -> `127.0.0.1` and `::` -> `::1`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p proxy-helper-core`
Expected: PASS (all tests green, 0 warnings).

- [ ] **Step 5: Commit**

Run:
```powershell
git add crates/proxy-helper-core/src/
git commit -m "feat(core): add models, AppProfile, proxy/YAML parsing, and port detection"
```

---

### Task 3: Config Paths, Atomic Argo Ops, Launch State, Legacy Migration & i18n

**Files:**
- Create: `crates/proxy-helper-core/src/config.rs`
- Create: `crates/proxy-helper-core/src/strings.rs`
- Modify: `crates/proxy-helper-core/src/lib.rs` (export `config`, `strings`)

**Interfaces:**
- Consumes: `models::{TargetId, PlatformKind, Settings, ArgoState, LaunchState}`
- Produces:
  - `config::{AppPaths, data_dir(), settings_file(), launch_state_file(TargetId), backup_dir(), log_file(), legacy_windows_settings_file(), sys_prefs_file(TargetId) -> Option<PathBuf>, clash_dirs() -> Vec<PathBuf>, log_line(msg: &str), write_text_atomic(path: &Path, content: &str) -> io::Result<()>, read_argo_state(path: &Path) -> ArgoState, apply_argo(path: &Path, backup_dir: &Path) -> io::Result<()>, rollback_argo(path: &Path, backup_dir: &Path) -> io::Result<()>, load_settings(path: &Path, legacy_win_path: Option<&Path>, platform: PlatformKind) -> Settings, save_settings(path: &Path, settings: &Settings) -> io::Result<()>, read_launch_state(path: &Path) -> Option<LaunchState>, save_launch_state(path: &Path, state: &LaunchState) -> io::Result<()>, clear_launch_state(path: &Path) -> io::Result<()>, normalize_auto_refresh_seconds(secs: u32) -> u32, migrate_legacy_settings_json(raw: &str) -> Option<Settings>}`.
  - `strings::{Lang (Zh | En), resolve_lang(setting: &str) -> Lang, t(lang: Lang, key: &str) -> &'static str, source_label(lang: Lang, source: &str) -> &'static str}`.

- [ ] **Step 1: Write failing unit tests in `config.rs` and `strings.rs`**

Cover:
- `test_argo_apply_merge_backup_rollback`: creates missing file with `{"EnableProxyResolver":true}`; merges into existing preserving other keys and creates timestamped backup under `backup_dir`; rollback removes key preserving other keys (and deletes file when object becomes empty); backup failure aborts write.
- `test_argo_corrupt_or_non_object_json` *(Review Focus #1)*: `"{invalid"` and `"[1,2,3]"` return `ArgoState { exists: true, valid: false, enabled: false }` on read, return `Err` on `apply_argo`/`rollback_argo`, and leave the original file bytes completely untouched.
- `test_settings_round_trip_and_corrupt_fallback` *(Review Focus #1)*: round-trips all fields including `custom_app_paths` and `loaded_from_file`; corrupt JSON falls back cleanly to defaults without panicking.
- `test_legacy_windows_settings_migration` *(Review Focus #2)*: reads `{"Host":"127.0.0.1","Port":7898,"Language":"en","AutoRefreshSeconds":15}` into new `Settings` only when new file is absent; ignores out-of-range `Port: 99999` and invalid `AutoRefreshSeconds: 45` (clamps to `30`); verifies legacy file contents & mtime are never modified or deleted.
- `test_launch_state_per_target_isolation`: `launch.gemini.json` and `launch.antigravity.json` do not overwrite each other; round-trip preserves `pid`, `start_time_unix_ms`, `injected`, `proxy_url`, `force_http1`, `disable_quic`.
- `test_strings_zh_en_completeness`: every key present in `ZH_MAP` is present in `EN_MAP` and vice versa.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p proxy-helper-core`
Expected: FAIL (modules not defined yet).

- [ ] **Step 3: Implement `config.rs` and `strings.rs`**

Use `std::env` + platform-specific env vars (`LOCALAPPDATA`, `APPDATA`, `HOME`, `XDG_DATA_HOME`) with zero extra path crates; `write_text_atomic` writes to `<path>.tmp-<pid>`, replaces atomically, and removes temp file on error/drop. Keep `strings.rs` bilingual parity matching the v0.1 copy plus Antigravity, Linux `UnsupportedDesktop`, inherited env warnings, and `google-ai-proxy-helper-cli` usage text.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p proxy-helper-core`
Expected: PASS.

- [ ] **Step 5: Commit**

Run:
```powershell
git add crates/proxy-helper-core/src/
git commit -m "feat(core): add config ops, atomic Argo backup, legacy migration, and i18n"
```

---

### Task 4: Network/Process Probe & Cross-Platform `PlatformAdapter`

**Files:**
- Create: `crates/proxy-helper-core/src/probe.rs`
- Create: `crates/proxy-helper-core/src/platform/mod.rs`
- Create: `crates/proxy-helper-core/src/platform/windows.rs`
- Create: `crates/proxy-helper-core/src/platform/linux.rs`
- Create: `crates/proxy-helper-core/src/platform/macos.rs`
- Modify: `crates/proxy-helper-core/src/lib.rs` (export `probe`, `platform`)

**Interfaces:**
- Consumes: `models::*`, `profile::AppProfile`, `proxy::*`, `config::*`
- Produces:
  - `probe::{TCP_STATE_SYN_SENT (3), TCP_STATE_ESTABLISHED (5), normalize_ip(ip: IpAddr) -> IpAddr, is_non_public_ip(ip: IpAddr) -> bool, resolve_target_addresses(target_host: &str) -> (HashSet<IpAddr>, bool), analyze_tcp_connections(conns: &[TcpConnectionInfo], target_pids: &HashSet<u32>, sidecar_pids: &HashSet<u32>, target_host: &str, target_port: u16, probe: &mut AppProbe), analyze_udp_endpoints(endpoints: &[UdpEndpointInfo], target_pids: &HashSet<u32>, probe: &mut AppProbe), match_launch_state(state: Option<&LaunchState>, procs: &[ProcessInfo], target_host: &str, target_port: u16, probe: &mut AppProbe), run_probe(adapter: &dyn PlatformAdapter, profile: &AppProfile, launch_state: Option<&LaunchState>, target_host: &str, target_port: u16) -> AppProbe}`.
  - `platform::{PlatformAdapter trait (platform_kind, read_system_proxy, read_global_proxy_env, clean_global_proxy_env, list_processes, query_tcp_connections, query_udp_endpoints, kill_process_and_wait, spawn_detached, reconcile_launched_pid), SystemPlatform, parse_scutil_proxy(output: &str) -> SystemProxyInfo, parse_gsettings_proxy(mode: &str, http_host: &str, http_port: &str, https_host: &str, https_port: &str) -> SystemProxyInfo, parse_kioslaverc_proxy(content: &str) -> SystemProxyInfo, parse_proc_net_addr_v4(hex: &str) -> Option<(IpAddr, u16)>, parse_proc_net_addr_v6(hex: &str) -> Option<(IpAddr, u16)>, parse_proc_net_tcp_table(content: &str, is_v6: bool, inode_to_pid: &HashMap<u64, u32>) -> Vec<TcpConnectionInfo>, parse_proc_net_udp_table(content: &str, is_v6: bool, inode_to_pid: &HashMap<u64, u32>) -> Vec<UdpEndpointInfo>, extract_linux_process_name(cmdline: Option<&[u8]>, exe_path: Option<&str>, comm: Option<&str>) -> Option<String>, parse_proc_stat_starttime(stat: &str) -> Option<u64>, parse_lsof_network_output(output: &str) -> (Vec<TcpConnectionInfo>, Vec<UdpEndpointInfo>), is_env_key_managed(name: &str) -> bool, is_env_key_proxy_only(name: &str) -> bool, current_platform() -> PlatformKind}`.

- [ ] **Step 1: Write failing unit tests in `probe.rs` and `platform/mod.rs`**

Cover:
- `test_normalize_ip_and_non_public`: `::ffff:127.0.0.1` -> `127.0.0.1` (non-public & loopback); `::ffff:192.168.1.5` -> `192.168.1.5` (non-public); `::ffff:142.250.1.1` -> `142.250.1.1` (public); RFC1918, link-local, ULA `fc00::/7`, `0.0.0.0`, `::`.
- `test_analyze_tcp_and_udp_ipv4_mapped_ipv6` *(Review Focus #5)*: TCP connection to `::ffff:127.0.0.1:7897` counts as `sidecar_established` (0 `public_established`); UDP endpoint bound on `::ffff:127.0.0.1:5353` does NOT increment `non_loopback_udp_count`; public `ESTABLISHED` / `SYN_SENT` increments `public_established`.
- `test_match_launch_state_normalized_url_and_clock_skew`: `localhost:7897` matches `http://127.0.0.1:7897` within ±2000ms start time skew; >2000ms skew or mismatched PID rejected.
- `test_parse_scutil_proxy`: `HTTPEnable : 1` + `HTTPProxy` + `HTTPPort`; fallback to `HTTPS*`; disabled returns `SystemProxyStatus::Disabled`.
- `test_parse_gsettings_proxy_requires_manual_mode`: `mode = "'none'"` or `"'auto'"` with stale `host = "'127.0.0.1'"` / `port = 7897` returns `Disabled`; `mode = "'manual'"` parses HTTP (fallback HTTPS).
- `test_parse_kioslaverc_proxy`: `ProxyType=1` parses `httpProxy=http://127.0.0.1 7897` or `127.0.0.1:7897`; `ProxyType=0` returns `Disabled`.
- `test_parse_proc_net_tcp_and_tcp6_little_endian` *(Review Focus #5)*: decodes `0000000000000000FFFF00000100007F:1ED9` -> `127.0.0.1:7897` (state `01` -> `TCP_STATE_ESTABLISHED`, state `02` -> `TCP_STATE_SYN_SENT`) and `0100007F:1ED9` -> `127.0.0.1:7897`; maps socket inode to PID.
- `test_linux_process_name_prefers_cmdline_and_exe_over_comm` *(Review Focus #3)*: when `comm` is truncated to `"agy-desktop-hel"` (15 bytes) and `cmdline` is `b"/opt/Antigravity/resources/bin/agy-desktop-helper\0--flag\0"`, returns `"agy-desktop-helper"`; when `cmdline` is unreadable (`None`), uses `exe_path`; when both unreadable, falls back to `comm`; `parse_proc_stat_starttime` handles process names containing spaces and parentheses.
- `test_parse_lsof_network_output` *(Review Focus #5)*: parses `-F pPnT` output with IPv4, IPv6, `[::ffff:127.0.0.1]:7897`, `TST=ESTABLISHED`, `TST=SYN_SENT`, and UDP endpoints.
- `test_windows_env_key_matching_case_insensitive`: `http_proxy`, `HTTP_PROXY`, `All_Proxy`, `no_proxy` match managed keys; `AGENT_BROWSER_PROXY` does NOT match.
- `#[cfg(windows)] test_windows_live_tcp_udp_smoke`: calls `SystemPlatform.query_tcp_connections()` and `query_udp_endpoints()` and asserts `is_ok()`.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p proxy-helper-core`
Expected: FAIL.

- [ ] **Step 3: Implement `probe.rs`, `platform/mod.rs`, `windows.rs`, `linux.rs`, and `macos.rs`**

- `windows.rs`: `RegOpenKeyExW` / `RegEnumValueW` / `RegDeleteValueW` for case-insensitive `HKCU\Environment` enumeration/cleanup + single `SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, "Environment", SMTO_ABORTIFHUNG, 1500, ...)`; `GetExtendedTcpTable` / `GetExtendedUdpTable` (IPv4 + IPv6, handling `ERROR_INSUFFICIENT_BUFFER` retry loop and `ERROR_NOT_SUPPORTED` on IPv6); `CreateToolhelp32Snapshot` + `GetProcessTimes`; `TerminateProcess` + wait up to 3s; `Command::spawn` with `creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)`.
- `linux.rs`: `gsettings` (check `mode == "'manual'"`) -> KDE `kioslaverc` -> `SystemProxyStatus::UnsupportedDesktop`; read-only `std::env::var` check for inherited global proxy env (never touches dotfiles); `/proc` enumeration prioritizing `cmdline` -> `exe` -> `comm` (gracefully skipping `EACCES`/`ENOENT`); `/proc/<pid>/fd` socket inode map matched against `/proc/net/{tcp,tcp6,udp,udp6}`; `kill(SIGTERM)` -> wait 3s -> `SIGKILL`; detached `setsid()` spawn + shell-wrapper PID reconciliation scan (up to 2s, matching newly started target process with `start_time >= launch_time - 1s`).
- `macos.rs`: `scutil --proxy`; read-only `std::env::var` check; `sysinfo` process list + start times; `lsof -nP -a -p <pids> -iTCP -iUDP -F pPnT`; `SIGTERM`/`SIGKILL`; direct `.app/Contents/MacOS/<Binary>` detached spawn via `setsid()`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p proxy-helper-core`
Expected: PASS (all pure parser tests + Windows live TCP/UDP smoke test pass).

- [ ] **Step 5: Commit**

Run:
```powershell
git add crates/proxy-helper-core/src/
git commit -m "feat(core): add IPv4-mapped probe analyzer and cross-platform adapters"
```

---

### Task 5: Status State Machine & Operations Orchestration

**Files:**
- Create: `crates/proxy-helper-core/src/status.rs`
- Create: `crates/proxy-helper-core/src/ops.rs`
- Modify: `crates/proxy-helper-core/src/lib.rs` (export `status`, `ops`)

**Interfaces:**
- Consumes: `models::*`, `profile::*`, `proxy::*`, `config::*`, `probe::*`, `platform::PlatformAdapter`, `strings::*`
- Produces:
  - `status::{collect_status(adapter: &dyn PlatformAdapter, profile: &AppProfile, lang: Lang, host: &str, port: u16) -> StatusReport, build_report(platform: PlatformKind, profile: &AppProfile, lang: Lang, host: &str, port: u16, sys_proxy: SystemProxyInfo, listening: bool, tun_state: TunState, argo: ArgoState, global_env_dirty: Vec<(String, String)>, probe: AppProbe) -> StatusReport}`.
  - `ops::{LaunchOptions { pub force_http1: bool, pub disable_quic: bool, pub app_path_override: Option<String>, pub inject_proxy: bool }, find_target_exe(profile: &AppProfile, platform: PlatformKind, custom_path: Option<&str>) -> Option<PathBuf>, is_target_running(adapter: &dyn PlatformAdapter, profile: &AppProfile) -> bool, apply(adapter: &dyn PlatformAdapter, profile: &AppProfile, settings: &mut Settings, settings_path: &Path, lang: Lang, host: &str, port: u16, save_settings: bool) -> OpResult, rollback(adapter: &dyn PlatformAdapter, profile: &AppProfile, lang: Lang) -> OpResult, launch_target(adapter: &dyn PlatformAdapter, profile: &AppProfile, lang: Lang, host: &str, port: u16, options: &LaunchOptions) -> OpResult, auto_prepare_for_launch(adapter: &dyn PlatformAdapter, profile: &AppProfile) -> Result<(), String>}`.

- [ ] **Step 1: Write failing unit tests in `status.rs` and `ops.rs`**

Cover:
- `test_status_matrix_gemini_windows`: ready (all Ok, 8 items), TUN on (`tun_on = true`, `ready = false`), port not listening, sys proxy mismatch, Argo missing/off/invalid, Windows global `ALL_PROXY` dirty -> `Fail` & blocks ready, running uninjected -> `Fail`, public direct TCP > 0 -> `Fail`, TCP table failed -> `Warn` & blocks ready, non-loopback UDP > 0 with TUN off -> `ready = true` + `udp_warning = true`, UDP > 0 with TUN on -> `Info` + `udp_warning = false`.
- `test_status_matrix_antigravity_skips_argo`: `items` has 7 items (no `CheckArgo` row); ready even when `ArgoState::default()`.
- `test_status_matrix_linux_unsupported_desktop`: `SystemProxyStatus::UnsupportedDesktop` produces `Info` (not `Fail`) and does NOT block `READY` for Antigravity.
- `test_status_matrix_unix_inherited_env_non_blocking`: on macOS/Linux, inherited global proxy env produces `Warn` when idle or when running & matched to `launch.<target>.json` (does NOT block `READY`); running & unmatched produces `Fail` (blocks `READY`).
- `test_ops_apply_and_rollback_with_mock_adapter`: verifies `apply` updates Argo only when `profile.has_argo_switch`, cleans Windows managed env (including `ALL_PROXY`), and saves settings; `rollback` removes Argo (when applicable), cleans Windows managed env, and deletes only that target's `launch.<target>.json`.
- `test_ops_launch_injects_or_cleans_env_and_saves_launch_state`: verifies `inject_proxy = true` passes Chromium args + env block (incl. `GODEBUG=http2client=0` for Antigravity) and records `launch.<target>.json`; `inject_proxy = false` omits proxy args/env and records `injected = false`.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p proxy-helper-core`
Expected: FAIL.

- [ ] **Step 3: Implement `status.rs` and `ops.rs`**

Keep `build_report` completely pure so every matrix branch is deterministically tested without live OS state; in `find_target_exe`, check explicit `custom_path` first (if non-empty and exists), then apply platform candidate paths (for Windows Gemini, pick highest `app-<semver>` folder; for Linux Antigravity, search `PATH` then `/usr/bin/antigravity`, `/usr/share/antigravity/antigravity`, `/opt/Antigravity/antigravity`, `~/.local/bin/antigravity`).

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p proxy-helper-core`
Expected: PASS.

- [ ] **Step 5: Commit**

Run:
```powershell
git add crates/proxy-helper-core/src/
git commit -m "feat(core): add status matrix and apply/rollback/launch orchestration"
```

---

### Task 6: CLI Engine & Pure Console Companion Binary (`google-ai-proxy-helper-cli`)

**Files:**
- Create: `crates/proxy-helper-core/src/cli.rs`
- Modify: `crates/proxy-helper-core/src/lib.rs` (export `cli`)
- Modify: `crates/proxy-helper-cli/src/main.rs`

**Interfaces:**
- Consumes: `models::*`, `profile::*`, `proxy::*`, `config::*`, `status::*`, `ops::*`, `platform::{SystemPlatform, current_platform}`, `strings::*`
- Produces:
  - `cli::{CliCommand (Help | Status | Apply | SyncPort | Launch | Rollback), CliOptions, parse_args(args: &[String], platform: PlatformKind) -> Result<CliOptions, String>, format_status_report(report: &StatusReport, source: &str, lang: Lang) -> String, run_cli(args: &[String]) -> i32}`
  - Pure console binary `google-ai-proxy-helper-cli` calling `std::process::exit(proxy_helper_core::cli::run_cli(&args))`.

- [ ] **Step 1: Write failing unit tests in `cli.rs`**

Cover:
- `test_parse_args_all_commands_and_flags`: `--help`, `-h`, `--status`, `--apply`, `--sync-port`, `--launch`, `--rollback`, `--target`, `--port`, `--host`, `--app-path`, `--http1`, `--no-http1`, `--disable-quic`, `--allow-quic`, `--lang auto|zh|en`, `--out FILE`.
- `test_parse_args_os_defaults_and_rejections`: Linux defaults to `Antigravity` and rejects `--target gemini`; Windows/macOS default to `Gemini`; rejects missing args, conflicting subcommands, `--port 0`, `--port 99999`, `--lang fr`, `--help --unknown`, empty args.
- `test_single_run_override_flags_do_not_mutate_settings`: `--http1`/`--no-http1` and `--disable-quic`/`--allow-quic` override only `LaunchOptions`.
- `test_format_status_report_tags_and_overall`: checks `[ OK ]`, `[FAIL]`, `[WARN]`, `[INFO]`, `READY`, `READY (UDP WARNING)`, `NOT READY`, `TUN ON`.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p proxy-helper-core`
Expected: FAIL.

- [ ] **Step 3: Implement `cli.rs` and `crates/proxy-helper-cli/src/main.rs`**

Write standard UTF-8 stdout/stderr directly (`print!` / `eprint!`), NO `AttachConsole`/`WriteConsoleW`. When `--out FILE` is supplied, create parent dirs and write UTF-8 (return exit code `1` on write failure). In `--launch`, if port is listening and TUN is off, call `ops::auto_prepare_for_launch` before `ops::launch_target` (matching v0.1 behavior, immediate with no interactive prompt).

- [ ] **Step 4: Run tests and live CLI binary smoke tests**

Run:
```powershell
cargo test --workspace
cargo build --release -p proxy-helper-cli
.\target\release\google-ai-proxy-helper-cli.exe --help
echo "EXIT=$LASTEXITCODE"
```
Expected: `cargo test` PASS; `--help` prints clean UTF-8 usage and exits `0` synchronously in PowerShell (`EXIT=0`).

- [ ] **Step 5: Verify error exit codes**

Run:
```powershell
.\target\release\google-ai-proxy-helper-cli.exe --status --port 99999
echo "BAD_PORT=$LASTEXITCODE"
.\target\release\google-ai-proxy-helper-cli.exe --help --unknown
echo "UNKNOWN=$LASTEXITCODE"
```
Expected: `BAD_PORT=2`, `UNKNOWN=2`.

- [ ] **Step 6: Commit**

Run:
```powershell
git add crates/proxy-helper-core/src/ crates/proxy-helper-cli/src/main.rs
git commit -m "feat(cli): implement CLI engine and pure console companion binary"
```

---

### Task 7: Tauri v2 Pure GUI Shell & Zero-Dependency Vanilla Frontend (M2)

**Files:**
- Modify: `Cargo.toml` (add `"src-tauri"` to workspace `members`)
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/build.rs`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/capabilities/default.json`
- Create: `src-tauri/icons/` (generated from `assets/logo.png`: `icon.ico`, `icon.icns`, `32x32.png`, `128x128.png`, `128x128@2x.png`)
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/commands.rs`
- Create: `ui/index.html`
- Create: `ui/styles.css`
- Create: `ui/app.js`

**Interfaces:**
- Consumes: `proxy_helper_core::{models::*, profile::*, proxy::*, config::*, status::*, ops::*, platform::*, strings::*}`
- Produces Tauri IPC commands (all called via `window.__TAURI__.core.invoke`):
  - `get_bootstrap_state() -> BootstrapState` (`version`, `platform`, `available_targets`, `settings`, `data_dir`, `target_paths`)
  - `detect_port(target: TargetId) -> PortDetection`
  - `collect_status(target: TargetId, host: String, port: u16) -> StatusBundle` (`report`, `target_running`, `resolved_exe_path`)
  - `apply_config(target: TargetId, host: String, port: u16) -> OpResult`
  - `rollback_config(target: TargetId) -> OpResult`
  - `launch_target(target: TargetId, host: String, port: u16, inject_proxy: bool, force_http1: bool, disable_quic: bool) -> OpResult`
  - `save_settings(settings: Settings) -> Result<Settings, String>`
  - `pick_executable_path(target: TargetId) -> Result<Option<String>, String>` (via `tauri-plugin-dialog`)

- [ ] **Step 1: Generate Tauri icons from `assets/logo.png` and scaffold `src-tauri/`**

Generate required icon files in `src-tauri/icons/` from `assets/logo.png` (using Python Pillow if available or `cargo tauri icon assets/logo.png`), and copy `assets/logo.png` to `ui/logo.png` so the static `frontendDist` serves it cleanly without broken relative paths. Set `src-tauri/Cargo.toml` package name to `"google-ai-proxy-helper"` (so `cargo build --release -p google-ai-proxy-helper` matches the binary name). Configure `tauri.conf.json`:
- `productName`: `"Google AI Proxy Helper"`
- `version`: `"2.0.0"`
- `identifier`: `"io.github.suhoiyis.google-ai-proxy-helper"`
- `build.frontendDist`: `"../ui"`
- `app.withGlobalTauri`: `true`
- `app.windows[0]`: title `"Google AI Proxy Helper"`, width `880`, height `720`, minWidth `700`, minHeight `660`, resizable `true`.
- `bundle.targets`: `"all"`, icon list referencing `icons/*`.
Configure `capabilities/default.json` with minimal permissions (`core:default`, `dialog:default`).
In `src-tauri/src/main.rs`, use `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` and launch **pure GUI only** (zero CLI arg parsing).

- [ ] **Step 2: Implement `src-tauri/src/commands.rs`**

Wire the 8 async/blocking IPC commands cleanly to `proxy-helper-core` (wrapping blocking network/process ops in `tauri::async_runtime::spawn_blocking` so the UI never freezes).

- [ ] **Step 3: Build zero-dependency Vanilla frontend (`ui/index.html`, `ui/styles.css`, `ui/app.js`)**

Implement the one-page layout from Spec Section 8:
- Header with logo (`assets/logo.png` copied/referenced or embedded), title, subtitle, and target switcher pill (`Gemini` | `Antigravity`; automatically hides `Gemini` when `platform === "linux"`).
- Status banner (green Ready, amber TUN / UDP warning, red Not Ready).
- Status checklist card with header timestamp + auto-refresh dropdown (`Off` / `15s` / `30s` / `60s`, default `30s`; pauses during actions or open dialogs).
- Port input + source label + `Auto-detect` button.
- Antigravity-only inline option bar: `[✓] 强制 HTTP/1.1` (`GODEBUG=http2client=0`), `[ ] 禁用 QUIC` (`--disable-quic`).
- Conditional inline executable path row when `resolved_exe_path` is empty (shows `Browse…` button calling `pick_executable_path`).
- Action buttons: `Apply / Repair`, `Rollback / Off`, `Refresh`, `Start / Restart <Target>`.
- In-app confirmation modal for: port not listening, rollback, and **prominent workspace/Agent interruption warning** when restarting Antigravity.
- Activity log panel with timestamps + footer with version, data dir path, no-network/no-telemetry note, and language selector (`auto` / `zh` / `en`).
- Full light/dark mode via `prefers-color-scheme` CSS custom properties, system font stack, high-DPI crisp rendering.

- [ ] **Step 4: Build & verify on Windows**

Run:
```powershell
cargo test --workspace
cargo build --release -p google-ai-proxy-helper
```
Expected: Both `google-ai-proxy-helper.exe` (pure GUI) and `google-ai-proxy-helper-cli.exe` (pure CLI) build cleanly with zero errors.

- [ ] **Step 5: Windows real-machine verification**

Test locally on Windows (record results in notes for Task 9):
1. `google-ai-proxy-helper-cli.exe --status --target gemini` and `--target antigravity` (check exit codes and UTF-8 output).
2. Open `google-ai-proxy-helper.exe` GUI; verify target switcher, language switch (ZH/EN), auto-refresh, Antigravity confirmation modal, and Gemini/Antigravity status cards.
3. Verify Antigravity launch via helper with TUN off (no public direct TCP leaks for `Antigravity` / `language_server` / `agy-desktop-helper`).

- [ ] **Step 6: Commit**

Run:
```powershell
git add Cargo.toml Cargo.lock src-tauri/ ui/
git commit -m "feat(gui): add Tauri v2 pure GUI shell and zero-dependency vanilla frontend"
```

---

### Task 8: GitHub Actions Three-OS CI & Release Workflows (M3)

**Files:**
- Modify: `.github/workflows/ci.yml`
- Create: `.github/workflows/release.yml`

**Interfaces:**
- Consumes: Workspace crates (`proxy-helper-core`, `proxy-helper-cli`, `src-tauri`), `ui/`, `tauri.conf.json`.
- Produces: Automated 3-OS CI and tag-triggered release artifacts (`.exe`/`.msi` + CLI `.exe` on Windows x86_64; `.dmg` + CLI on macOS arm64; `.AppImage`/`.deb` + zero-WebKitGTK CLI on Linux x86_64; `.sha256` checksums).

- [ ] **Step 1: Update `.github/workflows/ci.yml`**

Matrix: `windows-latest`, `macos-latest`, `ubuntu-22.04`.
Steps per OS:
1. Checkout + install Rust stable toolchain.
2. Linux only: install Tauri v2 system deps (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`, `libgtk-3-dev`).
3. Run `cargo test --workspace`.
4. Build `cargo build --release -p proxy-helper-cli`.
5. Run CLI smoke tests against `google-ai-proxy-helper-cli`:
   - `--help` -> exit `0`
   - `--status --port 99999` -> exit `2`
   - `--help --unknown` -> exit `2`
   - Linux only: `--status --target gemini` -> exit `2`
   - Linux only: verify `ldd target/release/google-ai-proxy-helper-cli` does NOT contain `webkit2gtk` or `libgtk`.
6. Build Tauri GUI bundle via `tauri-apps/tauri-action@v0` (or `cargo tauri build`) in dry/artifact-upload mode.
7. Upload both GUI bundle and CLI binary as workflow artifacts.

- [ ] **Step 2: Create `.github/workflows/release.yml`**

Triggered on tag push `v2.*` (or `workflow_dispatch`): builds the same 3-OS matrix (unsigned/ad-hoc signed), generates SHA-256 files for every artifact, and publishes them to the GitHub Release via `softprops/action-gh-release`.

- [ ] **Step 3: Validate YAML syntax locally**

Run: `python -c "import yaml; [yaml.safe_load(open(f, encoding='utf-8')) for f in ['.github/workflows/ci.yml','.github/workflows/release.yml']]; print('YAML OK')"`
Expected: `YAML OK`.

- [ ] **Step 4: Commit**

Run:
```powershell
git add .github/workflows/ci.yml .github/workflows/release.yml
git commit -m "ci: add 3-OS test, smoke-check, and release packaging workflows"
```

---

### Task 9: Documentation & Cross-Platform Acceptance Checklists (M4)

**Files:**
- Modify: `README.md`
- Modify: `docs/DESIGN.md`
- Create: `docs/MACOS_ACCEPTANCE_CHECKLIST.md`

**Interfaces:**
- Consumes: Finalized paths, CLI flags, artifacts, and Windows verification results from Tasks 1–8.
- Produces: User-facing docs, updated v2 architecture doc, and step-by-step macOS & Linux real-machine acceptance checklist.

- [ ] **Step 1: Update `README.md`**

Include:
- Top notice banner linking to the preserved pure-Windows lightweight legacy branch (`legacy/winforms` / tag `v0.1.1-winforms-legacy`).
- New project name (`Google AI Proxy Helper` v2.0.0), dual-target support (`Gemini` / `Antigravity`), 3-OS support matrix (noting Linux covers `Antigravity` only).
- Installation & first-run notes: Windows SmartScreen, macOS `xattr -cr /Applications/Google\ AI\ Proxy\ Helper.app`, Linux `.AppImage` / `.deb`.
- Usage for both `google-ai-proxy-helper` (pure GUI) and `google-ai-proxy-helper-cli` (pure CLI, zero WebKitGTK on Linux, blocking console on Windows).
- Data directories across all 3 OSes, Windows legacy read-only migration note, and build-from-source commands.

- [ ] **Step 2: Update `docs/DESIGN.md`**

Document the v2.0.0 workspace architecture, pure GUI + pure CLI separation, `AppProfile`, `PlatformAdapter`, status matrix (incl. `UnsupportedDesktop`, `ALL_PROXY` Windows cleanup, IPv4-mapped IPv6 normalization, Linux `cmdline`/`exe` & wrapper PID reconciliation), and actual Windows verification results.

- [ ] **Step 3: Create `docs/MACOS_ACCEPTANCE_CHECKLIST.md`**

Provide concrete verification steps for both macOS (future real-machine check: `.dmg` install + `xattr -cr`, `scutil --proxy`, `lsof -F`, Gemini Argo switch, Antigravity launch via `.app/Contents/MacOS/Antigravity`, `SIGTERM`/`SIGKILL` restart) and Linux (user's real-machine acceptance: `.AppImage`/`.deb`, zero-WebKitGTK `ldd` check on CLI, GNOME `mode=='manual'` / KDE `kioslaverc` / WM `UnsupportedDesktop`, `/proc` `cmdline`/`exe` matching, Antigravity wrapper PID reconciliation, no direct public TCP leak with TUN off).

- [ ] **Step 4: Commit**

Run:
```powershell
git add README.md docs/DESIGN.md docs/MACOS_ACCEPTANCE_CHECKLIST.md
git commit -m "docs: update README, v2 DESIGN doc, and macOS/Linux acceptance checklists"
```
