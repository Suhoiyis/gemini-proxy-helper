use crate::models::{
    PlatformKind, ProcessInfo, SystemProxyInfo, SystemProxyStatus, TcpConnectionInfo,
    UdpEndpointInfo,
};
use crate::platform::{
    extract_linux_process_name, is_env_key_proxy_only, parse_gsettings_proxy,
    parse_kioslaverc_proxy, parse_proc_net_tcp_table, parse_proc_net_udp_table,
    parse_proc_stat_starttime, PlatformAdapter, SystemPlatform,
};
use crate::profile::{matches_process_name, matches_sidecar_name, AppProfile};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn run_gsettings_get(schema: &str, key: &str) -> Option<String> {
    let out = Command::new("gsettings")
        .args(["get", schema, key])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn is_gnome_family_desktop() -> bool {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    desktop.contains("gnome")
        || desktop.contains("ubuntu")
        || desktop.contains("cinnamon")
        || desktop.contains("mate")
        || desktop.contains("budgie")
        || desktop.contains("unity")
}

fn is_kde_family_desktop() -> bool {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    desktop.contains("kde") || desktop.contains("plasma")
}

fn read_boot_time_secs() -> Option<u64> {
    let stat = fs::read_to_string("/proc/stat").ok()?;
    for line in stat.lines() {
        if let Some(rest) = line.strip_prefix("btime ") {
            return rest.trim().parse::<u64>().ok();
        }
    }
    None
}

fn clock_ticks_per_sec() -> u64 {
    let tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if tck > 0 {
        tck as u64
    } else {
        100
    }
}

fn read_proc_entry(pid: u32, btime_secs: Option<u64>, clk_tck: u64) -> Option<ProcessInfo> {
    let base = PathBuf::from(format!("/proc/{pid}"));
    let cmdline = fs::read(base.join("cmdline")).ok();
    let exe_str = fs::read_link(base.join("exe"))
        .ok()
        .map(|p| p.to_string_lossy().into_owned());
    let comm = fs::read_to_string(base.join("comm")).ok();

    let name = extract_linux_process_name(
        cmdline.as_deref(),
        exe_str.as_deref(),
        comm.as_deref(),
    )?;

    let start_time_unix_ms = btime_secs.and_then(|btime| {
        let stat = fs::read_to_string(base.join("stat")).ok()?;
        let ticks = parse_proc_stat_starttime(&stat)?;
        let secs_since_boot_ms = (ticks as u128 * 1000) / (clk_tck as u128);
        let unix_ms = (btime as u128) * 1000 + secs_since_boot_ms;
        i64::try_from(unix_ms).ok()
    });

    Some(ProcessInfo {
        pid,
        name,
        start_time_unix_ms,
        exe_path: exe_str,
    })
}

fn collect_socket_inodes(pids: &HashSet<u32>) -> HashMap<u64, u32> {
    let mut map = HashMap::new();
    let target_pids: Vec<u32> = if pids.is_empty() {
        fs::read_dir("/proc")
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|e| e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()))
            .collect()
    } else {
        pids.iter().copied().collect()
    };

    for pid in target_pids {
        let fd_dir = PathBuf::from(format!("/proc/{pid}/fd"));
        let Ok(entries) = fs::read_dir(&fd_dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let Ok(link) = fs::read_link(entry.path()) else {
                continue;
            };
            let s = link.to_string_lossy();
            if let Some(rest) = s.strip_prefix("socket:[") {
                if let Some(inode_str) = rest.strip_suffix(']') {
                    if let Ok(inode) = inode_str.parse::<u64>() {
                        map.insert(inode, pid);
                    }
                }
            }
        }
    }
    map
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl PlatformAdapter for SystemPlatform {
    fn platform_kind(&self) -> PlatformKind {
        PlatformKind::Linux
    }

    fn read_system_proxy(&self) -> SystemProxyInfo {
        // 1. Try GNOME gsettings (must verify mode == 'manual')
        if let Some(mode) = run_gsettings_get("org.gnome.system.proxy", "mode") {
            let http_host = run_gsettings_get("org.gnome.system.proxy.http", "host")
                .unwrap_or_default();
            let http_port = run_gsettings_get("org.gnome.system.proxy.http", "port")
                .unwrap_or_default();
            let https_host = run_gsettings_get("org.gnome.system.proxy.https", "host")
                .unwrap_or_default();
            let https_port = run_gsettings_get("org.gnome.system.proxy.https", "port")
                .unwrap_or_default();
            let parsed = parse_gsettings_proxy(
                &mode,
                &http_host,
                &http_port,
                &https_host,
                &https_port,
            );
            if parsed.status != SystemProxyStatus::Disabled || is_gnome_family_desktop() {
                return parsed;
            }
        }

        // 2. Try KDE ~/.config/kioslaverc
        let config_dir = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".config"))
            });
        if let Some(dir) = config_dir {
            let kioslaverc = dir.join("kioslaverc");
            if let Ok(content) = fs::read_to_string(&kioslaverc) {
                let parsed = parse_kioslaverc_proxy(&content);
                if parsed.status != SystemProxyStatus::Disabled || is_kde_family_desktop() {
                    return parsed;
                }
            }
        }

        // 3. Unsupported WM / desktop (Hyprland, Sway, i3, XFCE, etc.)
        SystemProxyInfo::unsupported_desktop()
    }

    fn read_global_proxy_env(&self) -> Vec<(String, String)> {
        std::env::vars()
            .filter(|(k, v)| is_env_key_proxy_only(k) && !v.trim().is_empty())
            .collect()
    }

    fn clean_global_proxy_env(&self) -> io::Result<usize> {
        // Never modify user shell dotfiles on Linux
        Ok(0)
    }

    fn list_processes(&self) -> io::Result<Vec<ProcessInfo>> {
        let btime = read_boot_time_secs();
        let clk_tck = clock_ticks_per_sec();
        let mut out = Vec::new();
        for entry in fs::read_dir("/proc")? {
            let Ok(entry) = entry else {
                continue;
            };
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
            else {
                continue;
            };
            if let Some(info) = read_proc_entry(pid, btime, clk_tck) {
                out.push(info);
            }
        }
        Ok(out)
    }

    fn query_tcp_connections(&self, pids: &HashSet<u32>) -> io::Result<Vec<TcpConnectionInfo>> {
        let inodes = collect_socket_inodes(pids);
        let tcp4 = fs::read_to_string("/proc/net/tcp")?;
        let mut out = parse_proc_net_tcp_table(&tcp4, false, &inodes);
        if let Ok(tcp6) = fs::read_to_string("/proc/net/tcp6") {
            out.extend(parse_proc_net_tcp_table(&tcp6, true, &inodes));
        }
        Ok(out)
    }

    fn query_udp_endpoints(&self, pids: &HashSet<u32>) -> io::Result<Vec<UdpEndpointInfo>> {
        let inodes = collect_socket_inodes(pids);
        let udp4 = fs::read_to_string("/proc/net/udp")?;
        let mut out = parse_proc_net_udp_table(&udp4, false, &inodes);
        if let Ok(udp6) = fs::read_to_string("/proc/net/udp6") {
            out.extend(parse_proc_net_udp_table(&udp6, true, &inodes));
        }
        Ok(out)
    }

    fn kill_process_and_wait(&self, pid: u32, timeout_ms: u64) -> io::Result<()> {
        let raw_pid = pid as libc::pid_t;
        if raw_pid <= 0 {
            return Ok(());
        }
        unsafe {
            libc::kill(raw_pid, libc::SIGTERM);
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        while Instant::now() < deadline {
            // Reap if this process is a direct child (prevents zombie stall while GUI stays open)
            let reaped = unsafe { libc::waitpid(raw_pid, std::ptr::null_mut(), libc::WNOHANG) };
            if reaped == raw_pid {
                return Ok(());
            }
            let alive = unsafe { libc::kill(raw_pid, 0) } == 0;
            if !alive {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(50));
        }
        unsafe {
            libc::kill(raw_pid, libc::SIGKILL);
        }
        thread::sleep(Duration::from_millis(100));
        unsafe {
            libc::waitpid(raw_pid, std::ptr::null_mut(), libc::WNOHANG);
        }
        Ok(())
    }

    fn spawn_detached(
        &self,
        exe: &Path,
        args: &[String],
        set_env: &[(String, String)],
        remove_env: &[&str],
    ) -> io::Result<ProcessInfo> {
        let mut cmd = Command::new(exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        for key in remove_env {
            cmd.env_remove(key);
        }
        for (k, v) in set_env {
            cmd.env(k, v);
        }

        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }

        let child = cmd.spawn()?;
        let pid = child.id();
        let btime = read_boot_time_secs();
        let clk_tck = clock_ticks_per_sec();
        if let Some(info) = read_proc_entry(pid, btime, clk_tck) {
            return Ok(info);
        }
        let name = exe
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(ProcessInfo {
            pid,
            name,
            start_time_unix_ms: Some(now_unix_ms()),
            exe_path: Some(exe.to_string_lossy().into_owned()),
        })
    }

    fn reconcile_launched_pid(
        &self,
        profile: &AppProfile,
        spawned: ProcessInfo,
        launch_started_ms: i64,
    ) -> ProcessInfo {
        let btime = read_boot_time_secs();
        let clk_tck = clock_ticks_per_sec();
        let is_shell_wrapper = spawned
            .exe_path
            .as_deref()
            .map(|p| {
                let mut header = [0u8; 2];
                File::open(p)
                    .and_then(|mut f| f.read_exact(&mut header))
                    .is_ok()
                    && &header == b"#!"
            })
            .unwrap_or(false);

        if !is_shell_wrapper {
            if let Some(live) = read_proc_entry(spawned.pid, btime, clk_tck) {
                if matches_process_name(profile, &live.name) {
                    return live;
                }
            }
        }

        let deadline = Instant::now() + Duration::from_secs(2);
        let min_start = launch_started_ms.saturating_sub(1_000);

        while Instant::now() < deadline {
            if let Ok(procs) = self.list_processes() {
                let mut candidates: Vec<ProcessInfo> = procs
                    .into_iter()
                    .filter(|p| {
                        matches_process_name(profile, &p.name)
                            && p.start_time_unix_ms.is_some_and(|ts| ts >= min_start)
                    })
                    .collect();

                if !candidates.is_empty() {
                    // Prefer main app process (non-sidecar) over sidecar helpers
                    candidates.sort_by_key(|p| {
                        (
                            matches_sidecar_name(profile, &p.name),
                            p.start_time_unix_ms.unwrap_or(i64::MAX),
                        )
                    });
                    return candidates.remove(0);
                }
            }
            thread::sleep(Duration::from_millis(100));
        }

        spawned
    }
}
