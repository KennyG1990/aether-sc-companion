# SPEC-002: Native WASAPI Auto-Ducking, Cockpit Intercom Radio DSP & WASAPI Mic Engine

- **Component:** Native Audio Subsystem (`backend-rs/src/voice/audio_engine.rs`, `frontend/src/App.tsx`, `frontend/src/components/InspectorPanel.tsx`)
- **Problem Statement:** During active Star Citizen combat or Spotify playback, AETHER's voice replies compete with game audio, lack cockpit-comms radio texture, and rely purely on browser WebView2 mic plumbing with no native Windows WASAPI inspection.

## 1. Scope & Honest Boundaries
- **In Scope (Built Now):**
  1. **WASAPI Per-Process Auto-Ducking (`AudioDucker`):** Uses `windows 0.62` COM (`MMDeviceEnumerator` -> `IAudioSessionManager2` -> `IAudioSessionControl2::GetProcessId()` -> `ISimpleAudioVolume`) + `CreateToolhelp32Snapshot` PID-to-exe-name mapping to duck target processes (`["StarCitizen.exe", "Spotify.exe"]` by default) to `auto_duck_level_pct` (`10..=85`, default `40%`), restoring exact prior volumes on completion, watchdog timeout (`<= 30s`), or `Drop`.
  2. **Cockpit Intercom Radio DSP (`frontend/src/App.tsx`):** Optional real-time Web Audio graph (`highpass(300 Hz) -> peaking(1650 Hz, +5 dB) -> lowpass(3400 Hz) -> soft-clip WaveShaper`) plus subtle squelch chirp and VOIP-active duck/pause gating.
  3. **Native WASAPI Mic Engine (`WasapiMicEngine`):** Enumerates active `eCapture` endpoints, captures short shared-mode PCM buffers via `IAudioClient` / `IAudioCaptureClient`, computes RMS dBFS, peak amplitude, and Zero-Crossing Rate (ZCR) speech VAD, and writes clean 16-bit mono PCM WAV via `encode_pcm16_wav` ready for pluggable loopback STT (`whisper-server` / Player2 Whisper).
- **Explicitly Deferred (Transparent Boundary):** Embedded in-process `whisper-rs` C++ compilation is omitted from the `~16 MB` static-CRT `.exe` because offline builds lack `cmake`/`clang` and bundled GGML weights add `75–150 MB`.

## 2. API & Settings Contract
- **Config Keys (`AetherConfig`):** `auto_duck_enabled: bool`, `auto_duck_level_pct: u8`, `duck_target_processes: Vec<String>`, `radio_dsp_enabled: bool`.
- **Endpoints:**
  - `GET /api/audio/status` -> `{wasapi_supported, ducking_active, active_session_count, target_sessions, capture_devices, default_capture_device}`
  - `POST /api/audio/duck` -> `{active: bool, level_pct?: u8}` -> engages/restores WASAPI ducking deterministically (`target_sessions` returns matched session details; graceful no-op if no target audio session is currently playing)
  - `POST /api/audio/mic/probe` -> `{duration_ms?: u64}` -> performs `100..=1500 ms` WASAPI mic capture and returns `{ok, device_name, sample_rate, channels, frame_count, rms_db, peak, zero_crossing_rate, speech_detected, wav_bytes}`

## 3. Safety & Watchdog Invariants
- Never calls `OpenProcess` on any process; PID resolution strictly uses `CreateToolhelp32Snapshot`.
- Saved pre-duck volume scalars (`HashMap<u32, f32>`) are automatically restored within at most `30s` by a watchdog timer even if the UI client disconnects mid-utterance.

## 4. Verification Requirements
1. Unit test (`test_v010_audio_wasapi_ducker_and_wav_vad`) validating WAV RIFF headers (`encode_pcm16_wav`), synthetic speech vs. silence RMS/ZCR VAD detection, and real host COM initialization + session/endpoint enumeration (`AudioDucker::status_snapshot`, `duck`/`restore`).
2. Live `:8786` endpoint test hitting `/api/audio/status`, `/api/audio/duck`, and `/api/audio/mic/probe`.
