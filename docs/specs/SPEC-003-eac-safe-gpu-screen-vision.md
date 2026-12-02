# SPEC-003: EAC-Safe DXGI GPU Screen Vision & Offline WinRT OCR

- **Component:** Screen Vision & Scanners (`backend-rs/src/telemetry/vision.rs`, `backend-rs/src/llm/router.rs`, `backend-rs/src/main.rs`)
- **Problem Statement:** Pilots have to manually read 4–5 numbers off Prospector/MOLE mining HUDs (`Mass`, `Resistance`, `Instability`, `Ore %`) or commodity terminals into AETHER before CIG's gRPC schema exposes them natively.

## 1. Zero-Hook Architecture
1. **DXGI Desktop Duplication (`list_monitors`, `capture_dxgi_frame`):** Uses standard Windows OS APIs (`CreateDXGIFactory1` -> `IDXGIAdapter1` -> `IDXGIOutput1::DuplicateOutput` -> `D3D11_USAGE_STAGING` copy) identical to OBS Studio—**zero** DirectX DLL hooking and **zero** `StarCitizen.exe` memory reads.
2. **Offline Windows WinRT OCR (`ocr_bgra_frame`):** Converts captured BGRA pixels into `Windows.Graphics.Imaging.SoftwareBitmap` via `DataWriter` + `OcrEngine::TryCreateFromUserProfileLanguages()` + `.join()`, running 100% locally offline without sending screenshots to external APIs.
3. **Deterministic Parsers (No Hallucinated Fabrication):**
   - `parse_mining_scanner_ocr(text, ship_type)`: Matches ore names, `Mass` (`t` / `kg`), `Resistance` (`%`), and `Instability`, then delegates to `crate::telemetry::tactical::analyze_mining_rock(...)` for Prospector vs. MOLE vs. Sabir gadget verdicts. Returns `matched: false` on non-mining frames.
   - `parse_tdd_terminal_ocr(text)`: Extracts terminal location header and commodity rows (`BUY` / `SELL`, bounded `1..=500_000 aUEC`) ready for review or opt-in log recording. Returns `matched: false` on non-terminal frames.

## 2. Privacy & Opt-In Contract
- **No Continuous Recording:** Single-frame on-demand capture only (`AcquireNextFrame` -> `ReleaseFrame` immediately, raw pixel buffer dropped after OCR).
- **Config Keys (`AetherConfig`):** `vision_enabled: bool` (default `false`), `vision_monitor_index: u32` (default `0`).
- **Endpoints:**
  - `GET /api/vision/monitors` -> enumerates connected displays (`index`, `device_name`, `width`, `height`, `left`, `top`, `primary`).
  - `POST /api/vision/scan` -> rate-limited; requires `vision_enabled == true` or explicit UI `force: true` click. Body: `{mode: "raw" | "mining" | "terminal", monitor_index?: u32, ship_type?: string, force?: bool}`.
- **LLM Tool (`scan_cockpit_screen`):** Enabled when `vision_enabled == true` so asking *"Can I crack this rock?"* captures one frame, runs offline OCR + deterministic rock/terminal analysis, and answers from structured sensor readings.

## 3. Verification Requirements
1. Unit & integration test (`test_v010_vision_parsers_negative_guard_and_live_dxgi_ocr`) testing real DXGI multi-monitor enumeration, live host DXGI frame capture + WinRT OCR round-trip, synthetic high-res mining HUD & TDD terminal parsing, and clean `matched: false` rejection on random non-game text.
2. Live `:8786` API test verifying `/api/vision/monitors` and `POST /api/vision/scan` capture timings and structured response.
