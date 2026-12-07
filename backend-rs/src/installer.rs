//! Native Rust Custom-Directory Windows Self-Installer, Path Safety Validator & Folder Browser.

use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{resolve_data_dir, resolve_resource_path};
use crate::AETHER_VERSION;

const APP_DISPLAY_NAME: &str = "AETHER — Star Citizen AI Co-Pilot";
const APP_INSTALL_REG_KEY: &str = r"Software\AETHER";
const APP_UNINSTALL_REG_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\AETHER_StarCitizen_CoPilot";

#[cfg(windows)]
pub fn get_windows_special_dir(csidl: i32, fallback: PathBuf) -> PathBuf {
    use windows_sys::Win32::UI::Shell::SHGetFolderPathW;
    let mut buf = [0u16; 260];
    let hr = unsafe { SHGetFolderPathW(std::ptr::null_mut(), csidl, std::ptr::null_mut(), 0, buf.as_mut_ptr()) };
    if hr == 0 {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..end]);
        if !s.is_empty() {
            return PathBuf::from(s);
        }
    }
    fallback
}

#[cfg(not(windows))]
pub fn get_windows_special_dir(_csidl: i32, fallback: PathBuf) -> PathBuf {
    fallback
}

pub fn get_desktop_shortcut_path() -> PathBuf {
    let home = env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    get_windows_special_dir(0x0010, PathBuf::from(home).join("Desktop")).join("AETHER Co-Pilot.lnk")
}

pub fn get_start_menu_shortcut_path() -> PathBuf {
    let appdata = env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    get_windows_special_dir(
        0x0002,
        PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"),
    )
    .join("AETHER Co-Pilot.lnk")
}

pub fn default_install_dir() -> PathBuf {
    let base = env::var("LOCALAPPDATA")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("Programs").join("AETHER")
}

fn expand_env_vars(raw: &str) -> String {
    let mut out = raw.to_string();
    for key in ["LOCALAPPDATA", "APPDATA", "USERPROFILE", "SystemRoot", "ProgramFiles"] {
        let token = format!("%{key}%");
        if out.to_lowercase().contains(&token.to_lowercase()) {
            if let Ok(val) = env::var(key) {
                let re = regex::Regex::new(&format!("(?i){}", regex::escape(&token))).unwrap();
                out = re.replace_all(&out, val.as_str()).to_string();
            }
        }
    }
    out
}

pub fn validate_install_dir(raw_path: &str, check_writable: bool) -> Result<PathBuf, String> {
    let cleaned = raw_path.trim().trim_matches('"').trim_matches('\'');
    if cleaned.is_empty() {
        return Err("Please enter or browse to an installation folder.".to_string());
    }
    let expanded = expand_env_vars(cleaned);
    let cand = PathBuf::from(&expanded);
    if !cand.is_absolute() {
        return Err("Install directory must be an absolute path (for example, C:\\Games\\AETHER).".to_string());
    }
    if cand.parent().is_none() {
        return Err(format!(
            "Cannot install directly into drive root '{}'. Pick a dedicated folder such as '{}AETHER'.",
            cand.display(),
            cand.display()
        ));
    }
    let norm = cand.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    let win_root = env::var("SystemRoot")
        .unwrap_or_else(|_| r"C:\Windows".to_string())
        .trim_end_matches(['\\', '/'])
        .to_lowercase();
    if norm == win_root || norm.starts_with(&format!("{win_root}\\")) {
        return Err("Cannot install inside the Windows system directory.".to_string());
    }

    let mut blocked = Vec::new();
    if let Ok(home) = env::var("USERPROFILE") {
        let hp = PathBuf::from(&home);
        for sub in ["", "Desktop", "Downloads", "Documents", "AppData"] {
            let p = if sub.is_empty() { hp.clone() } else { hp.join(sub) };
            blocked.push(p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase());
        }
    }
    for k in ["ProgramData", "ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA", "APPDATA"] {
        if let Ok(v) = env::var(k) {
            blocked.push(v.trim_end_matches(['\\', '/']).to_lowercase());
        }
    }
    if blocked.iter().any(|b| b == &norm) {
        return Err(format!(
            "Choose a dedicated subfolder (for example, '{}\\AETHER') rather than installing directly into '{}'.",
            cand.display(),
            cand.display()
        ));
    }
    if cand.exists() && !cand.is_dir() {
        return Err(format!("Target path '{}' is an existing file, not a folder.", cand.display()));
    }

    if check_writable {
        let mut probe_dir = cand.clone();
        while !probe_dir.exists() {
            let Some(p) = probe_dir.parent() else { break };
            probe_dir = p.to_path_buf();
        }
        if !probe_dir.is_dir() {
            return Err(format!("Drive or parent folder for '{}' does not exist.", cand.display()));
        }
        let probe = probe_dir.join(format!(".aether_write_probe_{}.tmp", std::process::id()));
        if fs::write(&probe, b"ok").is_err() {
            return Err(format!(
                "No write permission to '{}'. Choose a user-writable folder such as '{}'.",
                cand.display(),
                default_install_dir().display()
            ));
        }
        let _ = fs::remove_file(probe);
    }

    Ok(cand)
}

pub fn pick_folder_windows(initial_dir: &str) -> Value {
    #[cfg(not(windows))]
    {
        let _ = initial_dir;
        return json!({"ok": false, "cancelled": true, "path": "", "detail": "Folder picker requires Windows."});
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let mut init_p = PathBuf::from(expand_env_vars(initial_dir.trim()));
        while !init_p.exists() {
            if let Some(parent) = init_p.parent() {
                init_p = parent.to_path_buf();
            } else {
                break;
            }
        }
        let init_str = if init_p.exists() {
            init_p.to_string_lossy().to_string()
        } else {
            String::new()
        };

        let ps_script = concat!(
            "Add-Type -AssemblyName System.Windows.Forms; ",
            "[System.Windows.Forms.Application]::EnableVisualStyles(); ",
            "$owner = New-Object System.Windows.Forms.Form; $owner.TopMost = $true; $owner.Width = 1; $owner.Height = 1; $owner.Opacity = 0; ",
            "$dlg = New-Object System.Windows.Forms.FolderBrowserDialog; ",
            "$dlg.Description = 'Select where to install AETHER — Star Citizen AI Co-Pilot'; ",
            "$dlg.UseDescriptionForTitle = $true; $dlg.ShowNewFolderButton = $true; ",
            "if ($env:AETHER_BROWSE_INIT -and (Test-Path $env:AETHER_BROWSE_INIT)) { $dlg.SelectedPath = $env:AETHER_BROWSE_INIT }; ",
            "$owner.Show(); $owner.Hide(); $res = $dlg.ShowDialog($owner); $owner.Dispose(); ",
            "if ($res -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $dlg.SelectedPath }"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", ps_script])
            .env("AETHER_BROWSE_INIT", init_str)
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match out {
            Ok(o) => {
                let raw = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if raw.is_empty() {
                    return json!({"ok": false, "cancelled": true, "path": "", "detail": "Folder selection cancelled."});
                }
                let mut picked = PathBuf::from(&raw);
                let mut auto_appended = false;
                let has_aether_name = picked
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase().contains("aether"))
                    .unwrap_or(false);
                let non_empty = fs::read_dir(&picked).map(|mut d| d.next().is_some()).unwrap_or(false);
                if !has_aether_name && !picked.join("AETHER.exe").is_file() && (picked.parent().is_none() || non_empty) {
                    picked = picked.join("AETHER");
                    auto_appended = true;
                }
                json!({
                    "ok": true,
                    "cancelled": false,
                    "path": picked.to_string_lossy().to_string(),
                    "auto_appended_aether": auto_appended,
                    "detail": format!("Selected '{}'.", picked.display()),
                })
            }
            Err(e) => json!({"ok": false, "cancelled": true, "path": "", "detail": format!("Folder picker failed: {e}")}),
        }
    }
}

pub fn create_windows_lnk(link_path: &Path, target_exe: &str, work_dir: &str) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (link_path, target_exe, work_dir);
        false
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Some(parent) = link_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let ps = concat!(
            "$ws = New-Object -ComObject WScript.Shell; ",
            "$s = $ws.CreateShortcut($env:AETHER_SC_LINK); ",
            "$s.TargetPath = $env:AETHER_SC_TARGET; ",
            "$s.WorkingDirectory = $env:AETHER_SC_WORKDIR; ",
            "$s.IconLocation = ($env:AETHER_SC_TARGET + ',0'); ",
            "$s.Description = 'AETHER - Star Citizen AI Co-Pilot'; ",
            "$s.Save()"
        );
        Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ps])
            .env("AETHER_SC_LINK", link_path.to_string_lossy().to_string())
            .env("AETHER_SC_TARGET", target_exe)
            .env("AETHER_SC_WORKDIR", work_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success() && link_path.is_file())
            .unwrap_or(false)
    }
}

#[cfg(windows)]
fn write_install_registry_keys(
    install_dir: &Path,
    exe_path: &Path,
    uninstaller_path: &Path,
    portable_data: bool,
) {
    use std::ptr;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD,
        REG_SZ,
    };

    let set_sz = |hkey: windows_sys::Win32::System::Registry::HKEY, name: &str, val: &str| {
        let nw: Vec<u16> = format!("{name}\0").encode_utf16().collect();
        let vw: Vec<u16> = format!("{val}\0").encode_utf16().collect();
        unsafe {
            RegSetValueExW(
                hkey,
                nw.as_ptr(),
                0,
                REG_SZ,
                vw.as_ptr() as *const u8,
                (vw.len() * 2) as u32,
            );
        }
    };
    let set_dword = |hkey: windows_sys::Win32::System::Registry::HKEY, name: &str, val: u32| {
        let nw: Vec<u16> = format!("{name}\0").encode_utf16().collect();
        let bytes = val.to_le_bytes();
        unsafe {
            RegSetValueExW(
                hkey,
                nw.as_ptr(),
                0,
                REG_DWORD,
                bytes.as_ptr(),
                bytes.len() as u32,
            );
        }
    };

    let sub_inst: Vec<u16> = format!("{APP_INSTALL_REG_KEY}\0").encode_utf16().collect();
    let mut h_inst = ptr::null_mut();
    if unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub_inst.as_ptr(),
            0,
            ptr::null(),
            0,
            KEY_SET_VALUE,
            ptr::null(),
            &mut h_inst,
            ptr::null_mut(),
        )
    } == 0
    {
        set_sz(h_inst, "InstallDir", &install_dir.to_string_lossy());
        set_sz(h_inst, "Version", AETHER_VERSION);
        set_dword(h_inst, "PortableData", u32::from(portable_data));
        unsafe { RegCloseKey(h_inst) };
    }

    let sub_uninst: Vec<u16> = format!("{APP_UNINSTALL_REG_KEY}\0").encode_utf16().collect();
    let mut h_uninst = ptr::null_mut();
    if unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub_uninst.as_ptr(),
            0,
            ptr::null(),
            0,
            KEY_SET_VALUE,
            ptr::null(),
            &mut h_uninst,
            ptr::null_mut(),
        )
    } == 0
    {
        set_sz(h_uninst, "DisplayName", APP_DISPLAY_NAME);
        set_sz(h_uninst, "DisplayVersion", AETHER_VERSION);
        set_sz(h_uninst, "Publisher", "AETHER Project");
        set_sz(h_uninst, "InstallLocation", &install_dir.to_string_lossy());
        set_sz(h_uninst, "DisplayIcon", &format!("{},0", exe_path.to_string_lossy()));
        set_sz(
            h_uninst,
            "UninstallString",
            &format!("\"{}\"", uninstaller_path.to_string_lossy()),
        );
        set_dword(h_uninst, "NoModify", 1);
        set_dword(h_uninst, "NoRepair", 1);
        unsafe { RegCloseKey(h_uninst) };
    }
}

#[cfg(not(windows))]
fn write_install_registry_keys(
    _install_dir: &Path,
    _exe_path: &Path,
    _uninstaller_path: &Path,
    _portable_data: bool,
) {
}

pub fn install_aether_to_directory(
    target_dir: &str,
    portable_data: bool,
    create_desktop: bool,
    create_start: bool,
    source_exe_override: Option<&Path>,
) -> Value {
    let resolved = match validate_install_dir(target_dir, true) {
        Ok(p) => p,
        Err(reason) => return json!({"ok": false, "detail": reason}),
    };
    let source_exe = if let Some(ov) = source_exe_override {
        ov.to_path_buf()
    } else {
        env::current_exe().unwrap_or_else(|_| resolve_resource_path("dist/AETHER.exe"))
    };
    if !source_exe.is_file() {
        return json!({"ok": false, "detail": format!("Source executable '{}' not found.", source_exe.display())});
    }
    let _ = fs::create_dir_all(&resolved);
    let dest_exe = resolved.join("AETHER.exe");
    if source_exe != dest_exe {
        let tmp = resolved.join("AETHER.exe.tmp");
        if let Err(e) = fs::copy(&source_exe, &tmp).and_then(|_| fs::rename(&tmp, &dest_exe)) {
            let _ = fs::remove_file(&tmp);
            return json!({"ok": false, "detail": format!("Failed to copy AETHER.exe: {e}")});
        }
    }

    let flag_file = resolved.join("portable_data.flag");
    let data_dir = if portable_data {
        let _ = fs::write(&flag_file, "Store AETHER persistent data in ./data\n");
        let d = resolved.join("data");
        let _ = fs::create_dir_all(&d);
        if crate::config::is_packaged_release() && source_exe_override.is_none() {
            let src_data = resolve_data_dir();
            for fname in ["aether_memory.db", "aether_settings.json"] {
                let s = src_data.join(fname);
                let dst = d.join(fname);
                if s.is_file() && !dst.is_file() {
                    let _ = fs::copy(&s, &dst);
                }
            }
        }
        d
    } else {
        let _ = fs::remove_file(&flag_file);
        let base = env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
        let d = PathBuf::from(base).join("AETHER").join("data");
        let _ = fs::create_dir_all(&d);
        d
    };

    let desk_lnk = get_desktop_shortcut_path();
    let start_lnk = get_start_menu_shortcut_path();
    let uninst = resolved.join("Uninstall-AETHER.cmd");
    let _ = fs::write(
        &uninst,
        format!(
            "@echo off\r\ntitle Uninstall {APP_DISPLAY_NAME}\r\ntaskkill /IM AETHER.exe /F >nul 2>&1\r\n\
             powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"$d = [Environment]::GetFolderPath('Desktop'); $s = [Environment]::GetFolderPath('Programs'); foreach ($p in @((Join-Path $d 'AETHER Co-Pilot.lnk'), (Join-Path $s 'AETHER Co-Pilot.lnk'))) {{ if (Test-Path -LiteralPath $p) {{ Remove-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue }} }}\" >nul 2>&1\r\n\
             reg delete \"HKCU\\{APP_UNINSTALL_REG_KEY}\" /f >nul 2>&1\r\n\
             reg delete \"HKCU\\{APP_INSTALL_REG_KEY}\" /f >nul 2>&1\r\n\
             if exist \"%~dp0portable_data.flag\" del /F /Q \"%~dp0portable_data.flag\" >nul 2>&1\r\n\
             if exist \"%~dp0AETHER.exe\" del /F /Q \"%~dp0AETHER.exe\" >nul 2>&1\r\n\
             echo Uninstalled AETHER ({AETHER_VERSION}).\r\npause\r\n"
        ),
    );

    if source_exe_override.is_none() {
        write_install_registry_keys(&resolved, &dest_exe, &uninst, portable_data);
    }

    let desk_ok = if create_desktop {
        create_windows_lnk(&desk_lnk, &dest_exe.to_string_lossy(), &resolved.to_string_lossy())
    } else {
        false
    };
    let start_ok = if create_start {
        create_windows_lnk(&start_lnk, &dest_exe.to_string_lossy(), &resolved.to_string_lossy())
    } else {
        false
    };

    json!({
        "ok": true,
        "install_dir": resolved.to_string_lossy().to_string(),
        "exe_path": dest_exe.to_string_lossy().to_string(),
        "data_dir": data_dir.to_string_lossy().to_string(),
        "portable_data": portable_data,
        "desktop_shortcut_created": desk_ok,
        "start_menu_shortcut_created": start_ok,
        "uninstaller_path": uninst.to_string_lossy().to_string(),
        "detail": format!("Installed AETHER to '{}' (vault: '{}').", resolved.display(), data_dir.display()),
    })
}

#[cfg(windows)]
pub fn enable_grpc_env_hkcu() -> Value {
    use std::ptr;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };

    let sub: Vec<u16> = "Environment\0".encode_utf16().collect();
    let name: Vec<u16> = "GRPC_CLIENT_SERVER_ENABLED\0".encode_utf16().collect();
    let val: Vec<u16> = "true\0".encode_utf16().collect();
    let mut hkey = ptr::null_mut();
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            ptr::null(),
            0,
            KEY_SET_VALUE,
            ptr::null(),
            &mut hkey,
            ptr::null_mut(),
        )
    };
    if rc != 0 {
        return json!({"ok": false, "grpc_env_enabled": false, "detail": format!("Registry write failed (code {rc}).")});
    }
    let set_rc = unsafe {
        RegSetValueExW(
            hkey,
            name.as_ptr(),
            0,
            REG_SZ,
            val.as_ptr() as *const u8,
            (val.len() * 2) as u32,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if set_rc != 0 {
        return json!({"ok": false, "grpc_env_enabled": false, "detail": format!("SetValue failed (code {set_rc}).")});
    }
    unsafe {
        let env_w: Vec<u16> = "Environment\0".encode_utf16().collect();
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            env_w.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            1000,
            ptr::null_mut(),
        );
    }
    json!({
        "ok": true,
        "grpc_env_enabled": true,
        "detail": "Set GRPC_CLIENT_SERVER_ENABLED=true in HKCU\\Environment. Restart RSI Launcher & Star Citizen to enable 127.0.0.1:2942.",
    })
}

#[cfg(not(windows))]
pub fn enable_grpc_env_hkcu() -> Value {
    json!({"ok": false, "grpc_env_enabled": false, "detail": "Requires Windows."})
}

pub fn get_install_status() -> Value {
    let cur_exe = env::current_exe().unwrap_or_default();
    let rec_dir = default_install_dir();
    let mut installed_dir = String::new();
    let mut installed_exe = String::new();
    let mut installed_exe_exists = false;
    let mut running_from_install = false;
    let mut portable_active = false;

    #[cfg(windows)]
    {
        use std::ptr;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
        };
        let sub: Vec<u16> = format!("{APP_INSTALL_REG_KEY}\0").encode_utf16().collect();
        let name: Vec<u16> = "InstallDir\0".encode_utf16().collect();
        let mut hkey = ptr::null_mut();
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut hkey) } == 0 {
            let mut buf = [0u16; 520];
            let mut len = (buf.len() * 2) as u32;
            let mut rtype = 0u32;
            if unsafe {
                RegQueryValueExW(
                    hkey,
                    name.as_ptr(),
                    ptr::null_mut(),
                    &mut rtype,
                    buf.as_mut_ptr() as *mut u8,
                    &mut len,
                )
            } == 0
                && rtype == REG_SZ
            {
                let wchar_len = (len as usize / 2).saturating_sub(1);
                installed_dir = String::from_utf16_lossy(&buf[..wchar_len]).trim_end_matches('\0').to_string();
            }
            unsafe { RegCloseKey(hkey) };
        }
    }

    if !installed_dir.is_empty() {
        let p = PathBuf::from(&installed_dir).join("AETHER.exe");
        installed_exe_exists = p.is_file();
        installed_exe = p.to_string_lossy().to_string();
        if let (Ok(a), Ok(b)) = (fs::canonicalize(&cur_exe), fs::canonicalize(&p)) {
            running_from_install = a == b;
        }
    }
    if let Some(parent) = cur_exe.parent() {
        portable_active = parent.join("portable_data.flag").is_file();
    }

    json!({
        "recommended_install_dir": rec_dir.to_string_lossy().to_string(),
        "installed_dir": installed_dir,
        "installed_exe_path": installed_exe,
        "installed_exe_exists": installed_exe_exists,
        "running_from_install_dir": running_from_install,
        "portable_data_active": portable_active,
        "source_exe_ready": cur_exe.is_file(),
        "source_exe_path": cur_exe.to_string_lossy().to_string(),
        "appdata_vault_dir": format!("{}\\AETHER\\data", env::var("LOCALAPPDATA").unwrap_or_default()),
    })
}

pub fn is_allowed_explorer_dir(dir: &Path) -> bool {
    let Ok(canon_dir) = fs::canonicalize(dir) else {
        return false;
    };
    let mut allowed_roots = vec![resolve_data_dir(), default_install_dir()];
    if let Ok(exe) = env::current_exe() {
        if let Some(p) = exe.parent() {
            allowed_roots.push(p.to_path_buf());
        }
    }
    if let Some(inst) = get_install_status()["installed_dir"].as_str() {
        if !inst.trim().is_empty() {
            allowed_roots.push(PathBuf::from(inst.trim()));
        }
    }
    allowed_roots.into_iter().any(|root| {
        fs::canonicalize(&root)
            .map(|cr| canon_dir.starts_with(&cr))
            .unwrap_or(false)
    })
}

pub fn open_folder_in_explorer(raw_path: &str) -> Value {
    let cleaned = raw_path.trim().trim_matches('"');
    if cleaned.starts_with("\\\\") || cleaned.starts_with("//") {
        return json!({"ok": false, "detail": "Restricted: network UNC paths are not allowed."});
    }
    let target = if cleaned.is_empty() {
        resolve_data_dir()
    } else {
        PathBuf::from(expand_env_vars(cleaned))
    };
    if !target.exists() {
        return json!({"ok": false, "detail": format!("Folder '{}' does not exist.", target.display())});
    }
    let dir = if target.is_file() {
        target.parent().unwrap_or(&target).to_path_buf()
    } else {
        target
    };
    if !is_allowed_explorer_dir(&dir) {
        return json!({"ok": false, "detail": "Restricted: Explorer can only open AETHER data or installation folders."});
    }
    #[cfg(windows)]
    {
        if Command::new("explorer.exe").arg(&dir).spawn().is_ok() {
            return json!({"ok": true, "path": dir.to_string_lossy().to_string(), "detail": format!("Opened {}", dir.display())});
        }
    }
    json!({"ok": false, "path": dir.to_string_lossy().to_string(), "detail": "Could not open folder."})
}
