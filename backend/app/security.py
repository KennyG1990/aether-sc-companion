"""AETHER Security Primitives: Windows DPAPI Secret Encryption, Localhost Origin/SSRF Guards & Spend Rate Limiter."""

from __future__ import annotations

import base64
from collections import deque
import ctypes
from ctypes import wintypes
import secrets
import sys
import time
from urllib.parse import urlparse


ALLOWED_LOCAL_ORIGINS: frozenset[str] = frozenset(
    {
        "http://localhost:5173",
        "http://127.0.0.1:5173",
        *(f"http://localhost:{p}" for p in range(8785, 8800)),
        *(f"http://127.0.0.1:{p}" for p in range(8785, 8800)),
    }
)

MAX_AUDIO_UPLOAD_BYTES: int = 10 * 1024 * 1024  # 10 MB ceiling on STT uploads
BOOT_SESSION_TOKEN: str = secrets.token_urlsafe(24)

_DPAPI_PREFIX = "dpapi:"
_CRYPTPROTECT_UI_FORBIDDEN = 0x01


class _DATA_BLOB(ctypes.Structure):
    _fields_ = [
        ("cbData", wintypes.DWORD),
        ("pbData", ctypes.POINTER(ctypes.c_char)),
    ]


def dpapi_encrypt_secret(plaintext: str) -> str:
    """Encrypt an API key or OAuth token using Windows DPAPI bound to the current OS user login.

    Transparently idempotent if already `dpapi:`-prefixed. Falls back cleanly on non-Windows test hosts.
    """
    if not plaintext:
        return ""
    if plaintext.startswith(_DPAPI_PREFIX):
        return plaintext
    if sys.platform != "win32":
        return plaintext

    raw = plaintext.encode("utf-8")
    buf = ctypes.create_string_buffer(raw, len(raw))
    in_blob = _DATA_BLOB(len(raw), ctypes.cast(buf, ctypes.POINTER(ctypes.c_char)))
    out_blob = _DATA_BLOB()

    crypt32 = ctypes.windll.crypt32
    kernel32 = ctypes.windll.kernel32
    crypt32.CryptProtectData.argtypes = [
        ctypes.POINTER(_DATA_BLOB),
        wintypes.LPCWSTR,
        ctypes.POINTER(_DATA_BLOB),
        ctypes.c_void_p,
        ctypes.c_void_p,
        wintypes.DWORD,
        ctypes.POINTER(_DATA_BLOB),
    ]
    crypt32.CryptProtectData.restype = wintypes.BOOL
    kernel32.LocalFree.argtypes = [ctypes.c_void_p]
    kernel32.LocalFree.restype = ctypes.c_void_p

    ok = crypt32.CryptProtectData(
        ctypes.byref(in_blob),
        "AETHER Secret",
        None,
        None,
        None,
        _CRYPTPROTECT_UI_FORBIDDEN,
        ctypes.byref(out_blob),
    )
    if not ok or not out_blob.pbData:
        return plaintext
    try:
        cipher_bytes = ctypes.string_at(out_blob.pbData, out_blob.cbData)
        return _DPAPI_PREFIX + base64.b64encode(cipher_bytes).decode("ascii")
    finally:
        kernel32.LocalFree(ctypes.cast(out_blob.pbData, ctypes.c_void_p))


def dpapi_decrypt_secret(stored: str) -> str:
    """Decrypt a `dpapi:`-prefixed secret from disk, or pass through legacy plaintext transparently."""
    if not stored:
        return ""
    if not stored.startswith(_DPAPI_PREFIX):
        return stored
    if sys.platform != "win32":
        return ""

    try:
        cipher_bytes = base64.b64decode(stored[len(_DPAPI_PREFIX) :])
    except Exception:
        return ""

    buf = ctypes.create_string_buffer(cipher_bytes, len(cipher_bytes))
    in_blob = _DATA_BLOB(len(cipher_bytes), ctypes.cast(buf, ctypes.POINTER(ctypes.c_char)))
    out_blob = _DATA_BLOB()

    crypt32 = ctypes.windll.crypt32
    kernel32 = ctypes.windll.kernel32
    crypt32.CryptUnprotectData.argtypes = [
        ctypes.POINTER(_DATA_BLOB),
        ctypes.c_void_p,
        ctypes.POINTER(_DATA_BLOB),
        ctypes.c_void_p,
        ctypes.c_void_p,
        wintypes.DWORD,
        ctypes.POINTER(_DATA_BLOB),
    ]
    crypt32.CryptUnprotectData.restype = wintypes.BOOL
    kernel32.LocalFree.argtypes = [ctypes.c_void_p]
    kernel32.LocalFree.restype = ctypes.c_void_p

    ok = crypt32.CryptUnprotectData(
        ctypes.byref(in_blob),
        None,
        None,
        None,
        None,
        _CRYPTPROTECT_UI_FORBIDDEN,
        ctypes.byref(out_blob),
    )
    if not ok or not out_blob.pbData:
        return ""
    try:
        plain_bytes = ctypes.string_at(out_blob.pbData, out_blob.cbData)
        return plain_bytes.decode("utf-8")
    finally:
        kernel32.LocalFree(ctypes.cast(out_blob.pbData, ctypes.c_void_p))


def is_loopback_endpoint(url_or_target: str) -> bool:
    """Strictly allow only loopback hosts (127.0.0.1 / localhost / ::1) to block SSRF & key exfiltration."""
    val = (url_or_target or "").strip()
    if not val:
        return False
    if "://" not in val:
        val = f"http://{val}"
    try:
        parsed = urlparse(val)
    except Exception:
        return False
    if parsed.scheme not in {"http", "https", "ws", "wss"}:
        return False
    host = (parsed.hostname or "").lower()
    return host in {"127.0.0.1", "localhost", "::1"} and (parsed.port is None or 1 <= parsed.port <= 65535)


def is_valid_relay_url(url: str) -> bool:
    """Validate squad lobby relay URLs (ws:// or wss:// only; block cloud metadata IPs)."""
    val = (url or "").strip()
    if not val:
        return False
    if val.startswith("http://"):
        val = "ws://" + val[7:]
    elif val.startswith("https://"):
        val = "wss://" + val[8:]
    try:
        parsed = urlparse(val)
    except Exception:
        return False
    if parsed.scheme not in {"ws", "wss"}:
        return False
    host = (parsed.hostname or "").lower()
    if not host or host in {"169.254.169.254", "metadata.google.internal", "0.0.0.0"}:
        return False
    return True


def is_allowed_browser_origin(origin: str | None) -> bool:
    """Block cross-site browser CSRF attacks against localhost while allowing non-browser CLI/local clients."""
    if not origin:
        return True
    clean = origin.strip().rstrip("/").lower()
    return clean in ALLOWED_LOCAL_ORIGINS


class SlidingWindowRateLimiter:
    """Simple deterministic sliding-window rate limiter to protect paid LLM/TTS APIs from runaway loops."""

    def __init__(self, max_calls: int = 45, window_sec: float = 60.0) -> None:
        self.max_calls = max_calls
        self.window_sec = window_sec
        self._buckets: dict[str, deque[float]] = {}

    def allow(self, bucket: str = "default") -> bool:
        now = time.monotonic()
        q = self._buckets.setdefault(bucket, deque())
        cutoff = now - self.window_sec
        while q and q[0] <= cutoff:
            q.popleft()
        if len(q) >= self.max_calls:
            return False
        q.append(now)
        return True
