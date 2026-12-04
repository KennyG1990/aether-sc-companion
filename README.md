<div align="center">

# AETHER // Star Citizen AI Co-Pilot & 3D Holographic C2 Deck

**Autonomous Executive Telemetry & Holographic Engagement Relay**

### *Your ship has a hull. Give it a mind.*

[![Latest Release v0.9.5](https://img.shields.io/badge/release-v0.9.5-00f0ff?style=for-the-badge&logo=github)](https://github.com/KennyG1990/aether-sc-companion/releases/tag/v0.9.5)
[![Live Hype Deck](https://img.shields.io/badge/Hype_Deck-Live_Site-16f2b3?style=for-the-badge&logo=googlechrome&logoColor=white)](https://kennyg1990.github.io/aether-sc-companion/)
[![Single EXE 16.4 MB](https://img.shields.io/badge/Windows_EXE-16.4_MB_Static_Rust-00f0ff?style=for-the-badge&logo=rust)](https://github.com/KennyG1990/aether-sc-companion/releases/latest/download/AETHER.exe)
[![EAC Safe Zero Memory Reads](https://img.shields.io/badge/EAC_Safety-Zero_Memory_Hooks-16f2b3?style=for-the-badge&logo=shield)](https://github.com/KennyG1990/aether-sc-companion#100-easy-anti-cheat-eac-safe--hardened-security)
[![License GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-ffb020?style=for-the-badge)](./LICENSE)

**[Launch the Interactive Hype Deck](https://kennyg1990.github.io/aether-sc-companion/)** · **[Download `AETHER.exe` (v0.9.5)](https://github.com/KennyG1990/aether-sc-companion/releases/latest/download/AETHER.exe)** · **[Release Notes](https://github.com/KennyG1990/aether-sc-companion/releases/tag/v0.9.5)** · **[Browse Capabilities](#wait-it-does-what--9-things-nobody-expects)** · **[Quick Start](#60-second-quick-start-windows-1011)**

<br/>

<img src="./docs/assets/aether-holodeck-stanton.png" alt="AETHER 3D Holographic C2 Deck tracking Stanton System and allied squad telemetry" width="900"/>

*Live 3D Stanton / Pyro / Nyx Command & Control Holodeck tracking allied squad telemetry, shields, fuel, and system vectors over AES-256-GCM encrypted lobbies.*

</div>

---

## Stop Playing Star Citizen Through Nine Alt-Tabbed Browser Windows

Every serious Star Citizen session looks the same: **Erkul** in one tab for hardpoint math, **UEX** in another for commodity spreads, a **Klescher timer** on your phone, a **spreadsheet** for Mo.Trader crew payouts, **Discord** shouting contradictory callouts, and an `actionmaps.xml` file you haven't opened since 3.22.

Meanwhile, your actual cockpit feels mute.

**AETHER** packs all of that into a **single `16.4 MB` native Rust + WebView2 desktop companion** (zero Python install, zero Node runtime, zero VC++ Redistributable DLLs) designed for your second monitor—an AI bridge officer, persistent SQLite memory bank, and 3D holographic deck built specifically for Star Citizen.

---

## Inside the Deck (Real `1280×800` Captures)

| 3D Atomic AI Core & Voice Bridge | 3D Hardpoint Shipyard & Orbit Shopping List |
| :---: | :---: |
| <img src="./docs/assets/aether-core-orb.png" alt="AETHER 3D audio-reactive dissolved particle neural core" width="430"/> | <img src="./docs/assets/aether-shipyard-cutlass.png" alt="Cutlass Black 3D wireframe shipyard with hardpoints and Orison reminder toast" width="430"/> |
| *Audio-reactive Three.js particle core shifting with alert state, TTS speech, and "Hey Aether" wake-word cadence.* | *Exact `=S#` hardpoint envelopes, buyable-first upgrade scoring, shopping list, and spoken planet-arrival reminders.* |

| Encrypted 3D Fleet Holodeck | Tactical Ops, Fixer Contracts & Crew Accounting |
| :---: | :---: |
| <img src="./docs/assets/aether-holodeck-stanton.png" alt="3D Stanton System fleet holodeck with allied ship status cards" width="430"/> | <img src="./docs/assets/aether-tactical-ops.png" alt="Tactical & Log drawer showing Voice Macros, AI Fixer Contracts, KOS Radar, and Mo.Trader 0.5% Payout Splitter" width="430"/> |
| *Interactive Stanton / Pyro / Nyx orbital map syncing encrypted squad ships, shields, fuel, and Quantum destinations.* | *Chained cockpit voice macros, Game.log-driven Fixer contracts, stowaway/KOS radar, and `0.5%` Mo.Trader crew math.* |

| Live CIG API Monitor (`StarCitizen.exe` + `Game.log`) | Embedded CIG `proto3` Schema Extractor |
| :---: | :---: |
| <img src="./docs/assets/aether-cig-api-monitor.png" alt="CIG and Star Citizen API Monitor tracking embedded StarCitizen.exe gRPC protos, Game.log build, Wiki v2, and UEX 2.0" width="430"/> | <img src="./docs/assets/aether-cig-proto-extractor.png" alt="Extracted CIG proto3 definition viewer decoded from StarCitizen.exe" width="430"/> |
| *Passive disk-only scanner tracking embedded `StarCitizen.exe` descriptors (`132 sc/*.proto`), `Game.log` build shifts, and upstream schemas.* | *Live reconstructed `proto3` messages (`sc/external/common/types/v1/gameversion.proto`, `GameTelemetryService`) decoded straight from your local build.* |

| Hardpoint Upgrade Inspector & Stat Deltas | Encrypted P2P Mesh, WASAPI Mic & Cockpit Actions |
| :---: | :---: |
| <img src="./docs/assets/aether-shipyard-hardpoints.png" alt="Cutlass Black Quantum Drive hardpoint upgrade dropdown comparing XL-1, Hemera, and Khaos" width="430"/> | <img src="./docs/assets/aether-systems-deck.png" alt="Manual safety-gated cockpit triggers, AES-256-GCM Squad Lobby, and Direct UDP P2P Mesh with WASAPI mic probe" width="430"/> |
| *Click any 3D hardpoint node to inspect exact `=S#` component upgrades (`XL-1` / `Hemera` / `Khaos`), stat deltas, and station pricing.* | *Safety-gated cockpit triggers, `AES-256-GCM` squad lobbies, direct UDP P2P mesh (`AETHER-P2P:`), and native Windows WASAPI microphone probing.* |

---

## Who It's Built For

| Pilot Profile | The Headache Today | How AETHER Solves It |
| :--- | :--- | :--- |
| **Solo Cargo Haulers & Miners** | Alt-tabbing to stale trade tables, forgetting where an S2 shield is sold, losing runs to 30k disconnects vs. real deaths | Spoken terminal **eyewitness price overrides**, multi-leg UEX route plans, **planet-arrival shopping reminders**, and live **30k vs. hull-kill separation** |
| **PvP Aces, Pirates & Bounty Hunters** | Blind-sided by boarding channel stowaways, losing track of repeat pad-rammers, sluggish multi-key defensive macros | Instant **`Game.log` boarding radar**, persistent **KOS grudge dossier**, Quantanium/parole timers, and single-phrase **foreground-gated voice macros** |
| **Org & Squad Commanders** | *"Wait, where did Vanguard-2 jump?"* and messy post-op crew split math in global chat | **Zero-knowledge `AES-256-GCM` squad lobbies** rendering teammates' live status on your 3D Holodeck + automatic **principal-first `0.5%` Mo.Trader splits** |
| **HOSAS Sim-Pit & Immersion Builders** | Unbound flight controls buried in `actionmaps.xml`, robotic canned TTS packs, silent multi-monitor rigs | Native Win32 HID **VKB/Virpil stick capture**, live **`actionmaps.xml` keybind doctor**, expressive ElevenLabs/Player2 voice + mood-reactive 3D orb |

---

## "Wait... It Does *WHAT*?" — 9 Things Nobody Expects

Most game companions read tooltips or recite static wiki paragraphs. AETHER was engineered with deterministic game forensics and strict anti-hallucination engines for the weird realities of playing Star Citizen:

### 1. The Bugged-Server Dungeon Master (*AI Fixer Sandbox Contracts*)
> *CIG bunker elevator missing? Cargo terminal spinning forever? Make your own mission.*
Spin up emergent multi-stage contracts (**Operation Black-Ice Blockade Run**, **Operation Nine-Tails Sweep**, **Operation Blind-Vector Dead Reckoning**, **Operation Glaciem Deep-Core Claim**, **Operation Terminus Iron-Run**) matched to your system. As you fly, AETHER watches real `Game.log` location transitions (`Grim HEX -> Pyro Gateway -> Bloom`) and **advances contract stages automatically** when your ship arrives.

### 2. The Ground-Truth Lie Detector & Flip-Flop Catcher
> *"We're in an Idris over Bloom!"* — No, you're sitting in a Cutlass Black at Orison, and AETHER won't play along.
Every conversational turn passes through a deterministic **Ground-Truth Lie & Flip-Flop Detector** comparing what you claim against live ship/zone telemetry and prior preferences—preventing LLM yes-man sycophancy when testing scenarios or bluffing on comms.

### 3. Live Eyewitness Commodity Price Overrides
> *Because crowd-sourced trade websites go stale 20 minutes after a patch hotfix.*
See Brass, Medical Supplies, or Beryl trading for a different price on an actual TDD kiosk? Just tell AETHER (`"ARC-L4 Medical Supplies buying at 5500"`). Your **pilot eyewitness price** is persisted in SQLite with higher authority than crowd estimates and **survives future UEX resyncs**.

### 4. Ship Stowaway Wiretap & Persistent KOS Grudge Dossier
> *Know someone slipped up your Starlifter ramp before you hear footsteps.*
AETHER tails `Game.log` vehicle channel join/leave events in real time, **separating legitimate ship owners from unauthorized boarders**, firing an immediate boarding alert, and letting you tag hostile player handles in your persistent **KOS / Grudge Dossier**.

### 5. `30k` Crash Immunity vs. Real Destruction Autopsies
> *Your ASOP hangar ledger shouldn't mark your Corsair destroyed because a server hiccupped.*
`Game.log` disconnection forensics cleanly distinguish **30k server/network drops** from genuine `<Vehicle Destruction>` and `<Actor Death>` events, updating your **Hangar Fleet lifecycle** (`ACTIVE` -> `DESTROYED · UNCLAIMED` -> `CLAIMED`), computing **expedited ASOP claim costs/timers**, and reading back killer/weapon autopsies.

### 6. The Anti-Regret 3D Shipyard (`=S# EXACT` Hardpoint Physics & Orbit Reminders)
> *Never fly 60 Gm across Stanton only to realize a ship slot can't mount Size 4.*
AETHER enforces strict **`=S# EXACT`** internal hardpoint sizing (e.g., blocking an S4 shield recommendation on a Cutlass Black), ranks **buyable in-game shop upgrades ahead of loot-only unicorn drops**, builds a grouped **Upgrade Shopping List** by planet, and **speaks up automatically** when telemetry shows you entering orbit near a vendor stocking parts on your list.

### 7. Klescher Prison Lawyer & Mo.Trader `0.5%` Tax Accountant
> *No more mental math at 02:00 AM after a 6-person salvage haul.*
Feed AETHER your remaining **Klescher Aberdeen** sentence and it immediately tells you exact merits + Hadanite / O2 kiosk targets. After a haul, punch in gross sale, captain upfront capital, and crew handles—AETHER reimburses captain principal first and calculates exact wire transfers **including the in-game `0.5%` Mo.Trader transfer fee**.

### 8. HOSAS Sim-Pit Listener & `actionmaps.xml` Keybind Doctor
> *Dual VKB Gladiators mapped wrong after a patch? Let your co-pilot read the XML for you.*
AETHER inspects your live Star Citizen `actionmaps.xml`, listens directly to raw Win32 HID VKB/Virpil joystick events, detects unbound flight/tactical keys, and can execute **5 chained cockpit voice macros** (*Red Alert*, *Break Lock & Evade Torpedo*, *Hot Dust-Off*, *ATC Landing Config*, *Mining Rig Hot*)—strictly **foreground-gated** so keys never fire outside `StarCitizen.exe`.

### 9. Zero-Knowledge Encrypted Squad Holodeck (`AES-256-GCM + HKDF`)
> *Coordinate wingmen across Stanton, Pyro, and Nyx without leaking squad intel to a third-party server.*
Create an ephemeral squad room (up to `64` rooms) using `AES-256-GCM` authenticated encryption + `HKDF` key derivation with **sliding-window replay-nonce protection**. Allies relay their own telemetry (`wss://` enforced off-LAN) onto one synchronized **3D Holodeck map** without the relay server ever holding decryption keys.

---

## Radical Transparency: Retail `4.x` Today vs. Native `127.0.0.1:2942` gRPC

No smoke and mirrors. Here is **exactly** what runs live against Retail `StarCitizen.exe` right now versus what awaits CIG's local gRPC protobuf schema or runs via the built-in 17 Hz simulator:

| Capability | Retail Star Citizen `4.x` (LIVE Today) | `127.0.0.1:2942` gRPC Bridge & `17 Hz` Simulator |
| :--- | :--- | :--- |
| **Game Link, Shard, Ship & Location** | **Live** — Win32 process detection + real-time `Game.log` parser (`LIVE`/`PTU`/`EPTU`/`TECH-PREVIEW`) across drives `C:`–`Z:` + RSI `libraryFolder` | Probes `GRPC_CLIENT_SERVER_ENABLED` & `127.0.0.1:2942` TCP reachability (`Red / Yellow / Green` link indicator) |
| **Boarding Radar, 30k vs. Death, Hangar & Fixer** | **Live** — Automatic channel join/leave, `<Actor Death>`, `<Vehicle Destruction>`, Mission End & Fixer contract stage advancement | Enhanced instant state updates when fed live or simulated `TelemetryFrame` ticks |
| **Economy, Shipyard, Parole & Crew Splits** | **Live** — Real UEX Corp routes, SQLite pilot price overrides, `=S#` shipyard catalog, Klescher & Mo.Trader `0.5%` calculators | **Live** — Orbit proximity triggers shopping list reminders on planet arrival |
| **Cockpit Controls & HOSAS PTT** | **Live** — Read-only `actionmaps.xml` binding + raw Win32 HID stick input + foreground-gated `SendInput` macros | **Ready (`proto_loaded: false`)** — Built-in **17 Hz Live Flight & Combat Simulator** drives attitude, 4-quadrant shields, fuel, Master Modes & all **22 safety-gated actions**; live `StreamTelemetry` protobuf decoding awaits drop-in `sc_telemetry.proto` bindings for your build |
| **Voice, RAG Memory & Squad Lobbies** | **Live** — Offline Demo Co-Pilot (zero keys) or Player2 / OpenRouter LLM + ElevenLabs / Player2 TTS + Whisper STT + SQLite FTS5 BM25+Vector RAG + `AES-256-GCM` Lobbies | Identical AI, SPEC-912 prompt compiler & lobby stack regardless of telemetry source |

---

## 100% Easy Anti-Cheat (EAC) Safe & Hardened Security

AETHER was architected from line one to respect Cloud Imperium Games' boundaries and protect the user's host:

* **Zero Process Intrusion:** Never calls `OpenProcess`, `ReadProcessMemory`, `WriteProcessMemory`, or DLL/DirectX overlay injection against `StarCitizen.exe`.
* **Read-Only Telemetry & Opt-In Foreground Macros:** Only reads text logs (`Game.log`), XML profiles (`actionmaps.xml`), non-invasive Win32 process snapshots (`CreateToolhelp32Snapshot`), HID joystick events, and CIG's official loopback socket (`127.0.0.1:2942`). Keystroke macros fire only when `StarCitizen.exe` holds OS foreground focus.
* **Anti-ESP Compliant Squads:** Never reads other players' world coordinates from memory—all fleet positions on the Holodeck come strictly from consenting teammates inside your encrypted `AES-256-GCM` squad lobby.
* **Host-Level Defense in Depth (`v0.9.5`):**
  * **Windows DPAPI** encryption for saved API keys & OAuth tokens (with memory zeroization and strict refusal of plaintext fallback).
  * **DNS-Rebinding & Cross-Site Guards:** Loopback-only `Host` validation, port-scoped `Origin` checks, and `Sec-Fetch-Site` enforcement.
  * **Zero Sidecar Clutter & Clean-PC Runtime:** Statically linked MSVC CRT (`0` VCRUNTIME/UCRT DLL dependencies) and isolated `%LOCALAPPDATA%\AETHER\data` + WebView2 profile storage.
  * **SPEC-912 Prompt-Injection Defense:** External chat/ally strings are sanitized and quarantined inside untrusted `<retrieved_evidence>` truth-class envelopes—prompt injections cannot spoof tool execution receipts.

---

## 60-Second Quick Start (Windows 10/11)

### Option A — Instant Run (No API Keys Needed)
1. Download **[`AETHER.exe` (`16.4 MB`)](https://github.com/KennyG1990/aether-sc-companion/releases/latest/download/AETHER.exe)** directly or open the **[Latest Release (`v0.9.5`)](https://github.com/KennyG1990/aether-sc-companion/releases/tag/v0.9.5)** (optional integrity check against `AETHER.exe.sha256` below).
2. Double-click `AETHER.exe` (single-file portable launcher — you can also click **Install AETHER** inside the launcher to copy cleanly to `C:\Games\AETHER` with Start Menu / Desktop shortcuts and clean uninstaller).
3. Click **Launch AETHER** and talk or type right away — **Offline Demo Co-Pilot**, the **17 Hz Combat Simulator**, **3D Shipyard**, **Holo-Deck**, **AI Fixer**, **Klescher / Mo.Trader Calculators**, and **Game.log Forensics** all run locally out of the box with zero API keys.

<details>
<summary><strong>Windows Defender SmartScreen & SHA256 Verification Note (Click to Read)</strong></summary>

Because AETHER is an indie open-source tool distributed without a paid EV code-signing certificate, Windows SmartScreen will show *"Windows protected your PC"* on first launch.

1. Verify the downloaded binary's hash matches `AETHER.exe.sha256` in PowerShell:
   ```powershell
   Get-FileHash .\AETHER.exe -Algorithm SHA256
   ```
2. Audit the full source code right here in this repository (`backend-rs/src/` & `frontend/src/`), or build `AETHER.exe` yourself in one command below.
3. On the SmartScreen prompt, click **More info** -> **Run anyway**.

*Note: Windows 11 includes Microsoft Edge WebView2 Runtime out of the box. On stripped Windows 10 builds without WebView2 Runtime, AETHER automatically falls back to opening its local deck in Edge or Chrome.*

</details>

### Option B — Full Voice & Frontier AI (Optional)
Open **Settings (`⚙` bottom-right)** to unlock live voice and frontier reasoning:
- **Player2 (`127.0.0.1:4315`):** Local LLM chat + Whisper STT + ElevenLabs-quality companion TTS.
- **OpenRouter + ElevenLabs:** Bring your own OpenRouter key (Claude, GPT, Gemini, DeepSeek, Llama) and/or ElevenLabs voice ID—encrypted at rest with Windows DPAPI.
- **Spotify PKCE OAuth:** Connect your own Spotify app for voice-controlled cockpit music without leaving the helm.

---

## Build From Source (1 Command on Windows)

**Prerequisites:** Rust (`stable-msvc`), Node.js `20+`, and Python `3.12+` (only for the icon script & legacy parity test runner).

```powershell
# Clone the repo, build Vite + Three.js SPA, and compile static-CRT dist\AETHER.exe
git clone https://github.com/KennyG1990/aether-sc-companion.git
cd aether-sc-companion
.\build-exe.ps1
```

### Run Automated Verification Suites
```powershell
# Rust core tests (65 unit & integration suites: RAG, SPEC-912, Shipyard, Economy, P2P Crypto, WASAPI, Vision, API Watcher, Security)
cd backend-rs ; cargo test --offline ; cd ..

# Legacy Python parity suite (30 tests)
cd backend ; .\.venv\Scripts\python.exe -m pytest -q ; cd ..
```

---

## Repository Architecture

```text
aether-sc-companion/
├── LICENSE                         # GNU General Public License v3.0
├── README.md                       # Project overview, emergent use cases & quick start
├── build-exe.ps1                   # Vite production build -> ICO generation -> cargo build --release + smoke test
├── backend-rs/                     # Primary v0.9.5 Native Rust + Axum + SQLite + wry/tao Desktop Engine
│   ├── .cargo/config.toml          # Static MSVC CRT (+crt-static) for zero-DLL clean-PC portability
│   └── src/
│       ├── main.rs                 # HTTP/SSE/WS router, Host/Origin/Sec-Fetch-Site guards, SPA path sanitizer, 45 tests
│       ├── config.rs               # Packaged %LOCALAPPDATA%\AETHER\data isolation & strict DPAPI secret storage
│       ├── desktop.rs              # Native WebView2 window + WebContext isolation + browser fallback
│       ├── installer.rs            # Safe Windows folder installer, HKCU uninstall keys & Explorer dir jail
│       ├── security.rs             # DNS-rebinding, voice_id allowlist, wss:// relay policy, DPAPI zeroization
│       ├── integrations/           # 3D Shipyard (=S# EXACT + shopping list), UEX routes + price overrides, Spotify PKCE
│       ├── llm/                    # Single-turn tool router, SPEC-912 execution & OpenRouter / Player2 clients
│       ├── network/lobby.rs        # Zero-knowledge AES-256-GCM + HKDF encrypted squad holodeck relays
│       ├── rag/                    # SQLite FTS5 BM25 + Vector RRF memory store, sanitizer, lie detector, prompt compiler
│       ├── telemetry/              # Game.log forensics, Fixer contracts, 22 actions, HOSAS HID, tactical math, 17Hz sim
│       └── voice/tts.rs            # Sentence-streaming ElevenLabs / Player2 TTS + Whisper STT
├── frontend/                       # React 19 + TypeScript + Three.js HUD (code-split < 325 kB chunks)
│   └── src/components/
│       ├── JarvisCore3D.tsx        # Dissolved particle neural core + audio/mood reactivity
│       ├── HoloDeck3D.tsx          # 3D Stanton / Pyro / Nyx orbital & allied fleet tactical projection
│       ├── ShipBay3D.tsx           # 3D hardpoint wireframe & Upgrade / Catalog drawer
│       ├── SettingsModal.tsx       # Config, Persona, Tactical & Log, Sim, Auto-RAG Inspector & API Docs
│       └── LauncherExperience.tsx  # Portable exe / installer onboarding flow
├── docs/                           # GitHub Pages Hype Site + Architecture, API Reference & Engineering Ledger
├── packaging/                      # Atomic orb desktop icon generator
├── relay/                          # Lightweight standalone relay reference
└── backend/                        # Legacy Phase 0 Python reference & 30-test parity suite
```

---

## Roadmap

- [x] **Phase 0 (`v0.1`–`v0.6`):** FastAPI PoC, SPEC-912 SQLite BM25+Vector RAG, prompt-injection sanitizer, 3D Jarvis Core & HoloDeck, `AES-256-GCM` squad lobbies.
- [x] **Phase 1 (`v0.7`–`v0.9.5`):** Single static-CRT Rust + WebView2 `.exe`, retail `Game.log` forensics, `=S# EXACT` 3D Shipyard + Shopping List, UEX price overrides, AI Fixer sandbox contracts, Ground-Truth Lie Detector, VKB/HOSAS + `actionmaps.xml`, Klescher/Mo.Trader math, and clean-PC CRT + security hardening.
- [x] **Phase 2 Core (`v0.10.0 dev`):** Implemented & verified locally/offline for [SPEC-001](./docs/specs/SPEC-001-system-tray-and-overlay.md)–[SPEC-006](./docs/specs/SPEC-006-cig-api-watcher-and-diff-notifier.md): Native Win32 System Tray + `TaskbarCreated` recovery, WASAPI auto-ducking & PCM mic VAD + Web Audio radio DSP, DXGI Desktop Duplication + offline WinRT OCR mining/TDD scanners, direct UDP P2P AES-256-GCM mesh + RFC 5389 STUN, SemVer + constant-time SHA-256 auto-updater staging, embedded `StarCitizen.exe` `FileDescriptorProto` extractor + live CIG API Monitor, and app-wide WebGL/ErrorBoundary/mutex/UTF-8 stability pass.
- [ ] **Phase 2 Live-Hardware Verification & Release (`Next`):** Live in-game verification over fullscreen Star Citizen (real `127.0.0.1:2942` protobuf wire stream decoding, Explorer tray clicks, WAN P2P across NATs, DXGI mining/kiosk OCR tuning, unproxied HTTPS auto-update test), `dev → main` fast-forward, and cutting `v0.10.0` GitHub Release.
- [ ] **Phase 3 (`Future`):** GitHub Actions Windows CI release pipeline, optional on-demand local `whisper.cpp` GGML model downloader, and Ship Builder minor HUD polish.

---

## License & Fan Project Notice

* **License:** Released under the **[GNU General Public License v3.0](./LICENSE)** — audit every line, fork it, compile it yourself, and contribute back freely.
* **Unofficial Star Citizen Fan Project:** AETHER is an unofficial community tool and is **not affiliated with, endorsed by, or sponsored by Cloud Imperium Games (CIG) or Roberts Space Industries (RSI)**. *Star Citizen*, *Squadron 42*, *Roberts Space Industries*, and *Cloud Imperium Games* are trademarks of Cloud Imperium Rights LLC / Cloud Imperium Games Corporation. Ship, component, and universe data referenced or cached locally from community/public APIs (such as UEX Corp) remain the property of their respective creators.
