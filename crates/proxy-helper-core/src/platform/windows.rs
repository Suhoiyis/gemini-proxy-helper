use crate::models::{
    PlatformKind, ProcessInfo, SystemProxyInfo, TcpConnectionInfo, UdpEndpointInfo,
};
use crate::platform::{is_env_key_managed, is_env_key_proxy_only, PlatformAdapter, SystemPlatform};
use crate::probe::normalize_ip;
use crate::proxy::try_parse_proxy_server;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::io;
use std::mem::{offset_of, size_of, zeroed};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::ptr;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INSUFFICIENT_BUFFER, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS,
    ERROR_NOT_SUPPORTED, ERROR_SUCCESS, FILETIME, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
    MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDP6TABLE_OWNER_PID,
    MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, TerminateProcess, WaitForSingleObject, CREATE_NEW_PROCESS_GROUP,
    DETACHED_PROCESS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
};

const INTERNET_SETTINGS_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
const ENVIRONMENT_KEY: &str = "Environment";
const FILETIME_EPOCH_DIFF_100NS: u64 = 116_444_736_000_000_000;

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn wide_bytes_to_string(bytes: &[u8]) -> String {
    let mut u16s = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks_exact(2) {
        u16s.push(u16::from_le_bytes([chunk[0], chunk[1]]));
    }
    while u16s.last() == Some(&0) {
        u16s.pop();
    }
    String::from_utf16_lossy(&u16s)
}

fn wide_slice_to_string(slice: &[u16]) -> String {
    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..len])
}

struct RegKeyGuard(HKEY);

impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                RegCloseKey(self.0);
            }
        }
    }
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn reg_query_dword(hkey: HKEY, name: &str) -> Option<u32> {
    let wname = to_wide_null(name);
    let mut reg_type = 0u32;
    let mut val = 0u32;
    let mut size = size_of::<u32>() as u32;
    let ret = unsafe {
        RegQueryValueExW(
            hkey,
            wname.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            (&mut val as *mut u32).cast::<u8>(),
            &mut size,
        )
    };
    if ret == ERROR_SUCCESS && reg_type == REG_DWORD {
        Some(val)
    } else {
        None
    }
}

fn reg_query_string(hkey: HKEY, name: &str) -> Option<String> {
    let wname = to_wide_null(name);
    let mut reg_type = 0u32;
    let mut size = 0u32;
    let ret = unsafe {
        RegQueryValueExW(
            hkey,
            wname.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            ptr::null_mut(),
            &mut size,
        )
    };
    if ret != ERROR_SUCCESS || size == 0 {
        return None;
    }
    if reg_type != REG_SZ && reg_type != REG_EXPAND_SZ {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let ret2 = unsafe {
        RegQueryValueExW(
            hkey,
            wname.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    if ret2 != ERROR_SUCCESS {
        return None;
    }
    buf.truncate(size as usize);
    Some(wide_bytes_to_string(&buf))
}

fn enum_hkcu_environment(hkey: HKEY) -> Vec<(String, Vec<u16>, String)> {
    let mut entries = Vec::new();
    let mut index = 0u32;
    let mut name_cap = 512usize;
    let mut data_cap = 4096usize;

    loop {
        let mut name_buf = vec![0u16; name_cap];
        let mut data_buf = vec![0u8; data_cap];
        let mut name_len = name_buf.len() as u32;
        let mut data_len = data_buf.len() as u32;
        let mut reg_type = 0u32;

        let ret = unsafe {
            RegEnumValueW(
                hkey,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                ptr::null_mut(),
                &mut reg_type,
                data_buf.as_mut_ptr(),
                &mut data_len,
            )
        };

        if ret == ERROR_NO_MORE_ITEMS {
            break;
        }
        if ret == ERROR_MORE_DATA {
            if name_cap >= 32_768 && data_cap >= 1_048_576 {
                index += 1;
                continue;
            }
            name_cap = (name_cap * 2).min(32_768);
            data_cap = (data_len as usize + 256).max(data_cap * 2).min(1_048_576);
            continue;
        }
        if ret != ERROR_SUCCESS {
            break;
        }

        let name_exact_len = name_len as usize;
        let name = String::from_utf16_lossy(&name_buf[..name_exact_len]);
        let mut name_wide_null = name_buf[..name_exact_len].to_vec();
        name_wide_null.push(0);

        let value = if reg_type == REG_SZ || reg_type == REG_EXPAND_SZ {
            wide_bytes_to_string(&data_buf[..data_len as usize])
        } else {
            String::new()
        };

        entries.push((name, name_wide_null, value));
        index += 1;
    }

    entries
}

fn broadcast_environment_change() {
    let env_w = to_wide_null("Environment");
    let mut result = 0usize;
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            env_w.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            1500,
            &mut result,
        );
    }
}

fn query_process_start_time_ms(pid: u32) -> Option<i64> {
    if pid == 0 {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let _guard = HandleGuard(handle);
    let mut creation: FILETIME = unsafe { zeroed() };
    let mut exit: FILETIME = unsafe { zeroed() };
    let mut kernel: FILETIME = unsafe { zeroed() };
    let mut user: FILETIME = unsafe { zeroed() };
    let ok = unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    let ticks = ((creation.dwHighDateTime as u64) << 32) | (creation.dwLowDateTime as u64);
    if ticks < FILETIME_EPOCH_DIFF_100NS {
        return None;
    }
    Some(((ticks - FILETIME_EPOCH_DIFF_100NS) / 10_000) as i64)
}

fn net_to_host_port(raw_port: u32) -> u16 {
    (((raw_port & 0xFF) << 8) | ((raw_port >> 8) & 0xFF)) as u16
}

fn query_tcp_table_af(
    af: u32,
    pids: &HashSet<u32>,
    out: &mut Vec<TcpConnectionInfo>,
) -> Result<(), u32> {
    let mut size = 0u32;
    let ret = unsafe {
        GetExtendedTcpTable(
            ptr::null_mut(),
            &mut size,
            0,
            af,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if ret != ERROR_SUCCESS && ret != ERROR_INSUFFICIENT_BUFFER {
        return Err(ret);
    }
    if size == 0 {
        return Ok(());
    }

    let mut buf = Vec::new();
    let mut succeeded = false;
    for _ in 0..3 {
        let alloc = (size as usize).saturating_add(4096);
        buf.resize(alloc, 0u8);
        size = alloc as u32;
        let ret = unsafe {
            GetExtendedTcpTable(
                buf.as_mut_ptr().cast(),
                &mut size,
                0,
                af,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if ret == ERROR_SUCCESS {
            buf.truncate(size as usize);
            succeeded = true;
            break;
        }
        if ret != ERROR_INSUFFICIENT_BUFFER {
            return Err(ret);
        }
    }
    if !succeeded {
        return Err(ERROR_INSUFFICIENT_BUFFER);
    }

    if buf.len() < size_of::<u32>() {
        return Ok(());
    }
    let count = u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    let filter = !pids.is_empty();

    if af == AF_INET as u32 {
        let base = offset_of!(MIB_TCPTABLE_OWNER_PID, table);
        let stride = size_of::<MIB_TCPROW_OWNER_PID>();
        for i in 0..count {
            let off = base + i * stride;
            if off + stride > buf.len() {
                break;
            }
            let row = unsafe {
                ptr::read_unaligned(buf.as_ptr().add(off).cast::<MIB_TCPROW_OWNER_PID>())
            };
            if filter && !pids.contains(&row.dwOwningPid) {
                continue;
            }
            out.push(TcpConnectionInfo {
                pid: row.dwOwningPid,
                local_addr: IpAddr::V4(Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes())),
                local_port: net_to_host_port(row.dwLocalPort),
                remote_addr: IpAddr::V4(Ipv4Addr::from(row.dwRemoteAddr.to_ne_bytes())),
                remote_port: net_to_host_port(row.dwRemotePort),
                state: row.dwState,
            });
        }
    } else if af == AF_INET6 as u32 {
        let base = offset_of!(MIB_TCP6TABLE_OWNER_PID, table);
        let stride = size_of::<MIB_TCP6ROW_OWNER_PID>();
        for i in 0..count {
            let off = base + i * stride;
            if off + stride > buf.len() {
                break;
            }
            let row = unsafe {
                ptr::read_unaligned(buf.as_ptr().add(off).cast::<MIB_TCP6ROW_OWNER_PID>())
            };
            if filter && !pids.contains(&row.dwOwningPid) {
                continue;
            }
            out.push(TcpConnectionInfo {
                pid: row.dwOwningPid,
                local_addr: normalize_ip(IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr))),
                local_port: net_to_host_port(row.dwLocalPort),
                remote_addr: normalize_ip(IpAddr::V6(Ipv6Addr::from(row.ucRemoteAddr))),
                remote_port: net_to_host_port(row.dwRemotePort),
                state: row.dwState,
            });
        }
    }

    Ok(())
}

fn query_udp_table_af(
    af: u32,
    pids: &HashSet<u32>,
    out: &mut Vec<UdpEndpointInfo>,
) -> Result<(), u32> {
    let mut size = 0u32;
    let ret = unsafe {
        GetExtendedUdpTable(
            ptr::null_mut(),
            &mut size,
            0,
            af,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if ret != ERROR_SUCCESS && ret != ERROR_INSUFFICIENT_BUFFER {
        return Err(ret);
    }
    if size == 0 {
        return Ok(());
    }

    let mut buf = Vec::new();
    let mut succeeded = false;
    for _ in 0..3 {
        let alloc = (size as usize).saturating_add(4096);
        buf.resize(alloc, 0u8);
        size = alloc as u32;
        let ret = unsafe {
            GetExtendedUdpTable(
                buf.as_mut_ptr().cast(),
                &mut size,
                0,
                af,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if ret == ERROR_SUCCESS {
            buf.truncate(size as usize);
            succeeded = true;
            break;
        }
        if ret != ERROR_INSUFFICIENT_BUFFER {
            return Err(ret);
        }
    }
    if !succeeded {
        return Err(ERROR_INSUFFICIENT_BUFFER);
    }

    if buf.len() < size_of::<u32>() {
        return Ok(());
    }
    let count = u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    let filter = !pids.is_empty();

    if af == AF_INET as u32 {
        let base = offset_of!(MIB_UDPTABLE_OWNER_PID, table);
        let stride = size_of::<MIB_UDPROW_OWNER_PID>();
        for i in 0..count {
            let off = base + i * stride;
            if off + stride > buf.len() {
                break;
            }
            let row = unsafe {
                ptr::read_unaligned(buf.as_ptr().add(off).cast::<MIB_UDPROW_OWNER_PID>())
            };
            if filter && !pids.contains(&row.dwOwningPid) {
                continue;
            }
            out.push(UdpEndpointInfo {
                pid: row.dwOwningPid,
                local_addr: IpAddr::V4(Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes())),
                local_port: net_to_host_port(row.dwLocalPort),
            });
        }
    } else if af == AF_INET6 as u32 {
        let base = offset_of!(MIB_UDP6TABLE_OWNER_PID, table);
        let stride = size_of::<MIB_UDP6ROW_OWNER_PID>();
        for i in 0..count {
            let off = base + i * stride;
            if off + stride > buf.len() {
                break;
            }
            let row = unsafe {
                ptr::read_unaligned(buf.as_ptr().add(off).cast::<MIB_UDP6ROW_OWNER_PID>())
            };
            if filter && !pids.contains(&row.dwOwningPid) {
                continue;
            }
            out.push(UdpEndpointInfo {
                pid: row.dwOwningPid,
                local_addr: normalize_ip(IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr))),
                local_port: net_to_host_port(row.dwLocalPort),
            });
        }
    }

    Ok(())
}

impl PlatformAdapter for SystemPlatform {
    fn platform_kind(&self) -> PlatformKind {
        PlatformKind::Windows
    }

    fn read_system_proxy(&self) -> SystemProxyInfo {
        let subkey = to_wide_null(INTERNET_SETTINGS_KEY);
        let mut hkey: HKEY = ptr::null_mut();
        let ret = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
        if ret != ERROR_SUCCESS {
            return SystemProxyInfo::disabled();
        }
        let _guard = RegKeyGuard(hkey);

        let enabled = reg_query_dword(hkey, "ProxyEnable").unwrap_or(0) != 0;
        let raw = reg_query_string(hkey, "ProxyServer")
            .unwrap_or_default()
            .trim()
            .to_string();

        if !enabled {
            return SystemProxyInfo::disabled();
        }
        if raw.is_empty() {
            return SystemProxyInfo::unparsable("");
        }
        match try_parse_proxy_server(&raw) {
            Some((host, port)) => SystemProxyInfo::enabled(raw, host, port),
            None => SystemProxyInfo::unparsable(raw),
        }
    }

    fn read_global_proxy_env(&self) -> Vec<(String, String)> {
        let subkey = to_wide_null(ENVIRONMENT_KEY);
        let mut hkey: HKEY = ptr::null_mut();
        let ret = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
        if ret != ERROR_SUCCESS {
            return Vec::new();
        }
        let _guard = RegKeyGuard(hkey);

        enum_hkcu_environment(hkey)
            .into_iter()
            .filter(|(name, _, val)| is_env_key_proxy_only(name) && !val.trim().is_empty())
            .map(|(name, _, val)| (name, val))
            .collect()
    }

    fn clean_global_proxy_env(&self) -> io::Result<usize> {
        let subkey = to_wide_null(ENVIRONMENT_KEY);
        let mut hkey: HKEY = ptr::null_mut();
        let ret = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_READ | KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if ret != ERROR_SUCCESS {
            return Ok(0);
        }
        let _guard = RegKeyGuard(hkey);

        let to_delete: Vec<Vec<u16>> = enum_hkcu_environment(hkey)
            .into_iter()
            .filter(|(name, _, _)| is_env_key_managed(name))
            .map(|(_, wide_name, _)| wide_name)
            .collect();

        let mut deleted = 0usize;
        for wide_name in to_delete {
            let del_ret = unsafe { RegDeleteValueW(hkey, wide_name.as_ptr()) };
            if del_ret == ERROR_SUCCESS {
                deleted += 1;
            }
        }

        if deleted > 0 {
            broadcast_environment_change();
        }
        Ok(deleted)
    }

    fn list_processes(&self) -> io::Result<Vec<ProcessInfo>> {
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return Err(io::Error::last_os_error());
        }
        let _guard = HandleGuard(snap);

        let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

        let mut out = Vec::new();
        if unsafe { Process32FirstW(snap, &mut entry) } == 0 {
            return Ok(out);
        }

        loop {
            let pid = entry.th32ProcessID;
            let name = wide_slice_to_string(&entry.szExeFile);
            let start_time_unix_ms = query_process_start_time_ms(pid);
            out.push(ProcessInfo {
                pid,
                name,
                start_time_unix_ms,
                exe_path: None,
            });
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }

        Ok(out)
    }

    fn query_tcp_connections(&self, pids: &HashSet<u32>) -> io::Result<Vec<TcpConnectionInfo>> {
        let mut out = Vec::new();
        if let Err(code) = query_tcp_table_af(AF_INET as u32, pids, &mut out) {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        if let Err(code) = query_tcp_table_af(AF_INET6 as u32, pids, &mut out) {
            if code != ERROR_NOT_SUPPORTED {
                return Err(io::Error::from_raw_os_error(code as i32));
            }
        }
        Ok(out)
    }

    fn query_udp_endpoints(&self, pids: &HashSet<u32>) -> io::Result<Vec<UdpEndpointInfo>> {
        let mut out = Vec::new();
        if let Err(code) = query_udp_table_af(AF_INET as u32, pids, &mut out) {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        if let Err(code) = query_udp_table_af(AF_INET6 as u32, pids, &mut out) {
            if code != ERROR_NOT_SUPPORTED {
                return Err(io::Error::from_raw_os_error(code as i32));
            }
        }
        Ok(out)
    }

    fn kill_process_and_wait(&self, pid: u32, timeout_ms: u64) -> io::Result<()> {
        let handle = unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            // Process may have already exited
            return Ok(());
        }
        let _guard = HandleGuard(handle);
        unsafe {
            TerminateProcess(handle, 1);
            WaitForSingleObject(handle, timeout_ms.min(u32::MAX as u64) as u32);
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
        if let Some(parent) = exe.parent() {
            if !parent.as_os_str().is_empty() {
                cmd.current_dir(parent);
            }
        }
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);

        // Remove matching inherited env vars case-insensitively on Windows
        for (existing_k, _) in std::env::vars_os() {
            let k_str = existing_k.to_string_lossy();
            if remove_env
                .iter()
                .any(|target| k_str.eq_ignore_ascii_case(target))
            {
                cmd.env_remove(&existing_k);
            }
        }
        for key in remove_env {
            cmd.env_remove(key);
        }
        for (k, v) in set_env {
            cmd.env(k, v);
        }

        let child = cmd.spawn()?;
        let pid = child.id();
        let start_time_unix_ms = query_process_start_time_ms(pid);
        let name = exe
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        Ok(ProcessInfo {
            pid,
            name,
            start_time_unix_ms,
            exe_path: Some(exe.to_string_lossy().into_owned()),
        })
    }
}
