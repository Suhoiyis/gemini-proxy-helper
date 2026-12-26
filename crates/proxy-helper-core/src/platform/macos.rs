use crate::models::{
    PlatformKind, ProcessInfo, SystemProxyInfo, TcpConnectionInfo, UdpEndpointInfo,
};
use crate::platform::{
    is_env_key_proxy_only, parse_lsof_network_output, parse_scutil_proxy, PlatformAdapter,
    SystemPlatform,
};
use std::collections::HashSet;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{ProcessesToUpdate, System};

fn run_lsof_for_pids(
    pids: &HashSet<u32>,
) -> io::Result<(Vec<TcpConnectionInfo>, Vec<UdpEndpointInfo>)> {
    if pids.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let pid_list: Vec<String> = pids.iter().map(|p| p.to_string()).collect();
    let out = Command::new("lsof")
        .args([
            "-nP",
            "-a",
            "-p",
            &pid_list.join(","),
            "-iTCP",
            "-iUDP",
            "-F",
            "pPnT",
        ])
        .stdin(Stdio::null())
        .output()?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() && stdout.trim().is_empty() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !stderr.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!("lsof failed: {}", stderr.trim()),
            ));
        }
        // lsof returns exit code 1 with empty stdout/stderr when target PIDs have no open sockets
        return Ok((Vec::new(), Vec::new()));
    }

    Ok(parse_lsof_network_output(&stdout))
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl PlatformAdapter for SystemPlatform {
    fn platform_kind(&self) -> PlatformKind {
        PlatformKind::MacOs
    }

    fn read_system_proxy(&self) -> SystemProxyInfo {
        let Ok(out) = Command::new("scutil")
            .arg("--proxy")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return SystemProxyInfo::disabled();
        };
        if !out.status.success() {
            return SystemProxyInfo::disabled();
        }
        parse_scutil_proxy(&String::from_utf8_lossy(&out.stdout))
    }

    fn read_global_proxy_env(&self) -> Vec<(String, String)> {
        std::env::vars()
            .filter(|(k, v)| is_env_key_proxy_only(k) && !v.trim().is_empty())
            .collect()
    }

    fn clean_global_proxy_env(&self) -> io::Result<usize> {
        // Never modify user shell dotfiles on macOS
        Ok(0)
    }

    fn list_processes(&self) -> io::Result<Vec<ProcessInfo>> {
        let mut sys = System::new();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        let mut out = Vec::new();
        for (pid, proc_) in sys.processes() {
            let start_secs = proc_.start_time();
            let start_ms = if start_secs > 0 {
                Some((start_secs as i64).saturating_mul(1000))
            } else {
                None
            };
            out.push(ProcessInfo {
                pid: pid.as_u32(),
                name: proc_.name().to_string_lossy().into_owned(),
                start_time_unix_ms: start_ms,
                exe_path: proc_.exe().map(|p| p.to_string_lossy().into_owned()),
            });
        }
        Ok(out)
    }

    fn query_tcp_connections(&self, pids: &HashSet<u32>) -> io::Result<Vec<TcpConnectionInfo>> {
        Ok(run_lsof_for_pids(pids)?.0)
    }

    fn query_udp_endpoints(&self, pids: &HashSet<u32>) -> io::Result<Vec<UdpEndpointInfo>> {
        Ok(run_lsof_for_pids(pids)?.1)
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
        // Direct execution of .app/Contents/MacOS/<Binary> (never `open -a`)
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
}
