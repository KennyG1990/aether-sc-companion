"""Windows Self-Installer, Native Folder Picker & HKCU Apps Registration for AETHER.exe."""

from __future__ import annotations

import ctypes
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from typing import Any

from .config import DATA_DIR, is_frozen_exe, resolve_resource_path


APP_VERSION = "0.4.0"
APP_DISPLAY_NAME = "AETHER — Star Citizen AI Co-Pilot"
APP_INSTALL_REG_KEY = r"Software\AETHER"
APP_UNINSTALL_REG_KEY = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\AETHER_StarCitizen_CoPilot"


def get_windows_special_dir(csidl: int, fallback: Path) -> Path:
    """Resolve Windows Desktop / Start Menu Programs path (handles OneDrive Known Folder Move)."""
    if sys.platform != "win32":
        return fallback
    try:
        buf = ctypes.create_unicode_buffer(260)
        hr = ctypes.windll.shell32.SHGetFolderPathW(None, csidl, None, 0, buf)
        if hr == 0 and buf.value:
            return Path(buf.value)
    except Exception:
        pass
    return fallback


def get_desktop_shortcut_path() -> Path:
    desktop = get_windows_special_dir(0x0010, Path.home() / "Desktop")
    return desktop / "AETHER Co-Pilot.lnk"


def get_start_menu_shortcut_path() -> Path:
    programs = get_windows_special_dir(
        0x0002,
        Path(os.getenv("APPDATA") or str(Path.home())) / "Microsoft" / "Windows" / "Start Menu" / "Programs",
    )
    return programs / "AETHER Co-Pilot.lnk"


def create_windows_lnk(
    link_path: Path, target_exe: str, target_args: str, work_dir: str, icon_loc: str
) -> tuple[bool, str]:
    """Create a standard Windows .lnk shortcut using env-passed parameters (zero shell interpolation)."""
    if sys.platform != "win32":
        return False, "Windows shortcuts are only supported on Windows."
    link_path.parent.mkdir(parents=True, exist_ok=True)
    ps_script = (
        "$ws = New-Object -ComObject WScript.Shell; "
        "$s = $ws.CreateShortcut($env:AETHER_SC_LINK); "
        "$s.TargetPath = $env:AETHER_SC_TARGET; "
        "if ($env:AETHER_SC_ARGS) { $s.Arguments = $env:AETHER_SC_ARGS }; "
        "$s.WorkingDirectory = $env:AETHER_SC_WORKDIR; "
        "$s.Description = 'AETHER - Star Citizen Voice Co-Pilot & 3D Holo-Deck'; "
        "if ($env:AETHER_SC_ICON) { $s.IconLocation = $env:AETHER_SC_ICON }; "
        "$s.Save()"
    )
    env = {
        **os.environ,
        "AETHER_SC_LINK": str(link_path),
        "AETHER_SC_TARGET": target_exe,
        "AETHER_SC_ARGS": target_args,
        "AETHER_SC_WORKDIR": work_dir,
        "AETHER_SC_ICON": icon_loc,
    }
    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    try:
        proc = subprocess.run(
            ["powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ps_script],
            env=env,
            capture_output=True,
            text=True,
            timeout=10,
            creationflags=flags,
        )
        if proc.returncode == 0 and link_path.is_file():
            return True, str(link_path)
        err = (proc.stderr or proc.stdout or f"exit {proc.returncode}").strip()
        return False, err[:240]
    except Exception as exc:
        return False, f"{exc.__class__.__name__}: {exc}"


def read_registered_install_dir() -> str:
    """Return previously registered AETHER install directory from HKCU\\Software\\AETHER, or empty string."""
    if sys.platform != "win32":
        return ""
    try:
        import winreg  # type: ignore

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, APP_INSTALL_REG_KEY) as key:
            val, _ = winreg.QueryValueEx(key, "InstallDir")
            return str(val or "").strip()
    except OSError:
        return ""


def default_install_dir() -> Path:
    """Return previously installed dir if valid, else standard per-user %LOCALAPPDATA%\\Programs\\AETHER."""
    reg_dir = read_registered_install_dir()
    if reg_dir:
        return Path(reg_dir)
    local_app = os.getenv("LOCALAPPDATA") or str(Path.home())
    return Path(local_app) / "Programs" / "AETHER"


def _blocked_exact_paths() -> set[str]:
    home = Path.home().resolve()
    blocked: set[Path] = {
        home,
        home / "Desktop",
        home / "Downloads",
        home / "Documents",
        home / "AppData",
        get_desktop_shortcut_path().parent.resolve(),
    }
    for env_key in ("SystemRoot", "WINDIR", "ProgramData", "ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA", "APPDATA"):
        val = os.getenv(env_key, "").strip()
        if val:
            try:
                blocked.add(Path(val).resolve())
            except Exception:
                pass
    return {str(p).rstrip("\\/").lower() for p in blocked}


def validate_install_dir(raw_path: str, check_writable: bool = True) -> tuple[bool, Path | None, str]:
    """Validate a user-chosen installation directory against OS roots, protected system paths, and write access."""
    cleaned = (raw_path or "").strip().strip('"').strip("'")
    if not cleaned:
        return False, None, "Please enter or browse to an installation folder."

    expanded = os.path.expandvars(os.path.expanduser(cleaned))
    candidate = Path(expanded)
    if not candidate.is_absolute():
        return False, None, "Install directory must be an absolute path (for example, C:\\Games\\AETHER)."

    try:
        resolved = candidate.resolve(strict=False)
    except Exception as exc:
        return False, None, f"Invalid install path ({exc.__class__.__name__})."

    # Reject drive roots like C:\ or G:\
    if resolved.parent == resolved:
        return False, None, f"Cannot install directly into drive root '{resolved}'. Pick a dedicated folder such as '{resolved}AETHER'."

    norm = str(resolved).rstrip("\\/").lower()
    win_root = (os.getenv("SystemRoot") or r"C:\Windows").rstrip("\\/").lower()
    if norm == win_root or norm.startswith(win_root + "\\"):
        return False, None, "Cannot install inside the Windows system directory."

    if norm in _blocked_exact_paths():
        return (
            False,
            None,
            f"Choose a dedicated subfolder (for example, '{resolved / 'AETHER'}') rather than installing directly into '{resolved}'.",
        )

    if resolved.exists() and not resolved.is_dir():
        return False, None, f"Target path '{resolved}' is an existing file, not a folder."

    if check_writable:
        probe_dir = resolved
        while not probe_dir.exists() and probe_dir.parent != probe_dir:
            probe_dir = probe_dir.parent
        if not probe_dir.exists() or not probe_dir.is_dir():
            return False, None, f"Drive or parent folder for '{resolved}' does not exist."
        probe_file = probe_dir / f".aether_write_check_{os.getpid()}.tmp"
        try:
            probe_file.write_text("ok", encoding="utf-8")
            probe_file.unlink(missing_ok=True)
        except OSError:
            return (
                False,
                resolved,
                f"No write permission to '{resolved}' (Windows requires Administrator rights for protected folders like Program Files). Pick a user-writable folder such as '{default_install_dir()}' or a Games folder.",
            )

    return True, resolved, "OK"


def pick_folder_windows(initial_dir: str = "") -> dict[str, Any]:
    """Open Windows' native Folder Browser dialog on top of the active window and return the chosen folder."""
    if sys.platform != "win32":
        return {"ok": False, "cancelled": True, "path": "", "detail": "Folder picker requires Windows."}

    init_path = ""
    if initial_dir:
        p = Path(os.path.expandvars(os.path.expanduser(initial_dir.strip())))
        while not p.exists() and p.parent != p:
            p = p.parent
        if p.exists():
            init_path = str(p)

    ps_script = (
        "Add-Type -AssemblyName System.Windows.Forms; "
        "[System.Windows.Forms.Application]::EnableVisualStyles(); "
        "$owner = New-Object System.Windows.Forms.Form; "
        "$owner.TopMost = $true; "
        "$owner.StartPosition = 'CenterScreen'; "
        "$owner.Width = 1; $owner.Height = 1; $owner.Opacity = 0; "
        "$dlg = New-Object System.Windows.Forms.FolderBrowserDialog; "
        "$dlg.Description = 'Select where to install AETHER — Star Citizen AI Co-Pilot'; "
        "$dlg.UseDescriptionForTitle = $true; "
        "$dlg.ShowNewFolderButton = $true; "
        "if ($env:AETHER_BROWSE_INIT -and (Test-Path $env:AETHER_BROWSE_INIT)) { $dlg.SelectedPath = $env:AETHER_BROWSE_INIT }; "
        "$owner.Show(); $owner.Hide(); "
        "$res = $dlg.ShowDialog($owner); "
        "$owner.Dispose(); "
        "if ($res -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $dlg.SelectedPath }"
    )
    env = {**os.environ, "AETHER_BROWSE_INIT": init_path}
    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    try:
        proc = subprocess.run(
            ["powershell", "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-Command", ps_script],
            env=env,
            capture_output=True,
            text=True,
            timeout=120,
            creationflags=flags,
        )
        picked_raw = (proc.stdout or "").strip()
        if not picked_raw:
            return {"ok": False, "cancelled": True, "path": "", "detail": "Folder selection cancelled."}

        picked = Path(picked_raw)
        auto_appended = False
        # Standard Windows installer behavior: if user picks an existing non-empty parent like G:\Games,
        # append \AETHER so files stay neatly isolated unless folder already is AETHER or contains AETHER.exe.
        if (
            "aether" not in picked.name.lower()
            and not (picked / "AETHER.exe").is_file()
            and (picked.parent == picked or any(picked.iterdir()))
        ):
            picked = picked / "AETHER"
            auto_appended = True

        return {
            "ok": True,
            "cancelled": False,
            "path": str(picked),
            "raw_picked": picked_raw,
            "auto_appended_aether": auto_appended,
            "detail": (
                f"Selected '{picked}' (added AETHER subfolder to keep files cleanly organized)."
                if auto_appended
                else f"Selected '{picked}'."
            ),
        }
    except subprocess.TimeoutExpired:
        return {"ok": False, "cancelled": True, "path": "", "detail": "Folder dialog timed out."}
    except Exception as exc:
        return {"ok": False, "cancelled": True, "path": "", "detail": f"Folder dialog failed ({exc.__class__.__name__})."}


def _write_uninstaller_script(install_dir: Path, desktop_lnk: Path, start_lnk: Path) -> Path:
    """Create a clean Uninstall-AETHER.cmd inside the user's install folder."""
    uninst = install_dir / "Uninstall-AETHER.cmd"
    lines = [
        "@echo off",
        "title Uninstall AETHER — Star Citizen AI Co-Pilot",
        "echo Uninstalling AETHER from \"%~dp0\"...",
        "taskkill /IM AETHER.exe /F >nul 2>&1",
        f'if exist "{desktop_lnk}" del /F /Q "{desktop_lnk}" >nul 2>&1',
        f'if exist "{start_lnk}" del /F /Q "{start_lnk}" >nul 2>&1',
        f'reg delete "HKCU\\{APP_UNINSTALL_REG_KEY}" /f >nul 2>&1',
        f'reg delete "HKCU\\{APP_INSTALL_REG_KEY}" /f >nul 2>&1',
        "echo Shortcuts and Windows Installed Apps registration removed.",
        "echo Removing AETHER executable...",
        'if exist "%~dp0AETHER.exe" del /F /Q "%~dp0AETHER.exe" >nul 2>&1',
        'if exist "%~dp0portable_data.flag" del /F /Q "%~dp0portable_data.flag" >nul 2>&1',
        "echo Done! Your data folder (if present) was preserved for safety — delete it manually if desired.",
        "pause",
        'start "" /b cmd /c "timeout /t 1 /nobreak >nul & del /F /Q \"%~f0\""',
    ]
    uninst.write_text("\r\n".join(lines) + "\r\n", encoding="utf-8")
    return uninst


def _register_hkcu_app(install_dir: Path, exe_path: Path, uninstaller_path: Path, portable_data: bool) -> tuple[bool, str]:
    if sys.platform != "win32":
        return False, "Registry registration requires Windows."
    try:
        import winreg  # type: ignore

        size_kb = max(1, int(exe_path.stat().st_size / 1024)) if exe_path.is_file() else 23000
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, APP_INSTALL_REG_KEY) as k:
            winreg.SetValueEx(k, "InstallDir", 0, winreg.REG_SZ, str(install_dir))
            winreg.SetValueEx(k, "ExePath", 0, winreg.REG_SZ, str(exe_path))
            winreg.SetValueEx(k, "Version", 0, winreg.REG_SZ, APP_VERSION)
            winreg.SetValueEx(k, "PortableData", 0, winreg.REG_DWORD, 1 if portable_data else 0)

        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, APP_UNINSTALL_REG_KEY) as uk:
            winreg.SetValueEx(uk, "DisplayName", 0, winreg.REG_SZ, APP_DISPLAY_NAME)
            winreg.SetValueEx(uk, "DisplayVersion", 0, winreg.REG_SZ, APP_VERSION)
            winreg.SetValueEx(uk, "Publisher", 0, winreg.REG_SZ, "AETHER Co-Pilot")
            winreg.SetValueEx(uk, "InstallLocation", 0, winreg.REG_SZ, str(install_dir))
            winreg.SetValueEx(uk, "DisplayIcon", 0, winreg.REG_SZ, f"{exe_path},0")
            winreg.SetValueEx(uk, "UninstallString", 0, winreg.REG_SZ, f'"{uninstaller_path}"')
            winreg.SetValueEx(uk, "EstimatedSize", 0, winreg.REG_DWORD, size_kb)
            winreg.SetValueEx(uk, "NoModify", 0, winreg.REG_DWORD, 1)
            winreg.SetValueEx(uk, "NoRepair", 0, winreg.REG_DWORD, 1)
        return True, "Registered in Windows Installed Apps (HKCU)."
    except Exception as exc:
        return False, f"HKCU registration warning ({exc.__class__.__name__}: {exc})"


def _migrate_data_to_portable_folder(source_data_dir: Path, target_data_dir: Path) -> list[str]:
    """Copy existing settings & memory DB into `<install_dir>\\data` without overwriting existing target files."""
    copied: list[str] = []
    target_data_dir.mkdir(parents=True, exist_ok=True)
    if source_data_dir.resolve() == target_data_dir.resolve():
        return copied

    src_db = source_data_dir / "aether_memory.db"
    dst_db = target_data_dir / "aether_memory.db"
    if src_db.is_file() and not dst_db.is_file():
        try:
            shutil.copy2(src_db, dst_db)
            copied.append("aether_memory.db")
        except OSError:
            pass

    src_cfg = source_data_dir / "aether_settings.json"
    dst_cfg = target_data_dir / "aether_settings.json"
    if src_cfg.is_file() and not dst_cfg.is_file():
        try:
            raw = json.loads(src_cfg.read_text(encoding="utf-8"))
            raw["db_path"] = str(dst_db)
            dst_cfg.write_text(json.dumps(raw, indent=2), encoding="utf-8")
            copied.append("aether_settings.json")
        except Exception:
            try:
                shutil.copy2(src_cfg, dst_cfg)
                copied.append("aether_settings.json")
            except OSError:
                pass
    return copied


def get_install_status() -> dict[str, Any]:
    """Inspect current installation status for Launcher Pre-Flight & Install tab."""
    reg_dir_str = read_registered_install_dir()
    rec_dir = default_install_dir()
    installed_dir = Path(reg_dir_str) if reg_dir_str else None
    installed_exe = (installed_dir / "AETHER.exe") if installed_dir else None
    installed_exe_exists = bool(installed_exe and installed_exe.is_file())

    current_exe = Path(sys.executable).resolve() if is_frozen_exe() else resolve_resource_path("dist/AETHER.exe")
    running_from_install = bool(
        is_frozen_exe()
        and installed_exe
        and installed_exe_exists
        and current_exe.resolve() == installed_exe.resolve()
    )
    portable_active = bool(
        (is_frozen_exe() and (current_exe.parent / "portable_data.flag").is_file())
        or (installed_dir and (installed_dir / "portable_data.flag").is_file())
    )
    return {
        "recommended_install_dir": str(rec_dir),
        "installed_dir": str(installed_dir) if installed_dir else "",
        "installed_exe_path": str(installed_exe) if installed_exe else "",
        "installed_exe_exists": installed_exe_exists,
        "running_from_install_dir": running_from_install,
        "portable_data_active": portable_active,
        "source_exe_ready": current_exe.is_file(),
        "source_exe_path": str(current_exe),
        "appdata_vault_dir": str(Path(os.getenv("LOCALAPPDATA") or str(Path.home())) / "AETHER" / "data"),
    }


def install_aether_to_directory(
    target_dir: str,
    portable_data_in_install_dir: bool = True,
    create_desktop_shortcut: bool = True,
    create_start_menu_shortcut: bool = True,
    register_windows_app: bool = True,
    source_exe_override: Path | None = None,
    source_data_override: Path | None = None,
) -> dict[str, Any]:
    """Install AETHER.exe to the user-selected folder with optional portable vault, shortcuts & HKCU uninstaller."""
    ok_path, resolved_dir, reason = validate_install_dir(target_dir, check_writable=True)
    if not ok_path or resolved_dir is None:
        return {"ok": False, "detail": reason, "install_dir": target_dir}

    if source_exe_override is not None:
        source_exe = Path(source_exe_override).resolve()
    elif is_frozen_exe():
        source_exe = Path(sys.executable).resolve()
    else:
        candidates = [
            p.resolve()
            for p in (resolve_resource_path("dist/AETHER.exe"), resolve_resource_path("dist/AETHER-latest.exe"))
            if p.is_file()
        ]
        if candidates:
            source_exe = max(candidates, key=lambda p: p.stat().st_mtime)
        else:
            source_exe = resolve_resource_path("dist/AETHER.exe").resolve()

    if not source_exe.is_file():
        return {
            "ok": False,
            "install_dir": str(resolved_dir),
            "detail": f"Packaged AETHER.exe not found at '{source_exe}'. Run build-exe.ps1 first.",
        }

    resolved_dir.mkdir(parents=True, exist_ok=True)
    dest_exe = (resolved_dir / "AETHER.exe").resolve()
    already_running_target = source_exe == dest_exe

    if not already_running_target:
        tmp_exe = resolved_dir / "AETHER.exe.tmp"
        try:
            shutil.copy2(source_exe, tmp_exe)
            os.replace(tmp_exe, dest_exe)
        except OSError as exc:
            tmp_exe.unlink(missing_ok=True)
            return {
                "ok": False,
                "install_dir": str(resolved_dir),
                "detail": f"Could not write '{dest_exe}' ({exc}). Close any running AETHER.exe in that folder and retry.",
            }

    flag_file = resolved_dir / "portable_data.flag"
    migrated_files: list[str] = []
    if portable_data_in_install_dir:
        flag_file.write_text("Store AETHER persistent settings and SQLite memory in ./data\n", encoding="utf-8")
        dest_data_dir = resolved_dir / "data"
        src_data = source_data_override if source_data_override is not None else DATA_DIR
        migrated_files = _migrate_data_to_portable_folder(src_data, dest_data_dir)
    else:
        flag_file.unlink(missing_ok=True)
        dest_data_dir = Path(os.getenv("LOCALAPPDATA") or str(Path.home())) / "AETHER" / "data"
        dest_data_dir.mkdir(parents=True, exist_ok=True)

    desktop_lnk = get_desktop_shortcut_path()
    start_lnk = get_start_menu_shortcut_path()
    uninstaller_path = _write_uninstaller_script(resolved_dir, desktop_lnk, start_lnk)

    desk_ok = False
    start_ok = False
    if create_desktop_shortcut:
        desk_ok, _ = create_windows_lnk(desktop_lnk, str(dest_exe), "", str(resolved_dir), f"{dest_exe},0")
    if create_start_menu_shortcut:
        start_ok, _ = create_windows_lnk(start_lnk, str(dest_exe), "", str(resolved_dir), f"{dest_exe},0")

    reg_ok = False
    if register_windows_app:
        reg_ok, _ = _register_hkcu_app(resolved_dir, dest_exe, uninstaller_path, portable_data_in_install_dir)

    parts = [f"Installed AETHER to '{resolved_dir}'"]
    if portable_data_in_install_dir:
        parts.append(f"data vault in '{dest_data_dir}'")
    else:
        parts.append(f"data vault in '{dest_data_dir}'")
    if desk_ok and start_ok:
        parts.append("Desktop & Start Menu shortcuts created")
    elif desk_ok:
        parts.append("Desktop shortcut created")
    if reg_ok:
        parts.append("registered in Windows Installed Apps")

    return {
        "ok": True,
        "install_dir": str(resolved_dir),
        "exe_path": str(dest_exe),
        "data_dir": str(dest_data_dir),
        "portable_data": portable_data_in_install_dir,
        "migrated_files": migrated_files,
        "already_running_from_target": already_running_target,
        "desktop_shortcut_created": desk_ok,
        "start_menu_shortcut_created": start_ok,
        "windows_registered": reg_ok,
        "uninstaller_path": str(uninstaller_path),
        "detail": "; ".join(parts) + ".",
    }


def open_folder_in_explorer(folder_path: str) -> tuple[bool, str]:
    """Open an existing local directory in Windows File Explorer."""
    if sys.platform != "win32":
        return False, "File Explorer is only available on Windows."
    cleaned = (folder_path or "").strip().strip('"')
    if not cleaned:
        return False, "No folder path provided."
    p = Path(os.path.expandvars(os.path.expanduser(cleaned)))
    if not p.is_dir():
        return False, f"Folder '{p}' does not exist yet."
    try:
        subprocess.Popen(["explorer.exe", str(p)])
        return True, f"Opened '{p}' in File Explorer."
    except Exception as exc:
        return False, f"Failed to open Explorer ({exc.__class__.__name__})."
