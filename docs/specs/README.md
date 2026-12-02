# AETHER Architecture Specifications Index (`v0.10.0`)

This directory stores the formal engineering specification sheets for AETHER's native Windows hardware, audio, GPU vision, peer-to-peer networking, and release-verification subsystems in `backend-rs/` and `frontend/`.

## Cross-Cutting Invariants (Mandatory Across All Specs)
1. **100% Easy Anti-Cheat (EAC) Safe:** Zero `OpenProcess`, zero `ReadProcessMemory` / `WriteProcessMemory`, zero DirectX/Vulkan DLL injection into `StarCitizen.exe`. Process identification uses `CreateToolhelp32Snapshot` only.
2. **Zero External Toolchain / Static-CRT Binary:** All Rust components compile cleanly offline against cached MSVC targets with `+crt-static` (`0` `VCRUNTIME`/`UCRT` DLL runtime imports).
3. **Loopback Security & Explicit Opt-In:** Local HTTP/WebSocket control endpoints enforce `Host`, port-scoped `Origin`, and `Sec-Fetch-Site` guards. Screen capture, outbound STUN UDP, and binary update staging require explicit user action or opt-in flags.
4. **Honest Boundaries:** Where an upstream build constraint makes a pure embedded C++ library impractical (e.g., bundling `whisper.cpp` GGML models inside the single `~16 MB` `.exe` or traversing symmetric CGNAT across the public internet without a relay), the spec explicitly separates what is **Built & Verified Today** from **Deferred / Pluggable** boundaries.

## Specification Sheets

| ID | Title | Primary Modules | Verification Status |
| :--- | :--- | :--- | :--- |
| [SPEC-001](./SPEC-001-system-tray-and-overlay.md) | Win32 System Tray & Click-Through Transparent HUD Overlay | `backend-rs/src/desktop.rs`, `backend-rs/src/main.rs` | State machine, `CreateDIBSection` orb `HICON`, `TaskbarCreated` recovery, `/api/desktop/tray`, & Config UI `VERIFIED`; live Explorer shell click requires interactive GUI launch (`PARTIAL`) |
| [SPEC-002](./SPEC-002-local-audio-wasapi-dsp.md) | Native WASAPI Auto-Ducking, Cockpit Intercom Radio DSP & WASAPI Mic Engine | `backend-rs/src/voice/audio_engine.rs`, `frontend/src/App.tsx`, `backend-rs/src/main.rs` | Smooth 6-step duck/restore + self-PID exclusion, live `WASAPI Capture #1` WAV/VAD, `/api/audio/mic/transcribe` silence gate, `hosas_ptt_held`, & Web Audio DSP `VERIFIED` (`whisper-rs` deferred — pluggable HTTP loopback) |
| [SPEC-003](./SPEC-003-eac-safe-gpu-screen-vision.md) | EAC-Safe DXGI GPU Frame Capture, Offline WinRT OCR & Deterministic Scanners | `backend-rs/src/telemetry/vision.rs`, `backend-rs/src/llm/router.rs` | DXGI 3-monitor enum, `403` opt-in guard, ultrawide box downscaler, OCR tag sanitizer, WinRT `OcrEngine` pixel test, & TDD->SQLite economy auto-feed `VERIFIED`; live `DuplicateOutput` returns `0x80070005` in isolated sandbox desktop (`PARTIAL`) |
| [SPEC-004](./SPEC-004-p2p-encrypted-squad-mesh.md) | Zero-Server Direct UDP P2P Encrypted Squad Mesh & RFC 5389 STUN Discovery | `backend-rs/src/network/p2p_mesh.rs`, `backend-rs/src/network/lobby.rs` | Cached HKDF AEAD key, lock-free decrypt + 120 pkt/s flood cap, multicast/port-0/broadcast SSRF guard, stale peer eviction, live 2-process `:8786 <-> :8787` exchange & crew-split sync `VERIFIED` (WAN CGNAT traversal requires external NAT peers — WebSocket relay fallback kept, `PARTIAL`) |
| [SPEC-005](./SPEC-005-verified-auto-updater.md) | SemVer Release Checker & SHA-256 Verified Staging Auto-Updater | `backend-rs/src/updater.rs`, `frontend/src/components/InspectorPanel.tsx` | Open-redirect SSRF `Policy::none()`, streaming payload size caps, PE `MZ` header check, `.part` SHA-256 verify-before-promote, & HTTP `400` rejection `VERIFIED` (live `api.github.com` check subject to host proxy TLS in sandbox, `PARTIAL`) |
