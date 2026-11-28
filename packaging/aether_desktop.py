"""AETHER Standalone Windows Desktop Launcher Entrypoint (FastAPI + Edge WebView2)."""

from __future__ import annotations

import argparse
import ctypes
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
import webbrowser


def _ensure_paths_and_stdio(headless: bool) -> Path:
    """Ensure `backend/` is importable and windowed PyInstaller builds never crash on None stdout/stderr."""
    if getattr(sys, "frozen", False):
        local_app = os.getenv("LOCALAPPDATA") or str(Path.home())
        data_dir = Path(local_app) / "AETHER" / "data"
    else:
        repo_root = Path(__file__).resolve().parent.parent
        backend_dir = repo_root / "backend"
        if str(backend_dir) not in sys.path:
            sys.path.insert(0, str(backend_dir))
        data_dir = backend_dir / "data"

    data_dir.mkdir(parents=True, exist_ok=True)

    # PyInstaller --windowed sets sys.stdout / sys.stderr to None; uvicorn crashes if they remain None!
    if not headless and (sys.stdout is None or sys.stderr is None):
        log_file = data_dir / "aether_desktop.log"
        stream = open(log_file, "a", encoding="utf-8", buffering=1)
        if sys.stdout is None:
            sys.stdout = stream
        if sys.stderr is None:
            sys.stderr = stream
    return data_dir


def _set_windows_app_id() -> None:
    if sys.platform != "win32":
        return
    try:
        ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("AETHER.StarCitizen.CoPilot.v04")
    except Exception:
        pass


def _probe_existing_aether(port: int) -> bool:
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/health", timeout=0.6) as resp:
            if resp.status == 200:
                payload = json.loads(resp.read().decode("utf-8"))
                return payload.get("name") == "AETHER"
    except Exception:
        return False
    return False


def _find_free_port(start: int = 8785, end: int = 8799) -> int:
    for port in range(start, end + 1):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
            sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            try:
                sock.bind(("127.0.0.1", port))
                return port
            except OSError:
                continue
    raise RuntimeError(f"No free localhost port available in range {start}-{end}.")


def _wait_for_health(port: int, timeout_sec: float = 18.0) -> dict | None:
    deadline = time.monotonic() + timeout_sec
    url = f"http://127.0.0.1:{port}/api/health"
    while time.monotonic() < deadline:
        try:
            with urllib.request.urlopen(url, timeout=0.8) as resp:
                if resp.status == 200:
                    return json.loads(resp.read().decode("utf-8"))
        except Exception:
            time.sleep(0.15)
    return None


def _start_embedded_server(port: int):
    import uvicorn
    from app.main import app as fastapi_app

    config = uvicorn.Config(
        fastapi_app,
        host="127.0.0.1",
        port=port,
        log_config=None,
        access_log=False,
    )
    server = uvicorn.Server(config)
    # Disable signal handler installation inside background worker thread
    server.install_signal_handlers = lambda: None  # type: ignore[method-assign]

    thread = threading.Thread(target=server.run, name="aether-uvicorn", daemon=True)
    thread.start()
    return server, thread


def _run_headless_smoke(port: int, smoke_out: str | None) -> int:
    """Self-verify frozen/standalone AETHER server boots cleanly and serves API + compiled SPA."""
    server, thread = _start_embedded_server(port)
    result: dict = {"ok": False, "port": port, "frozen": bool(getattr(sys, "frozen", False))}
    try:
        health = _wait_for_health(port, timeout_sec=20.0)
        if not health or health.get("name") != "AETHER":
            result["error"] = "Timed out waiting for /api/health"
            return 2

        with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/launcher/preflight", timeout=5.0) as pf_resp:
            preflight = json.loads(pf_resp.read().decode("utf-8"))

        with urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=5.0) as root_resp:
            root_html = root_resp.read().decode("utf-8", errors="replace")
            root_status = root_resp.status

        spa_has_root = '<div id="root">' in root_html
        result.update(
            {
                "ok": bool(root_status == 200 and spa_has_root and preflight.get("api_doc_ready")),
                "health_name": health.get("name"),
                "codex_count": health.get("codex_count"),
                "root_status": root_status,
                "spa_has_root": spa_has_root,
                "spa_dist_ready": preflight.get("spa_dist_ready"),
                "api_doc_ready": preflight.get("api_doc_ready"),
                "is_frozen_exe": preflight.get("is_frozen_exe"),
                "data_dir": preflight.get("data_dir"),
                "exe_path": preflight.get("exe_path"),
            }
        )
        return 0 if result["ok"] else 3
    except Exception as exc:
        result["error"] = f"{exc.__class__.__name__}: {exc}"
        return 4
    finally:
        server.should_exit = True
        thread.join(timeout=5.0)
        encoded = json.dumps(result, indent=2)
        if smoke_out:
            Path(smoke_out).write_text(encoded, encoding="utf-8")
        if sys.stdout is not None:
            try:
                print(encoded, flush=True)
            except Exception:
                pass


def _open_browser_app_fallback(url: str) -> None:
    """Fallback if Edge WebView2 fails to initialize: launch Edge/Chrome in chromeless --app window."""
    candidates = [
        shutil.which("msedge"),
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        shutil.which("chrome"),
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    ]
    for exe in candidates:
        if exe and Path(exe).is_file():
            proc = subprocess.Popen([exe, f"--app={url}", "--window-size=1280,840"])
            proc.wait()
            return
    webbrowser.open(url)
    # Keep backend alive if opened in regular browser tab until user interrupts
    while True:
        time.sleep(2.0)


def main() -> int:
    parser = argparse.ArgumentParser(description="AETHER Star Citizen AI Co-Pilot Desktop Launcher")
    parser.add_argument("--headless-smoke", action="store_true", help="Run automated standalone smoke test and exit.")
    parser.add_argument("--smoke-out", type=str, default=None, help="Optional path to write JSON smoke-test report.")
    parser.add_argument("--port", type=int, default=None, help="Optional fixed localhost port (default auto 8785..8799).")
    args = parser.parse_args()

    _ensure_paths_and_stdio(headless=args.headless_smoke)
    _set_windows_app_id()

    if args.headless_smoke:
        port = args.port or _find_free_port(8790, 8799)
        return _run_headless_smoke(port, args.smoke_out)

    # Interactive Desktop Launch: always start our own self-contained embedded backend on the first free port
    # (8785..8799) so a packaged .exe never splits data/lifecycle with an unrelated dev server!
    port = args.port or _find_free_port(8785, 8799)
    server, thread = _start_embedded_server(port)
    health = _wait_for_health(port, timeout_sec=18.0)
    if not health:
        server.should_exit = True
        return 1

    url = f"http://127.0.0.1:{port}/"
    try:
        import webview

        webview.create_window(
            title="AETHER — Star Citizen AI Co-Pilot",
            url=url,
            width=1280,
            height=840,
            min_size=(960, 680),
            background_color="#010507",
            confirm_close=False,
        )
        webview.start(gui="edgechromium", private_mode=False)
    except Exception:
        _open_browser_app_fallback(url)
    finally:
        if server is not None:
            server.should_exit = True
        if thread is not None:
            thread.join(timeout=4.0)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
