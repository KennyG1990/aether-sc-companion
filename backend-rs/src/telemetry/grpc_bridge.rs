//! Native Win32 StarCitizen.exe Process Watcher, HKCU/HKLM gRPC Env Detector & 127.0.0.1:2942 Probe.

use serde_json::{json, Value};
use std::env;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

const COMMON_SC_CHANNEL_SUBS: &[&str] = &[
    r"Roberts Space Industries\StarCitizen",
    r"StarCitizen",
    r"Program Files\Roberts Space Industries\StarCitizen",
    r"Games\StarCitizen",
    r"Games\Roberts Space Industries\StarCitizen",
];

const SC_CHANNELS: &[&str] = &["LIVE", "PTU", "EPTU", "TECH-PREVIEW"];

pub fn candidate_sc_install_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(appdata) = env::var("APPDATA") {
        let rsi_settings = PathBuf::from(appdata).join("rsilauncher").join("settings.json");
        if let Ok(raw) = std::fs::read_to_string(&rsi_settings) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Some(lib) = val.get("libraryFolder").and_then(Value::as_str) {
                    let lib_trim = lib.trim();
                    if !lib_trim.is_empty() {
                        for chan in SC_CHANNELS {
                            let d = PathBuf::from(lib_trim).join("StarCitizen").join(chan);
                            if d.is_dir() && !dirs.contains(&d) {
                                dirs.push(d);
                            }
                        }
                    }
                }
            }
        }
    }
    for letter in 'C'..='Z' {
        let root_str = format!("{letter}:\\");
        if !Path::new(&root_str).exists() {
            continue;
        }
        for base in COMMON_SC_CHANNEL_SUBS {
            for chan in SC_CHANNELS {
                let cand = PathBuf::from(format!("{letter}:\\{base}")).join(chan);
                if cand.is_dir() && !dirs.contains(&cand) {
                    dirs.push(cand);
                }
            }
        }
    }
    dirs
}

#[cfg(windows)]
pub fn find_windows_process_pid(target_exe: &str) -> Option<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let target_low = target_exe.to_lowercase();
    let mut found = None;

    unsafe {
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
                if name == target_low {
                    found = Some(entry.th32ProcessID);
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    found
}

#[cfg(not(windows))]
pub fn find_windows_process_pid(_target_exe: &str) -> Option<u32> {
    None
}

#[cfg(windows)]
pub fn is_grpc_env_enabled() -> bool {
    use std::ptr;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_READ,
    };

    if let Ok(v) = env::var("GRPC_CLIENT_SERVER_ENABLED") {
        if matches!(v.trim().to_lowercase().as_str(), "1" | "true" | "yes" | "on") {
            return true;
        }
    }
    let val_name: Vec<u16> = "GRPC_CLIENT_SERVER_ENABLED\0".encode_utf16().collect();
    for (hive, sub) in [
        (HKEY_CURRENT_USER, "Environment\0"),
        (HKEY_LOCAL_MACHINE, "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment\0"),
    ] {
        let sub_w: Vec<u16> = sub.encode_utf16().collect();
        let mut hkey = ptr::null_mut();
        if unsafe { RegOpenKeyExW(hive, sub_w.as_ptr(), 0, KEY_READ, &mut hkey) } == 0 {
            let mut buf = [0u16; 64];
            let mut bytes: u32 = (buf.len() * 2) as u32;
            let rc = unsafe {
                RegQueryValueExW(
                    hkey,
                    val_name.as_ptr(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    buf.as_mut_ptr() as *mut u8,
                    &mut bytes,
                )
            };
            unsafe { RegCloseKey(hkey) };
            if rc == 0 {
                let len_u16 = (bytes as usize) / 2;
                let end = buf[..len_u16].iter().position(|&c| c == 0).unwrap_or(len_u16);
                let s = String::from_utf16_lossy(&buf[..end]).trim().to_lowercase();
                if matches!(s.as_str(), "1" | "true" | "yes" | "on") {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(not(windows))]
pub fn is_grpc_env_enabled() -> bool {
    false
}

pub fn discover_star_citizen_exe(configured: &str) -> (bool, String) {
    let raw = configured.trim().trim_matches('"');
    if !raw.is_empty() {
        let p = PathBuf::from(raw);
        if p.is_file() && p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false) {
            return (true, p.to_string_lossy().to_string());
        }
        for c in [p.join("StarCitizen.exe"), p.join("Bin64").join("StarCitizen.exe")] {
            if c.is_file() {
                return (true, c.to_string_lossy().to_string());
            }
        }
        return (false, raw.to_string());
    }
    for dir in candidate_sc_install_dirs() {
        let cand = dir.join("Bin64").join("StarCitizen.exe");
        if cand.is_file() {
            return (true, cand.to_string_lossy().to_string());
        }
    }
    (false, String::new())
}

pub struct GrpcBridge {
    pub target: String,
    pub configured_exe_path: String,
    pub test_override: Option<String>,
    pub last_state: Value,
}

impl GrpcBridge {
    pub fn new_lazy(target: String, exe_path: String) -> Self {
        Self {
            target: target.clone(),
            configured_exe_path: exe_path,
            test_override: None,
            last_state: json!({
                "state": "red",
                "status": "INITIALIZING",
                "exe_configured": false,
                "exe_path": "",
                "exe_running": false,
                "exe_pid": null,
                "grpc_env_enabled": false,
                "api_connected": false,
                "grpc_target": target,
                "proto_loaded": true,
                "proto_schema": "sc.game.telemetry.v1.GameTelemetryService/TelemetryStream",
                "label": "Scanning StarCitizen.exe...",
                "detail": "Probing StarCitizen.exe and local gRPC API on 127.0.0.1:2942...",
            }),
        }
    }

    pub fn new(target: String, exe_path: String) -> Self {
        let mut b = Self {
            target,
            configured_exe_path: exe_path,
            test_override: None,
            last_state: json!({}),
        };
        b.refresh_game_link();
        b
    }

    pub fn probe_port(&self) -> bool {
        let Ok(addr) = self.target.parse::<SocketAddr>() else {
            return false;
        };
        TcpStream::connect_timeout(&addr, Duration::from_millis(180)).is_ok()
    }

    pub fn refresh_game_link(&mut self) -> Value {
        let (exe_found, exe_path) = discover_star_citizen_exe(&self.configured_exe_path);
        let pid = find_windows_process_pid("StarCitizen.exe");
        let exe_running = pid.is_some();
        let grpc_env = is_grpc_env_enabled();
        let port_open = self.probe_port();

        let (state, status, label, detail) = if let Some(ref ov) = self.test_override {
            match ov.as_str() {
                "green" => ("green", "CONNECTED", "gRPC Telemetry Live (Test)", "Previewing green Star Citizen gRPC link."),
                "yellow" => ("yellow", "HANDSHAKING", "StarCitizen.exe running (Test)", "Previewing yellow handshake state."),
                _ => ("red", "OFFLINE", "StarCitizen.exe not running (Test)", "Previewing red offline state."),
            }
        } else if exe_running && port_open {
            ("green", "CONNECTED", "Star Citizen gRPC Live", "Connected to StarCitizen.exe gRPC telemetry on 127.0.0.1:2942.")
        } else if exe_running {
            ("yellow", "AWAITING_GRPC", "StarCitizen.exe running", "StarCitizen.exe detected; awaiting local gRPC API on 127.0.0.1:2942 (Game.log live).")
        } else if exe_found {
            ("red", "STANDBY", "StarCitizen.exe not running", "StarCitizen.exe detected on disk; launch Star Citizen to link.")
        } else {
            ("red", "NOT_CONFIGURED", "StarCitizen.exe offline", "StarCitizen.exe not found automatically; set path in Settings if installed elsewhere.")
        };

        self.last_state = json!({
            "state": state,
            "status": status,
            "exe_configured": exe_found,
            "exe_path": exe_path,
            "exe_running": exe_running,
            "exe_pid": pid,
            "grpc_env_enabled": grpc_env,
            "api_connected": port_open,
            "grpc_target": self.target,
            "proto_loaded": true,
            "proto_schema": "sc.game.telemetry.v1.GameTelemetryService/TelemetryStream",
            "label": label,
            "detail": detail,
            "override": self.test_override,
        });
        self.last_state.clone()
    }
}
