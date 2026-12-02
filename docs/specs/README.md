# AETHER Architecture Specifications Index (`v0.10.0`)

This directory stores the formal engineering specification sheets for AETHER's native Windows hardware, audio, GPU vision, peer-to-peer networking, and release-verification subsystems in `backend-rs/` and `frontend/`.

## Cross-Cutting Invariants (Mandatory Across All Specs)
1. **100% Easy Anti-Cheat (EAC) Safe:** Zero `OpenProcess`, zero `ReadProcessMemory` / `WriteProcessMemory`, zero DirectX/Vulkan DLL injection into `StarCitizen.exe`. Process identification uses `CreateToolhelp32Snapshot` only.
2. **Zero External Toolchain / Static-CRT Binary:** All Rust components compile cleanly offline against cached MSVC targets with `+crt-static` (`0` `VCRUNTIME`/`UCRT` DLL runtime imports).
3. **Loopback Security & Explicit Opt-In:** Local HTTP/WebSocket control endpoints enforce `Host`, port-scoped `Origin`, and `Sec-Fetch-Site` guards. Screen capture, outbound STUN UDP, and binary update staging require explicit user action or opt-in flags.
4. **Honest Boundaries:** Where an upstream build constraint makes a pure embedded C++ library impractical (e.g., bundling `whisper.cpp` GGML models inside the single `~16 MB` `.exe` or traversing symmetric CGNAT across the public internet without a relay), the spec explicitly separates what is **Built & Verified Today** from **Deferred / Pluggable** boundaries.

## Specification Sheets

| ID | Title | Primary Modules | Status Target |
| :--- | :--- | :--- | :--- |
| [SPEC-001](./SPEC-001-system-tray-and-overlay.md) | Win32 System Tray & Click-Through Transparent HUD Overlay | `backend-rs/src/desktop.rs`, `backend-rs/src/main.rs` | System Tray + Minimize-to-Tray + Overlay `VERIFIED` |
| [SPEC-002](./SPEC-002-local-audio-wasapi-dsp.md) | Native WASAPI Auto-Ducking, Cockpit Intercom Radio DSP & WASAPI Mic Engine | `backend-rs/src/voice/audio_engine.rs`, `frontend/src/App.tsx` | Ducking, Radio DSP, WASAPI Mic + Energy/ZCR VAD `VERIFIED` (`whisper-rs` deferred — pluggable HTTP loopback) |
| [SPEC-003](./SPEC-003-eac-safe-gpu-screen-vision.md) | EAC-Safe DXGI GPU Frame Capture, Offline WinRT OCR & Deterministic Scanners | `backend-rs/src/telemetry/vision.rs`, `backend-rs/src/llm/router.rs` | Live DXGI + WinRT OCR + Mining/TDD Parsers `VERIFIED` |
| [SPEC-004](./SPEC-004-p2p-encrypted-squad-mesh.md) | Zero-Server Direct UDP P2P Encrypted Squad Mesh & RFC 5389 STUN Discovery | `backend-rs/src/network/p2p_mesh.rs`, `backend-rs/src/network/lobby.rs` | AES-256-GCM UDP Mesh + STUN Codec `VERIFIED` (`WebSocket` relay fallback for symmetric CGNAT) |
| [SPEC-005](./SPEC-005-verified-auto-updater.md) | SemVer Release Checker & SHA-256 Verified Staging Auto-Updater | `backend-rs/src/updater.rs`, `frontend/src/components/InspectorPanel.tsx` | GitHub HTTPS Policy, SemVer, Constant-Time SHA-256 Staging `VERIFIED` |
