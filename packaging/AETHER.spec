# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller build specification for standalone Windows desktop AETHER.exe."""

from pathlib import Path
from PyInstaller.utils.hooks import collect_data_files, collect_dynamic_libs, collect_submodules

SPEC_DIR = Path(SPECPATH).resolve()
REPO_ROOT = SPEC_DIR.parent
BACKEND_DIR = REPO_ROOT / "backend"
FRONTEND_DIST = REPO_ROOT / "frontend" / "dist"
API_DOC = REPO_ROOT / "docs" / "STAR_CITIZEN_AND_AETHER_API.md"
ICON_PATH = SPEC_DIR / "aether.ico"

datas = [
    (str(FRONTEND_DIST), "frontend_dist"),
    (str(API_DOC), "docs"),
    (str(ICON_PATH), "packaging"),
]
datas += collect_data_files("webview")
datas += collect_data_files("clr_loader")

binaries = []
binaries += collect_dynamic_libs("webview")
binaries += collect_dynamic_libs("clr_loader")

hiddenimports = [
    "uvicorn.logging",
    "uvicorn.loops",
    "uvicorn.loops.auto",
    "uvicorn.protocols",
    "uvicorn.protocols.http",
    "uvicorn.protocols.http.auto",
    "uvicorn.protocols.http.h11_impl",
    "uvicorn.protocols.websockets",
    "uvicorn.protocols.websockets.auto",
    "uvicorn.protocols.websockets.websockets_impl",
    "uvicorn.lifespan",
    "uvicorn.lifespan.on",
    "uvicorn.lifespan.off",
    "websockets",
    "websockets.legacy",
    "websockets.legacy.server",
    "websockets.legacy.client",
    "multipart",
    "python_multipart",
    "cryptography.hazmat.primitives.ciphers.aead",
    "webview",
    "webview.platforms.edgechromium",
    "webview.platforms.winforms",
    "clr_loader",
    "pythonnet",
    "winreg",
    "sqlite3",
]
hiddenimports += collect_submodules("app")
hiddenimports += collect_submodules("webview")

a = Analysis(
    [str(SPEC_DIR / "aether_desktop.py")],
    pathex=[str(REPO_ROOT), str(BACKEND_DIR)],
    binaries=binaries,
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=["tkinter", "matplotlib", "pytest", "_pytest"],
    noarchive=False,
    optimize=0,
)

pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,
    [],
    name="AETHER",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    upx_exclude=[],
    runtime_tmpdir=None,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=str(ICON_PATH),
)
