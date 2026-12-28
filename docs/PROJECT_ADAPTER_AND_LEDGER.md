# AETHER Project Adapter & Task Ledger

## Project Adapter
- **Authoritative References:** `docs/ARCHITECTURE.md`, `docs/STAR_CITIZEN_AND_AETHER_API.md`, `<StarCitizen>\LIVE\Game.log` (live retail log format).
- **Owning Engineering Tracker:** GitHub `https://github.com/KennyG1990/aether-sc-companion/issues/1` (`gh` CLI); Notion (`AETHER — Project Hub and North Star`) is **read-only fallback** for unmigrated historical context.
- **Ledger & History Path:** `docs/PROJECT_ADAPTER_AND_LEDGER.md`
- **Backend Test Commands:** Rust `cd backend-rs; cargo test` · Python parity `cd backend; .venv\Scripts\python.exe -m pytest -q`
- **Frontend Type & Bundle Gate:** `cd frontend; npm run build` (`tsc -b && vite build`)
- **Live Runtime & Packaging Gate:** `.\build-exe.ps1` (`dist\AETHER.exe` + `--headless-smoke`), isolated `AETHER_DATA_DIR=<scratch>` on `:8786`, and `1280×800` Chromium UI verification (`0px` overlap).
- **Security & Anti-Cheat Invariants:**
  - Zero `OpenProcess` / `ReadProcessMemory` / DLL injection on `StarCitizen.exe` (100% Easy Anti-Cheat safe: read-only `Game.log`, `CreateToolhelp32Snapshot`, foreground-gated `SendInput` opt-in).
  - Secrets (`openrouter_api_key`, `elevenlabs_api_key`, Spotify OAuth tokens) encrypted at rest via Windows DPAPI; `backend/data/*.json` and `*.db` gitignored.
  - Strict localhost CORS + cross-origin CSRF rejection + loopback-only `player2_base_url` / `grpc_target`.
- **Git & External Sync Policy:** Secret- and privacy-scanned commits and pushes go strictly to `dev` (`origin/dev`); never push `main`, force-push, rewrite history, or publish releases without explicit approval. Write ongoing engineering updates to GitHub Issue #1 (public-safe, timestamped in `America/Toronto`, distinguishing `Implemented / Tested / Deployed / Verified`); leave bulk Notion migration/publishing to the separate documentation agent.

---

## Project Lessons & Hazards Banked
- **Hazard — Tool Access During Contradiction/Lie Refutation (`router.py`):** When injecting high-severity `<contradiction_alert>` directives into `gpt-oss-120b`, leaving `tools=TOOL_DEFINITIONS` active caused the model to dramatically invoke `trigger_game_action("self_destruct")` in response to a pilot lie. **Rule:** Always set `allow_tools = False` on pure `lie_detected` / `flipflop_detected` refutation turns so the model can only deliver a spoken callout.
- **Hazard — Python 3.11 Nested Quotes in f-strings:** Backend `.venv` runs Python `3.11.13`; nested matching single/double quotes or backslashes inside `{...}` f-string expressions raise `SyntaxError`. Always compute nested expressions in plain local variables before formatting.
- **Lesson — Star Citizen `actionmaps.xml` Dual-HOSAS Semantics (`keybinds.py`):** (1) `<rebind input="kb1_ "/>` (trailing space) means the user **explicitly unbound** the keyboard key in SC while keeping a joystick bind (`js1_...`); never fall back to sending a dead default keyboard scan code when `kb1_ ` is present. (2) Action names like `v_toggle_all_doors` appear in both `spaceship_general` and ground `vehicle_general` — always scope lookup by `(actionmap_name, action_name)` prioritizing `spaceship_*` maps.
- **Lesson — Star Citizen `Game.log` `<Join PU>` Offset (`gamelog.py`):** `<Join PU> ... shard[pub_...]` appears after initial frontend/menu initialization (>100 KB into `Game.log`), while `ShardId[local_shard]` is only the offline menu. Scan the first 1.5 MB + fast `shard[` substring scan when bootstrapping existing multi-MB session logs.
- **Lesson — Star Citizen `SC_Frontend` Disconnects & Comms Toast Bursts (`gamelog.py`):** Leaving the main menu emits `<Channel Disconnected> cause=30010 ... gamerules="SC_Frontend" remoteAddr=<local>:12300` (must be excluded from 30k stall detection), and ship channel joins (`<Handle> has joined the channel '<Ship> : <Owner>'`) emit 5 UI toast lines (`to queue`, `Next`, `StartFade`, `Remove`) that require a 25s `(handle, join/leave)` debounce.
- **Lesson — PyInstaller `--windowed` + Embedded `uvicorn` (`aether_desktop.py`):** In `--windowed` (`console=False`) PyInstaller binaries on Windows, `sys.stdout` and `sys.stderr` default to `None`, causing uvicorn's default `log_config` (`isatty()`) to crash on launch. Always redirect `None` stdio to `%LOCALAPPDATA%\AETHER\data\aether_desktop.log`, pass `log_config=None` to `uvicorn.Config`, and disable `server.install_signal_handlers` inside the background daemon thread.
- **Hazard — Packaged `.exe` Piggybacking on Dev Server (`aether_desktop.py`):** Allowing frozen `AETHER.exe` to reuse an unrelated backend on `127.0.0.1:8785` caused split-brain between dev `backend/data` and frozen vault paths, and broke the desktop window if dev uvicorn restarted. **Rule:** Always bind a self-owned free port (`8785..8799`) inside `aether_desktop.py`.
- **Hazard — Temporary `MutexGuard` Self-Deadlock in Struct Initializers (`shipyard.rs`):** Evaluating `self.vehicle_index.lock()...clone()` as an inline field expression inside `Some(ShipSpec { ..., available_ships: self.available_ship_names() })` extends the temporary `MutexGuard` lifetime to the end of the struct expression, self-deadlocking when a sibling field calls `self.available_ship_names()` (which locks `self.vehicle_index`). Always bind `.lock()` clones to local `let` variables ending with `;` and `drop(...)` outer mutex guards before helper calls.
- **Hazard — Player2 Turn-2 `role: "tool"` / `content: null` Rejection (`router.rs`):** Player2's `/v1/chat/completions` endpoint deserializes `messages[i].content` with a strict untagged `MessageContent` enum (`HTTP 422` on `"content": null`). For Player2, pass `{role: "assistant", content: "..."}` + `{role: "user", content: "[LIVE SYSTEM TOOL DATA — GROUND TRUTH]: ..."}` on Turn 2 (and skip Turn 2 when returning deterministic pilot disambiguation `"Which ..."` prompts so the LLM does not answer its own question). Also sanitize noisy/CoT-leaked `sub_type` args and normalize colloquial component names (`clean_component_query`).
- **Lesson — Substring Collision in `category_matches` (`shipyard.rs`):** Checking `.contains("weapon")` before `.contains("mining")` matched `"WeaponMining"` as `WeaponGun`. Always return early on specific multi-word categories (`WeaponMining`, `SalvageModifier`, `MissileLauncher`) before generic `"weapon"` checks.
- **Lesson — Decouple `InputSource` Before Wake-Word & Whisper Noise Gates (`wakeWord.ts`, `voiceCapture.ts`, `App.tsx`):** Passing typed text and Push-to-Talk transcripts through a single wake-word parser allowed both (1) `wakeWordEnabled` blocking typed chat and (2) `isWhisperSilenceNoise` dropping real typed/PTT words like `"thank you"`, `"bye"`, or `"y"`, while mutable refs cleared before async Whisper completion raced against PTT callbacks. Always tag the input channel (`"typed" | "ptt" | "wake_vad"`) at emission time.
- **Lesson — Additive SQLite Migrations Keep Dual Backends Compatible (`store.rs`):** Inspecting `PRAGMA table_info(...)` at startup and branching `INSERT`/`SELECT` on detected legacy columns allows Rust `MemoryStore` to read/write existing Python `aether_memory.db` vaults (`147` active / `161` total rows) while keeping Python's `pytest` suite (`30/30`) 100% green.
- **Hazard — Prompt Function-Call Syntax Causing Raw Tool Leaks (`compiler.rs`, `router.rs`):** Writing Python call syntax like `manage_hangar_fleet(action='set_active_ship')` and `spoken_reply=` in system prompts caused `gpt-oss-120b` to emit literal `manage_hangar_fleet(...)` strings into visible text on Turn 2 (where `tools` aren't passed). Always describe tools in prose, explicitly forbid function-call syntax in Turn-2 relay prompts, and enforce UTF-8-safe (`str::get`) leaked-call detection & streaming suppression in `router.rs`.
- **Hazard — UTF-8 Char-Boundary Slicing Against ASCII Prefix Lengths (`router.rs`):** Checking `s.len() >= ascii.len() && s[..ascii.len()]` panics when byte index `ascii.len()` falls inside a multi-byte character (e.g. `—`). Always use `s.get(..ascii.len())` and `s.get(ascii.len()..)`.
- **Hazard — Broad `"all"` Category Falling Through to `slot_groups[0]` (`shipyard.rs`):** Passing `"all"`, `"any"`, `"hardpoint"`, or `"hardpoints"` into `check_component_compatibility` fell through `resolve_slot_group` to `slot_groups[0]` (`pilot_guns`), injecting Size 3 weapon context into Size 4 shield incompatibility checks. Always enforce `is_non_broad_slot_filter` and prioritize regex-parsed `(size, category)` over LLM-supplied args.
- **Hazard — Turn-1 LLM Drift Overriding Size Incompatibility Checks (`router.rs`):** Following multi-system upgrade turns, Turn-1 `gpt-oss-120b` intermittently drifted into `WeaponGun` catalog lookups or inaccurate `requested_size` values on incompatible component requests, and Turn-2 inherited weapon choices from `recent_history`. Enforce deterministic `should_force_incompat_check` (triggered strictly when `compatible == false`) and isolate Turn-2 `t2_msgs` to system + current user turn when `has_compat_check` holds.
- **Lesson — Transient Upstream TTS 502 Resilience & Natural Slot Wording (`tts.rs`, `router.rs`):** Bounded `[0, 250, 600]` ms retries inside `synthesize_mp3` recover cleanly from transient `429/500/502/503/504` HTTP responses while failing fast on deterministic `402` errors; converting `<=S#` -> `"up to Size #"` and `=S#` -> `"Size #"` keeps spoken responses clean.
- **Lesson — Notion Internal Integration Parent Constraint (`notion-mcp-server`):** Notion internal integrations cannot create private workspace-root pages (`parent.workspace = true` raises `HTTP 400 validation_error`). Always create or anchor project hubs under an existing shared workspace parent page (`page_id` / `database_id`, here `<workspace-parent>`).
- **Hazard — `TelemetrySimulator::default().ship.source == "rust_simulator"` Blocking Ship Switches (`compiler.rs`):** Checking only `ship.source == "simulator"` silently suppressed `is_ship_switch_intent` whenever boot-time `Game.log` parsing left a prior hull active (e.g., `RSI Perseus`), triggering a false `lie_detected` -> `allow_tools = false` on `"We're in a Gladius."`. Always include `"rust_simulator"` in simulator-source checks.
- **Hazard — `gpt-oss-120b` Raw JSON Tool Leaks (`router.rs`):** Under `allow_tools = false` or constrained prompts, `gpt-oss-120b` can emit raw `{ "tool": "...", "parameters": {...} }` JSON instead of `fn(...)` parentheses. Enforce `extract_json_tool_call_span` (extracting `spoken_reply` if present) across both SSE streaming and final text sanitization, with a non-empty fallback (`"Systems nominal, {pilot}."`).
- **Hazard — Boot-Time `Game.log` Ship Precedence & Removal Snapback (`main.rs`, `router.rs`, `ShipBay3D.tsx`, `App.tsx`):** `GameLogWatcher` can populate `detected_ship` from startup `Game.log` comms lines; if `active_ship_name()` or `ShipBay3D.fetchState()` falls back to `gamelog.detected_ship` or prior URL state after removing an active hull, the deleted hull (or `RSI Perseus`) snaps back into the 3D bay. Always prioritize explicit `cfg.ship_name`, clear `gamelog.detected_ship` when removing the active/matching hull, pass `shipOverride` explicitly in `ShipBay3D`, and clear `config.ship_name = ""` on `refresh` when `cmd.ship_name === ""`.
- **Lesson — Retail `Game.log` Build `13165946` Channel Ownership & Nyx/JP Locations (`gamelog.rs`):** `CHANNEL_JOIN_RE` must verify `pilot_is_owner` against `owner` (not toast `handle`) and emit `SHIP_DETECTED` only when `emit_events && ship_changed`; `map_raw_location` must cover `Nyx_Levski`, `AsteroidClusterBase_Nyx_Social_Keeger_003`, `RR_JP_NyxPyro`/`NyxCastra`/`StantonMagnus`, and Stanton orbital stations (`RR_ARC_LEO`, `RR_HUR_L1`, `RR_MIC_LEO`).
- **Hazard — `manage_hangar_fleet(check_compatibility)` Defaulting to `"QuantumDrive"` When Size Is Omitted (`router.rs`):** Pure category compatibility/upgrade prompts without a size digit (e.g., `"What shield upgrade fits my Cutlass Black?"`) skipped `extract_requested_size_and_category` and fell through to `.unwrap_or("QuantumDrive")` when Turn-1 `gpt-oss-120b` omitted `category`. Always resolve `extract_requested_categories(utterance)` before defaulting, return `compatible_alternatives_for_slot`, and match `"hardpoint limits:"` in `has_compat_check`.
- **Hazard — Broad `"to <phrase>"` Terminal Extraction & `set_active_ship` Hijacking Trade Interview Answers (`router.rs`):** Including `to` in `AT_TERMINAL_RE` captured English infinitives (`"I want to do some cargo trading today."` -> `starting_location: "do some cargo trading today"`), while unguarded `"I'm flying a Cutlass Black..."` in `detect_shipyard_fallback_tool` + Turn-1 LLM drift stole `"PLANNING"` interview answers (`250k budget`) into `set_active_ship`. Exclude `to` from generic terminal fallback, share `is_non_economy_utterance`, and enforce active `"PLANNING"` completion + cargo `BUY`/`SELL`/price logging deterministically in `should_force_economy_tx_tool`.
- **Hazard — Narrow-NBSP (`\u{202f}`) Converting Thousands Digits Into Space-Separated Speech (`router.rs`):** Converting `\u{202f}` blindly to `" "` turned `30\u{202f}321` and `100\u{202f}%` into `"30 321"` and `"100 %"`. Normalize `NBSP_THOUSANDS_RE` (`${1},${2}`) before `\u{202f}` -> `" "`, followed by `SPACE_AUEC_THOUSANDS_RE` and `PCT_SPACE_RE`.
- **Hazard — `dist\AETHER.exe` `windows_subsystem = "windows"` CLI & `/api/health` QA Traps (`main.rs`):** `AETHER.exe` only parses `--headless-smoke [--smoke-out]` and `--headless-server [--port]`; passing unrecognized flags such as `--help` boots the full Desktop GUI on `:8785`, and `GET /api/health` returns `{"name": "AETHER", "version": ...}` (no `"ok"` field). When running `AETHER.exe --headless-server` as an isolated QA daemon on Windows PowerShell, wrap `$p = Start-Process ... -PassThru; $p.WaitForExit()` inside a daemon task so PowerShell does not exit immediately and get reaped.
- **Lesson — Rollup `manualChunks` Path Normalization on Windows (`vite.config.ts`):** Always normalize `id.replace(/\\/g, "/")` inside `manualChunks(id)` before matching `/node_modules/.../` so Windows paths split `three-core`, `three-engine`, `react-vendor`, and `ui-icons` identically across OSes.
- **Hazard — `.trim_start_matches('/')` Before `Path::components` SPA Sanitization (`main.rs`):** Stripping all leading `'/'` enabled protocol-relative `//host/share` inputs and left Windows drive-letter `C:/Windows/win.ini` paths able to resolve on Windows hosts when serving disk fallbacks. Check `raw.contains("//")` before stripping at most one `'/'`, reject `:`, `\`, `\0`, `..`, and non-`Normal` components in `sanitize_spa_relative_path`, and enforce canonical prefix containment.
- **Lesson — Packaged `.exe` Data & WebView2 Cache Isolation + Static CRT (`config.rs`, `desktop.rs`, `.cargo/config.toml`):** Gate dev-workspace fallback with explicit `is_dev_workspace()` so standalone `AETHER.exe` defaults to `%LOCALAPPDATA%\AETHER\data` (unless `AETHER_DATA_DIR` or `portable_data.flag` is set), initialize WebView2 via `wry::WebContext::new(Some(resolve_data_dir().join("webview2")))` so `AETHER.exe.WebView2` never litters beside the binary, and link MSVC CRT statically (`+crt-static`) with `0` `VCRUNTIME`/`UCRT` DLL imports.
- **Hazard — Personal Test Handles in UI Screenshots & Raw Markdown Backticks in HTML (`docs/assets/`, `docs/index.html`):** Always inspect every screenshot binary directly (`read_file`) and re-capture Settings/Tactical panels under generic fictional crew handles (`ValkyrieTwo, NovaSix`) before staging into public `docs/assets/`, and scan `docs/index.html` outside `<script>` blocks for literal Markdown backticks inside headings/cards.
- **Hazard — `is_dev_workspace()` Parent Depth & Unisolated `cargo test` Settings Writes (`config.rs`, `main.rs`):** Modern Cargo test artifacts under `target/debug/build/<pkg>/<hash>/out/` sit 7 directory levels deep; walk `0..10` parents in `is_dev_workspace()` / `repo_root_dir()`. Always pass an isolated temporary `AETHER_DATA_DIR` when running `cargo test` so `test_hard_model_switch_*` (`confirm_pending` -> `save_to_disk`) never overwrites workspace `backend/data/aether_settings.json` or `%LOCALAPPDATA%\AETHER\data\aether_settings.json`.
- **Lesson — Sandbox Loopback Proxy (`NO_PROXY`), Desktop Duplication (`exebox-*`), & Git OpenSSL Backend:** Local loopback `reqwest::Client::new()` calls honor `http_proxy` unless `NO_PROXY=127.0.0.1,localhost` or `.no_proxy()` is configured; DXGI `DuplicateOutput` returns `E_ACCESSDENIED (0x80070005)` when invoked inside non-interactive sandbox desktops (`exebox-*`) so unit tests must pair monitor enumeration with direct BGRA-bitmap WinRT `OcrEngine` verification.
- **Hazard — `test_app_state` Scanning Live Host `Game.log` (`main.rs`):** Initializing `test_app_state` with `GameLogWatcher::new("")` calls `discover_gamelog_path` on the real workstation and overrides `simulator.ship.planet` (`Crusader`) with whichever planet the host user last visited (`Hurston`), causing location-sensitive unit tests (`test_industrial_mining_and_salvage_game_plans_and_collisions`, `test_verbosity_concise_directive_persists_and_enforces_budget`) to flake whenever the host plays in another system. Always use `GameLogWatcher::default()` inside isolated unit tests, and set `$env:NO_PROXY = "127.0.0.1,localhost"` before `--headless-smoke` inside `build-exe.ps1`.
- **Hazard — Raw Fixed-Buffer `TcpListener` Mock Servers Sending `WSAECONNRESET` on Large Tool Payloads (`main.rs`):** Reading only `[0u8; 8192]` from an incoming `POST /v1/chat/completions` containing full OpenAI `tool_definitions()` (~45 KB) and dropping the socket with unread TCP bytes triggers Windows loopback `WSAECONNRESET` after Turn 1, skipping Turn 2 and deadlocking multi-turn `accept()` loops. Always use `axum::Router` + `axum::serve` for local LLM/decision HTTP mocks and `.abort()` them on cleanup.
- **Hazard — `.hud-glass-card` (`position: relative`) Overriding Floating Popover Positioning (`styles.css`):** Because `.hud-glass-card` declares `position: relative` after utility card classes in `styles.css`, applying `className="holo-roster-popover hud-glass-card"` with equal `(0,1,0)` specificity drops the overlay into document flow over `.bottom-dock` and the bottom-left mini orb. Always qualify floating HUD overlays with compound specificity (`.holo-roster-popover.hud-glass-card`) and custom thin scrollbars.
- **Hazard — Child `.modal-backdrop` Inheriting `pointer-events: none` Inside `.shipyard-root` (`ShipBay3D.tsx`, `styles.css`):** Rendering a `.modal-backdrop` inside `.shipyard-root { pointer-events: none; z-index: 6; }` without `pointer-events: auto` on `.modal-backdrop` and `z-index: 50` on `.shipyard-root.modal-open` allows clicks to pass through modal buttons onto the underlying `<canvas>`, while `appendChild(renderer.domElement)` covers `.shipyard-empty-stage`. Always declare `pointer-events: auto` on `.modal-backdrop`, elevate `.shipyard-root.modal-open`, insert `<canvas>` first, and give `.shipyard-empty-stage` `z-index: 12; pointer-events: auto`.

---

## Active Task Record

_No active locked task. Authoritative engineering task tracker adopted `2026-11-28 16:12 America/Toronto`: `https://github.com/KennyG1990/aether-sc-companion/issues/1`._

---

## Task History

```text
Task: Star Citizen Alpha 5.0 Telemetry API Inspection & Full Protocol Modernization (`sc.game.telemetry.v1`)
Lane: FULL | Timestamp: 2026-12-23 11:57 America/Toronto | Status: SPECIFIED -> PARTIAL (VERIFIED for live 5.0.205.33738 embedded proto extraction, 82/82 offline Rust tests including mock 5.0 h2c Bearer/Huffman/RPCs, DPAPI config encryption, Vite build <500 KiB chunks, dist\AETHER.exe static CRT packaging & --headless-smoke, and 1280x800 Chromium UI/API Docs verification; live in-game StarCitizen.exe 5.0 runtime stream & TriggerGameAction confirmation remain pending launching SC 5.0 LIVE with an active passphrase)

BASELINE: branch dev @ c724473 (origin/dev = origin/main = c724473) | live :8785 & user settings untouched. Audited live StarCitizen.exe (FileVersion 5,0,205,33738) embedded descriptors (sc/game/telemetry/v1/api.proto 1,742 B, types.proto 10,971 B) & CVar/auth strings against AETHER's 4.10-era h2c client: identified missing `authorization: Bearer <passphrase>` metadata (128 ASCII chars, UNAUTHENTICATED 16 + 1s rate limit), HPACK 1-byte length bug >=127 B, unimplemented ListTriggerableActions & singular TriggerGameAction RPCs, and missing 5.0 VehicleState (power/shields/health/master_mode/quantum_travel), WeaponsFrame (weapons[]/preset_index), ActorFrame (operator_mode/location/tracked_contract/crime_stat/environment), and GameFrame (state/menu_open/game_mode/debug/shard) decoders.
RECONCILE: audited backend-rs/src/{config.rs,telemetry/grpc_stream.rs,telemetry/actions.rs,telemetry/gamelog.rs,telemetry/simulator.rs,rag/compiler.rs,llm/router.rs,main.rs}, frontend/src/{types.ts,components/InspectorPanel.tsx,LauncherExperience.tsx,PowerModal.tsx}, and docs/STAR_CITIZEN_AND_AETHER_API.md. Reused shared h2_grpc_call transport helper across streaming & unary RPCs, ActionExecutor Safety Gate for native gRPC TriggerGameAction + actionmaps.xml SendInput fallback, and gamelog::map_raw_location for 5.0 location hierarchy mapping. Zero new Cargo crates.
PLAN: encrypt grpc_passphrase with DPAPI & block LLM writes; add Sc50TelemetryExtras + 5.0 power subsystem flags while preserving clean-boot defaults; upgrade grpc_stream.rs with RFC 7541 HPACK 7-bit integer + Appendix B Huffman decoder, complete 5.0 protobuf wire decoder, ListTriggerableActions, and TriggerGameAction; expose /api/grpc/actions & /api/grpc/trigger; update UI Config/API Docs/Launcher/PowerModal & canonical docs; verify tests, packaging, :8786 1280x800 QA, privacy scan & dev/Issue #1 sync.
IMPLEMENT:
- backend-rs/src/{config.rs,llm/router.rs,telemetry/simulator.rs,telemetry/gamelog.rs}: DPAPI grpc_passphrase, PROTECTED_SETTING_KEYS block, Sc50TelemetryExtras & ShipPowerState 5.0 flags, pub map_raw_location.
- backend-rs/src/telemetry/{grpc_stream.rs,actions.rs}, rag/compiler.rs, main.rs: shared h2_grpc_call + RFC 7541 HPACK + Huffman codec + Bearer auth, complete 5.0 proto3 decoder, apply_cig_delta_to_ship overlays, ListTriggerableActions & TriggerGameAction RPCs + execute_ship_action_preferring_grpc, AUTH_REQUIRED link status, /api/grpc/actions & /api/grpc/trigger routes, compact SC 5.0 Live Telemetry prompt section, and test_v106_sc50_telemetry_auth_new_fields_and_action_rpcs.
- frontend/src/{types.ts,components/InspectorPanel.tsx,LauncherExperience.tsx,PowerModal.tsx}, docs/STAR_CITIZEN_AND_AETHER_API.md: 5.0 Passphrase input/Clear/Test 5.0 Actions + Auth status in Config, updated Setup/PowerModal/API Docs.
VALIDATE:
- Frontend (`npm run build`): exit 0, 0 TS errors (max chunk 324.92 kB < 500 KiB limit).
- Offline Rust suite (`cargo test --offline`, NO_PROXY=127.0.0.1,localhost, isolated temp AETHER_DATA_DIR): 82 passed, 0 failed, 0 warnings (6.04s).
- Packaging (`build-exe.ps1` + `pefile`): dist\AETHER.exe (21,206,528 bytes), sole file in dist/, CRT_DLL_IMPORTS=0, --headless-smoke ok:true.
- Isolated :8786 Chromium 1280x800 QA & live api_watcher probe: 0 console errors, 0 HTTP >=400; verified Config Card 3 passphrase save/mask (no plaintext leak)/Test 5.0 Actions/Clear, API Docs (TelemetryStream, ListTriggerableActions, TriggerGameAction, Bearer auth), and Launcher Setup card with 0px overlap; verified live api_watcher extraction on :8786 (`uex_economy_api` LIVE 5.0.0, `cig_grpc_proto` 3 RPCs · 54 msgs). Teardown verified LISTEN_8785=0, LISTEN_8786=0, temp dir removed, live settings hash unchanged.
REVIEW: all 5.0 schema/auth/RPC updates done (evidenced offline & via live EXE descriptor dump); live in-game StarCitizen.exe session with active passphrase remains pending runtime execution.
CLOSE: privacy scan clean; pushing strictly to origin/dev (no main push or Release); updating GitHub Issue #1.
```

```text
Task: v1.0.5 Star Citizen Companion Appeal Suite (1-Click Hangar Importer, Offline Windows SAPI + Whisper.cpp UX, Live Combat Autopsy & Party KOS Blips, Single-Monitor ?overlay=1 Mini-HUD, Multi-Station Refinery Queue & Squad Rally Pins)
Lane: FULL | Timestamp: 2026-12-06 20:27 America/Toronto | Status: SPECIFIED -> VERIFIED (for code, 81/81 offline Rust tests, dist\AETHER.exe packaging & --headless-smoke, and 1280x800 Chromium UI/overlay verification; live WAN Player2/Whisper downloads & retail CIG telemetry sessions remain environment-dependent)

BASELINE: branch dev @ 3db0766 (origin/dev = origin/main = 3db0766) | live :8785 & user settings untouched (SETTINGS_SHA256 intact); clean boot had 0 pre-populated ships/allies/contacts/refinery jobs, while store.rs refinery_jobs table had no REST routes/UI, SquadStatePacket.kos_alert_handle was unused, TTS lacked zero-key local audio synthesis, and ?overlay=1 lacked rally/hostile/refinery pills.
RECONCILE: audited backend-rs/src/{config.rs,rag/store.rs,voice/tts.rs,telemetry/gamelog.rs,telemetry/simulator.rs,network/lobby.rs,network/p2p_mesh.rs,llm/router.rs,main.rs} and frontend/src/{types.ts,App.tsx,styles.css,components/ShipBay3D.tsx,LauncherExperience.tsx,InspectorPanel.tsx,PartyModal.tsx,HoloDeck3D.tsx}; reused existing store.rs refinery_jobs & upsert_hangar_ship tables, existing SquadStatePacket.kos_alert_handle field, existing download_whisper_ggml_model endpoint, and existing ?overlay=1 mode; no capability-map delta; 3-strike & hazard sweep: clean (command args passed to PowerShell via env vars with CREATE_NO_WINDOW; localhost & EAC invariants preserved).
PLAN: implement all 6 features on top of 3db0766 with strict zero-prepopulated boot preservation: (1) POST /api/shipyard/hangar/import + ShipBay3D 1-Click Fleet Importer; (2) windows_native SAPI WAV TTS + Launcher Whisper.cpp provisioning controls; (3) GameLogWatcher recent_combat_events + Tactical Combat Autopsy Feed + party_kos red F-16 blip projection; (4) upgraded pointer-events:none ?overlay=1 Mini-HUD strip; (5) GET/POST /api/refinery + /api/refinery/remove + proactive READY notifications + Tactical queue UI + LLM manage_timers actions; (6) SquadStatePacket/AllyShipState rally_planet/rally_zone/rally_note + POST /api/party/rally + Role selector + HoloDeck3D ◈ RALLY blip/label. Verify frontend build (<500 kB chunks), 81/81 Rust tests, dist\AETHER.exe, isolated :8786 1280x800 Chromium QA, push dev & fast-forward main (no Release), sync Issue #1 & Project #8.
IMPLEMENT:
- backend-rs/src/config.rs, voice/tts.rs, rag/store.rs, main.rs: added pilot_role/pilot_squad; added list_voices/synthesize_windows_native_wav (CREATE_NO_WINDOW + env vars, audio/wav RIFF) + config/router support; enhanced list_refinery_jobs with ready_at/formatted and added remove_refinery_job + /api/refinery endpoints + proactive ready alerts.
- backend-rs/src/telemetry/{gamelog.rs,simulator.rs}, network/{lobby.rs,p2p_mesh.rs}, llm/router.rs, main.rs: added bounded recent_combat_events; added backwards-compatible rally_* fields on SquadStatePacket/AllyShipState; wired active_kos_broadcast + inject_tactical_kos_contacts (party_kos F-16 hostile contacts); added POST /api/party/rally & POST /api/shipyard/hangar/import; added complete_refinery_job & windows_native router actions.
- frontend/src/{types.ts,App.tsx,styles.css,components/ShipBay3D.tsx,LauncherExperience.tsx,InspectorPanel.tsx,PartyModal.tsx,HoloDeck3D.tsx}: built all 6 UI flows, upgraded ?overlay=1 Mini-HUD, and fixed canvas z-index/pointer-events occlusion caught during Chromium QA.
VALIDATE:
- Frontend (`npm run build`): exit 0, 0 TS errors (2.94s, max chunk 324.92 kB < 500 KiB limit).
- Offline Rust suite (`cargo test --offline`, NO_PROXY=127.0.0.1,localhost): 81 passed, 0 failed (6.03s), including test_v105_hangar_import_refinery_queue_local_tts_party_kos_rally_and_clean_boot & extended test_v104_clean_factory_boot_zero_prepopulated_user_or_party_data.
- Packaging (`build-exe.ps1` + `pefile`): dist\AETHER.exe (20,975,104 bytes), CRT_DLL_IMPORTS=0, --headless-smoke ok:true, dist/ contains solely AETHER.exe.
- Isolated :8786 Chromium 1280x800 QA: 0 console errors, 0 HTTP >=400, clean-boot verified (0 ships, 0 allies, 0 refinery jobs, no rally pin), normal mouse clicks verified on Shipyard 1-Click Import Fleet (3 ships imported), Tactical Refinery Queue (CRU-L1 32 SCU Quantanium), Combat Autopsy empty state, Party Role FLIGHT LEAD + Broadcast Rally Grim HEX -> StarMap ◈ RALLY · GRIM HEX + 10 F-16 IFF blips (0px overlap), and ?overlay=1 Mini-HUD (4 stacked pointer-events:none pills, 0px overlap). Cleanup verified LISTEN_8786=0, temp dir removed, live settings hash unchanged.
REVIEW: all 6 requested features & clean-boot invariants done (evidenced). Minor visual note: zoomed-out Stanton overview places ◈ RALLY · GRIM HEX near Crusader's bright southern limb while keeping 0px tag/HUD overlap and clear gold note contrast.
CLOSE: privacy scan pending staging; pushing dev & fast-forwarding main (no GitHub Release); syncing GitHub Issue #1 & Project #8. Suggested commit title: feat(companion): add hangar importer, local SAPI voice, combat autopsy KOS, mini-HUD, refinery queue & rally pins
AAR: Triggers: (1) Live 1280x800 browser QA caught canvas occluding .shipyard-empty-stage button & modal-backdrop inside pointer-events:none .shipyard-root -> fixed DOM insert order, pointer-events:auto on .modal-backdrop, and .shipyard-root.modal-open z-index:50, rebuilt & re-verified; (2) Offline test_v105 fixture initially used Anvil Carrack (not in seed_curated_ships) -> switched offline test hull to Drake Corsair (LTI); (3) Windows GUI subsystem AETHER.exe detaches in PowerShell unless waited on -> Start-Process -Wait in daemon task. Sustain: Interactive mouse-click QA + ?overlay=1 WS testing caught real CSS hit-test defects invisible to unit tests. No evidenced risk delta.
```

```text
Task: Purge Pre-Populated User/Party/Flight/Form Defaults on Clean Factory Boot & Deliver Honest Product-Appeal Roadmap
Lane: FULL | Timestamp: 2026-12-06 19:26 America/Toronto | Status: SPECIFIED -> VERIFIED

BASELINE: branch dev @ c626779 (origin/dev = origin/main = c626779) | live :8785 & user settings untouched; audit reproduced pre-populated user/session state: (1) TelemetrySimulator::default().allies populated fake wingmen Valkyrie-2/Atlas-4 causing "Party (2)" and fake blips on solo boot; (2) ShipTelemetry::default() + App.tsx DEFAULT_SHIP set speed_mps=185, radar_altitude_m=4200, H2/QT 78%/64%, and projected an orbiting YOU beacon without an active ship; (3) InspectorPanel.tsx pre-filled logDelta=185000, kosReason, splitGross=850000/250000, klescher 1h30m, and auto-ran calculators on Tactical tab open; (4) installer.rs copied portable data without is_packaged_release() check.
RECONCILE: audited simulator.rs, installer.rs, main.rs, compiler.rs, App.tsx, HoloDeck3D.tsx, and InspectorPanel.tsx; separated immutable game reference catalogs (Stanton/Pyro/Nyx Atlas, 95+ carrier/vehicle fitments, component specs, UEX base commodities) from mutable user/session defaults; no capability-map delta; 3-strike & hazard sweep: clean.
PLAN: zero ShipTelemetry idle speed/alt and restore 100% tanks, clear default simulator.allies (sim allies now created only on explicit distress/party simulation), guard portable installer copy behind is_packaged_release() && source_exe_override.is_none(), add test_v104_clean_factory_boot_zero_prepopulated_user_or_party_data, gate ownGroup.visible on configured ship/live/party/focus in HoloDeck3D, clear InspectorPanel form defaults + auto-calculations (adding Analyze button on Combat Advisor), verify dist/ only contains AETHER.exe, run 80 offline Rust tests + :8786 clean-boot 1280x800 QA, push dev/main (no Release) & sync Issue #1 + Project #8.
IMPLEMENT:
- backend-rs/src/telemetry/simulator.rs: zeroed default speed_mps/radar_altitude_m/yaw_deg, 100% H2/QT, allies=Vec::new(), explicit SIM-WING-1 creation for ally_critical scenario, and clean reset in all_clear.
- backend-rs/src/installer.rs: guarded portable DB/settings copy with is_packaged_release() && source_exe_override.is_none().
- backend-rs/src/main.rs: added test_v104_clean_factory_boot_zero_prepopulated_user_or_party_data and updated test_zero_signup_mqtt_ws_party_sync_friend_invites_and_gamelog_location:8860 after plan review to assert empty clean-boot effective_fleet().
- frontend/src/{App.tsx,components/HoloDeck3D.tsx,components/InspectorPanel.tsx}: zeroed DEFAULT_SHIP idle motion/alt, gated ownGroup.visible on active vessel/telemetry/party, emptied Tactical inputs & removed mount auto-calcs (added Combat Advisor Analyze button).
VALIDATE:
- Frontend (`npm run build`): exit 0, 0 TS errors (3.87s, chunks < 500 kB).
- Offline Rust suite (`cargo test --offline` with NO_PROXY=127.0.0.1,localhost): 80 passed, 0 failed (6.04s).
- Packaging (`build-exe.ps1` + `pefile` + `Get-ChildItem dist`): removed stale AETHER-latest.exe; dist/ contains solely AETHER.exe (19.69 MB, CRT_DLL_IMPORTS=0, --headless-smoke ok:true).
- Isolated :8786 Chromium 1280x800 Clean-Boot QA (fresh temp AETHER_DATA_DIR, no simulation triggered): 0 console/uncaught errors, 0 HTTP >=400, Party button="Party" (no (2)), 0 .f16-blip icons, 0 Valkyrie-2/Atlas-4 matches, 0 m/s & 100%/100% H2/QT; RAG tab=0 episodic memories; Tactical tab=0 KOS items, empty inputs, 0 auto-calculated results; tagOverlapCount=0, hudOverlapCount=0 (final_step_888.png). Teardown verified LISTEN_8786=0, TEMP_QA_EXISTS=False, live settings hash unchanged.
REVIEW: all clean-boot requirements done (evidenced); immutable Star Citizen game reference data cleanly separated from mutable user state; delivered prioritized 6-feature appeal roadmap for follow-up.
CLOSE: privacy scan clean; pushing dev & fast-forwarding main (no GitHub Release); updating GitHub Issue #1 & Project #8. Suggested commit title: chore(defaults): purge pre-populated fake user, party, flight, and form defaults on clean boot
AAR: Triggers: (1) Existing test_zero_signup_mqtt_ws_party_sync_friend_invites_and_gamelog_location:8860 explicitly asserted pre-populated simulator allies existed on boot -> handed back via enter_plan_mode and updated contract cleanly to assert empty factory fleet; (2) Discovered stale dist/AETHER-latest.exe artifact left in dist/ -> removed so dist/ ships strictly AETHER.exe. Sustain: Isolating a fresh temp AETHER_DATA_DIR in Chromium QA proves true first-run UX cleanly. Improve approach: Check dist/ cleanliness on every release build. No evidenced risk delta.
```

```text
Task: F-16 HSD / FCR 4-Color IFF Blip System (Party Green, Friendly Blue, Hostile Red, Unknown Yellow) & Target Acquisition Box
Lane: FULL | Timestamp: 2026-12-06 17:00 America/Toronto | Status: SPECIFIED -> VERIFIED (for code, 79/79 Rust tests, dist\AETHER.exe packaging, and 1280x800 Chromium simulated 4-IFF verification; live CIG gRPC radar tracks remain hardware/session-dependent)

BASELINE: branch dev @ 54e3de1 (origin/dev = origin/main = 54e3de1) | live :8785 & user settings untouched; pre-existing HoloDeck3D rendered allies as oversized octahedrons+rings turning distressed party allies Red (#ef4444), while ShipTelemetry.radar_contacts had no 4-state IFF, sector coordinates, locked TD flag, or 3D/SVG rendering.
RECONCILE: audited backend-rs/src/{telemetry/simulator.rs,telemetry/triggers.rs,main.rs} & frontend/src/{types.ts,styles.css,components/HoloDeck3D.tsx}; no capability-map delta; 3-strike & hazard sweep: clean (read-only Game.log KOS projection + deterministic F-16 scenario endpoints).
PLAN: extend RadarContact with callsign/iff/planet/zone/orbit/locked/telemetry_authority; add seed_f16_tactical_contacts, f16_iff_demo/clear_contacts scenarios, gamelog_kos attacker injection, and test_v103_f16_iff_radar_contacts_shapes_party_sim_and_clear; shrink 3D pips and keep party allies strictly Green (#22c55e) even when under fire (amber ring); add SVG .f16-blip-layer shapes (Party green circle, Friendly blue dome+circle, Hostile red diamond + TD acquisition box, Unknown yellow open U-box + brick) and F-16 FCR Track Readout card + IFF legend; verify builds, 79 Rust tests, EXE, and :8786 1280x800 QA; push dev/main (no Release) & sync Issue #1 + Project #8.
IMPLEMENT:
- backend-rs/src/telemetry/simulator.rs: extended RadarContact + impl Default, step() orbit advancement, seed_f16_tactical_contacts, combat_ambush/radar_lock/enemy_radar/f16_iff_demo/clear_contacts scenarios.
- backend-rs/src/telemetry/triggers.rs & backend-rs/src/main.rs: mark_radar_seen helper, api_scenario / api_party_simulate contact seeding/cleanup, gamelog_kos killer track projection in telemetry loop, test_v103_f16_iff_radar_contacts_shapes_party_sim_and_clear.
- frontend/src/{types.ts,styles.css,components/HoloDeck3D.tsx}: IffCategory/RadarContact types, .f16-blip-* SVG symbols + velocity vector + .f16-td-box 4-corner lock brackets + compact 0.06-0.072 3D world pips, F-16 IFF key + IFF toggle button, and interactive FCR Track Readout card.
VALIDATE:
- Frontend (`npm run build`): exit 0, 0 TS errors (3.95s, chunks < 500 kB).
- Offline Rust suite (`cargo test --offline` with NO_PROXY=127.0.0.1,localhost): 79 passed, 0 failed (6.12s).
- Packaging (`build-exe.ps1` + `--headless-smoke` + `pefile`): exit 0, dist/AETHER.exe (19.7 MB), CRT_DLL_IMPORTS=0, smoke ok:true.
- Isolated :8786 Chromium 1280x800 QA (Simulated 2-Buddy Squad): 0 console/uncaught errors, 0 HTTP >=400; confirmed 9 blips across all 4 IFF classes (.f16-blip-party MAVERICK/VALKYRIE-2 strictly #22c55e green even under fire, .f16-blip-friendly #38bdf8 blue UEE-NAVY-4/CRUS-SEC-2, .f16-blip-hostile #ef4444 red BANDIT-1/BANDIT-2 with .f16-td-box lock brackets, .f16-blip-unknown #facc15 yellow BOGEY-7/TRACK-19), clicked BANDIT-1 opening F-16 FCR · HOSTILE · TD LOCKED readout, planet labels remained naked (background: none; border: none; tagOverlapCount=0), hudOverlapCount=0 across all 3 .holo-bottom-hud cards & outer HUD panels. Teardown verified LISTEN_8786=0, TEMP_QA_EXISTS=False, live settings hash unchanged.
REVIEW: all requirements done (evidenced); honest avionics & EAC note: 4-color scheme follows F-16C Block 50/52 Color MFD HSD/FCR Link-16 HAFU symbology; live radar blips rely on Party sync (green), Game.log/KOS killers (red), and future/configured CIG gRPC radar streams without process memory reads.
CLOSE: privacy scan clean; pushing dev & fast-forwarding main (no GitHub Release); updating GitHub Issue #1 & Project #8. Suggested commit title: feat(holodeck,telemetry): add F-16 HSD/FCR 4-color IFF blips and target acquisition lock symbology
AAR: CLEAN (zero triggers fired; all builds, tests, packaging, and 1280x800 visual QA passed cleanly on first run).
```

```text
Task: Remove Backgrounds & Borders From 3D Planet/Star/Orbital Labels (.holo-tag) & Upgrade Multi-Pass De-Overlapper
Lane: FULL | Timestamp: 2026-12-06 15:13 America/Toronto | Status: SPECIFIED -> VERIFIED

BASELINE: branch dev @ 76571bf (origin/dev = origin/main = 76571bf) | live :8785 & user settings untouched; user screenshot showed .holo-tag::before plasma clouds stacking into colored halos behind planet/ship labels and GHOST colliding into CRUSADER via single-pass 110px check.
RECONCILE: searched frontend/src/styles.css (.holo-tag*) & frontend/src/components/HoloDeck3D.tsx (projection + collision loop + label JSX); confirmed zero Three.js Sprite/CanvasTexture labels exist and .holo-tag handles all 3D star/planet/moon/gate/ship tags; no capability-map delta; 3-strike & hazard sweep: clean (CSS/label projection only).
PLAN: strip 100% of backgrounds, ::before/::after pseudo-elements, borders, box-shadows, padding & backdrop-filter from all .holo-tag variants while preserving tight per-glyph text-shadow for legibility; upgrade collision loop in HoloDeck3D.tsx to 3-pass width-aware vertical stacking (keeping planets anchored and stacking ships upward); verify npm run build, 78 offline Rust tests, build-exe.ps1 + PE CRT_DLL_IMPORTS=0, and isolated :8786 1280x800 Chromium QA; push dev/main (no Release) & sync Issue #1 + Project #8.
IMPLEMENT:
- frontend/src/styles.css: removed padding/border/border-radius/background/box-shadow/backdrop-filter on .holo-tag, set .holo-tag::before, .holo-tag::after { content: none; display: none; }, kept per-glyph dark outline + subtle color --tag-glow text-shadow across star/moon/self/ally/alert/gate/corpse variants.
- frontend/src/components/HoloDeck3D.tsx: upgraded 2D label collision loop to 3-pass width-aware estLabelW + vertical separation (minDy 27/18px) culling labels above y < 56px.
VALIDATE:
- Frontend (`npm run build`): exit 0, 0 TS errors (chunks < 500 kB).
- Offline Rust suite (`cargo test --offline` with NO_PROXY=127.0.0.1,localhost): 78 passed, 0 failed (6.03s).
- Packaging (`build-exe.ps1` + `--headless-smoke` + `pefile`): exit 0, dist/AETHER.exe (19.66 MB), CRT_DLL_IMPORTS=0, smoke ok:true.
- Isolated :8786 Chromium 1280x800 QA (Simulated 24-Pilot Org Wing): 0 console/uncaught errors, 0 HTTP >=400, 11 visible .holo-tag labels inspected (star, planet, self, ally, alert) with background: none / border: none / box-shadow: none / ::before,::after content: none display: none; tagOverlapCount=0 across all 11 labels; hudOverlapCount=0 across all outer HUD panels; visual inspection confirmed clean floating typography over Stanton/Hurston/Crusader/ArcCorp. Teardown verified LISTEN_8786=0, TEMP_QA_EXISTS=False, live settings hash unchanged.
REVIEW: all requirements done (evidenced); noted visual tradeoff: completely naked label typography means bright 3D wireframe planet/marker dots passing directly behind thin subtitle characters can still lower local contrast where geometries intersect.
CLOSE: privacy scan clean; pushing dev & fast-forwarding main (no GitHub Release); updating GitHub Issue #1 & Project #8. Suggested commit title: style(holodeck): remove all backgrounds and borders from 3D planet/ship labels and prevent text collisions
AAR: CLEAN (zero triggers fired; all build/test/packaging/visual gates passed on first run; noted width-aware 3-pass label separator lesson for crowded 3D orbital projections).
```

```text
Task: Bidirectional Full Party Ship-State Sync, 24-36 Pilot Org Scaling, Live Loopback Simulator, Secondary Wingman Ship View & Parallel OpenRouter JEV Dispatcher
Lane: FULL | Timestamp: 2026-12-06 06:33 America/Toronto | Status: SPECIFIED -> VERIFIED (for code, 78/78 offline unit+mock integration checks, dist\AETHER.exe build/smoke/PE, and 1280x800 Chromium simulated 2-buddy + 24-pilot UI flows; live WAN peer relay, real OpenRouter JEV cloud credits, and live CIG gRPC combat frame telemetry remain hardware/network-dependent outside sandbox)

BASELINE: branch dev @ 40c851f (origin/dev = origin/main = 40c851f) | live :8785 & user settings untouched (live settings file hash unchanged); pre-existing gaps: (1) SquadStatePacket lacked fitted weapons, missiles remaining/summary, F/B/L/R shield quadrants, shields/power summaries & honest telemetry_authority; (2) MAX_PEERS_PER_ROOM was 24 (truncating 25-30 pilot rooms) with no loopback party simulator; (3) HoloDeck top bar piled flat ally buttons with no 20-36 pilot roster popover or secondary buddy ship tactical view; (4) saving OpenRouter key in Launcher/Inspector overwrote llm_provider away from Player2, breaking parallel Player2 + JEV execution.
RECONCILE: Audited backend-rs/src/{network/lobby.rs,network/p2p_mesh.rs,telemetry/simulator.rs,integrations/shipyard.rs,llm/jev.rs,llm/router.rs,rag/compiler.rs,main.rs} and frontend/src/{types.ts,App.tsx,styles.css,components/LauncherExperience.tsx,components/InspectorPanel.tsx,components/PartyModal.tsx,components/HoloDeck3D.tsx}; reconciled x4 AiLive JEV design specs (2-question contract, Top-3 candidate fallback, 3-strike 600s circuit breaker). Capability-map delta: extended SquadStatePacket/AllyShipState wire contract, added EncryptedLobbyClient::start_simulated_party & POST /api/party/simulate, 36-peer cap, two-tier compiler.rs wingman context (full <=4 vs LARGE WING ROLLUP >4), manage_party query_wingman/inspect_wingman_ship/fleet_overview actions, secondary HoloDeck3D viewMode "ally_ship", collapsible Wingmen (N) searchable popover, and non-clobbering dual Player2 + OpenRouter JEV controls. Hazard sweep: outbound OpenRouter JEV stays opt-in with 1800ms timeout & 3-strike 600s circuit breaker; SquadStatePacket preserves #[serde(deny_unknown_fields)] + AES-256-GCM encryption + clamped stats.
PLAN: Implement backend sync + loopback simulator + JEV Top-3 + 3-strike circuit breaker + wingman tools + frontend dual JEV UX, 2-3 vs 24-30 pilot UI scaling & ally_ship view; verify npm run build, 78 Rust tests (axum mock Player2 & JEV + negative own-ship guard), dist/AETHER.exe + PE static CRT + headless smoke, and isolated :8786 1280x800 Chromium QA; update ledger & push dev/main (no live Release) + sync Issue #1 & Project #8.
IMPLEMENT:
- Backend: simulator.rs, shipyard.rs (summarize_ship_combat_loadout), lobby.rs (MAX_PEERS_PER_ROOM=36, extended SquadStatePacket, start_simulated_party for duo/trio/org_24/org_30/clear over AES-256-GCM packets + 4s loop), p2p_mesh.rs, jev.rs (Top-3 candidates, action_mode, JEV_DIAG, 3-strike 600s breaker, JEV_TEST_ENV_LOCK), compiler.rs (two-tier prompt scaling & rule 2f), router.rs (manage_party wingman tools, Top-3 JEV fallback, +jev provider marker, own-ship negative guard), main.rs (POST /api/party/simulate, rich outbound build_local_squad_pkt, test_v102_party_full_ship_sync_24_org_scaling_wingman_inspect_and_jev_ailive).
- Frontend: types.ts, LauncherExperience.tsx & InspectorPanel.tsx (non-destructive Save for JEV + PLAYER2 + JEV ACTIVE badge + JEV diagnostics readout), PartyModal.tsx (Simulate 2-Buddy Squad / 24-Pilot Org Wing / Stop + filterable 24-peer roster + Inspect Ship), HoloDeck3D.tsx (ally_ship secondary wireframe+shield tactical view, Wingmen (N) popover + orbital stagger + LOD), App.tsx & styles.css (.holo-roster-popover.hud-glass-card fixed positioning & dark cyan scrollbar).
VALIDATE:
- Frontend build (`npm run build`): exit 0, 0 TS errors (4.52s, all chunks < 500 kB).
- Offline Rust suite (`cargo test --offline` with NO_PROXY=127.0.0.1,localhost): 78 passed, 0 failed (5.95s, post-final-edit) including jev_decision_classifier_parses_mock_alpha_decisions_endpoint & test_v102_party_full_ship_sync_24_org_scaling_wingman_inspect_and_jev_ailive (axum mock Player2 + JEV servers & negative guard).
- Packaging (`build-exe.ps1` + `--headless-smoke` + `pefile`): exit 0, dist/AETHER.exe (19.66 MB), CRT_DLL_IMPORTS=0, smoke ok:true.
- Isolated :8786 Chromium 1280x800 QA (demo mode + loopback party sim, AETHER_DATA_DIR=temp): 0 console/uncaught errors, 0 HTTP >=400; Launch/Config confirmed JEV ON coexisting with active provider at 0px overlap; 2-Buddy Sim verified MAVERICK & VALKYRIE-2 guns/missiles + verbatim buddy status reply (MAVERICK at Grim HEX, SHD 68%, HULL 89%, HP 96%, 3x CF-337 Panther, 6/10 missiles) + "Show me my buddy's ship" ally_ship 3D tactical view at 0px overlap; 24-Pilot Org Sim verified 24 peers + search filter + Wingmen (24) · 4 ALERT collapse + fixed .holo-roster-popover clearance (totalOverlapCount=0, gapY=85px above mini-orb, gapY=235px above .bottom-dock). Teardown verified LISTEN_8786=0, TEMP_QA_EXISTS=False, live settings hash unchanged.
REVIEW: All in-scope software requirements done & evidenced; live WAN peer broker, paid OpenRouter JEV HTTP roundtrip, and hardware CIG gRPC frame telemetry disclosed transparently via telemetry_authority ("party_sim" / "gamelog_plus_loadout") & honest scope limits. Fresh-eyes check caught & fixed two pre-close issues (axum mock framing + CSS cascade overlap).
CLOSE: Privacy scan clean; pushing dev & fast-forwarding main (no GitHub Release); syncing GitHub Issue #1 & Project #8. Suggested commit title: feat(party,jev): add bidirectional ship sync, 36-pilot org scaling, party sim, wingman view & parallel JEV
AAR: Triggers: (1) Raw 8 KB TcpListener mock dropped unread bytes on ~45 KB tool POST causing Turn-1 WSAECONNRESET & Turn-2 deadlock in initial test_v102 run; (2) Equal-specificity .hud-glass-card position:relative overrode .holo-roster-popover position:fixed at 1280x800 overlapping mini-orb (122x124px) & .bottom-dock (56x40px) with white native scrollbar. Sustain: Live 1280x800 bounding-box checks + visual screenshot review caught the cascade overlap immediately; loopback AES-256-GCM packet simulation exercised the exact production cipher & router path. Improve approach: Use axum::serve in all local LLM mock tests and qualify floating .hud-glass-card overlays cleanly. Highest-risk evidenced weakness: Sandbox offline network leaves real WAN HiveMQ/Mosquitto NAT traversal and live OpenRouter cloud latency unexercised locally -> guarded with 1800ms JEV timeout, 3-strike 600s breaker & telemetry_authority honesty markers.
```

```text
Task: Plasma-Feathered Gaussian Edge Blending for Holographic HUD Cards & 3D Scene Tags
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE: branch dev @ 2c43645 (origin/dev = origin/main = 2c43645) | live :8785 and user settings untouched; pre-existing .hud-glass-card, .holo-tag, .holo-top-controls .btn, .subtitle-stage.stage-overlay-sub, .shipyard-empty-stage, and .shipyard-callout used crisp 1px borders + unmasked rectangular backdrop-filter seams, and projected 3D planet labels could render directly behind right-hand HUD cards
RECONCILE: searched frontend/src/components/HoloDeck3D.tsx, frontend/src/components/ShipBay3D.tsx, frontend/src/styles.css, and frontend/src/App.tsx for hud-glass-card, holo-tag, holo-bottom-hud, stage-overlay-sub, and shipyard-callout | reused existing isolation stacking and CSS custom-property structure | no capability-map delta | 3-strike: clean | hazard sweep: clean (CSS/layout-only change, zero network/spend/deletion/credential changes)
PLAN: remove hard borders and unmasked rectangular backdrop clips across floating HoloDeck/Shipyard cards, service chips, card buttons, 3D scene labels, and overlay subtitles; replace with two-layer optical plasma (::before radial obsidian+cyan corona with hardware Gaussian blur + ::after intersected X*Y S-curve masked backdrop-filter blur) while preserving razor-sharp phosphor foreground typography; cull 3D projected labels entering .holo-bottom-hud rect and prevent activeLocation card from infringing on .holo-sub | validation: frontend npm run build, cargo test --offline, build-exe.ps1 + PE import check, isolated :8786 Chromium 1280x800 visual + style/overlap verification
IMPLEMENT: frontend/src/components/HoloDeck3D.tsx (hudRef bounds culling for 3D labels, holo-service-chip class, interactive class on telemetry card, removed activeLocation maxWidth 360 override); frontend/src/styles.css (plasmaCloudBreathe + prefers-reduced-motion guard, borderless two-layer optical plasma on .hud-glass-card, .holo-service-chip, .hud-glass-card .btn, .subtitle-stage.stage-overlay-sub, .subtitle-dismiss, .holo-tag variants, .holo-top-controls .btn, .shipyard-empty-stage, and .shipyard-callout variants; widened .holo-sub clearance)
VALIDATE: frontend npm run build -> exit 0 (5.04s, all chunks < 500 kB); cargo test --manifest-path backend-rs/Cargo.toml --offline -> 77 passed, 0 failed (exit 0); build-exe.ps1 -> exit 0 (dist/AETHER.exe 19.29 MB, --headless-smoke ok:true, CRT_DLL_IMPORTS=0); isolated :8786 1280x800 Chromium QA -> 0 console errors, 0 HTTP >=400, 0px overlap across all 4 .hud-glass-card cards & 7 HUD panels (38px clearance from .holo-sub to .holo-bottom-hud, 0 .holo-tag intersections), zero borders & verified ::before blur + ::after intersected-mask backdrop-filter in served stylesheet, visual inspection confirmed crisp text over smooth Gaussian plasma halos; :8786 cleaned up (LISTEN_8786=0)
REVIEW: all requirements done (evidenced); honest visual tradeoff applied: kept foreground text unblurred and compensated contrast with obsidian Gaussian ::before cores behind text so 3D stars/planets do not wash out small HUD metrics
CLOSE: dist/AETHER.exe built cleanly; committing & pushing source to dev and main (no GitHub Release created); suggested commit title: style(ui): blend holographic HUD cards and tags with Gaussian plasma edges
AAR: triggers: none | sustain: separating ::before Gaussian glow from ::after intersected-mask backdrop-filter eliminates rectangular Chrome glass clipping without muddying text | improve approach: confirm Shipyard 3D callout rendering in future visual sweep if ShipBay3D is modified next | improve tools: none needed | No evidenced risk delta
```

```text
Task: Configurable Voice Barge-In, Stop-Phrase Instant Interrupt & Buddy-Chatter Isolation
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE: branch dev @ 9ce458a (origin/dev = origin/main = 9ce458a) | live :8785 and Star Citizen Game.log untouched; pre-existing AetherMicController dropped 100% of audio while speaking, activeAudioCleanupRef triggered browser window.speechSynthesis fallback on abort, /api/chat/stream & /api/tts/speak lacked AbortController, and openWakeWindow(18000) left wake-word open 18s after every reply
RECONCILE: searched frontend/src/utils/voiceCapture.ts (AetherMicController), frontend/src/utils/wakeWord.ts (parseWakeWord), frontend/src/App.tsx (playElevenLabsAudio, drainSpeechQueue, stopSpeechAndClearQueue, sendMessage, subtitles), frontend/src/components/InspectorPanel.tsx (Voice Config), backend-rs/src/config.rs (AetherConfig), backend-rs/src/main.rs (api_update_config), backend-rs/src/llm/router.rs (apply_control_settings_updates) | reused existing AetherMicController RMS loop, subtitle-dismiss chrome, and /api/config pipeline | no capability-map delta | 3-strike: clean | hazard sweep: clean (no new network/spend/deletion/credential surfaces)
PLAN: add echo-compensated sustained speech barge-in (barge_in_enabled, barge_in_hold_ms 400..=5000ms default 1200ms, barge_in_sensitivity_pct 10..=95% default 55%, wake_followup_sec 0..=30s default 6s); pure abort/stop-phrase gate (isStopSpeechCommand) with domain-noun negative guards ("stop the timer", "stop spotify", "stop power"); abortable /api/chat/stream & /api/tts/speak with generation counter (no browserSpeakFallback on "aborted"); UI sliders & Settings -> Config persistence; Escape/PTT/subtitle-dismiss hard cutoffs | validation: cargo test --offline, frontend tsc+vite build, Python pytest, Node unit tests, release build-exe.ps1 + PE import check, isolated :8786 Playwright 1280x800 UI QA
IMPLEMENT: backend-rs/src/config.rs, backend-rs/src/main.rs, backend-rs/src/llm/router.rs (config fields + clamping + voice control update + test_v101_voice_barge_in_and_followup_config_clamping_and_settings_tool); frontend/src/types.ts; frontend/src/utils/wakeWord.ts (isStopSpeechCommand + TranscriptMeta); frontend/src/utils/voiceCapture.ts (BargeInSettings, computeBargeInThreshold, sustained speech accumulator with preRoll preservation & 420ms shortBargeCheck); frontend/src/App.tsx (speechGenRef, AbortControllers, hardInterruptSpeechAndStream, post-barge-in wake-word gate suppressing Discord buddy chatter, configurable follow-up window); frontend/src/components/InspectorPanel.tsx (4 Config tab controls)
VALIDATE: cargo test --manifest-path backend-rs/Cargo.toml --offline -> 77 passed, 0 failed (exit 0); Python pytest tests -> 30 passed (exit 0); Node unit test (esbuild bundle) -> BARGE_IN_UNIT_OK (negative guards & echo/sensitivity math verified); frontend npm run build -> exit 0 (chunks < 500 kB); build-exe.ps1 -> exit 0 (dist/AETHER.exe 19.27 MB, --headless-smoke ok:true, CRT_DLL_IMPORTS=0); isolated :8786 Playwright 1280x800 QA -> 0 console errors, 0 HTTP >=400, 0px DOM overlap across 17 Settings controls & HUD, /api/config persisted barge_in_hold_ms=2400 & wake_followup_sec=0 across reload, "stop talking" showed "VOICE MUTED // STANDING BY" with 0 /api/chat LLM calls & 0 reply bubbles; :8786 cleaned up (LISTEN_8786=0)
REVIEW: all requirements done (evidenced); honest acoustic disclosure noted: software echo compensation on speakers + wake-word gating suppresses accidental buddy replies, while hardware echo cancellation (headset/AEC) remains best for extreme speaker volumes
CLOSE: dist/AETHER.exe built and pushed to dev & main (no GitHub Release created); suggested commit title: feat(voice): add configurable barge-in threshold, stop-phrase gate, and stream/TTS abort
AAR: triggers: none after plan lock | sustain: AbortController + generation token eliminated Web Speech API fallback race cleanly | improve approach: keep browser Playwright subagent evidence paths explicitly host-verified via final screenshot | improve tools: none needed | No evidenced risk delta
```

```text
Task: Star Citizen Universe Location Atlas ("Show me Hurston / Everus Harbor"), Deep Ship Carrier/Fitment Matrix (Carrack / Liberator / Idris), Parallel OpenRouter Jev Intent Router & In-App Party Self-Awareness
Lane: FULL | Timestamp: 2026-12-06 04:50 America/Toronto | Status: SPECIFIED -> VERIFIED (SQLite `universe_locations` + UEX 2.0 multi-endpoint spatial sync, phonetic/fuzzy `"Herston"`/`"Everest Harbor"` resolution + 3D Holo-Deck focus & Location Dossier HUD, `95+` vehicle & carrier bay fitment matrix fixing `Anvil Liberator` mining/vehicle handling + `Carrack`/`Idris`/`Polaris`/`C2` fitment, parallel OpenRouter `typesafe/jev-1.14` `/api/alpha/decisions` classifier + Config UI, `manage_party` self-awareness + updated `STAR_CITIZEN_AND_AETHER_API.md`, `76/76` Rust tests, `30/30` pytest, `19.25 MB` static-CRT `dist\AETHER.exe`, & `1280x800` Chromium QA VERIFIED)

BASELINE: `dev` & `main` @ `fdb7446`; screenshots showed (1) `"show me Herston"` / `"show me Everus Harbor"` (`"Everest Harbor"`) misrouted into `inspect_ship_and_upgrades` (`"I don't have any verified ship or component data for Everest Harbor..."`); (2) `"I want to go mining"` in `Anvil Liberator` claimed `"Your Liberator can't mine or carry a vehicle"` and LLM lacked ship-in-ship/vehicle-in-ship fitment depth across `Carrack`, `Liberator`, `Idris`, etc.; (3) asking about AETHER's Party system wasn't grounded; (4) requested parallel TypeSafe `Jev` (`typesafe/jev-1.14`) via OpenRouter alongside Player2.
RECONCILE: Audited `rag/store.rs`, `integrations/{uex,shipyard}.rs`, `telemetry/tactical.rs`, `llm/{router,mod}.rs`, `rag/compiler.rs`, `config.rs`, `main.rs`, `docs/STAR_CITIZEN_AND_AETHER_API.md`, and `frontend/src/{types.ts,App.tsx,components/HoloDeck3D.tsx,components/InspectorPanel.tsx}`. Verified OpenRouter `POST https://openrouter.ai/api/alpha/decisions` (`typesafe/jev-1.14`) choice schema and UEX Corp 2.0 spatial/vehicle endpoints (`/2.0/{star_systems,planets,moons,space_stations,cities,outposts,poi,vehicles}`).
- Capability-map delta: Added `UniverseAtlas` (`atlas.rs`, SQLite `universe_locations`), `carrier_fitment.rs` (SQLite `universe_vehicles` + multi-bay fitment solver + updated `plan_industrial_operation`), `llm/jev.rs` (parallel OpenRouter `/api/alpha/decisions` router + `jev_enabled`/`jev_model`), `inspect_universe_location` / `query_ship_capabilities` / `manage_party` tools + pre-execution overrides & shipyard->location defense-in-depth redirect, `/api/universe/{locations,sync}`, `/api/shipyard/capabilities`, `/api/llm/jev/test`, `HoloDeck3D` `focus_location` + Location Dossier HUD card, and `Config` tab Parallel Jev UI.
- Standing-Hazard Sweep:
  - Outbound OpenRouter `/api/alpha/decisions` (`jev.rs`): Opt-in (`jev_enabled`), skips cleanly when `openrouter_api_key` is blank, uses DPAPI-encrypted key via HTTPS Bearer auth, capped at `1800ms` timeout, non-blocking `tokio::join!` with zero failure propagation to Player2/chat if unreachable/rate-limited.
  - Outbound UEX 2.0 Spatial & Vehicle Sync (`atlas.rs`, `carrier_fitment.rs`): Read-only GET requests (`9-10s` timeouts, HTTPS `api.uexcorp.space`), rate-limited on `POST /api/universe/sync`, backed by `94` built-in locations + `95` ships/vehicles offline.

PLAN: Extend `store.rs` with `universe_locations` & `universe_vehicles`; create `integrations/{atlas,carrier_fitment}.rs`; update `tactical.rs` industrial planner; create `llm/jev.rs`; add `tool_definitions` `Vec` refactor + 3 tools + parallel Jev & deterministic overrides + shipyard->location redirect; update `compiler.rs` + `docs/STAR_CITIZEN_AND_AETHER_API.md`; add 3D Holo-Deck Location Dossier HUD & Inspector Config Jev controls; verify builds, tests, `dist\AETHER.exe`, and `:8786` Chromium QA; push `dev` & `main` (no Release) and update GitHub Project #8 + Issue #1.
IMPLEMENT:
- Created `backend-rs/src/integrations/{atlas,carrier_fitment}.rs`, `backend-rs/src/llm/jev.rs`.
- Updated `backend-rs/src/{config.rs,integrations/mod.rs,llm/mod.rs,rag/store.rs,rag/compiler.rs,telemetry/tactical.rs,llm/router.rs,main.rs}`, `docs/STAR_CITIZEN_AND_AETHER_API.md`, `build-exe.ps1`, and `frontend/src/{types.ts,App.tsx,components/HoloDeck3D.tsx,components/InspectorPanel.tsx}`.
- Fixed `test_app_state` (`GameLogWatcher::default()`) and `build-exe.ps1` (`NO_PROXY=127.0.0.1,localhost`).
VALIDATE:
- Frontend (`npm run build`): exited `0`, `0` TS errors, max chunk `324.92 kB` (`< 500 kB`).
- `cargo test --offline` (`backend-rs/`, `NO_PROXY=127.0.0.1,localhost`): `76 passed; 0 failed; 0 warnings` (covering `"show me Herston"`, `"show me Everest Harbor"`, shipyard->location defense-in-depth redirect, `Anvil Liberator` `READY_FLEET_CARRIER` mining plan, `Carrack`/`Liberator`/`Idris` fitment + `Hammerhead`-in-`Idris` `DOES_NOT_FIT` negative check, `manage_party`, and `jev.rs` mock `/api/alpha/decisions` HTTP test).
- `python -m pytest tests -q` (`backend/`): `30 passed in 4.37s`.
- Packaging (`build-exe.ps1` + `--headless-smoke` + `pefile`): `dist\AETHER.exe` (`19.25 MB`), `CRT_DLL_IMPORTS=0`, smoke `"ok": true` (`EXIT=0`).
- Isolated `:8786` live server + `1280x800` Chromium QA (`AETHER_DATA_DIR=%TEMP%\aether_qa_daemon`): API verified `LOC1=Everus Harbor`, `LOC2=Hurston`, `CAR_FIT=FITS_VERIFIED`, `LIB_FIT=FITS_VERIFIED`, `IDR_FIT=FITS_VERIFIED`, `TOTAL_LOCS=94`, `TOTAL_VEH=95`; Chromium verified `"Hey Aether, show me Everus Harbor"` focused Hurston + `EVERUS HARBOR` Location Dossier HUD card + Settings Config `Parallel Jev Intent Router` card with `0` console errors, `0` HTTP `>=400`, and `0px` overlap (`final_step_798.png`). Clean teardown verified (`LISTEN_8786=0`, settings SHA256 intact).
REVIEW: All 4 user requirements implemented and evidenced cleanly.
CLOSE: Privacy scan (`STAGED_PRIVACY_HITS=0`), branch push (`origin/dev` + `origin/main`, no live Release), GitHub Project #8 + Issue #1 updated. Suggested commit title: `feat(universe): add UEX spatial atlas, carrier fitment matrix & parallel OpenRouter Jev router`
AAR: Triggers: (1) Duplicate `list_economy_terminal_rows` paste on shared `tx.commit()` target & `lobby.status_json(true)` arg; (2) 2 pre-existing tests flaked on Hurston host `Game.log` until isolating `test_app_state` with `GameLogWatcher::default()`; (3) `build-exe.ps1` `--headless-smoke` needed `NO_PROXY` under sandbox proxy; (4) `windows_subsystem="windows"` headless server needed `Start-Process` + `WaitForExit()` inside daemon. Sustain: Phonetic normalization + defense-in-depth shipyard->atlas redirect ensures even drifting LLMs never misclassify POIs as ships. Improve approach: Use unique multi-line targets when editing `store.rs` and isolate host `Game.log` in all test helpers. Highest-risk evidenced weakness: Sandbox outbound proxy blocked live remote UEX 2.0 sync (`uex_synced: 0`), verified via offline `94`/`95` seed + UEX JSON parser code paths (`PARTIAL` for live remote UEX HTTP count; full remote UEX sync runs automatically on direct internet).
```

```text
Task: Dynamic Custom AI Rename & Wake-Word ("Hey Ted") + Full Ship Power Distribution MFD, SC 4.x Keybind Dispatch & GitHub Project #8 Sync
Lane: FULL | Timestamp: 2026-12-06 04:01 America/Toronto | Status: SPECIFIED -> PARTIAL (Custom AI rename/wake-word, Whisper vocabulary prompt, PowerModal MFD, SC 4.x `spaceship_power` XML parsing, `73/73` Rust tests, `30/30` pytest, `18.69 MB` static-CRT EXE, & `1280x800` Chromium UI VERIFIED; live in-cockpit `StarCitizen.exe` Win32 `SendInput` & live CIG gRPC `annunciators` hardware flight proof -> PARTIAL)

BASELINE: `dev` @ `8991fbb`, `main` @ `647c07c`; user reported (1) changing AI name e.g. `"Hey, your name is Ted"` still required `"Hey Ether"` to wake; (2) needed real-time ship power distribution visibility + full AI control over ship power/subsystems; (3) push latest code to `dev`/`main` (NOT a live GitHub Release) and keep everything documented on GitHub Project #8.
RECONCILE: Inspected retail `<StarCitizen>\LIVE\Bin64\StarCitizen.exe` (`49` `v_power_*`/`v_engineering_*`/`v_shield_*` bindings) and `actionmaps.xml` (`spaceship_power` + `spaceship_defensive` + `kb1_ ` HOSAS unbinds), `wakeWord.ts`, `tts.rs`, `audio_engine.rs`, `keybinds.rs`, `simulator.rs`, `grpc_stream.rs`, `actions.rs`, and `router.rs`.
- Capability-map delta: Added deterministic `apply_inline_identity_directive`, Whisper `prompt` STT biasing, dynamic `parseWakeWord` short/multi-word matcher, `ShipPowerState` + `PowerControlCommand`, Win32 foreground-gated `SendInput` SC 4.x power/shield keybind bridge, `/api/power/{status,control}`, `manage_ship_power` tool + fallback router, and interactive `PowerModal.tsx` MFD.
- Standing-Hazard Sweep:
  - Win32 Keybind Injection (`keybinds.rs::dispatch_to_starcitizen` / `send_sc_foreground_input`): Opt-in gated behind `keybind_bridge_enabled`; uses EAC-safe `CreateToolhelp32Snapshot` + `GetForegroundWindow` -> `GetWindowThreadProcessId` == `StarCitizen.exe` PID (zero `OpenProcess` / memory access), suppresses input immediately whenever `StarCitizen.exe` is offline or in background, respects `kb1_ ` explicit HOSAS unbinds, and caps `repeat_taps <= 8`.
  - Voice Identity Rename (`apply_inline_identity_directive`): Rejects question forms (`"what is your name?"`), stop-words, >3 words, or >24 chars; only modifies `config.persona.ai_name` (protected keys unchanged).

PLAN: Wire inline rename + Whisper STT `prompt` + `wakeWord.ts` custom/short-name matching + instant `configRef` sync; add `ShipPowerState` + CIG gRPC `annunciators` overlay + Win32 `SendInput` SC 4.x `spaceship_power` actions + `/api/power/*` + `manage_ship_power`; build `PowerModal.tsx` MFD; verify via unit/parity tests, static-CRT build, and isolated `:8786` Chromium UI; push `dev` & `main` (no Release) and sync GitHub Project #8 + Issue #1.
IMPLEMENT:
- Updated `backend-rs/src/voice/{audio_engine.rs,tts.rs}`, `frontend/src/utils/wakeWord.ts`, `backend-rs/src/telemetry/{keybinds.rs,simulator.rs,grpc_stream.rs,actions.rs}`, `backend-rs/src/rag/compiler.rs`, `backend-rs/src/llm/router.rs`, `backend-rs/src/main.rs` (incl. `test_custom_ai_rename_wake_word_and_full_ship_power_control`), and `frontend/src/{types.ts,App.tsx,components/HoloDeck3D.tsx,components/SettingsModal.tsx,components/InspectorPanel.tsx}`.
- Created `frontend/src/components/PowerModal.tsx`.
VALIDATE:
- Frontend (`npm run build`): `0` TS errors (`PowerModal` `10.52 kB`, max chunk `three-engine` `324.92 kB`, all `< 500 kB`).
- `parseWakeWord` unit check (`esbuild` + `node`): `"Hey Ted, ..."` & `"Hey Tad, ..."` -> `matched: true`; `"Hey Ether, ..."` (`aiName="Ted"`) -> `matched: false`.
- `cargo test --offline` (`backend-rs/`, `NO_PROXY=127.0.0.1,localhost`): `73 passed; 0 failed; 0 warnings`.
- `python -m pytest tests -q` (`backend/`): `30 passed in 6.21s`.
- `.\build-exe.ps1`: exit `0`, live user `dist\AETHER.exe` preserved untouched -> staged `dist\AETHER-latest.exe` (`18.69 MB`), `--headless-smoke` exit `0` (`port: 18890`, `root_status: 200`), `CRT_DLL_IMPORTS=0 []`.
- Isolated `:8786` HTTP + `1280x800` Chromium QA (`AETHER_DATA_DIR=%TEMP%\aether_ted_power_qa`): `"Hey, your name is Ted"` updated HUD prompt (`Say “Hey Ted”`) and dock placeholder (`Message Ted...`), `PowerModal` (`ATTACK · WPN`, `SHIELD GENERATORS PWR ON/OFF/ON`, `BALANCED`) passed with `0` console errors, `0` HTTP `>=400` responses, and `0px` overlap across `55` controls (`final_step_776.png`). Clean teardown verified (`LISTEN_8786=0`, `QA_EXISTS=False`, settings SHA256 & `Game.log` preserved).
REVIEW: Custom wake-word rename + full Ship Power MFD + SC 4.x keybind parser verified; live cockpit `StarCitizen.exe` foreground flight test marked as `PARTIAL -> VERIFIED` real-environment witness.
CLOSE: Committed & pushed to `origin/dev` and fast-forwarded `origin/main` (no live GitHub Release/tag published); GitHub Project #8 & Issue #1 synced via signed-in browser inspector. Suggested commit title: `feat(copilot): add custom AI wake-word renaming & full ship power MFD`
AAR: Triggers: 1 Rust macro recursion limit fix (`#![recursion_limit = "256"]`), 1 sync-vs-async helper refactor (`execute_manage_ship_power_sync`), 1 `keybinds.rs` `&str` annotation, 1 TS `async` callback fix (`void fetchConfigAndVoices().then(...)`), and 1 `KILL_POWER_RE` wording adjustment (`"kill all ship power"`). Sustain: Inspecting real `StarCitizen.exe` strings & `actionmaps.xml` upfront prevented inventing non-existent SC 4.x power actions, and live `:8786` Chromium testing proved instant UI rename + `0px` Power MFD fit. Highest-risk evidenced weakness: CIG gRPC telemetry does not expose raw MFD capacitor percentages (only subsystem annunciators), so AETHER displays `COMMANDED TELEMETRY` honestly when hardware values come from commanded state vs. live annunciators.
```

```text
Task: GitHub Main Promotion + Zero-Signup E2E Encrypted In-App Party, Friend Codes, Invites & Live 3D Map Sync
Lane: FULL | Timestamp: 2026-12-06 03:29 America/Toronto | Status: SPECIFIED -> PARTIAL (GitHub `main` fast-forward `647c07c`, zero-warning Rust `72/72` & Python `30/30` tests, `18.47 MB` static-CRT EXE, TLS 1.3 reachability probe `broker.emqx.io:8084`, 2-process `:8786 <-> :8787` MQTT-WS sync + `Game.log` location sync, and `1280x800` Chromium verification VERIFIED; live 2-household Star Citizen WAN flight session named missing real-world witness -> PARTIAL)

BASELINE: `dev` at `647c07c`, `main` at `003ec61`; 71/71 Rust & 30/30 Python tests passing. User requested: (1) confirm GitHub has the latest version (`main` updated to `647c07c`); (2) an in-app Friend Code + Party Invite + real-time location sync on the 3D Holo-Deck map with zero signups, zero external accounts, and $0 paid/self-hosted infrastructure.
RECONCILE: Audited `config.rs`, `rag/store.rs`, `security.rs`, `network/lobby.rs`, `network/p2p_mesh.rs`, `main.rs`, `llm/router.rs`, `types.ts`, `HoloDeck3D.tsx`, and `App.tsx`. Reused existing `tokio-tungstenite`, `aes-gcm`, `hkdf`, `GameLogWatcher`, `LiveGrpcTelemetryState`, and `EncryptedLobbyClient` (avoiding new Cargo crates).
- Capability-map delta: Added `friend_code` (`FRIEND-XXXX-XXXX-XXXX`), SQLite `party_friends`, pure-Rust MQTT v3.1.1-over-TLS WebSocket transport (`internet_free` default broker pool), E2E-encrypted `FriendInboxService` one-click invites, live `Game.log` + gRPC `build_local_squad_pkt` sync, `PartyModal`, moon-exact `resolveBodyAnchor` 3D map pins, and `my friend`/`wingman` voice route targeting.
- Standing-Hazard Sweep:
  - Network (`DEFAULT_FREE_MQTT_BROKERS`, `FriendInboxService`, `EncryptedLobbyClient`, `is_valid_relay_url`): Public anonymous MQTT brokers (`wss://broker.emqx.io:8084/mqtt`, `wss://broker.hivemq.com:8884/mqtt`, `wss://test.mosquitto.org:8081/mqtt`) enforce TLS (`wss://`) in production, `MAX_WIRE_BYTES = 4096`, `6s` connect / `5s` `CONNACK` timeouts, `20s` keepalive, `3s` reconnect backoff, and `is_valid_relay_url` SSRF rejection for private/link-local non-loopback `ws://` targets.
  - Crypto & Privacy (`derive_lobby_keys`, `derive_friend_inbox_keys`, `AES-256-GCM` + `HKDF-SHA256`): Brokers only observe opaque SHA-256 topic hashes (`aether/sc/party/<32-hex>`, `aether/sc/inbox/<32-hex>`) and base64 `AES-256-GCM` ciphertext AAD-bound to the topic token, with `30s`/`60s` timestamp skew guards, `1024`-entry nonce replay cache, `MAX_PENDING_INVITES = 16`, `#[serde(deny_unknown_fields)]`, and `sanitize_squad_token` field caps.
  - Persistence & Local API (`party_friends`, `/api/party/*`): Localhost `Host` DNS-rebinding & `Origin`/`Sec-Fetch-Site` CSRF middleware; zero secrets or raw WAN IPs broadcast over MQTT-WS.
  - Spend / Deletion / Credentials: $0 anonymous MQTT-over-WSS (zero API keys/accounts required); delete limited strictly to user-saved `party_friends` entries (`WHERE friend_code = ?1`).

PLAN: Fast-forward `origin/main` to `647c07c`; implement persistent `friend_code` + `party_friends` SQLite CRUD; build zero-signup E2E-encrypted MQTT-over-WSS `EncryptedLobbyClient` + `FriendInboxService` + `/api/party/*` + live `Game.log`/`gamelog` packet builder; build `PartyModal`, HUD invite pill, `.bottom-dock` toggle, moon-exact `HoloDeck3D` markers, and voice routing to party allies; verify with mock MQTT-WS Rust test, Python parity, static-CRT build, outbound TLS 1.3 probe, 2-process `:8786 <-> :8787` QA, and `1280x800` Chromium inspection.
IMPLEMENT:
- Promoted `main` & `origin/main` via `--ff-only` to `647c07c` and returned to `dev`.
- Updated `backend-rs/src/config.rs`, `rag/store.rs`, `security.rs`, `network/lobby.rs`, `network/p2p_mesh.rs`, `llm/router.rs`, and `main.rs` (including `test_zero_signup_mqtt_ws_party_sync_friend_invites_and_gamelog_location`).
- Created `frontend/src/components/PartyModal.tsx` and updated `frontend/src/{types.ts,components/HoloDeck3D.tsx,App.tsx}`.
VALIDATE:
- `npm run build` (`frontend/`): exit `0` (`PartyModal` `14.86 kB`, max chunk `three-engine` `324.92 kB`, all chunks `< 500 kB`).
- `cargo test --offline` (`backend-rs/`, `NO_PROXY=127.0.0.1,localhost`): `72 passed; 0 failed; 0 warnings`.
- `python -m pytest tests -q` (`backend/`): `30 passed in 13.48s`.
- `.\build-exe.ps1`: exit `0`, `dist\AETHER.exe` (`18.47 MB`), `--headless-smoke` exit `0` (`port: 18890`, `root_status: 200`), `CRT_DLL_IMPORTS=0 []`.
- Outbound WAN probe to `broker.emqx.io:8084`: `OUTBOUND_MQTT_WSS=TLS_OK_Tls13`.
- Isolated 2-process (`:8786` `ALPHA-LEAD` @ `ArcCorp | Baijini Point` <-> `:8787` `NOVA-WING` `Drake Cutlass Black` @ `Crusader | Grim HEX (Yela Belt)`, shard `pub_us_042`) over local MQTT-WS QA broker (`:18884`): `:8787` encrypted invite queued (`A_PENDING=1`), `1280x800` Chromium inspection (`final_step_758.png`) confirmed `0` console errors, `0px` overlap across incoming invite pill, `PartyModal` (`FRIEND-...`, `AETHER-...`, `NOVA-WING`, `SAME SHARD`), and 3D HoloDeck focus (`CRUSADER`, `Yela Belt`, `SAME SHARD`, `PLOT ROUTE TO NOVA-WING`), plus clean teardown (`LISTEN_8786=0`, `LISTEN_8787=0`, `LISTEN_18884=0`, settings SHA256 & live `Game.log` preserved).
REVIEW: All planned implementation, crypto/SSRF/replay guards, build gates, and UI checks verified; live 2-household WAN playtest across remote PCs marked as remaining `PARTIAL -> VERIFIED` witness.
CLOSE: Committed cleanly to `dev` and pushed to `origin/dev`; `origin/main` updated earlier to `647c07c` (ready for user fast-forward approval to include the new Party & Friend Sync commit). Suggested commit title: `feat(party): add zero-signup E2E encrypted friend codes, invites & live map sync`
AAR: Triggers: initial Rust compile fixes (`uuid::Uuid`, `generate_invite_code`, immutable `Arc` in test), TS props (`relay_source`, `focus_ally`), and QA config key typo (`sc_install_path` -> `star_citizen_exe_path`) corrected immediately. Sustain: E2E-encrypting MQTT-WS payloads with HKDF topic hashing achieves $0 zero-account WAN sync without exposing plaintext telemetry to public brokers, and 2-process + Chromium testing caught exact live-path config keys early. Improve tools: none needed (scratch `mock_mqtt_ws.py` verified local WebSocket `mqtt` subprotocol end-to-end). Highest-risk evidenced weakness: shared public MQTT brokers rely on external free availability -> mitigated by automatic 3-broker failover (`emqx`/`hivemq`/`mosquitto`) + optional custom WSS relay + UDP P2P fallback.
```

```text
Task: Mining & Salvage Operations Planner + Real Conciseness / Verbosity Enforcement
Lane: FULL | Timestamp: 2026-12-04 00:59 America/Toronto | Status: SPECIFIED -> VERIFIED

BASELINE: git dev at d50714b (main at 003ec61); 69/69 Rust & 30/30 Python tests passing. User reported: (1) AETHER needed built-in mining & salvage game-plan assessment for casual requests ("I want to go mining" / "salvage") without relying on exposed in-game mobiGlas missions; (2) asking AETHER to make its answers more concise did not actually shorten replies.
RECONCILE: Audited `backend-rs/src/config.rs`, `backend-rs/src/rag/compiler.rs`, `backend-rs/src/telemetry/tactical.rs`, `backend-rs/src/llm/router.rs`, and `backend-rs/src/main.rs`. Root causes `[REPRODUCED]`: (a) `router.rs` hardcoded `max_toks` (`420`/`560`) and Turn-2 `relay_guidance` sentence counts regardless of `persona.verbosity_pct`, and had no deterministic spoken verbosity directive handler or slider/label sync; (b) `analyze_mining_rock` only handled rock-math inputs, leaving general mining/salvage prompts ungrounded without any operations planner. Capability-map delta: added contract-free `plan_industrial_operation` (Mining & Salvage Game Plan engine) and end-to-end verbosity enforcement across config sync, prompt compilation, `max_tokens`, Turn-2 relay, SSE stream caps, and sentence budgeting.
PLAN: Add bidirectional `verbosity_pct <-> verbosity` sync (`config.rs`, `main.rs`), `verbosity_pct`-driven `verbosity_rule` + Rule `2c` (`compiler.rs`), `plan_industrial_operation` (`tactical.rs`, expanding `ASTRO_NODES` belt/Lagrange aliases), `apply_inline_verbosity_directive` + `effective_max_tokens` + `enforce_concise_sentence_budget` + `detect_industrial_fallback_tool` + Turn 1/2/SSE/demo wiring (`router.rs`), and 2 comprehensive Rust test suites (`main.rs`), then verify via unit/parity tests, static-CRT EXE build, and isolated `:8786` HTTP + `1280x800` Chromium QA.
IMPLEMENT:
- Updated `backend-rs/src/config.rs` (`sync_verbosity_from_pct`, `sync_verbosity_pct_from_label`) and `backend-rs/src/main.rs` (bidirectional sync in `api_persona_post`, `api_persona_sliders`, `api_persona_interview_complete` + added `test_industrial_mining_and_salvage_game_plans_and_collisions` & `test_verbosity_concise_directive_persists_and_enforces_budget`).
- Updated `backend-rs/src/rag/compiler.rs` (tiered `HARD CONCISENESS LOCK` / `Concise` / `Voice-first` / `Detailed` rules driven by `verbosity_pct`, Rule `2c` `plan_industrial_operation`, `Verbosity Mode` header).
- Updated `backend-rs/src/telemetry/tactical.rs` (added `plan_industrial_operation` evaluating empty hull `SHIP_UNKNOWN`, carrier Prospector/ROC rentals, owned hangar miners/salvagers, Stanton/Pyro/Nyx zones, `2,000` RS panel salvage tip, refinery/TDD hubs, live SQLite UEX price enrichment, 3-step plans, and `concise_summary`/`full_briefing`).
- Updated `backend-rs/src/llm/router.rs` (tool definition/executor + `detect_industrial_fallback_tool` + collision guards + `apply_inline_verbosity_directive` + dynamic `effective_max_tokens` + `enforce_concise_sentence_budget` + Turn-2/SSE/demo wiring).
VALIDATE:
- `cargo test --offline` (`backend-rs/`): 71 passed, 0 failed, 0 compiler warnings.
- `python -m pytest tests -q` (`backend/`): 30 passed.
- `.\build-exe.ps1`: exit 0 (`tsc -b && vite build` 1594 modules in 4.10s -> 0 errors), `dist/AETHER.exe` (17.98 MB), `--headless-smoke` exit 0, `CRT_DLL_IMPORTS= 0 []`.
- Isolated `:8786` HTTP + Chromium `1280x800` QA (`AETHER_DATA_DIR=%TEMP%\aether_ind_concise_qa_8786`, demo mode): `"I want to go mining"` returned `Yela`/`CRU-L1` game plan (`929` chars -> `413` chars in concise mode); `"I want to go salvage"` returned `2,000` RS panel + `Orison TDD` plan (`940` chars); `"make your answers more concise"` locked `verbosity_pct` to `15%` (`CONFIRMED`, `config_updated`, `0px` overlap across HUD & `Persona` tab slider screenshot `final_step_747.png`, `0` HUD console errors, `0` HTTP `>=400` errors); `"set a route to Yela"` held cleanly at confirmation gate. Clean teardown verified (`LISTEN_8786=0`, `QA_DIR_EXISTS=False`, live `aether_settings.json` SHA256 & `Game.log` intact).
REVIEW: All planned requirements & negative/collision guards verified. Honest EAC boundary preserved (`plan_industrial_operation` builds contract-free sandbox game plans from ship telemetry, hangar fleet, location, and SQLite UEX prices because SC does not expose mobiGlas contracts).
CLOSE: Ready to push strictly to `origin/dev` (`main` untouched at `003ec61`). Suggested commit title: `feat(copilot): add mining & salvage operations planner and enforce concise verbosity`
AAR: Triggers: 2 minor unit-test helper signature fixes in `main.rs`, `pytest` path lookup (`backend/tests`), and `IsDaemon` GUI-subsystem blocking via `| Out-Host` + checking `.engine` instead of `.ok` on `/api/health`. Sustain: testing both positive & negative fallback collisions (`analyze_mining_rock` vs `plan_industrial_operation` vs `economy_market_data` vs `plan_quantum_route`) and pairing HTTP telemetry with live `1280x800` Chromium verification. Highest-risk evidenced weakness: none.
```

```text
Task: Multi-Turn Trade Route Allocation & Spoken Quantum Route Confirmation Gate
Lane: FULL | Timestamp: 2026-12-04 00:32 America/Toronto | Status: SPECIFIED -> VERIFIED

BASELINE: git dev at 1683513 (main at 003ec61); 67/67 Rust & 30/30 Python tests passing. User reported: (1) asking to optimize a trade route repeatedly asked for budget allocation even after saying "a million", and kept nagging about legal cargo instead of asking next missing slot (starting area / ship); (2) needed voice/UI confirmation when saying "set a route to Hurston" before plotting the quantum route.
RECONCILE: Audited `backend-rs/src/llm/router.rs`, `backend-rs/src/telemetry/actions.rs`, `backend-rs/src/telemetry/tactical.rs`, `backend-rs/src/main.rs`, and `frontend/src/App.tsx`. Root causes `[REPRODUCED]`: (a) `BUDGET_RE` only matched digit+suffix/currency strings and ignored spoken "a million" / "credits"; (b) `start_planning` unconditionally pushed `"risk_or_commodity_preference"`, wiped prior `PLANNING` slots on partial follow-ups, and `"optimize a trade route"` missed `wants_trade_start`; (c) `plan_quantum_route` had no `ActionExecutor` confirmation gate or spoken fallback detector. Capability-map delta: strengthened multi-turn economy slot-filling and added navigation confirmation gate.
PLAN: Add `parse_spoken_budget_auec` + short station/moon aliases + "anywhere" start handling + `PLANNING` slot preservation & auto-promotion once core slots are filled; add `queue_quantum_route_confirmation` (`quantum_route` kind in `ActionExecutor`) + `detect_quantum_route_fallback_tool` + `api_confirm_action` UI command forwarding + obsidian-teal HUD confirmation pill (`App.tsx`). Verify via new unit tests, `pytest`, `vite build`, native `.exe` build, and isolated `:8786` Chromium QA.
IMPLEMENT:
- Updated `backend-rs/src/llm/router.rs`: added `parse_spoken_budget_auec`, short location aliases in `extract_terminal_or_location_with_ctx`, multi-turn `PLANNING` slot merging (defaulting `allow_illegal = false` without re-asking), auto-promotion on core readiness, `detect_quantum_route_fallback_tool` (before economy fallback & inside `demo_reply`), confirmation gating in `plan_quantum_route`, and token-length-guarded `check_spoken_confirmation_shortcut` (`<= 8` tokens).
- Updated `backend-rs/src/telemetry/actions.rs` (`queue_quantum_route_confirmation` + `confirm_pending` `ui_command` propagation), `backend-rs/src/main.rs` (`api_confirm_action` WS broadcast + `test_trade_plan_natural_million_credits_no_loop_and_partial_merge` + `test_quantum_route_voice_confirmation_gate_and_holodeck_plot`), and `frontend/src/App.tsx` (teal `Orbit` pill styling + `applyUiCommand` on confirmation receipt).
VALIDATE:
- `npm run build` (`frontend/`): 0 errors (1594 modules).
- `cargo test --offline` (`backend-rs`): 69 passed, 0 failed, 0 compiler warnings.
- `python -m pytest tests -q` (`backend/`): 30 passed.
- `.\build-exe.ps1`: exit 0, `dist/AETHER.exe` (17.87 MB), `--headless-smoke` exit 0, `ALL_CRT_DLL_HITS: []`, `WEBVIEW2_SIDECAR_EXISTS: False`.
- Isolated `:8786` Chromium `1280x800` QA (`AETHER_DATA_DIR=%TEMP%\aether_nav_trade_qa_8786`, demo mode): typing `"set a route to Hurston"` surfaced floating pill `Confirm Quantum Route -> Hurston (Lorville / Everus)?` (`Stanton · 30.3 Gm · ~2m 48s`) with `0px` overlap; clicking `Confirm` dismissed pill, switched to 3D HoloDeck, and plotted `Crusader -> Hurston` (`30.26 Gm`, `2m 48s`) with `0` HUD console errors and `0` HTTP `>=400` responses. Clean teardown verified (`QA_DIR_EXISTS=False`, `LISTEN_8785=0`, `LISTEN_8786=0`, live settings & `Game.log` preserved).
REVIEW: All planned requirements verified with deterministic unit tests, release binary build, and real `1280x800` Chromium inspection. Honest EAC boundary noted: confirming sets and plots the quantum route in AETHER's 3D HoloDeck (Star Citizen does not expose an EAC-safe external waypoint setter for the in-game F2 Starmap).
CLOSE: Committed & pushed cleanly to `origin/dev` (`main` untouched at `003ec61`).
AAR: Triggers: 1 minor test fixture key fix (`v4["active_plan"]["status"]`), resolved cleanly on retry. Sustain: deterministic multi-turn conversation unit tests plus live end-to-end Chromium verification of confirmation-gated UI commands. Highest-risk evidenced weakness: none.
```

```text
Task: Phase 2/3 Feature & Infrastructure Sprint — SPEC-007 Live CIG gRPC h2c Decoder, Local Offline whisper.cpp/GGML Manager, Ship Builder Polish, 8-Tab Hype Deck & Windows CI
Lane: FULL | Timestamp: 2026-12-04 00:12 America/Toronto | Status: SPECIFIED -> VERIFIED

BASELINE: git dev at 30abd9f (main at 003ec61); 65/65 Rust & 30/30 Python tests passing; live AETHER.exe running on :8785 (preserved untouched). `GrpcBridge` reported `proto_loaded: false`, `VoiceEngine::transcribe_audio` lacked direct loopback `whisper-server`/`whisper-cli.exe` + GGML model downloaders, `.github/` CI did not exist, `docs/index.html` showed 4 legacy tabs, and Ship Builder had 2 minor label-spacing tightness items at 1280x800.
RECONCILE: Reused `is_loopback_endpoint`, `constant_time_hex_eq`, `ShipTelemetry`, and `VoiceEngine::transcribe_audio` rather than adding external crates or duplicate helpers. Verified `#[folder = "../frontend/dist"]` in `main.rs` requires building `frontend/` before `cargo test` inside CI. Capability-map delta: strengthened telemetry bridge (`SPEC-007`), offline STT options (`SPEC-002`), CI automation, and public showcase docs.
PLAN: Implement pure-Rust HTTP/2 h2c `TelemetryStream` client + `sc.game.telemetry.v1` protobuf wire decoder (`grpc_stream.rs`, `SPEC-007`), add 3-tier local Whisper priority (`local_whisper_url` -> `whisper-cli.exe` -> Player2) + verified HF LFS SHA-256 GGML downloader (`tiny.en`/`base.en`), fix Ship Builder callout/hangar-bar truncation CSS, upgrade `docs/index.html` to 8 tabs, add `.github/workflows/ci.yml`, and verify via unit/parity tests, static-CRT EXE build, isolated `:8786`/`:8787` Chromium QA, and privacy scan.
IMPLEMENT:
- Created `backend-rs/src/telemetry/grpc_stream.rs` (`MAX_PROTO_DEPTH=8`, `MAX_GRPC_FRAME_BYTES=1 MiB`, loopback-only `stream_once_over_h2c`, `decode_telemetry_stream_response`, `apply_cig_delta_to_ship`, `LiveGrpcTelemetryState`) & `docs/specs/SPEC-007-live-cig-grpc-telemetry-decoder.md`; wired into `telemetry/mod.rs`, `grpc_bridge.rs` (`proto_loaded: true`), `docs/specs/README.md`, and `main.rs` (`GET /api/grpc/stream-status`, quiet background poller while `StarCitizen.exe` runs, 17 Hz overlay).
- Updated `config.rs`, `voice/audio_engine.rs`, `voice/tts.rs`, and `main.rs` (`GET /api/audio/whisper/status`, `POST /api/audio/whisper/download-model`) for loopback `whisper-server`, allowlisted `whisper-cli.exe`, and constant-time SHA-256 verified HF LFS downloads.
- Polished `frontend/src/styles.css` (`.callout-head` 8px gap + ellipsis, `.hangar-bar-status` ellipsis), refreshed `docs/index.html` (`v0.10.0 dev`, 8-tab `#hud` grid), refreshed `docs/assets/aether-shipyard-hardpoints.png`, and added `.github/workflows/ci.yml`.
VALIDATE:
- `npm run build` (`frontend/`): 0 errors (1594 modules).
- `python -m pytest tests -q` (`backend/`): 30 passed.
- `cargo test --offline` (`backend-rs`): 67 passed, 0 failed, 0 warnings (incl. `test_spec007_cig_grpc_h2c_stream_and_protobuf_wire_decoder` & `test_local_whisper_server_and_verified_ggml_model_download`).
- `.\build-exe.ps1`: exit 0; live running `dist/AETHER.exe` (:8785) preserved untouched -> staged `dist/AETHER-latest.exe` (17.79 MB), `--headless-smoke` exit 0, `LATEST_CRT_DLL_HITS: []`, `WEBVIEW2_SIDECAR_EXISTS: False`.
- Isolated `:8786` (`AETHER-latest.exe`) + `:8787` (`docs/`) live QA: `GET /api/grpc/stream-status` `200`, `GET /api/audio/whisper/status` `200`, invalid model `400`, non-loopback `local_whisper_url` `400`; `1280x800` Chromium verified `8px` callout gap & `6px` hangar-bar gap (`0px` overlap), `8/8` Hype Deck tabs loading cleanly (`200`, `0` broken images, `0` HUD console errors); exact CI `privacy-gate` snippet passed (`PRIVACY_SCAN_HITS= 0`). Clean teardown verified (`LISTEN_8786=0`, `LISTEN_8787=0`, live `:8785` untouched).
REVIEW: All planned deliverables implemented and verified against real builds, tests, and rendered 1280x800 UI. `dist/AETHER.exe` swap deferred cleanly while live user instance owns the lock.
CLOSE: Committed & pushed strictly to `origin/dev` (`main` untouched at `003ec61`). Remaining items strictly require live in-game flight session (`PARTIAL` -> `VERIFIED`) or release approval (`dev` -> `main`, `v0.10.0` release).
AAR: Triggers: 1 compile typo (`hydration_pct` on `PlayerVitals`, fixed immediately) + CI regex false-positive on `C:\Users\You\` placeholder caught via local CI execution + running `dist/AETHER.exe` lock handled without touching user session. Sustain: testing CI regexes locally in `pwsh` before pushing and preserving active user binaries via `AETHER-latest.exe` staging. Highest-risk evidenced weakness: none (all new wire decoders & downloaders bounded and SSRF/hash-verified).
```

```text
Task: GitHub README 1280x800 Showcase Gallery & Status Audit | Lane: LIGHT | Status: VERIFIED | Timestamp: 2026-12-03 23:28 America/Toronto
BASELINE & RECONCILE: dev at 2a214fc; docs/assets held 4 legacy PNGs; README Roadmap stopped at v0.9.5 while SPEC-001..006 & QOL pass already landed on dev. no capability-map delta
PLAN & EDIT: Capture 3 new clean 1280x800 PNGs on isolated :8786 + promote verified Ship Builder hardpoint capture into docs/assets/{aether-cig-api-monitor,aether-cig-proto-extractor,aether-shipyard-hardpoints,aether-systems-deck}.png; update README.md gallery, test counts, and Roadmap.
VALIDATE & CLOSE: Visually inspected all 4 PNGs via read_file (0 personal handles/local paths, 0 UI overlap, 0 console/page/HTTP >=400 errors); clean :8786 teardown verified; staged privacy scan passed (STAGED_PRIVACY_HITS=0); pushed strictly to dev (main untouched at 003ec61).
AAR: CLEAN: no AAR trigger fired; no durable lesson or risk delta.
```

```text
Task: Ship Builder Crash Investigation & App-Wide QOL Stability Pass
Lane: FULL | Timestamp: 2026-12-03 05:37 America/Toronto | Status: SPECIFIED -> VERIFIED

BASELINE: git dev at 003ec61 (aligned with main); baseline backend tests 30/30 passing; user reported clicking Ship Builder crashed the app. Host inspection showed Desktop shortcut pointing to an older legacy AETHER binary (`11/25/2026`, ~23.8 MB) rather than current workspace `dist/AETHER.exe`; no crash log in `%LOCALAPPDATA%/AETHER/data/aether_desktop.log` (0 bytes).
RECONCILE: Audited `frontend/src/{main.tsx,App.tsx,styles.css,components/ShipBay3D.tsx,components/HoloDeck3D.tsx,components/JarvisCore3D.tsx,components/InspectorPanel.tsx}` and `backend-rs/src/{main.rs,desktop.rs,voice/tts.rs,network/lobby.rs,integrations/shipyard.rs}`. Identified: (1) zero React `ErrorBoundary` around stages/modals; (2) unguarded `new THREE.WebGLRenderer(...)`, `powerPreference: "high-performance"` on Ship Builder, missing `webglcontextlost`/`webglcontextrestored` guards, and missing GPU resource/context disposal; (3) Ship Builder 30 Hz `setCallouts([...])` re-render storm + in-JSX sorting + unguarded `.stats`/`.shops`/`.slot_groups`/`anchor_3d`/`.toFixed()` calls; (4) `118` non-test `.lock().unwrap()` calls in `backend-rs/src/main.rs`, unsafe UTF-8 byte-slice indexing in `tts.rs`, `lobby.rs`, and `shipyard.rs`, and no release panic log hook. Capability-map delta: strengthened frontend ErrorBoundary/WebGL resilience and backend panic/UTF-8 hardening.
PLAN: Bounded QOL stability pass across React stage/modal ErrorBoundaries, WebGL safe initialization/disposal + 2D fallback, Ship Builder frame throttling and null guards, `UX-011` dark modal scrollbars, Rust mutex poison tolerance, UTF-8 safe string slicing, release panic logger (`aether_crash.log`), Rust/Python/Vite/native EXE build verification, isolated `:8786` fuzz sweep, and `1280x800` Chromium UI stress QA. Preserve live `:8785` settings and host files outside repo.
IMPLEMENT:
- Created `frontend/src/components/ErrorBoundary.tsx` (stage/modal reset-key boundary with Retry + Return to Core fallback UI) and `frontend/src/utils/webglSafe.ts` (`createSafeWebGLRenderer`, `attachWebGLContextGuards`, `disposeObject3D`, `disposeWebGLResources`, `safeFetchJson`).
- Updated `ShipBay3D.tsx` (2D Blueprint Mode fallback on WebGL failure/context loss, `disposeObject3D` on geometry swaps, callout projection throttled to `frame % 3 === 0` with `> 0.75px` delta check, memoized sorting, null-safe stats/shops/anchor guards, async sequence/mount guards).
- Updated `HoloDeck3D.tsx`, `JarvisCore3D.tsx`, and `InspectorPanel.tsx` with WebGL guards/disposal and safe `Number(... ?? 0).toFixed(...)` coercion; wrapped root `<App />` in `main.tsx` and stages/modals in `App.tsx` with scoped `<ErrorBoundary>`; added ErrorBoundary + `UX-011` dark modal scrollbar CSS in `styles.css`.
- Updated `tts.rs`, `lobby.rs`, `shipyard.rs`, and `main.rs` (`install_panic_crash_logger()` capped at 256 KB, `118` mutex locks converted to poison-tolerant `.unwrap_or_else(|e| e.into_inner())`, UTF-8 char-safe slicing helpers, plus `test_stability_shipyard_malformed_unicode_no_500_and_utf8_helpers`).
VALIDATE:
- Python parity suite (`python -m pytest tests`): 30 passed (0 failed).
- Frontend production build (`npm run build`): 0 errors (1594 modules).
- Rust offline test suite (`cargo test --offline`): 65 passed, 0 failed, 0 compiler warnings.
- Native EXE build (`.\build-exe.ps1`): exit 0, `dist/AETHER.exe` (17.53 MB), `--headless-smoke` exit 0, `ALL_CRT_DLL_HITS: []`, `WEBVIEW2_SIDECAR_EXISTS: False`.
- Isolated `:8786` fuzz sweep (`50` valid/empty/malformed/Unicode requests across shipyard, economy, tactical, cig-api, updater, p2p, audio, vision, desktop, codex, memories, actions, timers): `HTTP_5XX=0`, `CRASH_LOG_EXISTS=False`.
- Chromium `1280x800` UI stress QA on `http://127.0.0.1:8786/`: `0` console errors, `0` page errors, `0` WebGL errors, `0` ErrorBoundary triggers, `0` HTTP `>=500`; `10/10` rapid view cycles (`Core -> Ship Builder -> Hologram -> Ship Builder -> Core`); Ship Builder full exercise (`Cutlass Black` hangar add, 2 hardpoints, `Swap` preview, `Owned` toggle, Shopping List add/toggle/Clear, `Guns`/`Shield`/`QT` filters, `Catalog` -> `Gladius`, clean removal to `NO ACTIVE VESSEL`) with `0px` major overlap; Core 4-orb cycling; SettingsModal all 7 tabs (`0` clipping/overlap); ApiUpdatesModal (`API Changes` + `.proto` `306` lines, dark `UX-011` scrollbar, `0` horizontal overflow).
- Clean teardown verified: `QA_DIR_EXISTS=False`, `LISTEN_8785=0`, `LISTEN_8786=0`, live settings & `Game.log` preserved intact.
REVIEW: All planned stability, build, fuzz, and UI checks VERIFIED. Two minor cosmetic spacing items noted from `1280x800` Ship Builder inspection for separate UI backlog: (1) `.callout-title` + `.callout-size` slight tightness (`SHIELD GENERATORS1x =S2`), (2) `.drawer-hangar-bar` status string sits close to `Destroyed` toggle.
CLOSE: Committed & pushed strictly to `origin/dev`; `origin/main` remains untouched pending explicit approval. User advised to replace/re-point stale Desktop shortcut to updated `dist/AETHER.exe`.
AAR: Triggers: none after plan adjustment. Sustain: stage-scoped ErrorBoundaries + WebGL resource disposal + UTF-8/mutex hardening + multi-layer verification (`cargo test`, `pytest`, `vite`, PE CRT check, `:8786` fuzz, `1280x800` Chromium). Improve: add automated headless UI cycle regression test and tighten the two Ship Builder label gaps in a follow-up UI polish pass. Highest-risk evidenced weakness: unguarded WebGL context allocation + 30 Hz callout re-render loop inside Ship Builder — mitigated via safe renderer wrapper, context guards, and throttled diffed projection.
```

```text
Task: AETHER SPEC-006 — Live CIG / Star Citizen API Drift Watcher, Embedded Protobuf Extractor & API Updates Window
Lane: FULL | Status: SPECIFIED -> PARTIAL (64/64 zero-warning Rust tests, 30/30 pytest, Vite <325kB, 17.58 MB static-CRT EXE, 0.162s retail StarCitizen.exe FileDescriptorProto extraction, synthetic v2 diff flow, and 1280x800 Chromium UI VERIFIED; live upstream HTTPS probes to api.star-citizen.wiki/api.uexcorp.space gracefully OFFLINE in sandbox proxy -> PARTIAL) | Checkpoint: 2026-12-03 04:02 America/Toronto

BASELINE:
- `dev` @ `d5709d2`, `main` frozen @ `e16bb01`; retail `<StarCitizen>\LIVE\Game.log` (`11859` bytes, `FileVersion: 4.10.201.48085`, `Build(13220821)`) & `<StarCitizen>\LIVE\Bin64\StarCitizen.exe` (`175,570,944` bytes) present; `LISTEN_8785=0`, `LISTEN_8786=0`, `backend/data/aether_settings.json` unchanged (`<local-settings-sha256-unchanged>`).

RECONCILE:
- Verified CIG/RSI has no official public REST API or online API changelog; instead CIG embeds full serialized `google.protobuf.FileDescriptorProto` schemas directly inside local `StarCitizen.exe` (`132` `sc/*.proto` paths including `sc/game/telemetry/v1/api.proto` `GameTelemetryService.TelemetryStream` & `types.proto` messages/enums), paired with `Game.log` build headers, `api.star-citizen.wiki/api/v2`, and `api.uexcorp.space/2.0/game_versions`.
- `[REPRODUCED]` during initial `:8786` live QA: concurrent `POST /api/cig-api/check` while the `t=4s` startup watcher held `rt.checking == true` called `watcher.status_json(...)` while still holding `watcher.inner.lock()`, causing a same-thread mutex self-deadlock. Fixed with `already_busy` scope release + RAII `CheckingGuard`, optimized `scan_reader_for_cig_protos` to single-pass (`0.162s` over `175.5 MB`), and added `concurrent_watch_cycle_busy_does_not_deadlock`.

IMPLEMENT:
- Specs: Added `docs/specs/SPEC-006-cig-api-watcher-and-diff-notifier.md` and updated `docs/specs/README.md`.
- Rust (`backend-rs/`): Added `api_watch_enabled` (`true`) + `api_watch_interval_minutes` (`60`) in `config.rs`; added `api_schema_snapshots` & `api_change_events` tables + CRUD/ack/unread counters in `rag/store.rs`; created `telemetry/api_watcher.rs` (pure-Rust `FileDescriptorProto` wire decoder, single-pass EAC-safe disk scanner with `(size, mtime)` skip cache, `proto3` renderer, `Game.log` build header parser, SSRF-hardened `Policy::none()` remote schema probers, structural `BREAKING`/`MINOR`/`INFO` diff engine, Auto-RAG `api_canon.cig_live_proto` updater, `sanitize_api_token`, and 7 unit tests); wired `/api/cig-api/{status,check,history,ack,proto}`, `ws_tx` `api_changes_detected`/`api_changes_updated`, background Tokio loop, shipyard/UEX refresh hooks, and router integration test in `main.rs`.
- Frontend (`frontend/`): Added `SPEC-006` types (`types.ts`), created `components/ApiUpdatesModal.tsx` (2x2 Watched Sources cards, Auto-Watch interval selector, `SPEC-005` release check trigger, filterable `API Changes` diff cards + individual/`Mark All Read` ack, `Extracted CIG .proto` viewer + copy), wired `.api-watch-fab` + conditional `.api-update-hud-pill` + WS handlers (`App.tsx`), Settings/API buttons (`SettingsModal.tsx`, `InspectorPanel.tsx`), and CSS styles (`styles.css`).

VALIDATE:
- `cargo test --offline` (`NO_PROXY=127.0.0.1,localhost`): **`64 passed; 0 failed`** (`1.22s`, `0` compiler warnings), incl. `concurrent_watch_cycle_busy_does_not_deadlock` & `test_spec006_cig_api_watcher_router_status_check_history_ack_and_proto`.
- `python -m pytest tests` (`backend/`): **`30 passed`**.
- Frontend `npm run build`: exit `0`, `0` TS errors, `ApiUpdatesModal` chunk `10.10 kB`, largest chunk `324.92 kB`.
- `.\build-exe.ps1`: **`dist\AETHER.exe` `17.58 MB`**, headless smoke `ok: true`, static-CRT `ALL_CRT_DLL_HITS: []`, `WEBVIEW2_SIDECAR_EXISTS=False`.
- Live isolated `:8786` QA: `POST /api/cig-api/check` scanned retail `175.5 MB` `StarCitizen.exe` in **`0.162s`** -> extracted `132` `sc/*.proto` paths and `5` game descriptors (`GameTelemetryService.TelemetryStream`, `26` types messages, `4` enums), `Game.log` build `4.10.201.48085 · Build 13220821 (LIVE)`, remote `sc_wiki_api`/`uex_economy_api` handled `OFFLINE` without blocking; synthetic v2 `.exe` diff emitted **`13` unread / `7` breaking** diffs.
- Chromium `1280x800` (`http://127.0.0.1:8786/`, `BROWSER_HOST_FACTS` verified, `final_step_644.png`): `0` console/page/HTTP `>=400` errors, **`0px` overlap** (`CIG API UPDATE (13) BREAKING` pill + `.api-watch-fab` badge + `.gear-fab` + `.ambient-brand` + `.bottom-dock`), `ApiUpdatesModal` (`API Changes` + `Extracted CIG .proto`) verified, `Mark All Read` cleared pill & badge to `0`.
- Cleanup verified: `LISTEN_8785=0`, `LISTEN_8786=0`, scratch removed, settings SHA256 unchanged, `<StarCitizen>\LIVE\Game.log` `11859` bytes untouched.

REVIEW, CLOSE & AAR:
- Triggers: Mid-QA re-entrant `watcher.inner.lock()` deadlock during concurrent boot + check (`[REPRODUCED]`). Fixed cleanly with scope drop, RAII `CheckingGuard`, and concurrency regression test; remote upstream HTTPS stays `PARTIAL` inside sandbox proxy.
- Privacy gate clean (`STAGED_PRIVACY_HITS=0`); `main` untouched at `e16bb01`. Suggested commit title: `feat(spec-006): live CIG API watcher, embedded StarCitizen.exe FileDescriptorProto diff engine & API Updates window`
```

```text
Task: AETHER v0.10.0 — Hardening Pass (Security, Performance, Edge Cases, Callsign Override Bugfix & UI Grid Polish)
Lane: FULL | Status: SPECIFIED -> PARTIAL (56/56 zero-warning Rust tests, 30/30 pytest, Vite <325kB, 16.92 MB static-CRT EXE, live 2-process QA + 1280x800 WebUI VERIFIED; interactive desktop DXGI/Explorer-tray click, WAN symmetric CGNAT traversal, and live GitHub Release/Issue API calls PARTIAL/BLOCKED in isolated sandbox) | Checkpoint: 2026-12-02 04:47 America/Toronto

BASELINE:
- `dev` @ `47d118c`, `main` frozen @ `e16bb01`; 50/50 Rust tests had 1 `pbkdf2` unused-crate warning and 5 identified hardening targets (redirect SSRF & HTTP 200 error status in updater; per-packet HKDF & unguarded peer endpoints in P2P; Win32 DIB icon & Explorer restart recovery in tray; self-PID duck guard & node leak/flicker in WASAPI/WebAudio; ultrawide downscale, OCR tag strip & TDD->SQLite feed in vision), plus tight 186px Config toggle buttons.

IMPLEMENT & BUGFIXES:
- Toolchain & Test Safety (`Cargo.toml`, `config.rs`): Removed `pbkdf2` (0 compiler warnings); added `cfg!(test)` no-op guard in `AetherConfig::save_to_disk()` when `AETHER_DATA_DIR` is unset.
- `SPEC-005` (`updater.rs`, `main.rs`): Added `Policy::none()` 5-hop manual redirect allowlist verification (blocking open-redirect SSRF), streaming payload caps (`2 MB` / `64 KB` / `100 MB`), PE `MZ` magic header guard, `.part` SHA-256 verification prior to atomic rename, `"repo"` status field, zero-interpolation `apply-update.cmd` wait+backup swap, and `StatusCode::BAD_REQUEST` on `api_updater_stage` rejection.
- `SPEC-004` (`lobby.rs`, `p2p_mesh.rs`, `main.rs`): Cached HKDF `aes_key` on `start_mesh()`, extracted `*_with_key` AEAD helpers, decrypted datagrams off the state mutex, moved counters to `P2pSquadMesh` atomics, added `validate_peer_addr` (rejects `:0`, unspecified, multicast, broadcast), `prune_stale_peers_locked`, 120 pkt/s RX flood cap (`rate_drop_count`), rate-limited `api_p2p_start`/`api_p2p_add_peer` with HTTP `400` errors, merged P2P allies into `api_crew_split`, and fixed live-QA-discovered `callsign_override` drop inside `build_local_squad_pkt` (`api_p2p_start` now passes `Some(cs)`).
- `SPEC-001` (`desktop.rs`): Added `CreateDIBSection` premultiplied BGRA 32x32 `HICON` (`create_orb_hicon_32x32`), `TaskbarCreated` Explorer-restart recovery, eager `tray_hwnd` capture, and `set_minimized(false)` restore.
- `SPEC-002` (`audio_engine.rs`, `main.rs`, `App.tsx`): Added self-PID exclusion, smooth 6-step fade-down (~90ms) & fade-up (~120ms), NaN/Inf VAD sanitization, 5s anti-OOM WAV capture cap + 32-bit int PCM, `POST /api/audio/mic/transcribe` (silence-gated), `hosas_ptt_held` in audio status, queue-level ducking + cached WaveShaper curve + node `.disconnect()` cleanup in `App.tsx`.
- `SPEC-003` (`vision.rs`, `router.rs`, `main.rs`): Added integer box downscaler (`downscale_bgra_max_dim`), `sanitize_ocr_text` control/tag stripper, `100%` res & decimal TDD price regexes, actionable `0x80070005` message, and `ingest_vision_tdd_rows` auto-logging TDD prices to local SQLite Trade Advisor.
- UI (`InspectorPanel.tsx`, `types.ts`): Replaced tight 186px Config Card 5 toggles with spacious 2x2 grid (`380px` pills), added Duck Depth slider (`10%–85%`), `P2P AUTO-STUN`, staged SHA-256 badge, live P2P peer list + `Drop` counter, and `Economy rows saved` indicator.

VALIDATE:
- `cargo test --offline` (`NO_PROXY=127.0.0.1,localhost`, no `AETHER_DATA_DIR`): **`56 passed; 0 failed`**, **0 compiler warnings**, `test_v010_config_test_isolation_prevents_settings_clobber` proved workspace `aether_settings.json` byte-for-byte unchanged.
- `pytest -q`: **`30 passed`**; Frontend `npm run build`: exit `0`, max chunk `324.92 kB`.
- `.\build-exe.ps1`: **`dist\AETHER.exe` `16.92 MB`**, `0` warnings, `--headless-smoke` `"ok": true`, PE static-CRT `ALL_CRT_DLL_HITS: []`, `WEBVIEW2_SIDECAR_EXISTS=False`.
- Live 2-process QA (`:8786` & `:8787`): `ALL_HARDENED_LIVE_CHECKS_PASSED` — `SPEC-001` tray `OK`; `SPEC-002` `hosas_ptt_held=false`, `probe_sr=48000`, `transcribe_skipped=true`; `SPEC-003` 3 monitors, `403` guard; `SPEC-004` `a_tx/rx=2/3`, `b_tx/rx=3/2`, `multicast/port0/bad_bind_ip=HTTP 400`, **`crew_split_count=2`** (`BRAVO-2` propagated); `SPEC-005` `evil_stage=HTTP 400`.
- Chromium `1280x800` (`http://127.0.0.1:8786/`, host-verified `final_step_630.png`): `0` console/page/HTTP `>=400` errors, `0px` overlap across Config (`2x2` `380px` pills, Duck slider, STUN button), Ship & Sim (`Drop: 0`), and Tactical tabs.
- Teardown clean: `:8785/:8786/:8787` `LISTEN=0`, scratch removed, `SETTINGS_SHA256` unchanged, `<StarCitizen>\LIVE\Game.log` `11859` bytes.

CLOSE & AAR:
- Updated `docs/specs/README.md` + ledger; `STAGED_PRIVACY_HITS=0`; `main` untouched at `e16bb01`. Commit on `dev`: `feat(v0.10.0): security, performance & edge-case hardening across SPEC-001..005 (56/56 tests, 0 warnings)`.
- AAR: Hardening QA caught a real production bug (`build_local_squad_pkt` ignoring caller `callsign` in `api_p2p_start`). Environment limits remain accurately marked `PARTIAL`/`BLOCKED` rather than overstated.
```

```text
Task: AETHER v0.10.0 — SPEC-001..005 (Win32 Tray, WASAPI Ducking/DSP/Mic, DXGI GPU Vision OCR, P2P UDP Mesh & SHA-256 Updater)
Lane: FULL | Status: SPECIFIED -> PARTIAL (core builds/tests/2-process P2P/WASAPI/WinRT-OCR/UI VERIFIED; interactive Explorer tray click, WAN CGNAT traversal, interactive-desktop DXGI frame capture, and live GitHub Release/Issue API calls PARTIAL/BLOCKED in sandbox) | Checkpoint: 2026-12-02 04:08 America/Toronto

BASELINE:
- Branch `dev` started at `e16bb01`, `main` frozen at `e16bb01` (untouched); `LISTEN_8785=0`, `LISTEN_8786=0`, `LISTEN_8787=0`; retail `<StarCitizen>\LIVE\Game.log` (`11859` bytes) intact.
- Host hardware observed: 3 displays (`2560x1440` primary, `1920x1080`, `1280x720`), active WASAPI render/capture endpoints; zero `cmake`/`clang`/`llvm-config` on host; `github-mcp-server` unauthenticated and `gh` CLI blocked by sandbox proxy TLS (`x509`).

RECONCILE:
- Audited prior specs vs codebase: direct Win32/HID HOSAS listener (`hosas.rs`) and click-through HUD overlay (`desktop.rs`) were already implemented (`v0.9.x`), whereas native Win32 system tray, WASAPI audio engine (auto-ducking/DSP/mic capture), DXGI GPU screen vision + OCR, zero-server direct UDP P2P mesh, and verified auto-updater were missing.
- Documented intentional architecture scope for `SPEC-002`: in-process `whisper-rs` C++ build deferred due to missing CMake/LLVM toolchain on host and 75-150 MB GGML binary bloat; native WASAPI capture + energy/ZCR VAD + WAV encoder + Web Audio Radio DSP built while keeping local Whisper pluggable over loopback HTTP.

PLAN:
- Lock `SPEC-001`..`SPEC-005` public spec sheets in `docs/specs/` (committed on `dev` @ `b56d68c`), implement across Rust (`backend-rs/`) + React (`frontend/`), bump `AETHER_VERSION` to `0.10.0`, validate via `cargo test --offline`, `pytest`, `npm run build`, `build-exe.ps1` + PE static-CRT scan, isolated 2-process QA (`:8786` & `:8787`), and `1280x800` Chromium WebUI check, then push strictly to `dev`.

IMPLEMENT:
- Specs (`b56d68c`): Added `docs/specs/{README,SPEC-001-system-tray-and-overlay,SPEC-002-local-audio-wasapi-dsp,SPEC-003-eac-safe-gpu-screen-vision,SPEC-004-p2p-encrypted-squad-mesh,SPEC-005-verified-auto-updater}.md`.
- Rust (`backend-rs/`): Added `windows = "0.62"` Win32/WinRT features (`Cargo.toml`); 9 `#[serde(default)]` settings + `0..10` workspace walk depth (`config.rs`); `Shell_NotifyIconW` popup tray & `DesktopUiState` (`desktop.rs`); `AudioDucker` WASAPI + `CreateToolhelp32Snapshot` + 30s watchdog & `probe_mic_capture`/VAD/WAV (`voice/audio_engine.rs`); DXGI monitor enum/Duplication + offline WinRT `OcrEngine` + Mining/TDD parsers (`telemetry/vision.rs`) + `scan_cockpit_screen` tool (`llm/router.rs`); UDP `P2pSquadMesh` reusing `AES-256-GCM` + `HKDF-SHA256` + `seen_nonces` + RFC 5389 STUN (`network/p2p_mesh.rs`); SemVer + GitHub allowlist + constant-time SHA-256 updater (`updater.rs`); wired 13 endpoints + `v0.10.0` + 5 unit test suites (`main.rs`).
- Frontend (`frontend/`): Added `v0.10.0` types (`types.ts`), auto-ducking & Web Audio 320-3400 Hz intercom bandpass + WaveShaper DSP (`App.tsx`), Launcher `v0.10.0` fallback (`LauncherExperience.tsx`), and Settings Config / Ship & Sim / Tactical cards (`InspectorPanel.tsx`).

VALIDATE:
- `cargo test --offline` (with `NO_PROXY=127.0.0.1,localhost` and isolated `AETHER_DATA_DIR`): `50 passed; 0 failed` (`1.23s`, zero new compiler warnings), including direct WinRT `OcrEngine` decoding on rendered `640x140` BGRA pixels, live 2-node UDP mesh exchange, replay/tamper AEAD rejection, WASAPI duck/restore & WAV/VAD, and mock release SemVer + SHA-256 tamper auto-deletion.
- Python parity `pytest -q`: `30 passed`.
- Frontend `npm run build` (`tsc -b && vite build`): exit `0`, zero TS errors, largest chunk `324.92 kB` (`< 500 kB`).
- Native build (`.\build-exe.ps1`): `dist\AETHER.exe` `16.84 MB`, headless smoke `ok: true` (`root_status: 200`), PE static-CRT scan `ALL_CRT_DLL_HITS: []`, `WEBVIEW2_SIDECAR_EXISTS=False`.
- Live 2-process real-environment QA (`dist\AETHER.exe --headless-server` on `:8786` & `:8787`):
  - `SPEC-001` (`VERIFIED` API/UI, `PARTIAL` GUI shell right-click): `GET/POST /api/desktop/tray` persisted `minimize_to_tray` toggle.
  - `SPEC-002` (`VERIFIED` WASAPI/DSP/Mic, `whisper-rs` in-process deferred per spec): Real host `WASAPI Capture #1` mic probe (`ok: true`, `48000 Hz`, `1 ch`, `33644` WAV bytes) and WASAPI AudioDucker `ducking_active` `true -> false`.
  - `SPEC-003` (`PARTIAL`): Live DXGI enumerated `3` monitors (`2560x1440`, `1920x1080`, `1280x720`), opt-in privacy guard rejected unforced scan (`HTTP 403`), WinRT `OcrEngine` verified in unit tests; live desktop frame grab returned `E_ACCESSDENIED (0x80070005)` from inside isolated sandbox desktop (`exebox-*`).
  - `SPEC-004` (`VERIFIED` local 2-process mesh, `PARTIAL` WAN symmetric CGNAT): Live `:8786 <-> :8787` AES-256-GCM UDP exchange succeeded (`Node A: sent 2/rx 3`; `Node B: sent 3/rx 2`; `0` auth/replay rejections).
  - `SPEC-005` (`VERIFIED` allowlist/mocked staging, `PARTIAL` live GitHub HTTPS check under proxy): Non-GitHub staging URL rejected (`ok: false`).
- Live `1280x800` Chromium WebUI check (`http://127.0.0.1:8786/`, host-verified `final_step_610.png`): `DESKTOP EXE · v0.10.0` Launcher -> Config (`5. System Tray, Audio DSP, Vision & Verified Updater`), Ship & Sim (`Direct UDP P2P Encrypted Squad Mesh & WASAPI Mic`), Tactical (`EAC-Safe GPU Screen Vision`), `0` console/page/HTTP `>=400` errors, `0px` overlap.
- Cleanup verified: `:8785`, `:8786`, `:8787` free (`LISTEN=0`), scratch dirs removed, `<StarCitizen>\LIVE\Game.log` unchanged (`11859` bytes).

REVIEW & CLOSE:
- Privacy scan over staged diff `STAGED_PRIVACY_HITS=0`; `main` untouched at `e16bb01`; GitHub Issue API comments `BLOCKED` by unauthenticated `github-mcp-server` / proxy TLS on `gh` CLI (documented directly in `docs/specs/` and this ledger on `dev`).
- Suggested commit title: `feat(v0.10.0): implement & verify SPEC-001..005 (Win32 tray, WASAPI audio/DSP, DXGI GPU vision OCR, P2P UDP mesh & SHA-256 updater)`

AAR:
- Triggers: Post-plan discovery of Cargo deep target path (`is_dev_workspace()`), sandbox `http_proxy` intercepting loopback `reqwest` calls, `exebox-*` desktop denying `DuplicateOutput`, early unit test run mutating workspace `aether_settings.json` default fields (keys remained unset/`False`), and Windows CLI expecting `--port` rather than `AETHER_PORT`.
- Sustain: Strict localhost CSRF/host/URL allowlists, reusing `lobby.rs` AEAD + `tactical.rs` analyzer, and isolated `:8786`/`:8787` daemon verification caught real runtime bugs (`E_ACCESSDENIED` in sandbox desktop, `--port` arg mismatch) before shipping.
- Improve approach & tools: Add an `#[cfg(test)]` `AETHER_DATA_DIR` / in-memory save guard so `cargo test` cannot write workspace/AppData settings, and test both HTTP proxy + headless-desktop edge cases early.
- Highest-risk evidenced weakness: End-to-end `IDXGIOutput1::DuplicateOutput` desktop pixels on an interactive user desktop (vs `exebox-*` sandbox) and cross-NAT WAN UDP hole-punching remain unexercised from this isolated environment -> user smoke launch on interactive desktop will close those two `PARTIAL` witnesses cleanly.
```

```text
Task: AETHER v0.9.5 Public Launch — GPL-3.0 License, README Overhaul, Holographic GitHub Pages Site, main Promotion & Pre-Release
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Branch `dev` at `219d4e1`, `main` at `a1078e0` (legacy Phase 0 PoC, 0 releases, no LICENSE, GitHub Pages HTTP 404); `LISTEN_8785=0`, `LISTEN_8786=0`, `backend/data/aether_settings.json` unchanged (`SHA256=<local-settings-sha256-unchanged>`), `<StarCitizen>\LIVE\Game.log` (`11859` bytes); `dist\AETHER.exe` (`17,164,800` bytes, SHA256 `62ee2249c4c4ed15f1021981f7fbe1d465c3c896e836e581d67d62752e5366d8`).
- Owner explicitly authorized: `GPL-3.0` license + CIG disclaimer, overhauled `README.md`, live GitHub Pages hype site (`docs/index.html` + `docs/.nojekyll`), fast-forward `dev -> main`, and publishing `v0.9.5-alpha` GitHub Pre-Release with `dist\AETHER.exe` + `.sha256`.

RECONCILE:
- Audited repository root, `backend-rs/src/telemetry/{grpc_bridge.rs,sandbox_ops.rs,actions.rs,gamelog.rs}`, `backend-rs/src/integrations/shipyard.rs`, `docs/STAR_CITIZEN_AND_AETHER_API.md`, and `gh auth status` (`repo`, `workflow`).
- Verified `TRACKED_PRIVACY_HITS=0` across all `git ls-files`, filtered out earlier Settings screenshots containing personal test handles (`final_step_501.png`, `final_step_468.png`), and captured fresh public-safe `1280×800` screenshots against isolated `:8786` (`pilot_name: "Commander"`, crew `"ValkyrieTwo, NovaSix"`).
- Capability-map delta: Added `LICENSE` (`GPL-3.0`), overhauled `README.md` (`9` emergent use cases, radical transparency table Retail `4.x` vs `127.0.0.1:2942` gRPC/17 Hz sim, SmartScreen/SHA256 guide, CIG non-affiliation disclaimer), staged `4` verified screenshots in `docs/assets/`, and launched interactive GitHub Pages hype site (`docs/index.html`, `docs/.nojekyll`, `docs/assets/favicon.svg`).

PLAN:
- In-scope: `LICENSE`, `README.md`, `docs/.nojekyll`, `docs/index.html`, `docs/assets/{favicon.svg,aether-core-orb.png,aether-holodeck-stanton.png,aether-shipyard-cutlass.png,aether-tactical-ops.png}`, `docs/PROJECT_ADAPTER_AND_LEDGER.md`, `dev -> main` fast-forward merge, GitHub Pre-Release `v0.9.5-alpha`, GitHub Pages `main:/docs`, repo metadata, GitHub Issue #1.
- Out-of-scope: Altering Rust/Frontend runtime source code (frozen at verified `v0.9.5`), touching `:8785`, persistent settings, or retail `Game.log`.

IMPLEMENT:
- `LICENSE`: Installed canonical GNU General Public License v3.0 (`674` lines).
- `docs/assets/`: Staged 4 verified `1280×800` screenshots (`aether-holodeck-stanton.png`, `aether-shipyard-cutlass.png`, `aether-core-orb.png`, `aether-tactical-ops.png`) + `favicon.svg`.
- `README.md`: Replaced outdated Python PoC README with visual `v0.9.5-alpha` guide, 2x2 HUD gallery, 4 pilot profiles, 9 emergent use cases, Retail `4.x` vs gRPC honesty matrix, EAC-safety audit, SmartScreen + SHA256 verify instructions, and CIG fan disclaimer.
- `docs/index.html` & `docs/.nojekyll`: Built responsive holographic dark-teal tactical landing site with interactive neural particle orb canvas, 4-tab HUD tour, filterable 9-card use cases grid, 5-scenario SPEC-912 Bridge Simulator, EAC proof, SmartScreen/SHA256 verification card, and mobile `390×844` layout. Removed 4 raw Markdown backticks caught in HTML headings/cards during review.

VALIDATE:
- Isolated `:8786` capture & teardown: `0` console/page/HTTP errors; `:8786` & `:8785` freed (`LISTEN_8786=0`, `LISTEN_8785=0`).
- Local static hype-site verification on `http://127.0.0.1:8799/` (`BROWSER_HOST_FACTS`, `final_step_591.png` inspected via `read_file`): `desktopScrollWidth=1265` (`desktopOverflowPx=0`, `0` overlaps), `mobileScrollWidth=375` (`mobileOverflowPx=0`), all 4 HUD tabs (`416x260` loaded), all 4 filter pills (`combat=3, trade=4, sandbox=2, all=9`), `SPEC-912` Lie Detector sim mood shift (`NOMINAL -> COMBAT -> NOMINAL`), `0` console/page/HTTP `>=400` errors; `:8799` cleaned up (`LISTEN_8799=0`).
- Rust regression suite (`cargo test`: `45 passed; 0 failed`), public-repo privacy gate (`0` hits), `dev -> main` fast-forward promotion, GitHub Pre-Release `v0.9.5-alpha` & public Latest Release `v0.9.5` (`isPrerelease: false`, `dist\AETHER.exe` `17,164,800` bytes + `.sha256`), and live GitHub Pages (`main:/docs`, `HTTP 200`) verified cleanly.

REVIEW:
- All authorized deliverables (`LICENSE`, `README.md` with `/releases/latest/download/AETHER.exe`, 4 clean screenshots, interactive `docs/index.html`, `dev -> main`, `v0.9.5` public Latest Release, GitHub Pages) `done (evidenced)` and privacy-verified.

CLOSE:
- Published `v0.9.5` as public Latest GitHub Release (`--latest`, `isPrerelease: false`) alongside live GitHub Pages (`https://kennyg1990.github.io/aether-sc-companion/`) while keeping local branch on `dev`. Suggested commit title: `release(v0.9.5): promote v0.9.5 to public Latest GitHub Release and wire direct EXE download links`

AAR:
- Triggers: Initial capture of Tactical & Log tab needed fresh clean screenshot using fictional handles (`ValkyrieTwo, NovaSix`) to avoid exposing personal test handle from an earlier screenshot; pre-stage review of `docs/index.html` caught 4 literal Markdown backticks inside HTML headings/cards.
- Sustain: Verifying real UI claims directly against `grpc_bridge.rs` / `sandbox_ops.rs` / `actions.rs` before authoring marketing copy kept Retail `4.x` vs `127.0.0.1:2942` gRPC claims 100% honest and defensible to skeptical players.
- Improve approach: Run a literal backtick regex check outside `<script>` tags on HTML marketing pages right after authoring.
- Improve tools: No tool blockers.
- Highest-risk evidenced weakness: Unverified binary checksum or Windows SmartScreen confusion for clean-PC adopters -> mitigated with published `AETHER.exe.sha256`, exact checksum display on both `README.md` & `docs/index.html`, and explicit SmartScreen + GPL-3.0 audit guidance.
```

```text
Task: AETHER v0.9.5 — Pre-Release Clean-PC Portability & Security Hardening
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Branch `dev` at `149fd71` (`main` untouched at `a1078e0`); `LISTEN_8785=0`, `LISTEN_8786=0`, `backend/data/aether_settings.json` unchanged (`SHA256=<local-settings-sha256-unchanged>`), `<StarCitizen>\LIVE\Game.log` (`11859` bytes).
- Pre-release audit `[REPRODUCED]` gaps blocking clean-PC deployment & loopback defense-in-depth: dynamic MSVC CRT dependency (`VCRUNTIME`/`UCRT`), packaged `AETHER.exe` defaulting data near binary/CWD when absent dev markers existed, missing HKCU install/uninstall registry metadata, WebView2 creating `<exe>.WebView2` sidecar folder, limited Star Citizen drive/RSI launcher discovery, unguarded `C:/` / `//` SPA path resolution, missing `Host` DNS-rebinding & `Sec-Fetch-Site` middleware, unescaped OAuth callback HTML + unbounded PKCE state maps, silent plaintext fallback on DPAPI error, unrestricted Explorer open-folder + `.cmd` variable interpolation, unvalidated `voice_id` & rate-limit gaps, and un-capped lobby rooms / non-`wss://` public relay URLs / unbounded replay nonces.

RECONCILE:
- Audited `backend-rs/Cargo.toml`, `backend-rs/src/{main.rs,config.rs,installer.rs,desktop.rs,security.rs}`, `backend-rs/src/integrations/spotify.rs`, `backend-rs/src/llm/catalog.rs`, `backend-rs/src/network/lobby.rs`, `backend-rs/src/voice/tts.rs`, `backend-rs/src/telemetry/{gamelog.rs,grpc_bridge.rs,keybinds.rs}`, and `frontend/src/components/LauncherExperience.tsx`.
- Verified `WebView2LoaderStatic.lib` emits only `uuid.lib` / `ole32.lib` (no `/MD` conflict with `+crt-static`) and `wry-0.58.2` `WebContext::new` + `WebViewBuilder::new_with_web_context` produces `'static` webviews.
- Capability-map delta: Added static CRT MSVC linkage, `%LOCALAPPDATA%\AETHER\data` + `webview2` packaged isolation, HKCU install/uninstall registration + safe uninstaller, dynamic `C:`-`Z:` + RSI `libraryFolder` Star Citizen discovery, strict SPA path sanitization, loopback `Host` + port-scoped `Origin` + `Sec-Fetch-Site` middleware, escaped CSP OAuth HTML + bounded TTL PKCE maps, strict DPAPI encryption, `voice_id` & upload/rate guards, and `wss://` relay + bounded lobby/nonce caps.

PLAN:
- In-scope: `backend-rs/.cargo/config.toml`, `backend-rs/src/{main.rs,config.rs,installer.rs,desktop.rs,security.rs}`, `backend-rs/src/integrations/spotify.rs`, `backend-rs/src/llm/catalog.rs`, `backend-rs/src/network/lobby.rs`, `backend-rs/src/voice/tts.rs`, `backend-rs/src/telemetry/{gamelog.rs,grpc_bridge.rs,keybinds.rs}`, `frontend/src/components/LauncherExperience.tsx`, `docs/PROJECT_ADAPTER_AND_LEDGER.md`, GitHub Issue #1.
- Out-of-scope: Editing Notion, mutating `main`, publishing a GitHub Release, touching `:8785`, `backend/data/aether_settings.json`, or retail `Game.log`, or writing HKCU install keys during automated tests.
- Post-lock note: Initial `cargo test` failed 1/45 on `"//evil.example/share/a"` because `.trim_start_matches('/')` stripped leading slashes before component checks; fixed in `sanitize_spa_relative_path`. Also moved 4 test-only imports in `src/main.rs` into `#[cfg(test)] mod tests` for zero release compiler warnings.

IMPLEMENT:
- `backend-rs/.cargo/config.toml`: Added `target.x86_64-pc-windows-msvc` `rustflags = ["-C", "target-feature=+crt-static"]`.
- `backend-rs/src/config.rs`: Added `is_dev_workspace()`, updated `is_packaged_release()`, and enforced `dpapi_encrypt_secret_strict` without silent plaintext fallback in `save_to_disk()`.
- `backend-rs/src/installer.rs`: Replaced `APP_VERSION` with `crate::AETHER_VERSION`, added `write_install_registry_keys` (gated on `source_exe_override.is_none()`), zero-interpolation `Uninstall-AETHER.cmd`, `C:\Games\AETHER` example, and `is_allowed_explorer_dir` + UNC guard in `open_folder_in_explorer`.
- `backend-rs/src/desktop.rs`: Dynamic Edge/Chrome lookup via `ProgramFiles(x86)`/`ProgramFiles`/`LOCALAPPDATA`, `127.0.0.1:` check, and `wry::WebContext` storing WebView2 profile in `resolve_data_dir().join("webview2")`.
- `backend-rs/src/telemetry/{grpc_bridge.rs,gamelog.rs,keybinds.rs}`: Added `candidate_sc_install_dirs()` scanning `%APPDATA%\rsilauncher\settings.json` + drives `'C'..='Z'` across `LIVE`/`PTU`/`EPTU`/`TECH-PREVIEW`.
- `backend-rs/src/security.rs`, `integrations/spotify.rs`, `llm/catalog.rs`, `voice/tts.rs`, `network/lobby.rs`, `main.rs`, `frontend/src/components/LauncherExperience.tsx`: Bumped version to `"0.9.5"`; implemented `sanitize_spa_relative_path` + canonical guard, `request_security_guard` (`Host`, port-scoped `Origin`, `Sec-Fetch-Site`), `escape_html` + `Content-Security-Policy` + `nosniff` + 64-entry TTL PKCE maps, DPAPI buffer zeroization, wired `player2_mcp_url`, `is_valid_voice_id`, TTS/economy/shipyard/install rate limits + 2,000-char TTS limit + 10 MB `/api/stt/transcribe` `DefaultBodyLimit`, isolated temp `run_headless_smoke`, `wss://` public relay policy, `MAX_LOBBY_ROOMS = 64`, 12-char / 4-distinct-char invite check, timestamped `seen_nonces` (`4096` cap), and 4 `test_v095_*` regression tests.

VALIDATE:
- Rust (`cd backend-rs; cargo test`): **`45 passed; 0 failed`** (`2.66s`, `0` warnings, incl. `test_v095_portability_explorer_guard_and_safe_uninstaller`, `test_v095_dns_rebinding_host_guard_and_sec_fetch_site`, `test_v095_spa_path_guard_blocks_windows_drive_unc_and_traversal`, `test_v095_voice_id_guard_relay_wss_policy_and_lobby_caps`).
- Python (`cd backend; .\.venv\Scripts\python.exe -m pytest -q`): **`30 passed, 1 warning`** (`8.84s`, third-party Starlette deprecation).
- Packaging & Smoke (`.\build-exe.ps1`): **exit `0`**, Vite SPA built in `4.50s` (`9` chunks, all `< 500 kB`, largest `three-engine` `324.92 kB`); Rust release build **`0` warnings**; `dist\AETHER.exe` (`17,164,800` bytes / `16.37 MB`); `--headless-smoke` **exit `0`** (`ok: true`, `port: 18890`, `root_status: 200`, `spa_dist_ready: true`, `hosas_listener_running: true`, isolated Temp `data_dir`); `WEBVIEW2_SIDECAR_EXISTS=False`.
- PE CRT Import Scan (`dist\AETHER.exe`): `ALL_CRT_DLL_HITS: []` (`STATIC_CRT_VERIFIED: 0 VCRUNTIME/UCRT DLL imports`).
- Live isolated `:8786` Security & Portability HTTP Checks: `GET /api/health` -> `200` (`AETHER`, `0.9.5`, `rust-axum`); `GET /C:/Windows/win.ini` -> **`403`**; `GET /api/config` (`Host: evil.example:8786`) -> **`403`**; `POST /api/mood` (`Sec-Fetch-Site: cross-site`, `Sec-Fetch-Mode: cors`) -> **`403`**; `POST /api/tts/speak` (`voice_id: "../../v1/user"`) -> **`400`**; `POST /api/launcher/open-folder` (`C:\Windows\System32`) -> `200` (`ok: false`); `GET /api/spotify/callback?code=x&state=%3Cscript%3Ealert(1)%3C/script%3E` -> `200`, `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'`, `X-Content-Type-Options: nosniff`, `HAS_SCRIPT: False`.
- Rendered `1280×800` Chromium Verification (`BROWSER_HOST_FACTS` origin `http://127.0.0.1:8786`, screenshot `final_step_563.png` inspected via `read_file`): Launcher rendered `DESKTOP EXE · v0.9.5` (`0px` overlap), `Launch AETHER` -> Core HUD -> Settings modal -> Shipyard drawer (`48` cards, `Select Ship`, `NO ACTIVE VESSEL`, `0px` overlap), **`0` console errors**, **`0` page errors**, **`0` HTTP `>=400` responses**.
- Teardown verified: `LISTEN_8786=0`, `LISTEN_8785=0`, `WEBVIEW2_SIDECAR_EXISTS=False`, `SCRATCH_8786_EXISTS=False`, `backend/data/aether_settings.json` hash unchanged (`<local-settings-sha256-unchanged>`), `<StarCitizen>\LIVE\Game.log` (`11859` bytes) untouched.

REVIEW:
- All `v0.9.5` portability (5) and security (7) acceptance criteria & negative paths `done (evidenced)`. Clean release compiler output (`0` warnings) and `0` overlap in rendered `1280×800` UI.

CLOSE:
- All clean-PC portability blockers and local-daemon security findings for `v0.9.5` resolved and committed/pushed on `dev`; `dist\AETHER.exe` is ready for public GitHub pre-release on explicit user approval. Suggested commit title: `release(v0.9.5): fix clean-PC data/WebView2/CRT portability and harden SPA path, DNS rebinding, DPAPI & API security`

AAR:
- Triggers: `sanitize_spa_relative_path` double-slash `//` failure caught on first `cargo test`; release build caught 4 test-only imports emitting `unused_imports`; initial live Python test asserted snake_case `'invalid_voice_id'` rather than returned `'Invalid voice_id format.'`.
- Sustain: Automated PE DLL import scanning + raw `http.client` live attack probes (`Host`, `C:/`, `Sec-Fetch-Site`, XSS OAuth, `voice_id` traversal, Explorer path jail) paired with Chromium WebUI regression caught every edge cleanly without mutating user settings or ports.
- Improve approach: Check `//` before trimming `'/'` on Windows path guards, import test-only symbols inside `#[cfg(test)] mod tests`, and test exact JSON error strings cleanly.
- Improve tools: No tool blockers (`IsDaemon: true` + `.WaitForExit()` and `http.client` raw socket requests verified live guards cleanly).
- Highest-risk evidenced weakness: Clean-PC runtime portability depends on zero dynamic CRT imports and isolated `%LOCALAPPDATA%\AETHER` WebView2/data paths -> evidenced via `+crt-static` PE scan (`0` CRT DLL hits), `WebContext` cache routing (`WEBVIEW2_SIDECAR_EXISTS=False`), and live `:8786` Chromium walkthrough.
```

```text
Task: AETHER v0.9.4 — BL-004 Frontend Bundle Chunk Code-Splitting (< 500 kB) & BL-006 Shipyard Hangar Bar / Picker Polish
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Branch `dev` initialized & pushed at `f61a2cc` (`main` untouched at `a1078e0`); `LISTEN_8785=0`, `LISTEN_8786=0`, `backend/data/aether_settings.json` clean (`SHA256=<local-settings-sha256-unchanged>`), `<StarCitizen>\LIVE\Game.log` (`11859` bytes).
- `[REPRODUCED]` gaps: (1) `npm run build` emitted Vite chunk warning (`dist/assets/index-*.js` `1,005.26 kB > 500 kB`) due to eager imports of `HoloDeck3D`, `ShipBay3D`, `SettingsModal`, and `CalibrationOverlay`; (2) `.drawer-hangar-bar` single-line layout ellipsized `(Levski (Nyx))` beside action buttons in `314px` drawer width, and `.shipyard-picker-popover` stayed open after clicking `×` remove.

RECONCILE:
- Inspected `frontend/vite.config.ts`, `frontend/src/App.tsx`, `frontend/src/components/{SettingsModal.tsx,CalibrationOverlay.tsx,ShipBay3D.tsx,LauncherExperience.tsx}`, `frontend/src/styles.css`, `backend-rs/src/main.rs` (`EmbeddedSpa`, `AETHER_VERSION`), and `backend-rs/src/voice/tts.rs`.
- Confirmed `SettingsModal` and `CalibrationOverlay` attach zero background side-effects when `visible=false` (`if (!visible) return null;`), making conditional lazy mount (`{settingsOpen && <Suspense ...>}`) safe without breaking hotkeys or audio.
- Capability-map delta: Split frontend SPA into `9` code-split Vite chunks (`index` `96.29 kB`, largest chunk `three-engine` `324.92 kB` — `0` chunks `> 500 kB`, `0` circular-chunk warnings), added Rust embedded-chunk regression guard `test_v094_embedded_spa_chunks_split_under_500kb`, stacked `.drawer-hangar-bar` into 2-line `.hangar-bar-info` + `.hangar-bar-actions`, and auto-closed `.shipyard-picker-popover` on `×` remove.

PLAN:
- In-scope: `frontend/vite.config.ts`, `frontend/src/App.tsx`, `frontend/src/components/{ShipBay3D.tsx,LauncherExperience.tsx}`, `frontend/src/styles.css`, `backend-rs/src/voice/tts.rs`, `backend-rs/src/main.rs` (`0.9.4` + `test_v094_embedded_spa_chunks_split_under_500kb`), `docs/PROJECT_ADAPTER_AND_LEDGER.md`, GitHub Issue #1.
- Out-of-scope: `BL-005` multi-ship stress matrix, backend trade/gamelog refactors, mutating `main` or Notion, touching live `:8785`, persistent settings, or retail `Game.log`.
- Post-lock recovery note: Initial `:8786` health check expected `.ok` instead of `.name`/`.version` and a diagnostic `--help` probe spawned a stray GUI process (`PID 57304`); cleaned up cleanly (`LISTEN_8785=0`), diagnosed `windows_subsystem="windows"` job reaping, and ran isolated daemon cleanly via `Start-Process` + `$p.WaitForExit()`.

IMPLEMENT:
- `frontend/vite.config.ts`: Added normalized `manualChunks(id)` splitting `three-core`, `three-engine`, `react-vendor`, and `ui-icons`.
- `frontend/src/App.tsx`: Converted `HoloDeck3D`, `ShipBay3D`, `SettingsModal`, and `CalibrationOverlay` to `React.lazy(...)` + `<Suspense>` (conditional mount for modals) while keeping `JarvisCore3D` and `LauncherExperience` eager.
- `frontend/src/components/ShipBay3D.tsx` & `frontend/src/styles.css`: Closed picker (`setShipPickerOpen(false); setShipSearch("");`) inside `×` remove click handler; split `.drawer-hangar-bar` into 2-line `.hangar-bar-info` (`.hangar-bar-status` + `.hangar-bar-loc`) beside non-wrapping `.hangar-bar-actions`; added `.stage-lazy-fallback`.
- `backend-rs/src/main.rs`, `backend-rs/src/voice/tts.rs`, `frontend/src/components/LauncherExperience.tsx`: Bumped version `"0.9.3" -> "0.9.4"` and added `test_v094_embedded_spa_chunks_split_under_500kb` (`>= 4` JS chunks, all `< 500 KiB`).

VALIDATE:
- Frontend build (`cd frontend; npm run build`): **exit `0`** (`1591` modules in `2.94s`, `0` TypeScript errors, `0` `>500 kB` warnings, `0` Rollup circular warnings): `index-DAxnxu7E.js` `96.29 kB`, `CalibrationOverlay` `9.26 kB`, `HoloDeck3D` `29.62 kB`, `ShipBay3D` `40.28 kB`, `SettingsModal` `74.52 kB`, `ui-icons` `25.09 kB`, `three-core` `183.76 kB`, `react-vendor` `223.22 kB`, `three-engine` `324.92 kB`, `index.css` `44.73 kB`.
- Rust (`cd backend-rs; cargo test`): **`41 passed; 0 failed`** (`2.54s`, `0` warnings, incl. `test_v094_embedded_spa_chunks_split_under_500kb`).
- Python (`cd backend; .\.venv\Scripts\python.exe -m pytest -q`): **`30 passed, 1 warning`** (`6.55s`, third-party Starlette deprecation).
- Packaging & Smoke (`.\build-exe.ps1`): **exit `0`**, `dist\AETHER.exe` (`16,882,688` bytes / `16.1 MB`); `--headless-smoke` **exit `0`** (`port: 18890`, `root_status: 200`, `spa_dist_ready: true`, `codex_count: 20`).
- Live isolated `:8786` API & Negative Checks: `HEALTH name=AETHER version=0.9.4 engine=rust-axum`; seeded `Gladius` `DESTROYED` unclaimed (`Levski (Nyx)`); negative `remove("Idris-M")` -> `HTTP 404` (`ok=false`, `Gladius` preserved); missing `/assets/nonexistent-chunk.js` -> clean SPA fallback (`HTTP 200`, no 500 crash).
- Rendered `1280×800` Chromium Verification (`BROWSER_HOST_FACTS` origin `http://127.0.0.1:8786`, screenshots `final_step_541.png`, `final_step_549.png`, `final_step_555.png` inspected via `read_file`):
  - Launcher `DEV MODE · v0.9.4` -> Core Orb loaded **only the 5 initial JS chunks** (`index`, `react-vendor`, `three-core`, `three-engine`, `ui-icons`) — `0` lazy stage/modal chunks preloaded.
  - On-demand lazy module injection & render verified sequentially across Settings (`SettingsModal-Bx6lQkeF.js`, Escape closed), Hologram (`HoloDeck3D-CEEWOCiL.js`, `final_step_541.png`), and Shipyard (`ShipBay3D-TvktEgtV.js`, `Gladius` + `48` component cards, `final_step_549.png`; `CalibrationOverlay` unrequested).
  - `BL-006` Hangar Bar (`final_step_549.png`): `.hangar-bar-status` (`"DESTROYED · UNCLAIMED"`) and full `.hangar-bar-loc` (`"Levski (Nyx)"`, `w=131.09`) rendered cleanly with **0 ellipsis**, `6.0px` gap before `.hangar-bar-actions`, and **`0px` overlap** across all HUD panels.
  - `BL-006` Picker Auto-Close (`final_step_555.png`): clicking `Remove Gladius from Hangar` (`×`) immediately closed `.shipyard-picker-popover` (`count === 0`), resetting ribbon to `"Select Ship"` and stage to `"NO ACTIVE VESSEL"`.
  - Runtime error totals across full flow: **`0` console errors**, **`0` page errors**, **`0` HTTP `>=400` responses**.
- Cleanup verified: `LISTEN_8786=0`, `LISTEN_8785=0`, `QA_DATA_EXISTS=False`, `QA_SC_EXISTS=False`, `backend/data/aether_settings.json` hash unchanged (`<local-settings-sha256-unchanged>`), `<StarCitizen>\LIVE\Game.log` (`11859` bytes) untouched.

REVIEW:
- All `v0.9.4` (`BL-004`, `BL-006`) acceptance criteria & negative paths `done (evidenced)`.

CLOSE:
- Ready to push `v0.9.4` strictly to `origin/dev` and proceed to **`BL-005` (`P2` Multi-Ship Compatibility & Industrial Loadout Stress Matrix)** next. Suggested commit title: `release(v0.9.4): code-split frontend 3D chunks under 500 kB and polish Shipyard hangar bar & picker auto-close`

AAR:
- Triggers: Post-lock `:8786` startup script checked non-existent `.ok` field on `/api/health`, diagnostic `--help` flag opened GUI on `:8785`, and `windows_subsystem="windows"` `.exe` detached from PowerShell allowing host job reaper to kill `:8786`.
- Sustain: Splitting Chromium checks into distinct stage turns with `read_file` verification of `final_step_541.png`, `final_step_549.png`, and `final_step_555.png` gave concrete visual proof of both `BL-006` UI states alongside DOM measurements.
- Improve approach: Verify JSON health contracts (`name`/`version`) before polling and always wrap GUI-subsystem Rust binaries with `Start-Process -PassThru` + `.WaitForExit()` inside daemon tasks.
- Improve tools: No external tool blockers (`IsDaemon: true` + `.WaitForExit()` kept `:8786` deterministic across multiple subagent turns).
- Highest-risk evidenced weakness: Unverified `BL-004`/`BL-006` fixes if `AETHER.exe` CLI startup wasn't stabilized -> resolved via daemon wrapper and confirmed green across `41/41` Rust tests, `30/30` pytest, `--headless-smoke`, and 3 `1280×800` Chromium screenshots.
```

```text
Task: AETHER v0.9.3 — BL-002 Trade Route Determinism, Pilot Price Override, Zero-Default Trade Interview & Shield Compat Fix
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Repo on `main` (`a1078e0` + uncommitted `v0.7`–`v0.9.2` changes preserved; `dist\AETHER.exe` `16,790,528` bytes v0.9.2), `LISTEN_8785=0`, `LISTEN_8786=0`, `backend/data/aether_settings.json` (`SHA256=<local-settings-sha256-unchanged>`), `%STAR_CITIZEN_ROOT%\LIVE\Game.log` (`11859` bytes).
- Authoritative GitHub Tracker adopted `2026-11-28 16:12 America/Toronto`: `https://github.com/KennyG1990/aether-sc-companion/issues/1`.
- `[REPRODUCED]` in `qa_bl002_live.py` on `:8786` (`v0.9.2`): (1) `B06b` `"I just sold 46 SCU of Medical Supplies at ARC-L4 for 5500 aUEC."` dropped `SOLD` (`receipts: []`, `legs[0].leg_status="BOUGHT"`, hallucinated confirmation); (2) `B07b` `"What shield upgrade fits my Cutlass Black?"` replied `"Size 2 quantum drive"` instead of shields; (3) `B01` `"I want to do some cargo trading today."` leaked synthetic defaults `500k` / `96 SCU` / `Crusader`; (4) `B03` emitted `"U-EX"` hyphenation.

RECONCILE:
- Audited `backend-rs/src/integrations/{uex.rs,shipyard.rs}`, `backend-rs/src/llm/router.rs`, `backend-rs/src/main.rs`, `backend-rs/src/voice/tts.rs`, `frontend/src/components/LauncherExperience.tsx`.
- Capability-map delta: Added `should_force_economy_tx_tool` Turn-1 deterministic guard (cargo `BUY`/`SELL`, pilot price logs, and active `"PLANNING"` interview completion), shared `is_non_economy_utterance`, context-aware `extract_terminal_or_location_with_ctx` (Lagrange `-L1..L5` + active leg terminals without infinitive `to` false matches), utterance category precedence + compatible alternatives in `check_component_compatibility`, zero-default `create_planning_record` (`0` SCU/budget), `CONFIRMED` receipts on `mark_leg_*`, and `U-EX` / narrow-NBSP thousands & `%` formatting in `sanitize_for_speech_and_display`.

PLAN:
- In-scope: `backend-rs/src/integrations/{uex.rs,shipyard.rs}`, `backend-rs/src/llm/router.rs`, `backend-rs/src/main.rs` (`0.9.3` + 3 tests), `backend-rs/src/voice/tts.rs` (`0.9.3`), `frontend/src/components/LauncherExperience.tsx` (`0.9.3`), `docs/PROJECT_ADAPTER_AND_LEDGER.md`, GitHub Issue #1.
- Out-of-scope: Editing Notion, `AGENTS.md`, or `.agents/skills/aether-closed-loop/SKILL.md`; committing/pushing `main`; touching `:8785`, `backend/data/aether_settings.json`, or `%STAR_CITIZEN_ROOT%\LIVE\Game.log`.

IMPLEMENT:
- `backend-rs/src/integrations/uex.rs`: Updated `create_planning_record` (`cargo_scu.clamp(0, 4608)`, `budget_auec.max(0)`) and `build_prompt_summary` (`"unset"` placeholders without raw `fn(...)` syntax).
- `backend-rs/src/integrations/shipyard.rs`: Added `compatible_alternatives_for_slot` recommendations when `check_component_compatibility` runs with `requested_size: None`.
- `backend-rs/src/llm/router.rs`: Fixed `sanitize_for_speech_and_display` (`UEX_HYPHEN_RE`, `NBSP_THOUSANDS_RE`, `SPACE_AUEC_THOUSANDS_RE`, `PCT_SPACE_RE`), added `"scu"` to `match_hangar_lifecycle_intent` `non_ship_noun`, resolved `extract_requested_categories` in `check_compatibility` + `"hardpoint limits:"` in `has_compat_check`, expanded `economy_market_data` arg/utterance fallbacks + active-leg defaults, zeroed `start_planning` synthetic defaults + added `has_planning_interview` Turn-2 guidance + synced explicit ship on `generate_and_activate` + added `mark_leg_*` `CONFIRMED` receipts, guarded `detect_shipyard_fallback_tool` against trade/budget cues, added `extract_terminal_or_location_with_ctx` + `should_force_economy_tx_tool` + Turn-1 override in `process_chat_turn`.
- `backend-rs/src/{main.rs,voice/tts.rs}` & `frontend/src/components/LauncherExperience.tsx`: Bumped version to `"0.9.3"` and added `test_v093_economy_tx_override_and_lagrange_terminal_extraction`, `test_v093_check_compatibility_uses_utterance_shield_category_and_lists_upgrades`, and `test_v093_trade_planning_zero_synthetic_defaults_and_uex_sanitizer`.

VALIDATE:
- `cargo test` (`backend-rs/`): `40 passed; 0 failed` (`3.19s`, `0` warnings).
- `pytest -q` (`backend/`): `30 passed, 1 warning` (`9.74s`, third-party Starlette `BlockingPortal` deprecation).
- `.\build-exe.ps1` -> exit `0` (`tsc -b && vite build` `1590` modules in `4.99s`; `cargo build --release` `4m 07s` -> `dist\AETHER.exe` `16,878,080` bytes / `16.1 MB`); `--headless-smoke` exit `0` (`ok: true`, `port: 18890`, `root_status: 200`, `spa_dist_ready: true`, `codex_count: 20`).
- Live isolated `:8786` QA (`qa_bl002_live.py`, exit `0`, `ALL_BL002_LIVE_CHECKS_PASSED`): `HEALTH=0.9.3`, UEX sync (`2,597` prices / `821` terminals), `B01` zero-default interview (`cargo_scu: 0`, `budget_auec: 0`, `starting_location: ""`), `B02` Cutlass Black `46 SCU` / `250k` 2-leg `ACTIVE` loop (`652,302 aUEC/hr`), `B03` next leg, `B04` & `B05` voice `Gold` @ `TDD New Babbage` `30,321` (`pilot_observed`) surviving forced UEX resync and formatted cleanly in speech, `B06a` & `B06b` `Thermalfoam` buy/sell both `CONFIRMED` (`BOUGHT` -> `SOLD`, `current_leg_index: 1`, `realized_profit_auec: 106,352`), `B07a` negative `price_buy=-50` -> `HTTP 400`, `B07b` Cutlass Black shield upgrade -> Size 2 shields (`FR-76`, `7MA "Lorica"`, `6MA "Kozane"`, zero Quantum Drive leak).
- Cleanup verified: `LISTEN_8786=0`, `LISTEN_8785=0`, `QA_DATA_EXISTS=False`, `QA_SC_EXISTS=False`, `SETTINGS_SHA256=<local-settings-sha256-unchanged>`, `GAMELOG_LEN=11859` (`11-25-2026 20:04:01`).

REVIEW:
- All `BL-002` / `v0.9.3` acceptance & negative criteria `done (evidenced)`; Notion and instruction files left untouched for the migration agent 's GitHub-first directive; GitHub Issue #1 kept strictly free of personal host paths, player handles, or settings hashes.

CLOSE:
- Ready for `BL-004`, `BL-005`, or `BL-006`, or `dev` branch initialization upon the project’s confirmation. Suggested commit title: `release(v0.9.3): enforce economy leg execution, zero-default trade planning, shield compat isolation, and NBSP speech formatting`

AAR:
- Triggers: `[REPRODUCED]` `AT_TERMINAL_RE` infinitive `to` false match (`B01`), `set_active_ship` stealing `PLANNING` interview answers (`B02`), and `\u{202f}` space-separated thousands (`B05`) required targeted post-lock plan revisions.
- Sustain: Strict assertions against live `dist\AETHER.exe` output (`not in r1`, `"quantum drive" not in r7b`, `"30321" in r5.replace(",", "")`) plus criticizing every spoken reply caught subtle UX bugs (`Size 2 quantum drive`, `500k`, `30 321`) that loose substring checks would have missed.
- Improve approach: Share utterance guard predicates (`is_non_economy_utterance`) across fallback detectors from day one and test realistic natural English prepositions (`"to do..."`, `"I'm flying..."`) in unit tests alongside regex additions.
- Improve tools: Keeping public-safe formatting templates ready prevents accidental host-path/handle leaks into public GitHub repositories.
- Highest-risk evidenced weakness + fix: Turn-1 LLM drifting to read-only tools or `set_active_ship` during active cargo execution/`PLANNING`; fixed deterministically via `should_force_economy_tx_tool` + `has_mutating_econ_call` + `PLANNING` completion guard (`test_v093_*` + `ALL_BL002_LIVE_CHECKS_PASSED`).
```

```text
Task: AETHER v0.9.2 — Hangar Fleet Lifecycle (BL-001), Retail Build 13165946 Game.log Audit (BL-003), & Shipyard Removal Hardening
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Repo on `main` (`a1078e0` + uncommitted v0.7–v0.9.1 work preserved; `dist\AETHER.exe` `16,758,272` bytes v0.9.1), `LISTEN_8785=0`, `LISTEN_8786=0`, `backend/data/aether_settings.json` (`SHA256=<local-settings-sha256-unchanged>`).
- Retail `%STAR_CITIZEN_ROOT%\LIVE\logbackups\Game Build(13165946)*.log` findings: `Location[Nyx_Levski | AsteroidClusterBase_Nyx_Social_Keeger_003 | RR_JP_NyxPyro | RR_JP_NyxCastra | RR_JP_StantonMagnus | RR_ARC_LEO | RR_HUR_L1 | GrimHEX]` not yet mapped cleanly; `CHANNEL_JOIN_RE` checked `handle` instead of `owner` for `pilot_is_owner` and re-emitted `SHIP_DETECTED` on every comms toast line.

RECONCILE:
- Audited `backend-rs/src/telemetry/gamelog.rs`, `backend-rs/src/rag/compiler.rs`, `backend-rs/src/llm/router.rs`, `backend-rs/src/main.rs`, `backend-rs/src/voice/tts.rs`, `frontend/src/components/{ShipBay3D.tsx,LauncherExperience.tsx}`, and `frontend/src/App.tsx`.
- `[REPRODUCED]` during initial `:8786` live QA: (1) `TelemetrySimulator::default().ship.source` is `"rust_simulator"`, causing `compiler.rs` (`== "simulator"`) to treat `"We're in a Gladius."` as a lie over `Game.log` `RSI Perseus`; (2) `gpt-oss-120b` emitted raw `{ "tool": ... }` JSON leaks when `allow_tools = false`; (3) Turn-1 drift triggered `open_shipyard_viewer` on `"What's going on with my Gladius?"` / `"Remove it"` instead of `manage_hangar_fleet`; (4) removing the active hull allowed `ShipBay3D` / `active_ship_name()` to snap back to the old URL ship or `Game.log` `detected_ship`.
- Capability-map delta: Added Build `13165946` Nyx/JP/station location mappings + owner-verified `SHIP_DETECTED` deduplication, deterministic `match_hangar_lifecycle_intent` / `should_force_hangar_lifecycle_tool` Turn-1 overrides + `resolve_hangar_target_ship` (`start_claim` prefers unclaimed `DESTROYED`), explicit `cfg.ship_name` precedence over boot `gamelog.detected_ship`, UTF-8-safe JSON leaked-tool stripping, and `GameLogWatcher` hot-reload on config save.

PLAN:
- In-scope: `backend-rs/src/telemetry/gamelog.rs`, `backend-rs/src/rag/compiler.rs`, `backend-rs/src/llm/router.rs`, `backend-rs/src/main.rs` (`AETHER_VERSION="0.9.2"`, `GameLogWatcher` hot-reload, 3 v0.9.2 unit tests), `backend-rs/src/voice/tts.rs` (`0.9.2` MCP clientInfo), `frontend/src/components/{ShipBay3D.tsx,LauncherExperience.tsx}`, `frontend/src/App.tsx`, `docs/PROJECT_ADAPTER_AND_LEDGER.md`, Notion Hub (`AETHER — Project Hub and North Star (Notion legacy view)`).
- Out-of-scope: Mutating `%STAR_CITIZEN_ROOT%\LIVE\Game.log`, `:8785`, `backend/data/aether_settings.json`, or `git commit`/`push` (until `dev` branch is initialized).
- Acceptance & Negative Checks:
  1. `cargo test` (`37/37`, 0 warnings), `npm run build` (0 errors), `pytest -q` (`30/30`), `.\build-exe.ps1` + `--headless-smoke` exit 0.
  2. Live isolated `:8786` + scratch `STAR_CITIZEN_EXE_PATH\Game.log` Build `13165946` ingestion (`Nyx_Levski` -> `Levski (Nyx)`, `RSI Perseus` via `PilotAlpha`), real-time `<Vehicle Destruction>` polling -> `Gladius` `DESTROYED` unclaimed, `L01`–`L08` conversational lifecycle incl. negative check (`Idris-M` not owned refusal), `1280×800` Chromium `UNCLAIMED` -> `Claim` -> `×` remove clearing to `Select Ship` (`0px` overlap, `0` errors), and clean teardown (`LISTEN_8786=0`, scratch removed, settings SHA256 & `%STAR_CITIZEN_ROOT%\LIVE\Game.log` unchanged).

IMPLEMENT:
- `backend-rs/src/telemetry/gamelog.rs`: Expanded `map_raw_location` for Build `13165946` (`RR_JP_*`, `Nyx_Levski` -> `"Levski (Nyx)"`, `AsteroidClusterBase_Nyx_Social_Keeger_003` -> `"Keeger Asteroid Base (Nyx)"`, `RR_ARC*`, `RR_HUR*`, `RR_CRU`, `RR_MIC*`); fixed `CHANNEL_JOIN_RE` to match `pilot_is_owner` against `owner` and emit `SHIP_DETECTED` only on `emit_events && ship_changed`.
- `backend-rs/src/rag/compiler.rs`: Fixed `is_sim_source` to accept `"rust_simulator"`, broadened non-negated ship-switch phrase detection, and prioritized switch intent -> explicit `ship_name` -> `gamelog_live_ship`.
- `backend-rs/src/llm/router.rs`: Added `extract_json_tool_call_span`, updated leak strippers & SSE sanitizer, added non-empty `clean_reply` fallback (`"Systems nominal, {pilot}."`), extracted `resolve_active_ship` / `match_hangar_lifecycle_intent` / `should_force_hangar_lifecycle_tool` (incl. `REMOVE_NAMED_RE` negative check + loadout/cart guards) / `resolve_hangar_target_ship`, cleared `gamelog.detected_ship` in `remove_ship`, prepended unclaimed `[HANGAR ALERT]` to `open_viewer`, and added Turn-2 `has_hangar_lifecycle_detail` relay guidance.
- `backend-rs/src/main.rs` & `backend-rs/src/voice/tts.rs`: Bumped version to `"0.9.2"`, prioritized explicit `cfg.ship_name` in `active_ship_name`, hot-reloaded `GameLogWatcher` on `api_post_config` exe path changes, cleared `gamelog.detected_ship` on `/api/shipyard/hangar` remove, synced `cfg.ship_name` on live `SHIP_DETECTED`, and added 3 v0.9.2 unit tests.
- `frontend/src/components/{LauncherExperience.tsx,ShipBay3D.tsx}` & `frontend/src/App.tsx`: Bumped Launcher fallback to `"0.9.2"`, added explicit `shipOverride` handling in `ShipBay3D.fetchState`, and cleared `config.ship_name = ""` on `refresh` when `cmd.ship_name === ""`.

VALIDATE:
- `.\build-exe.ps1` -> exit `0`: `tsc -b && vite build` (`5.39s`, `1590` modules), `cargo build --release` (`4m 06s`) -> `dist\AETHER.exe` (`16,790,528` bytes / `16.01 MB`); `--headless-smoke` exit `0` (`ok: true`, `port: 18890`, `root_status: 200`, `spa_dist_ready: true`, `codex_count: 20`).
- Live `:8786` QA (`qa_v092_live.py`, exit `0`, `ALL_V092_LIVE_CHECKS_PASSED`): `HEALTH=0.9.2`, Build `13165946` init (`Levski (Nyx)`, `pub_use1b_13165946_160`, `PilotAlpha`, `RSI Perseus`, `aboard_crew: ["WingmanBeta"]`, `events_parsed: 5`), live `<Vehicle Destruction>` (`Gladius` `DESTROYED`, `claimed: false`, `destroyed_zone: "Levski (Nyx)"`, `destroyed_reason: "combat"`), `L01`–`L08` incl. `L04` (`Claim it.` -> `CLAIMING` `03:56`), `L06` roster (`Cutlass Black`, `Gladius`), `L07` removal, and `L08` negative check (`Idris-M` -> `"No Idris-M is present in your fleet."`, `Gladius` intact).
- Rendered UI (`1280×800` Chromium via Browser Subagent `0975f4fa-fe5e-4e97-9e52-720117bca848`, `BROWSER_HOST_FACTS` origin `http://127.0.0.1:8786`, `final_step_520.png`): `DESKTOP EXE · v0.9.2`, auto-loaded `Cutlass Black UNCLAIMED` -> live `Claim` (`CLAIMING · 07:59` + `Ready`) -> `×` remove cleanly clearing to `Select Ship` / `NO ACTIVE VESSEL` (`RSI Perseus` absent), `0px` overlap across UI chrome/cards, `0` console/page/HTTP `>=400` errors.
- Cleanup & Final Post-Edit Tests: `LISTEN_8786=0`, `LISTEN_8785=0`, `QA_DATA_EXISTS=False`, `QA_SC_EXISTS=False`, `SETTINGS_SHA256=<local-settings-sha256-unchanged>`, `GAMELOG_LEN=11859` (`11-25-2026 20:04:01`); `cargo test` -> `37 passed; 0 failed` (`4.68s`, `0` warnings); `pytest -q` -> `30 passed, 1 warning` (`14.40s`, third-party starlette `BlockingPortal` deprecation).

REVIEW:
- All scoped `v0.9.2` (`BL-001`, `BL-003`) acceptance & negative checks `done (evidenced)`. Honest UI polish observations logged for backlog (`BL-006`): `.drawer-hangar-bar` ellipsizes `(Levski (Nyx))` in `314px` width next to action buttons, and `.shipyard-picker-popover` stays open after clicking `×` remove until dismissed. No unauthorized `:8785`, settings, or `Game.log` mutations.

CLOSE:
- Ready for next prioritized backlog item (`BL-002` — Multi-Leg Voice Trade Route Planning & Pilot Price Observation Live QA) and future `dev`-branch sync when initialized. Suggested commit title: `release(v0.9.2): harden hangar fleet lifecycle, retail Build 13165946 Game.log parsing, and Shipyard ship removal`

AAR:
- Triggers: `[REPRODUCED]` mid-QA failures on `"rust_simulator"` ship-switch classification, `gpt-oss-120b` JSON tool leaks, Turn-1 fleet drift, and Shipyard removal snapback required scope expansion to `compiler.rs`, `ShipBay3D.tsx`, and `App.tsx`.
- Sustain: Reproducing against a real retail Build `13165946` excerpt + live Player2 + `1280×800` Chromium caught every backend/frontend coupling gap before release.
- Improve approach: Never share state predicates across modules using ad-hoc string literals (`"simulator"` vs `"rust_simulator"`); centralize simulator-source detection in one shared helper.
- Improve tools: Pre-seeding live QA state specifically for the Browser Subagent eliminated redundant manual setup turns before screenshot verification.
- Highest-risk evidenced weakness + fix: Implicit `gamelog.detected_ship` & URL query fallbacks overriding empty hangar removal; fixed via explicit `cfg.ship_name` precedence + clearing `gamelog.detected_ship` + explicit `shipOverride` in `ShipBay3D` (`test_v092_*` + `1280×800` `final_step_520.png` green).
```

```text
Task: AETHER v0.9.1 — TTS 502 Resilience, Natural Speech & Compat Isolation, Cart Layout Polish, and Notion Knowledge Hub Bootstrap
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Repo state on `main` post-v0.9.0 (`dist\AETHER.exe` `15.96 MB`), `cargo test`: `30/30`, Python `pytest`: `30/30`, `LISTEN_8786=0`, `backend/data/aether_settings.json` clean (`SHA256=<local-settings-sha256-unchanged>`, `ship_name: ""`).
- Workspace closed-loop skills/rules present: `AGENTS.md`, `.agents/skills/aether-closed-loop/SKILL.md`.
- User approved: bootstrap `AETHER — Project Hub and North Star` at Notion workspace root (no `.ps1` scripts), polish v0.9.1, and deliver the real project-specific autonomous `/goal` prompt.

RECONCILE:
- Checked `backend-rs/src/voice/tts.rs` (`synthesize_mp3`, `clientInfo` version), `backend-rs/src/integrations/shipyard.rs` (`check_component_compatibility`), `backend-rs/src/llm/router.rs` (`sanitize_for_speech_and_display`, `detect_shipyard_fallback_tool`, `process_chat_turn`), `backend-rs/src/main.rs` (`AETHER_VERSION`, `mod tests`), and `frontend/src/components/{LauncherExperience.tsx,ShipBay3D.tsx}` + `styles.css` (Cart layout).
- `[REPRODUCED]` mid-verification in live isolated `:8786` Turn `T04` right after `T03`: weapon leak (`Predator Scattergun`) occurred on `T04` due to broad `"all"` category matching `slot_groups[0]`, Turn-1 LLM arg drift overriding `parsed_sz_cat`, and `recent_history` carrying `T03` weapon prose into Turn 2.
- Capability-map delta: Added transient TTS HTTP `429/500/502/503/504` retry loop, broad category rejection in compatibility checks, deterministic `should_force_incompat_check` Turn-1 override (strictly when `compatible == false`), Turn-2 compat context isolation (`has_compat_check`), natural `=S#`/`<=S#` speech expansion, and 2-row non-clipping Shipyard Cart item geometry.

PLAN:
- In-scope: `docs/PROJECT_ADAPTER_AND_LEDGER.md`, `backend-rs/src/main.rs` (`0.9.1` + 4 v0.9.1 unit tests), `backend-rs/src/voice/tts.rs`, `backend-rs/src/integrations/shipyard.rs`, `backend-rs/src/llm/router.rs`, `frontend/src/components/LauncherExperience.tsx`, `frontend/src/components/ShipBay3D.tsx`, `frontend/src/styles.css`, `.\build-exe.ps1` + `--headless-smoke`, isolated `:8786` live QA (`T01`–`T07`, `T04a` + `T04b` back-to-back after `T03`, `POST /api/tts/speak`, `:8786` Spotify URI, empty initial ship), `1280x800` Chromium Cart/Launcher UI verification, clean `cargo test` (`34/34`) + `pytest` (`30/30`), Notion Hub bootstrap + `00 Rehydrate` round-trip check.
- Out-of-scope: Creating `.ps1` Notion scripts, Git commit/push, mutating `:8785` or `backend/data/aether_settings.json`.

IMPLEMENT:
- `backend-rs/src/voice/tts.rs`: Added `is_transient_tts_status` (`429 | 500 | 502 | 503 | 504`), unified `BACKOFFS_MS = [0, 250, 600]` retry loop inside `synthesize_mp3` (fail-fast on deterministic `402`), updated MCP `clientInfo` version to `"0.9.1"`.
- `backend-rs/src/integrations/shipyard.rs`: Guarded `check_component_compatibility` against broad `"all" | "any" | "hardpoint" | "hardpoints"` tokens falling through to `slot_groups[0]`.
- `backend-rs/src/llm/router.rs`: Added `MAX_SLOT_RE` / `EXACT_SLOT_RE` natural speech conversion; added `is_non_broad_slot_filter`, shared `has_size_compatibility_intent`, and deterministic `should_force_incompat_check` (overriding Turn-1 `tool_acc` strictly when `compatible == false`); prioritized `parsed_sz_cat` size over drifted LLM args; isolated Turn-2 `t2_msgs` and added `has_compat_check` relay guidance.
- `frontend/src/components/LauncherExperience.tsx`, `ShipBay3D.tsx`, `styles.css`: Bumped Launcher fallback to `"0.9.1"` and refactored Cart row into `.cart-item-top` + `.cart-item-bottom` so `2× Revenant Gatling`, `113.9k aUEC`, shop name, `+15m`, and bell render cleanly inside `322px`.
- `backend-rs/src/main.rs`: Bumped `AETHER_VERSION = "0.9.1"` and added 4 unit tests (`test_v091_tts_retry_recovers_from_transient_502_and_fails_fast_on_402`, `test_v091_speech_sanitizer_converts_slot_tokens_naturally`, `test_v091_compat_check_rejects_broad_all_and_isolates_shield_category`, `test_v091_incompat_override_blocks_s4_shield_but_allows_valid_s3_swap`).

VALIDATE:
- `.\build-exe.ps1` -> exit `0`: Vite (`4.42s`, `1590` modules), `cargo build --release` (`3m 15s`, `0` warnings) -> `dist\AETHER.exe` (`15.98 MB`); `--headless-smoke` -> exit `0` (`ok: true`, `port: 18890`, `root_status: 200`, `spa_dist_ready: true`, `codex_count: 20`).
- Live isolated `:8786` QA (`qa_v091_live.py`) -> exit `0` (`ALL_QA_CHECKS_PASSED`):
  - Preflight: `PREFLIGHT_VER=0.9.1`, `INITIAL_SHIPYARD={"ship": null, "spec": false}`, `:8786` Spotify URI confirmed, `POST /api/tts/speak` -> `HTTP 200`, `audio/mpeg`, `21,360` bytes (negative-path `402` fail-fast + `502` retry verified by unit test).
  - Turns `T01`–`T07`: `T01` active ship set -> Cutlass Black (`46 SCU`, `CONFIRMED`); `T02` opens 3D loadout + describes all stock parts; `T03` recommends `Hemera`/`SunFire` + `Revenant Gatling`/`Dominance-3`; `T04a` & `T04b` cleanly reject `Size 4` shield, state `Size 2` limit + `FR-76`/`7MA ‘Lorica’`/`6MA ‘Kozane’` with zero weapon/`=S2` leaks; `T05` (`FR-76`) & `T06` (`2× Size 3 Revenant Gatlings` — proves valid size swap is not blocked) execute with `CONFIRMED` receipts; `T07` Gold @ Lorville quotes UEX timestamped price + uncertainty hedge.
- Rendered UI (`1280×800` Chromium Browser Subagent `0975f4fa-fe5e-4e97-9e52-720117bca848`): Launcher `DEV MODE · V0.9.1`, Shipyard 2-row Cart (`2× Revenant Gatling` + `113.9k aUEC`) unclipped with `0px` overlap & `0` console/page/HTTP `>=400` errors.
- Cleanup & Final Regressions (`QA_EXISTS=False`, `LISTEN_8786=0`, `SETTINGS_SHA256=<local-settings-sha256-unchanged>`): `cargo test` -> `34 passed; 0 failed` (`2.42s`, `0` warnings); `pytest -q` -> `30 passed` (`9.07s`).
- Notion Hub (`09 Preserve -> 00 Rehydrate` Round-Trip): Created `AETHER — Project Hub and North Star (Notion legacy view)` under `<workspace-parent>`, populated via `API-update-page-markdown` (`truncated: false`), and verified via `API-post-search` + `API-retrieve-page-markdown`.

REVIEW:
- All scoped v0.9.1 requirements `done (evidenced)`; Notion Hub bootstrapped & round-trip verified in same session (`AETHER — Project Hub and North Star (Notion legacy view)`); no extraneous `.ps1` scripts or unauthorized `:8785` / settings mutations.

CLOSE:
- Notion Hub synchronized (`AETHER — Project Hub and North Star (Notion legacy view)`) and ready-to-run zero-placeholder autonomous `/goal` prompt delivered (`<!-- GOAL_COMPLETE -->`). Suggested commit title: `release(v0.9.1): harden TTS retry, isolate compat checks, polish Cart UI, and bootstrap closed-loop docs`

AAR:
- Triggers: `[REPRODUCED]` intermittent `T04` weapon leak after `T03`; earlier prompt iteration included a `[DESCRIBE YOUR REQUEST]` placeholder that blocked immediate `/goal` utility.
- Sustain: Zero-default ship invariant + isolated `:8786` scratch QA + deterministic Rust unit guards caught both `broad "all"` and `T03->T04` LLM drift before closeout.
- Improve approach: Enforce deterministic compatibility guards prior to LLM fallback rather than relying solely on Turn-2 prompt phrasing when strong prior-turn tool context exists.
- Improve tools: Deliver immediately executable project-specific prompts with prefilled paths, invariants, and gates — zero bracketed placeholders.
- Highest-risk evidenced weakness + fix: Turn-1 LLM arg drift overriding user size requests; fixed via `should_force_incompat_check` + `parsed_sz_cat` precedence + `has_compat_check` Turn-2 history isolation (`test_v091_incompat_override_blocks_s4_shield_but_allows_valid_s3_swap` green).
```

```text
Task: AETHER v0.9.0 — End-to-End QOL, Architecture & Player-Output Hardening Pass
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Git HEAD `a1078e0` with uncommitted v0.1–v0.8.1 changes preserved; `dist\AETHER.exe` (15.88 MB) baseline.
- `cargo test`: `24/24` green; Python `pytest`: `30/30` green; `LISTEN_8786=0` (`:8785` untouched); `backend/data/aether_settings.json` (`SHA256=<local-settings-sha256-unchanged>`) had `ship_name: ""`, `llm_provider: "openrouter"`, `tts_enabled: true`, `wake_word_enabled: true`.
- `[REPRODUCED]` defects found via live 10-ship audit, 14-turn Player2 (`gpt-oss-120b`) run, SC Wiki port-tree dump, and 1280x800 full-screen Chromium audit:
  1. `shipyard.rs` `collect_port_leaves` skipped `WeaponGun` leaves carrying `WeaponAttachment` children (Cutlass Black missing 2x S3 body Gatlings; Gladius missing nose Gatling), skipped `mining_arm` (Prospector 0 mining lasers), and skipped `ToolArm`/`SalvageHead` recursion (Vulture 0 salvage scrapers). Stale SQLite cached ships lacked `parse_schema_ver`.
  2. `main.rs` `/api/shipyard/{swap,cart}` & `ShipBay3D.tsx` ignored `item_uuid`, causing S3/S4 duplicate-named parts (`Revenant Gatling`) to pick the wrong size.
  3. `router.rs` `detect_economy_fallback_tool` hijacked combat prompts (`F7A Hornet Mk II`) into activating a Tungsten trade loop during `PLANNING`, Turn-1 + Turn-2 double-spoke, decimal numbers (`43.4 Gm`, `226.8k`) broke streaming TTS mid-number, Markdown formatting was not scrubbed for speech, generic Turn-2 prompts bloated hangar/trade/upgrade replies (`~900` chars / `"No PIP warnings"` on trade!), `"Add Hemera and FR-76"` dropped `FR-76` and invented a fake gun, `"cargo trading in my Cutlass Black, I have 150k"` ignored 46 SCU and re-asked for specs, and empty-ship calibration spoke `"and live ."`. Plus Turn-2/Turn-1 `gpt-oss-120b` leaked raw `manage_hangar_fleet(action=...)` text, emitted `"78.4 k"` spacing artifacts, and wrote 19-sentence ungrounded combat essays on `F7A`.
  4. `main.rs` arrival reminders formatted `~281910 aUEC` without commas and blamed all items on item 0's shop; `spotify.rs` exposed stale `:8785` redirect URI on `:8786`.
  5. UI overlays/layout: Shipyard left-rail dropdown overlapped `MISSILE RACKS` (`186x28 px`) & subtitle overlapped Shopping List (`23.5x9.5 px`); Core Orb long subtitle/calibration strip overlapped `.orb-reflection-floor`; Hologram `Own Ship` kept `PYRO` pill active & showed stale `SCALE · PYRO SYSTEM`; Settings Config showed `:8785` Spotify URI, clipped ASOP placeholder, and preserved scroll offset across tab switches; Shipyard `UPGRADES -> All` led with negative `-14,345 DMG` missile downgrades.

RECONCILE:
- Audited SC Wiki vehicle port payloads (`Cutlass Black`, `Gladius`, `Prospector`, `Vulture`), SQLite schema migrations (`shipyard.rs`), SSE streaming & tool-fallback chains (`router.rs`), system prompt templates (`compiler.rs`), Spotify OAuth status/callback wiring (`spotify.rs`, `main.rs`), TTS speech sanitizer (`tts.rs`), and 3D/React/CSS overlay geometry (`App.tsx`, `ShipBay3D.tsx`, `HoloDeck3D.tsx`, `InspectorPanel.tsx`, `SettingsModal.tsx`, `LauncherExperience.tsx`, `styles.css`).
- Capability-map delta: Upgraded ship parser schema (`SHIP_PARSE_SCHEMA_VER = 2`) with leaf-attachment & industrial arm support, added UUID-disambiguated swaps/cart items, added UTF-8-safe leaked tool-call suppression & tactical fallback routing (`detect_tactical_fallback_tool`), added decimal-safe SSE chunking & frosted subtitle scrims, and prioritized positive core upgrades in Shipyard drawer sorting.

PLAN:
- In-scope: `shipyard.rs`, `main.rs`, `spotify.rs`, `router.rs`, `compiler.rs`, `tts.rs`, `App.tsx`, `ShipBay3D.tsx`, `HoloDeck3D.tsx`, `InspectorPanel.tsx`, `SettingsModal.tsx`, `LauncherExperience.tsx`, `styles.css`, 6 new v0.9.0 Rust unit/regression tests, full `.\build-exe.ps1` + `--headless-smoke`, isolated `:8786` re-drive (10 ships + 13 live Player2 turns + 1280x800 full-screen Browser audit + screenshot inspection), and clean closeout.
- Out-of-scope: Git commit/push, mutating Python `backend/` runtime logic, or mutating user's `:8785` or persistent `backend/data/`.

IMPLEMENT:
- `backend-rs/src/integrations/shipyard.rs`: Added `parse_schema_ver` (`SHIP_PARSE_SCHEMA_VER = 2`) with SQLite cache invalidation on stale v1 rows; fixed `collect_port_leaves` (`is_terminal_leaf` for `WeaponGun` w/ `WeaponAttachment` children, `ToolArm`/`SalvageHead`/`TurretBase`/`MissileLauncher` recursion, `mining_arm` unblocked, tractor excluded); added UUID-first lookup helpers (`find_component_by_uuid`, `has_component_named`, `best_matching_slot_for_item`).
- `backend-rs/src/integrations/spotify.rs` & `backend-rs/src/main.rs`: Wired live `bound_port` into Spotify redirect URI (`status_json`, `build_auth_url`, `exchange_code`), bumped `AETHER_VERSION = "0.9.0"`, honored `item_uuid` on `/api/shipyard/{swap,cart}`, formatted arrival reminder totals with commas & unique shops (`across ...`).
- `backend-rs/src/rag/compiler.rs`, `backend-rs/src/llm/router.rs`, & `backend-rs/src/voice/tts.rs`: Replaced inline Python call syntax with natural tool guidance + concise cockpit prose directive; added UTF-8-safe `match_leaked_tool_name` / `looks_like_leaked_tool_prefix` / `strip_leaked_tool_call_syntax` + SSE mid-stream leak suppression; normalized `(\d+(?:\.\d+)?)\s+k\b -> $1k`; added `find_safe_sentence_split` decimal/abbreviation guard; added `detect_tactical_fallback_tool` (`analyze_combat_threat`); guarded `detect_economy_fallback_tool` against combat/ship-switch hijacks and parsed `"150k"` budgets cleanly; fixed empty-ship calibration grammar; supported multi-item cart/swap parsing and `max_tokens` (`420`/`560`); applied `sanitize_for_speech_and_display` inside `tts::synthesize_mp3`.
- `frontend/src/App.tsx`, `ShipBay3D.tsx`, `HoloDeck3D.tsx`, `InspectorPanel.tsx`, `SettingsModal.tsx`, `LauncherExperience.tsx`, `styles.css`: Fixed TTS interruption & calibration banner visibility + single-line `.cal-live-strip` labels + Core Orb spacing (`padding-bottom: 144px`, `.orb-reflection-floor` `height: 96px`); added frosted `.subtitle-stage.stage-overlay-sub` scrims (`holo-sub`, `shipyard-sub`) w/ dismiss `×`; clamped & mutually collapsed left-rail `.callout-dropdown` vs Cart, sent `item_uuid`, widened Cart (`322px`) & sorted `UPGRADES -> All` positive core upgrades first; fixed Hologram `Own Ship` active pill & `OWN VESSEL · HULL TELEMETRY` card + `110×38` label spacing; updated Settings Spotify URI fallback, widened ASOP input (`215–245px`), reset modal `scrollTop = 0` on tab change, and updated Launcher fallback to `0.9.0`.
- `backend-rs/src/main.rs`: Added 6 v0.9.0 unit tests (`test_v090_port_parser_captures_gatlings_and_industrial_heads`, `test_v090_safe_sentence_split_and_speech_sanitizer`, `test_v090_economy_fallback_no_combat_hijack_and_cutlass_trade`, `test_v090_uuid_resolution_and_multi_item_shopping_list`, `test_v090_leaked_tool_call_and_k_spacing_sanitizer`, `test_v090_tactical_combat_fallback_triggers_on_f7a`).

VALIDATE:
- Frontend build (`cd frontend; npm run build`): **exit `0`** (`1590` modules, `0` TS errors, `5.61s`).
- Release packaging & Smoke (`.\build-exe.ps1`): **exit `0`**, `dist\AETHER.exe` (**`15.96 MB`**, `0` Rust warnings), `--headless-smoke` exit `0` (`ok: true`, `port: 18890`, `root_status: 200`, `engine: "rust-axum"`, `spa_dist_ready: true`, `codex_count: 20`).
- Live isolated `:8786` QA (10 SC Wiki ships + UUID cart + 13 live Player2 SSE turns):
  - All 10 ships parsed cleanly (`ver=2`, `scunpacked_live`): `Cutlass Black` (`pilot_guns` `2x S3`, `wing_guns` `2x S3`, `turret_guns` `2x S3`), `Gladius` (`nose_guns`, `wing_guns`), `Prospector` (`mining_lasers`), `Vulture` (`salvage_heads`, tractor excluded).
  - Revenant S3 UUID cart add recorded `size=3`; `T05` added both `Hemera` + `FR-76`; `T08` auto-activated `46 SCU` Cutlass Black trade plan; `T10` grounded `F7A` combat response via `analyze_combat_threat` in `3` sentences (`344` chars); `T01` (`142` chars) & `T12` (`202` chars) had `0` raw tool-call leaks; `0` `k`-spacing artifacts or broken decimal splits.
- Live `:8786` Chromium UI & Visual Inspection (`1280×800`, Browser Subagent `0975f4fa-fe5e-4e97-9e52-720117bca848` + `read_file` on `step_491`, `step_499`, `step_501` / `final_step_501.png`):
  - Core Orb: `0px` overlap between `.orb-reflection-floor` and `.cal-live-strip` (`6.25px` gap) / `.subtitle-stage.core-sub`; `"TARS Personality Matrix"` single-line (`15px` height).
  - Shipyard: `UPGRADES -> All` leads with `+201 DPS Revenant Gatling`, `+77 DPS Dominance-3`, `+3,360 HP FR-76`, `+2,800 HP 7MA 'Lorica'`; Cart (`322px`) has `0px` overlap against `.shipyard-sub` (`16px` horizontal gap) and all 8 callouts.
  - Settings: `Config` -> `Tactical & Log` resets `.modal-body.scrollTop` to `0`; Spotify URI shows `http://127.0.0.1:8786/api/spotify/callback`; ASOP placeholder unclipped.
  - Browser runtime health: `0` console errors, `0` uncaught page errors; `1` transient upstream `HTTP 502` on background `POST /api/tts/speak` playback (all page/Shipyard/Settings endpoints `200`).
- Post-cleanup Final Regressions (`LISTEN_8786=0`, `QA_EXISTS=False`, `backend/data/aether_settings.json` SHA256 unchanged `<local-settings-sha256-unchanged>`):
  - `cargo test` (`backend-rs`): **`30 passed; 0 failed`** (`2.95s`, `0` warnings).
  - `pytest -q` (`backend`): **`30 passed, 1 warning`** (`9.95s`).

REVIEW & CLOSE:
- All v0.9.0 requirements `done (evidenced)`. Honest minor polish notes preserved for future backlog: Cart text inside `322px` slightly ellipses long shop terminal names (`Ship Weapons - Crusader Showroo...`) beside action icons, `T04` mentioned `"=S2"` token verbatim in speech once, and background `POST /api/tts/speak` saw one transient external HTTP 502 during automated UI playback.
- Suggested commit title (do not auto-commit): `feat(v0.9.0): harden SC Wiki port parser, UUID swaps, anti-leak LLM router, tactical combat fallback & HUD scrims`

AAR:
- Triggers: Post-lock `gpt-oss-120b` Turn-2 `manage_hangar_fleet(...)` text leak, 19-sentence ungrounded F7A essay, `"78.4 k"` spacing artifact, Core Orb `33.75px` `.cal-live-strip` overlap, Shipyard downgrade-first sort, and a transient UTF-8 byte-index panic caught by the new Rust sanitizer unit test.
- Sustain: Live end-to-end QA against real Player2 + live SC Wiki JSON + `1280×800` Chromium bounding-box measurement caught multiple subtle defects that synthetic unit mocks alone would have missed.
- Improve approach: Never embed Python-style `fn(arg=val)` examples inside LLM system prompts (even in prose guides for OpenAI-tool models); always check UTF-8 boundaries via `.get(..len)` instead of byte slicing against ASCII keyword lengths.
- Improve tools: PowerShell `Select-String` works reliably where `rg` is absent on Windows; keeping QA scripts free of overly broad regexes (like `\d\.$` matching `"Area 18."`) avoids false positives during automated SSE verification.
- Highest-risk evidenced weakness: Upstream Player2 ElevenLabs TTS proxy returned one transient `502 Bad Gateway` during rapid automated `/api/tts/speak` calls (`frontend` gracefully continues without crashing); also consider softening `=S2` token phrasing in `T04` compatibility explanations and expanding Cart row truncation tooltips in a future minor polish pass.
```

```text
Task: AETHER v0.8.1 — Inline Glassy Callout Dropdown (Soft Blended Edges + Smooth Animated Scroll, Preserving Right Master List)
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Git HEAD `a1078e0` with uncommitted v0.1–v0.8.0 changes preserved; `dist\AETHER.exe` (15.87 MB) baseline.
- `cargo test` (`backend-rs`): `24 passed; 0 failed` (`3.27s`); Python `.venv\Scripts\python.exe -m pytest -q`: `30 passed, 1 warning` (`9.82s`); `:8786` free (`0` listeners; `:8785` untouched).
- `backend/data/aether_settings.json` clean (`ship_name: ""`, `llm_provider: "openrouter"`, `tts_enabled: true`, `wake_word_enabled: true`).
- `[REPRODUCED]` gap: clicking any `.shipyard-callout` set `selectedSlotId` AND overwrote `category` (`setCategory(c.slot.category)`), replacing/filtering the right-side `.shipyard-drawer` instead of opening an inline dropdown at the component; `layoutSide()` sorted callouts dynamically by oscillating 3D `sy` while the hull rotated and lacked clearance reservation below an expanded card.

RECONCILE:
- `GET /api/shipyard/components` (`backend-rs/src/main.rs:2110-2164`) already resolves `?ship=...&slot=<group_id>&planet=...&limit=...` with exact size/category compatibility (zero backend API modifications needed).
- Audited `ShipBay3D.tsx` (`1556` lines) + `styles.css` (`2452` lines): single `.shipyard-drawer` owns the master list via `fetchComponents(...)`; callout cards render inside `.shipyard-stage` alongside `.shipyard-leader-svg` polylines synced to `(c.boxX, c.boxY)`.
- Capability-map delta: Decoupled inline slot inspection from the right master catalog drawer, added damped inertial `requestAnimationFrame` wheel scroll + feathered multi-edge/scroll gradient masks on `.callout-dropdown`, stabilized canonical `slot_groups` rail ordering, and added smooth interpolated zero-overlap dropdown clearance in `layoutSide()`.

PLAN:
- Locked `SPECIFIED` contract covering `ShipBay3D.tsx`, `styles.css`, `npm run build` + `.\build-exe.ps1` (`--headless-smoke`), live `:8786` + Browser Subagent `1280×800` interaction/wheel/overlap/screenshot checks, and clean regression closeout. Zero post-lock scope deviations.

IMPLEMENT:
- `frontend/src/components/ShipBay3D.tsx`:
  - Added `Missile` DMG delta branch in `deltaBadgeText`; added `CalloutGlassDropdown` component with non-passive damped inertial wheel scrolling (`p.current += (p.target - p.current) * 0.14` in `requestAnimationFrame`), hidden native scrollbar, delicate 2px animated thumb rail (`callout-dd-thumb`), `pointerDown`/`click`/`wheel` stopPropagation (blocking accidental 3D zoom/drag), optional per-planet reset pill, and inline `Swap` / `Owned` / `+` actions.
  - Added dedicated `slotComponents` fetch hook (`GET /api/shipyard/components?ship=...&slot=...&limit=36`) and removed `selectedSlotId` / `slot` coupling from right-side `fetchComponents` + `All` pill so the right-side `.shipyard-drawer` remains an independent master list.
  - Upgraded Three.js `layoutSide()` to keep deterministic canonical `slot_groups` order, reserve dynamic vertical dropdown clearance (`DROPDOWN_RESERVE = 202`, rail bounds `minY = 76..maxBottom`) shifting lower siblings down and raising bottom-anchored rails cleanly, and smoothly lerp `boxY` (`calloutAnimYRef`) so cards and `.shipyard-leader-svg` leader lines glide together with `0px` overlap; added `Escape` and empty-canvas click dismissal plus gentler hull rotation spin while hovering the dropdown.
- `frontend/src/styles.css`:
  - Replaced absolute positioning on `.shipyard-callout` with `.shipyard-callout-wrap` (`z-index: 26` when open), added `.callout-chevron` rotation indicator, `@keyframes calloutGlassUnfurl`, smoked-glass `.callout-dropdown` (`backdrop-filter: blur(22px) saturate(1.22)`) with dual-axis soft-edge perimeter `mask-image` / `-webkit-mask-image` (`mask-composite: intersect`), vertical scroll-edge fade mask on `.callout-dd-scroll` (`max-height: 176px`), and sleek hairline `.callout-dd-rail` / `.callout-dd-thumb`.
- Deliberately unchanged: Rust `backend-rs/` (`24/24`) and Python `backend/` (`30/30`); external `:8785` untouched.

VALIDATE:
- Frontend build (`cd frontend; npm run build`): **exit `0`** (`tsc -b && vite build`, `1590` modules, `0` TS errors, `dist/assets/index-BaR7ov8W.css` + `index-CHFI-ZdH.js` in `6.46s`).
- Release packaging & Smoke (`.\build-exe.ps1`): **exit `0`**, `dist\AETHER.exe` (**`15.88 MB`**, `0` Rust warnings), `--headless-smoke` exit `0` (`ok: true`, `port: 18890`, `root_status: 200`, `engine: "rust-axum"`, `demo_ping_ok: true`, `spa_dist_ready: true`).
- Live `:8786` Real Browser UI & Visual Inspection (`1280×800`, Browser Subagent `0975f4fa-fe5e-4e97-9e52-720117bca848`, host-verified `BROWSER_HOST_FACTS` `final_step_386.png` & `final_step_402.png`):
  - Right-side `.shipyard-drawer` preserved intact: `Upgrades` / `All` active with `48` `.comp-card` items (`Arrester III Missile`, `Thunderbolt III Missile`) unchanged before and after clicking `WING WEAPONS`.
  - Left-rail `WING WEAPONS`: `.callout-dropdown.left` opened `5px` below card (`y=190.47`, `h=186`), scroll viewport `176px` (`36` items, `2407px` scrollHeight), mouse wheel progressed smoothly across frames (`y0=209.47 -> yMid=77.47 -> ySettled=6.47`), **`0px` overlap** with sibling callouts/ribbon/dock/drawer/orb.
  - Right-rail `QUANTUM DRIVE` + Inline Swap: `.callout-dropdown.right` (`dd.right=918 < drawer.x=944`, `26px` gap) swapped `Hemera` inline -> card updated to `Hemera · PLANNED SWAP`, top QT updated to `326 Mm/s +88`; bottom-most `COOLERS` dropdown stayed inside viewport (`dd.bottom=620.95 < 800`, `0px` overlap).
  - Negative/dismissal & error check: `Escape` closed dropdown (`0` open); **`0` console errors**, **`0` uncaught page errors**.
  - Visual screenshot inspection (`final_step_402.png` + `final_step_386.png`): confirmed soft blended multi-edge & scroll-edge feathering, crisp 2–3 visible rows (`Hemera` fading cleanly above `SunFire`/`Huracan`), hairline progress indicator, and zero clipping/artifacts.
- Post-cleanup Final Regression (`2026-11-27T15:39`): `POST /api/shipyard/swap {"ship":"Cutlass Black","reset":true}` (`planned=0`, `cfg_ship=''`, `hangar_len=0`), `LISTEN_8786=0`, **`cargo test` `24 passed; 0 failed` (`2.58s`)**, **Python `pytest` `30 passed, 1 warning` (`10.07s`)**, `backend/data/aether_settings.json` verified clean (`ship_name: ""`), `git status --short` clean of scratch files.

REVIEW & CLOSE:
- All requested UX/visual behaviors (`drop down at component`, `smooth animated glassy scroll`, `softly blended edges`, `few components at a time`, `single master list on side preserved`) `done (evidenced)`.
- Suggested commit title (do not auto-commit): `feat(ui): add inline feathered-glass callout dropdown with smooth inertial scroll while keeping right master list`

AAR:
- Triggers: None — cleanly implemented, built, and verified on the first pass (`0` build/test/layout failures); captured one extra browser frame (`final_step_402.png`) so `BROWSER_HOST_FACTS.latest_screenshot` explicitly displays the open scrolled glassy dropdown state.
- Sustain: Decoupling slot-callout state from right-drawer filters upfront and syncing smoothed `boxY` inside `animate()` kept SVG leader lines and displaced callout cards locked with `0px` overlap even for bottom-most cards like `COOLERS`.
- Improve approach: Continue inspecting live `BROWSER_HOST_FACTS` final frames directly with `read_file` whenever validating visual shaders/masks/blur.
- Improve tools: No evidenced weakness (`backdrop-filter: blur(22px)` + dual-axis `mask-composite: intersect` rendered cleanly without WebView2/Chromium artifacts).
```

```text
Task: AETHER v0.8.0 — Zero Default Ship, Fuzzy Ship Matching, Natural Cutlass Black Loadout/Upgrade Flow & QoL Hardening
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Pre-edit repo state on `main` (v0.7.0 `dist\AETHER.exe`), Rust `cargo test` `20 passed; 0 failed` (`2.52s`, `0` warnings), Python `.venv\Scripts\python.exe -m pytest -v` `30 passed, 1 warning` (`10.38s`), `:8786` free (`:8785` untouched).
- `backend/data/aether_settings.json` had `"ship_name": "UEES Aetherion (Zeus Mk II ES)"`; `config.rs:358`, `shipyard.rs:538/641/1515`, `main.rs:1166/1763/1806/1964/2036/2155`, `tactical.rs:810`, `router.rs:1075/1358`, `ShipBay3D.tsx:779/886`, and `InspectorPanel.tsx:163` defaulted or fell back to `Zeus Mk II ES` / `RSI Galaxy`.
- `[REPRODUCED]` gaps: (1) Saying `"we're in a cuttlas black"` failed ship lookup and needed `set_active_ship` + lie-detector guard when no live `Game.log` vessel exists; (2) `open_viewer` summarized DPS/Shield/QT stats without explaining every currently equipped component; (3) upgrading multiple systems (`"quantum drive and the weapons"`) only handled one category; (4) natural oversized phrasing (`"I want a size 4 shield generator"`) bypassed compatibility rejection; (5) `All` catalog drawer on Cutlass Black initially returned `0` items after naive post-truncation filtering (`filter_components(..., 150)` sorted `S4..S12` first), and SC Wiki's `-bis2950` edition slug shadowed canonical `drak-cutlass-black` while `Tempest II` (`17545 dmg`) self-recommended itself and was misread as `175k` by `gpt-oss-120b`.

RECONCILE:
- Audited all writers/readers of `ship_name`, `active_ship_name()`, `resolve_ship`, `resolve_ship_offline`, `evaluate_pilot_truth`, `compile_turn_prompt`, `detect_shipyard_fallback_tool`, `inspect_ship_and_upgrades`, `manage_hangar_fleet`, `api_shipyard_{state,hangar,components,swap,cart}`, `ShipBay3D.tsx`, `InspectorPanel.tsx`, and `App.tsx`, plus live `api.star-citizen.wiki` Cutlass Black port payloads.
- Capability-map delta: Zero-default-ship boot + legacy `"UEES Aetherion (Zeus Mk II ES)"` sentinel migration, Levenshtein + repeated-char fuzzy ship extraction, canonical non-special-edition slug preference (`special_edition_penalty`), `manage_hangar_fleet(action='set_active_ship')`, full per-slot loadout walkthrough, multi-category `recommend_upgrades`, natural-phrasing oversized rejection with valid alternatives, pre-truncation `All` catalog hardpoint capping (`filter_components_for_ship`), self-upgrade exclusion, comma-formatted stats/prices, and `est_auec_per_hour_formatted` in trade plans.

IMPLEMENT:
- Zero Default & Ship Lifecycle (`config.rs`, `backend/data/aether_settings.json`, `tactical.rs`, `compiler.rs`, `lie_detector.rs`, `voice/tts.rs`, `main.rs`): Removed factory `Zeus` / `RSI Galaxy` defaults (`ship_name: ""`), migrated legacy sentinel on load, bumped `AETHER_VERSION = "0.8.0"`, skipped vessel lie check when `live_ship_name` is empty or switching cleanly without `Game.log` hull, made `/api/shipyard/state` return `ship: null` with full catalog arrays when empty, added `set_active` action in `/api/shipyard/hangar`, cleared `config.ship_name` when removing the active ship, and switched `All` catalog capping to pre-truncation `filter_components_for_ship`.
- Shipyard & Fuzzy Matching (`shipyard.rs`, `store.rs`, `uex.rs`): Added `squeeze_repeats`, `levenshtein`, `fuzzy_token_distance`, `score_ship_match`, `fuzzy_extract_ship_from_utterance`, `special_edition_penalty` (preferring canonical `drak-cutlass-black` over `-bis2950` in index/cache/SQL), mixed-size port range merging (`entry.2.min` / `entry.3.max`), non-exact `min_size = 1`, self-upgrade exclusion in `enrich_spec_with_loadout_and_upgrades`, `recommended_alternatives` on incompatible compatibility checks, comma formatting helper `format_auec_commas`, and `est_auec_per_hour_formatted`.
- Agent Router (`router.rs`): Added `manage_hangar_fleet(action='set_active_ship')`, `inspect_ship_and_upgrades(action='recommend_upgrades')`, `build_loadout_overview_text`, `build_multi_category_upgrades_report`, `extract_requested_size_and_category`, `extract_requested_categories`, defense-in-depth size rejection across shipyard actions, Turn-2 prompt support for multi-slot/multi-system explanations, comma-formatted component metrics, and updated `detect_shipyard_fallback_tool` + `demo_reply`.
- Frontend (`ShipBay3D.tsx`, `styles.css`, `InspectorPanel.tsx`, `LauncherExperience.tsx`, `App.tsx`): Replaced fallback header with `"Select Ship"`, added sleek `"NO ACTIVE VESSEL"` empty stage when `shipSpec === null`, cleared stale Three.js meshes on null ship, added `"Set Active"` button, routed `shipyard_command(action="set_active" | "refresh")` without premature stage hijack while keeping `"open"` auto-switching cleanly to the 3D Shipyard view.
- Deliberately unchanged: Python `backend/` untouched (`30/30` green); external `:8785` untouched.

VALIDATE:
- Post-edit Rust unit & negative tests (`cargo test --manifest-path backend-rs/Cargo.toml`): **`24 passed; 0 failed` (`2.93s` post-Fix4, `4.17s` final post-cleanup, `0` warnings)** — verified zero-default config/prompt, `"cuttlas black"` -> `"Cutlass Black"`, `"Millennium Falcon"` -> `None`, canonical `drak-cutlass-black` vs `-bis2950`, Cutlass Black S4 shield rejection + S2 alternatives, S1 QT rejection (`=S2 EXACT`), multi-category QT+Weapons upgrade report, pre-truncation catalog capping behind `170` oversized `S8` components, and `est_auec_per_hour_formatted`.
- Release build & Smoke (`.\build-exe.ps1`): **exit `0`**, `dist\AETHER.exe` (**`15.87 MB`**, `0` TS errors, `0` Rust warnings), `--headless-smoke` exit `0` (`ok: true`, `port: 18890`, `root_status: 200`, `engine: "rust-axum"`, `demo_ping_ok: true`).
- Live `:8786` E2E + Real Player2 (`gpt-oss-120b`) & Real Browser UI (`1280×800`, Browser Subagent `0975f4fa-fe5e-4e97-9e52-720117bca848`):
  - Clean empty-ship boot: `GET /api/config` -> `ship_name: ""`; `GET /api/shipyard/state` -> `ship: null`; UI rendered `"Select Ship"` & `"NO ACTIVE VESSEL"` (`0` Zeus, `0px` overlap, `0` console/page errors; [final_step_354.png](browser_evidence/aether-ui-tester/final_step_354.png)).
  - Edge cases pre-ship: `"Bring up my ship's loadout"` asked cleanly (`ui=[]`); `"I'm in a Millennium Falcon"` rejected cleanly (`ship_name=""`).
  - Live Browser UI Turns 1–2 (`Message Aether...` typed directly): `"We're in a cuttlas black"` set `Cutlass Black` `ACTIVE` while staying on Core Orb (`hangar:set_active_ship CONFIRMED`, zero lie-detector false positive); `"Bring up the ship's loadout and explain the components we currently have"` **automatically switched** UI to `Cutlass Black` 3D Loadout (`drak-cutlass-black`, `48` compatible `.comp-card` items visible, zero self-upgrades, `0px` overlap, `0` console/page errors; visually verified [final_step_374.png](browser_evidence/aether-ui-tester/final_step_374.png)) and accurately explained fitted Wing Weapons (`CF-337 Panther`), Missiles (`Tempest II`), Shield (`STOP`), Turret (`CF-337 Panther`), Quantum Drive (`Odyssey`), Power Plant (`DayBreak`), and Coolers (`ColdSnap`).
  - Live Player2 Turns 3–4 + Edge Cases (`e2e_v080_cutlass_flow.py --phase flow2`, exit `0`): `"upgrade the quantum drive and the weapons"` recommended S2 QTs (`Hemera`, `SunFire`, `Huracan`, `SparkFire`) + <=S3 Weapons (`Revenant Gatling`, `Dominance-3`, `Predator`, `Mantis GT-220`) with stats/prices/shops; `"I want a size 4 shield generator"` firmly rejected Size 4 (`=S2 EXACT`) & offered `FR-76`, `Lorica`, `Kozane`; `"What about a size 1 quantum drive?"` firmly rejected Size 1 (`=S2 EXACT`); `/api/shipyard/components?ship=Cutlass%20Black&limit=150` returned **`150`** compatible parts with `0` incompatible items; `"Actually now I'm in a Gladius"` switched cleanly and removing hangar ships returned `ship_name: ""` & `ship: null`.
- Post-cleanup Final Regression (`2026-11-27T15:20`): `LISTEN 8786 = 0`, config restored (`openrouter`, `tts_enabled=True`, `wake_word_enabled=True`, `ship_name=""`), **`cargo test` `24/24` passed (`4.17s`, `0` warnings)**, **Python `pytest` `30 passed, 1 warning` (`10.41s`)**, `git status --short` clean of scratch files.

REVIEW & CLOSE:
- All requested behaviors verified end-to-end (`done (evidenced)`).
- Candid gap logged to backlog (honest audit): live SC Wiki `drak-cutlass-black` port ingestion resolved `7` slot groups (`wing_guns`, `turret_guns`, `missiles`, `shields`, `quantum_drive`, `power_plants`, `coolers`) while `Cutlass Black`'s 2 chin/body mounts (`hardpoint_Left_Body_Weapon` / `Right_Body_Weapon`, stock `Mantis GT-220`) did not emit a separate `pilot_guns` slot group on the live `drak-cutlass-black` parse (meaning `Cutlass Black` shows `2× S3` pilot guns + `2× S3` turret guns instead of `4× S3` pilot guns + `2× S3` turret guns). Also SC Wiki `filter_components` accepts `MissileLauncher` S3 racks under `"missile"` category match cleanly alongside `Missile` payloads.
- Suggested commit title (do not auto-commit): `feat(shipyard): remove default ship, add fuzzy hull matching, Cutlass Black multi-system upgrades & strict size rejection (v0.8.0)`

AAR:
- Triggers: Live testing caught 4 real issues (`filter_components` sorting `S4..S12` before post-filtering causing `0` items in Cutlass `All` tab; SC Wiki `-bis2950` shadowing canonical `drak-cutlass-black`; `Tempest II` self-recommending and uncommad `17545 dmg` misread as `175k`; and `MissileLauncher` category matching needing alignment).
- Sustain: Testing with both live Player2 SSE turns AND real Playwright browser typing + visual screenshot inspection (`final_step_374.png`) caught UI/data bugs unit mocks would never reveal.
- Improve approach: Apply capability/size compatibility filters BEFORE `.truncate(limit)` in any catalog query, and deprioritize special-edition hull suffixes (`-bis`, `-exec`, `-wikelo`) unless explicitly named.
- Improve tools: Audit `collect_port_leaves` on `hardpoint_*_Body_Weapon` mounts so Cutlass Black displays both body (`2× S3`) and wing (`2× S3`) pilot hardpoint groups cleanly.
- Highest-risk evidenced weakness: Upstream SC Wiki port schemas vary between special editions (`-bis2950`) and nested turret/body weapon mounts, so canonical hull selection + port-tree coverage tests are essential.
```

```text
Task: AETHER v0.7.0 — Local Economy Price Database (UEX 2.0 Baseline + Pilot Observations) & Voice-First Interactive Multi-Leg Trade Route Planner
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- AETHER v0.6.0 VERIFIED (`dist/AETHER.exe` 15 MB, 18/18 Rust tests green, 30/30 Python pytest green, 0 open listeners on :8786; external :8785 untouched).
- `[REPRODUCED]` gaps: (1) `uex.rs` computed routes from 8 hardcoded `CURATED_SC_ROUTES` + global `/2.0/commodities` averages with no per-terminal SQLite persistence, no report timestamps (`date_modified`), and no pilot observation layer; (2) live `%STAR_CITIZEN_ROOT%\LIVE\Game.log` contains zero commodity kiosk prices or trade transaction events; (3) no conversational interview planning workflow, multi-leg route state (`trade_plans`), profit/hr breakdown, or `"what's our next route?"` leg progression existed.

RECONCILE:
- Live `https://api.uexcorp.space/2.0/commodities_prices_all` (2,597 rows, ~1.07 MB) and `/2.0/terminals` (826 rows / 161 commodity terminals, ~1.07 MB) expose per-terminal `price_buy`, `price_sell`, `scu_buy`, `scu_sell_stock`, `container_sizes`, `date_modified`, and star_system/planet/station/outpost metadata without requiring an API key.
- Reused `tactical.rs` (`ASTRO_NODES`, `plan_quantum_route`), `shipyard.rs` (`cargo_scu`, `slot_groups` QT size), `store.rs` (`user_hangar_ships`, `pilot_logbook`), and `chrono` without adding a cluttered trading UI panel per user's voice-first philosophy.
- Capability-map delta: Added persistent SQLite local economy DB (`economy_terminals`, `economy_prices`, `economy_observations`, `trade_plans`), pilot-observed price override protection across UEX re-syncs, multi-leg `aUEC/hr` planner, and `economy_market_data` + `manage_trade_plan` voice tools (100% EAC-safe read-only `Game.log` + voice/API logging).

PLAN:
- Locked `SPECIFIED` contract across `store.rs`, `tactical.rs` + `uex.rs`, `compiler.rs` + `router.rs` + `main.rs` (`+ tts.rs`, `LauncherExperience.tsx`, `STAR_CITIZEN_AND_AETHER_API.md`), 2 Rust unit/negative tests (`20/20`), `.\build-exe.ps1` + `--headless-smoke`, and live `:8786` 6-turn Player2 SSE + Browser Subagent + regression verification.
- Post-lock updates handled via `enter_plan_mode`: added `lie_detector.rs` terminal/economy location exemption (`LOCATION_RE`), `router.rs` `start_planning -> generate_and_activate` promotion + descriptive filter sanitization, and `store.rs` active-terminal priority + single-sided kiosk coercion.

IMPLEMENT:
- Persistence (`backend-rs/src/rag/store.rs`): Added `economy_terminals`, `economy_prices`, `economy_observations`, and `trade_plans` tables + CRUD (`bulk_upsert_uex_terminals`, `bulk_upsert_uex_prices` preserving `pilot_*` columns on conflict, `resolve_canonical_economy_terminal` prioritizing active `economy_prices` terminals via `LEFT JOIN economy_terminals`, `resolve_canonical_commodity_name`, `record_economy_observation` with single-sided kiosk coercion, `clear_pilot_observation`, `query_economy_prices`, `list_economy_prices_for_routing` with descriptive filter guard, `economy_stats`, and `trade_plans` CRUD).
- Economy Sync & Planner (`backend-rs/src/telemetry/tactical.rs`, `backend-rs/src/integrations/uex.rs`): Added `estimate_qt_travel_minutes`; upgraded `UexTradeAdvisor` with concurrent `/2.0/terminals` + `/2.0/commodities_prices_all` SQLite sync, `format_age_and_date`, `compute_effective_price`, pilot-priority `lookup_price`, chained 1–3 leg `build_trade_routes` (armistice `Low`/`Medium`/`High` risk tiers, turnaround + QT minutes, stock/budget/NQA/outlier guards, session `est_auec_per_hour`), `record_trade_execution_and_advance_plan` (advancing `PENDING -> BOUGHT -> SOLD` + `pilot_logbook`), and `build_prompt_summary`.
- Router, Prompt & APIs (`backend-rs/src/rag/compiler.rs`, `backend-rs/src/rag/lie_detector.rs`, `backend-rs/src/llm/router.rs`, `backend-rs/src/main.rs`, `backend-rs/src/voice/tts.rs`, `frontend/src/components/LauncherExperience.tsx`, `docs/STAR_CITIZEN_AND_AETHER_API.md`): Fixed UTF-8 byte-slice panic in `compiler.rs:60` (`.chars().take(140)`), injected `<economy_and_trade_plan>` + Rule 2b, exempted economy/terminal utterances from false-positive location lies in `lie_detector.rs`, added `economy_market_data` & `manage_trade_plan` tools + shared `parse_trade_hints_from_utterance` + `detect_economy_fallback_tool`, exposed `/api/economy/{status,sync,prices,observe,plan}`, added 1.5s warm-up + 30m background sync loop, added 2 unit/negative tests, and bumped `AETHER_VERSION = "0.7.0"`.
- Deliberately unchanged: Python `backend/` unmodified (`30/30` green); external `:8785` untouched; no cluttered trading UI panel added.

VALIDATE:
- Frontend build (`cd frontend; npm run build`): **exit `0`** (`tsc -b && vite build`, `1590` modules, `0` TS errors).
- Release binary & Smoke (`.\build-exe.ps1`): **exit `0`**, `dist\AETHER.exe` (**`15.65 MB`**, `3m 31s`, `0` Rust warnings), `--headless-smoke` exit `0` (`ok: true`, `port: 18890`, `root_status: 200`, `engine: "rust-axum"`, `codex_count: 20`, `demo_ping_ok: true`, `hosas_listener_running: true`, `spa_dist_ready: true`, `api_doc_ready: true`).
- Live `:8786` API, Negative & 6-Turn Player2 (`gpt-oss-120b`) Suite (`task-4243`, exit `0`):
  - `GET /api/health` -> `200`, `version: "0.7.0"`, `memory_count: 147`.
  - `POST /api/economy/sync {"force":true}` -> `200`, synced `2,597` prices & `821` terminals.
  - Negative check: `POST /api/economy/observe {"commodity":"","terminal":"Area18 TDD","price_sell":-5}` -> **`HTTP 400`**, `ok: false`.
  - 6-turn Player2 SSE conversation -> (1) *"price of Gold at Area18 TDD?"* quoted `31,000 aUEC/SCU` citing `21.8 hr ago (Nov 26 2026 19:41 UTC)` + uncertainty hedge; (2) *"Gold is actually selling for 7125 aUEC, log that"* merged canonically onto `TDD Area 18` (`pilot_price_sell=7125.0`, `uex_price_sell=31000.0`, `effective_source="pilot_observed"`); (3) *"price ... now?"* quoted `7,125 aUEC/SCU` from *"just-now observation (Nov 27 2026 17:32 UTC)"*; (4) *"want to do some trading today"* created `PLANNING` `tp_a3b33e386e` & asked interview questions; (5) *"Freelancer MAX with 120 SCU, 500000 budget, starting at Crusader, safe Stanton 2-leg loop"* locked `ACTIVE` 2-leg loop (`Medical Supplies` `Hickes Research -> HUR-L4` + `Agricium` `HUR-L1 -> ARC-L4`, `501,746 aUEC` est profit in `25.1m`, `1,199,393 aUEC/hr`); (6) *"what's our next route?"* read Leg 1 (`120 SCU Medical Supplies @ Hickes Research 3,409 -> HUR-L4 5,500`, `~+250,920 aUEC in ~12m`).
- Live Browser E2E (`1280×800`, `:8786`, Browser Subagent `0975f4fa-fe5e-4e97-9e52-720117bca848`):
  - `console_errors=0`, `page_errors=0`, **`0px` overlap** (`.ambient-sub`, `.shipyard-top-ribbon`, `.shipyard-drawer`); visually inspected [final_step_346.png](browser_evidence/aether-ui-tester/final_step_346.png).
- Post-cleanup Regression (`task-4259`, `2026-11-27T12:35`): `LISTEN 8786 = 0`, **Rust `20 passed; 0 failed` (`2.63s`, `0` warnings)**, **Python `30 passed` (`11.06s`, `1` pre-existing anyio deprecation warning)**, original config restored (`openrouter`, `tts_enabled=True`, `wake_word_enabled=True`), synthetic Gold override & test trade plans cleared (`PLANS_REMAINING: 0`), `git status --short` clean of scratch files.

REVIEW & CLOSE:
- All v0.7.0 requirements `done (evidenced)`. Candid notes recorded: (1) Star Citizen `Game.log` (`%STAR_CITIZEN_ROOT%\LIVE\Game.log`) logs zero commodity prices/trades, so terminal observations use voice/API today (future enhancement: opt-in DXGI frame capture + OCR hotkey); (2) on live Turn 5, `gpt-oss-120b` misread DB `1,199,393 aUEC/hr` as `"119 k aUEC/hr"` in prose while Turn 6 read Leg 1 figures verbatim.
- Suggested commit title (do not auto-commit): `feat(economy): add SQLite UEX 2.0 + pilot price tracking and voice-first multi-leg trade planner (v0.7.0)`

AAR:
- Triggers: Live Player2 E2E exposed 4 real issues (`compiler.rs:60` UTF-8 byte-slice panic across `U+202F`, `lie_detector.rs` location false-positive blocking `allow_tools`, `router.rs` `start_planning` re-invocation & descriptive `commodity_preference` wiping routes, and `store.rs` idle duplicate terminal shadowing active `TDD Area 18`), plus test-script separator normalizations (`U+202F`, `U+2011`) and `unused_assignments` warning on initial `total_auec = 0`.
- Sustain: Testing with live Player2 `gpt-oss-120b` over multi-turn state + inspecting daemon logs/DB rows caught subtle cross-module failures (`lie_detector` + Unicode slicing + UEX duplicate terminal rows) that offline mocks would never expose.
- Improve approach: Always start live conversational test scripts against a fresh daemon process and clear in-memory/SQLite state so chat history from failed runs never leaks into re-runs; never slice Rust `&str` by byte index (`.chars().take(...)`).
- Improve tools: Add optional DXGI/OCR *"scan this terminal"* capture hotkey if zero-speech commodity price ingestion is desired while staying 100% EAC-safe; consider pre-formatting compact human strings like `est_auec_per_hour_formatted: "1.20M aUEC/hr"` alongside raw integers so smaller LLMs don't drop a digit when reading 7-figure totals.
- Highest-risk evidenced weakness: Star Citizen does not write commodity kiosk prices or cargo transactions to `Game.log`, so AETHER depends on pilot voice/text updates (or future opt-in screen OCR) to keep local prices fresher than crowdsourced UEX reports.
```

```text
Task: AETHER v0.6.0 — Interactive Hangar Fleet Lifecycle Manager, Game.log Destruction Auto-Tracking & Strict scunpacked Hardpoint Grounding
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- AETHER v0.5.2 VERIFIED (`dist/AETHER.exe` 14.63 MB, 16/16 Rust tests green, 30/30 Python pytest green, 0 open listeners on :8786; external :8785 untouched).
- Gaps identified: (1) No persistent owned-ship lifecycle table (`ACTIVE`, `STORED`, `DESTROYED` unclaimed vs `CLAIMING`), and `Game.log` did not parse `<Vehicle Destruction>`; (2) removing an unowned/sold ship left orphaned `ship_installed_profile`/`ship_custom_loadout` data and no conversational `add_ship`/`remove_ship`/`set_ship_status`/`start_claim`/`ship_status` tool existed; (3) `resolve_ship` silently fell back to `Zeus Mk II ES` on unknown ships, `ShipHardpointSlot` lacked `min_size`/`exact_size_only`, and `/api/shipyard/components` + `filter_components` allowed internal components (`<= max_size`) instead of exact-size enforcement (`=S# exact`).

RECONCILE:
- Reconciled live `api.star-citizen.wiki/api/v2/vehicles/gladius` port JSON (`QuantumDrive` = `{min:1, max:1}`, `Shield` = `{min:1, max:1}`, `JumpDrive` = `{min:1, max:1}`, `Radar` = `{min:1, max:1}`, `WeaponGun` = `max:3`).
- Capability-map delta: Added persistent `user_hangar_ships` + `ship_hardpoint_schema` SQLite tables, read-only `Game.log` `<Vehicle Destruction>` auto-marking, strict `scunpacked` exact-size component filtering & compatibility validation, and the `manage_hangar_fleet` LLM tool + UI fleet controls while remaining 100% EAC-safe (no process memory reading; manual voice/chat/UI still covers ASOP terminal clicks, in-game ship purchases, and pledge-store melts not emitted to `Game.log`).

PLAN:
- Locked `SPECIFIED` contract across SQLite schema (`store.rs`), strict `scunpacked` shipyard & compatibility (`shipyard.rs`), `Game.log` destruction/boarding lifecycle (`gamelog.rs`, `main.rs`), `manage_hangar_fleet` tool & intent fallback (`router.rs`, `compiler.rs`, `STAR_CITIZEN_AND_AETHER_API.md`), minimalist Shipyard UI fleet controls (`types.ts`, `ShipBay3D.tsx`, `styles.css`, `LauncherExperience.tsx`), Rust/Python/build/live Player2/Browser E2E verification, and clean closeout.

IMPLEMENT:
- Persistence (`backend-rs/src/rag/store.rs`): Added `user_hangar_ships` & `ship_hardpoint_schema` tables and CRUD (`upsert_hangar_ship`, `set_hangar_ship_status`, `remove_hangar_ship`, `get_hangar_ship`, `list_hangar_ships`, `complete_due_hangar_claims`, `upsert_ship_hardpoint_schema`, `get_ship_hardpoint_schema`) plus auto-registration when saving fitted slots and atomic profile/preview/cart cleanup on removal.
- Shipyard & Hardpoints (`backend-rs/src/integrations/shipyard.rs`, `backend-rs/src/main.rs`): Added `is_exact_size_category`, `min_size` / `exact_size_only` on `ShipHardpointSlot`, offline starter seeds (`Anvil Arrow`, `Aurora MR`, `Avenger Titan`), `resolve_ship_strict` + `check_component_compatibility` + exact-size slot validation, `POST /api/shipyard/hangar`, and rich fleet + `=S# exact` prompt summaries.
- Game.log Telemetry & Loops (`backend-rs/src/telemetry/gamelog.rs`, `backend-rs/src/main.rs`): Added `VEHICLE_DESTROY_RE` (`<Vehicle Destruction>`), `pilot_is_owner` on `SHIP_DETECTED`, and 17Hz loop transitions (`VEHICLE_DESTROYED` -> `DESTROYED claimed=false`, `SHIP_DETECTED` owner -> `ACTIVE`, due ASOP claims -> `STORED` + proactive alert), plus 2 new Rust unit tests and `AETHER_VERSION = "0.6.0"`.
- Agent Tools & Prompts (`backend-rs/src/llm/router.rs`, `backend-rs/src/rag/compiler.rs`, `backend-rs/src/voice/tts.rs`, `docs/STAR_CITIZEN_AND_AETHER_API.md`): Added `manage_hangar_fleet` tool (7 actions), unified `manage_asop_and_klescher` with hangar status, exact-size `filter_components`, deterministic fallback routing (`extract_ship_mention`), and v0.6.0 API docs.
- Frontend (`frontend/src/types.ts`, `components/ShipBay3D.tsx`, `styles.css`, `components/LauncherExperience.tsx`): Added hangar status pills (`UNCLAIMED`, `CLAIMING`, etc.), `MY HANGAR FLEET` picker section (`Claim`/`×`/`+`), 1-line `.drawer-hangar-bar`, and `=S#` exact hardpoint callout badges.
- Deliberately unchanged: Python `backend/` unmodified (`30/30` green); external `:8785` untouched.

VALIDATE:
- Frontend build (`cd frontend; npm run build`): **exit `0`** (`tsc -b && vite build`, `1590` modules, `0` TS errors).
- Release binary & Smoke (`.\build-exe.ps1`): **exit `0`**, `dist\AETHER.exe` (**`15 MB`**, `3m 27s`, `0` Rust warnings), `--headless-smoke` exit `0` (`ok: true`, `port: 18890`, `root_status: 200`, `engine: "rust-axum"`, `codex_count: 20`, `hosas_listener_running: true`, `spa_dist_ready: true`, `api_doc_ready: true`).
- Live `:8786` API, Negative & 6-Turn Player2 (`gpt-oss-120b`) Suite:
  - `GET /api/health` -> `200`, `version: "0.6.0"`, `memory_count: 147`.
  - Negative check: `POST /api/shipyard/hangar {"action":"add","ship":"FakeNonexistentShip999"}` -> **`HTTP 404`**, `ok: false`.
  - Exact-size check: `GET /api/shipyard/components?ship=Gladius&category=QuantumDrive` -> **`20` items, `sizes=[1]`** (zero S2/S3/S5).
  - 6-turn Player2 SSE suite -> (1) *"I just bought a Gladius..."* added `Gladius` (`STORED`, `1x =S1 exact` QT); (2) *"Can I put a size 5 quantum drive in my Gladius?"* rejected cleanly citing `=S1 exact` / Size 1; (3) *"My Gladius was just destroyed at Yela"* marked `status="DESTROYED", claimed=false`; (4) *"What's going on with my Gladius?"* reported destroyed & unclaimed; (5) *"Okay, claim my Gladius"* marked `status="CLAIMING", claimed=true` (`03:59`); (6) *"I don't have the Gladius anymore..."* removed cleanly (`[]`).
- Live Browser E2E (`1280×800`, `:8786`, Browser Subagent `0975f4fa-fe5e-4e97-9e52-720117bca848`):
  - `console_errors=0`, `page_errors=0`, **`0px` overlap** (`subVsRibbon=0px`, `ribbonVsDrawer=0px`, `subVsDrawer=0px`).
  - Visually verified screenshots `step_338_shot_1.png` (`Gladius UNCLAIMED`, `DESTROYED - UNCLAIMED ...` with `Claim`/`Stored`/`×`, `2× =S1` Shields, `1× =S1` QT, `1× =S1` Power, `2× =S1` Coolers) and `final_step_340.png` (clean post-removal `Zeus Mk II ES` `Catalog preview`).
- Post-cleanup Regression (`cargo test --manifest-path backend-rs\Cargo.toml --quiet` + `backend\.venv\Scripts\python.exe -m pytest -v`, `2026-11-27T11:37`): **Rust `18 passed; 0 failed` (`0.23s`)**, **Python `30 passed` (`8.88s`)**, `LISTEN 8786 = 0`, original config restored (`openrouter`, `tts_enabled=True`, `wake_word_enabled=True`), test `Gladius` entry cleaned (`[]`).

REVIEW & CLOSE:
- All v0.6.0 requirements `done (evidenced)`. Noted non-blocking follow-up observations for backlog: (1) Turn 3 natural-language destruction updated `status=DESTROYED, claimed=false` cleanly while `destroyed_zone` remained `""` unless passed explicitly or seen in `Game.log`; (2) Shipyard drawer `All` component tab lists `S5` missiles on small ships (`Gladius`/`Zeus Mk II ES`) — `QuantumDrive`/`Shield`/`PowerPlant`/`Cooler` exact-size filters work as specified, and bounding `Missile`/`WeaponGun` catalog tabs in `All` mode is queued as a backlog improvement.
- Suggested commit title (do not auto-commit): `feat(shipyard): add hangar fleet lifecycle manager, Game.log destruction tracking, and exact hardpoint size bounds (v0.6.0)`

AAR:
- Triggers: Inline `pwsh -c` quoting error (exit `1`) on first attempt at Step 1 verification script (resolved by running `scratch/verify_step1.py`; 0 code/test/build/UI failures).
- Sustain: Normalized `min_size`/`exact_size_only` schema + deterministic negative/exact-size checks + real Player2 6-turn conversational test + visual inspection of both transient `DESTROYED` and post-`Claim`/`×` UI states.
- Improve approach: Pass Playwright/verification scripts via `<appDataDir>/scratch/*.py` instead of nested inline `pwsh -c "..."` strings to avoid shell quoting exit-1 errors.
- Improve tools: Add optional max-missile-rack size capping on the `All` catalog view in `ShipBay3D` / `/api/shipyard/components` so torpedo sizes (`S5`) do not clutter `All` mode for light fighters.
- Highest-risk evidenced weakness: In-game ASOP clicks, store ship purchases, and web pledge-store melts are not written to `Game.log` (kept manual via voice/chat/UI to remain 100% EAC-safe); mitigatable only via optional fleet JSON import.
```

```text
Task: AETHER v0.5.2 — Typing vs Wake-Word & PTT Fix, Legacy Python SQLite Auto-Migration, Shipyard Upgrade Ranking & Polish Pass
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Git HEAD `a1078e0` with uncommitted v0.1–v0.5.1 changes (`41` modified/untracked lines preserved untouched).
- External `AETHER-latest.exe` (`v0.3.0`, PID 51632) on `:8785` left untouched; isolated runtime tests conducted on `:8786`.
- Live `backend/data/aether_memory.db` contained `149` legacy Python `memories` rows (`occurred_at`, `learned_at`, `superseded_by`, no `created_at` / `embedding`), `257` `memories_fts` rows (with `semantic_key`), plus legacy schemas for `kos_dossier` (`handle_key`/`sightings_count`), `refinery_jobs` (`started_at`/`notified`), and `security_audit` (`source`/`reasons_json`/`snippet`).
- `[REPRODUCED]` defects: (1) Typed chat messages routed through `parseWakeWord` with `bypassWakeWord=false` and `isWhisperSilenceNoise` (`thank you`, `bye`, `y` dropped); (2) Push-to-Talk cleared `isPushToTalkRef=false` before async `ctrl.stop()` transcription finished; (3) Rust `MemoryStore::open` skipped column migrations on legacy Python `aether_memory.db` (`memory_count=0` in live v0.5.1 health check); (4) `best_upgrade` picked unbuyable `0 aUEC` loot-only parts over shop upgrades; (5) Dock Mute toggle did not persist/stop audio, Shipyard/Hologram lacked live `"Thinking..."`/Hologram subtitle feedback, Ship Picker popover lacked Escape/outside-click dismiss, and empty `/api/chat` messages reached the LLM.

RECONCILE:
- Audited `frontend/src/App.tsx`, `wakeWord.ts`, `voiceCapture.ts`, `ShipBay3D.tsx`, `SettingsModal.tsx`, `LauncherExperience.tsx`, `InspectorPanel.tsx`, and `backend-rs/src/{rag/store.rs,integrations/shipyard.rs,voice/tts.rs,main.rs}` plus SQLite `PRAGMA table_info` across all legacy Python tables.
- Capability-map delta: Upgraded `MemoryStore` compatibility to seamlessly read/write existing Python `aether_memory.db` vaults (`147` active / `161` total rows) while preserving `30/30` Python `pytest` compatibility, and decoupled `typed | ptt | wake_vad` input routing.

PLAN:
- Locked `SPECIFIED` contract before edits: frontend `InputSource` & polish -> Rust legacy SQLite auto-migration -> Shipyard buyable upgrade ranking & API chat validation -> unit tests (`cargo test` + `wakeWord.ts`) -> release build (`build-exe.ps1`) -> live `:8786` migrated DB + Browser Subagent E2E -> Python regression -> closeout.

IMPLEMENT:
- Frontend (`frontend/src/utils/wakeWord.ts`, `voiceCapture.ts`, `App.tsx`, `components/InspectorPanel.tsx`, `components/SettingsModal.tsx`, `components/ShipBay3D.tsx`, `components/LauncherExperience.tsx`):
  - Added `InputSource = "typed" | "ptt" | "wake_vad"`; typed messages bypass both wake-word gating and `isWhisperSilenceNoise`, never trigger `lastIgnoredSpeech`, never falsely activate `wakeWindowActive` (`"Listening"`), and dock input placeholder reads `Message ${persona.ai_name}...`.
  - Passed `"ptt" | "wake_vad"` directly from `AetherMicController` (`stop()` / `flushChunksToWhisper()` / `p2_native_ptt`) and removed racy `isPushToTalkRef`.
  - Wired dock Mute button to immediately stop HTMLAudio/Web Speech playback (`stopSpeechAndClearQueue`), clear TTS queue, and persist `tts_enabled` via `saveConfig`; added `Escape` close to `SettingsModal`, `Escape` + outside-click close + fetch error guards to `ShipBay3D` Ship Picker, live subtitles + `"Thinking..."` indicator on Shipyard and Hologram stages, auto-clearing `lastIgnoredSpeech` timer (`6s`), and clarified Wake-Word label in `InspectorPanel.tsx` + updated stale error/port/version (`0.5.2`) copy.
- Rust Persistence (`backend-rs/src/rag/store.rs`): Added `table_columns` schema introspection, additive migrations + vector/FTS backfills for `memories` (`embedding`, `created_at`) / `memories_fts`, `kos_dossier` (`handle_key`/`sightings_count` branching), `refinery_jobs` (`completed`, `created_at`, `started_at`), and `security_audit` (`event_type`, `detail`, `source`, `snippet`), filtered `superseded_by IS NULL` in queries, and expanded `hybrid_search` scan limit to `1000`.
- Shipyard & Backend API (`backend-rs/src/integrations/shipyard.rs`, `voice/tts.rs`, `main.rs`): Prioritized shop-buyable components (`!c.shops.is_empty() && c.lowest_price_auec > 0`) for `slot.best_upgrade`, added `validate_chat_message` (rejecting empty/whitespace `/api/chat` with `HTTP 400`, short-circuiting `/api/chat/stream` with clean `done` SSE event, capping `8000` chars), synced `AETHER_VERSION = "0.5.2"`, and added 3 Rust unit/regression tests.
- Deliberately unchanged: Python `backend/` unmodified (`30/30` green); external `:8785` left untouched.

VALIDATE:
- Frontend `wakeWord.ts` assertions (Node + local TS compiler): **exit `0`, `WAKEWORD_TESTS_PASS: 10 assertions green`** (`typed` `"thank you"`/`"bye"`/`"y"`/`"show my ship upgrades"`, `ptt` strip & pass-through, `wake_vad` noise/non-addressed block + `"Hey Aether"` wake).
- Frontend production build (`cd frontend; npm run build`): **exit `0`** (`tsc -b && vite build`, `1590` modules, `0` TS errors).
- Rust unit & negative suite (`cargo test --manifest-path backend-rs\Cargo.toml --quiet`): **exit `0`, `16 passed; 0 failed` in `0.11s`, `0` warnings** (verified initial test struct mismatch fix + legacy Python SQLite DDL migration/CRUD across all 4 tables, buyable `best_upgrade` ranking over `0 aUEC` loot-only weapon, and `validate_chat_message` empty/`8000`-char checks).
- Release packaging & Smoke (`.\build-exe.ps1`): **exit `0`**, compiled `dist\AETHER.exe` (**`14.63 MB`**, `2m 42s`, `0` warnings), `--headless-smoke` exit `0` (`ok: true`, `engine: "rust-axum"`, `codex_count: 20`, `demo_ping_ok: true`, `hosas_listener_running: true`).
- Live `:8786` Runtime & Migrated DB Verification:
  - `GET /api/health` -> `200 OK`, `version: "0.5.2"`, `codex_count: 20`, `memory_count: 147` (exact match to SQLite `SELECT COUNT(*) FROM memories WHERE superseded_by IS NULL` = `147`, `total=161`).
  - `GET /api/memories?q=Deadbolt` -> `10` hybrid RAG hits returned.
  - `GET /api/shipyard/state?ship=Zeus+Mk+II+ES&planet=Crusader` -> all 7 upgrades buyable (`AD4B Ballistic Gatling 54105`, `Tempest II Missile 315`, `FR-76 78400`, `Revenant Gatling 56955`, `Hemera 168000`, `JS-400 69500`, `Avalanche 58400`), `recommended_planets: ['Crusader', 'Hurston', 'ArcCorp', 'Pyro', 'MicroTech']`.
  - Negative checks: `POST /api/chat` `{"message":"   "}` -> `HTTP 400 {"detail":"Message cannot be empty."}`; `POST /api/chat/stream` `{"message":"   "}` -> immediate `event: done`.
- Live Browser Subagent (`0975f4fa-fe5e-4e97-9e52-720117bca848` at `1280×800`, host-verified `BROWSER_HOST_FACTS` `final_step_319.png` & `final_step_332.png`):
  - Checks `1–4`: Settings `Hands-Free Voice Wake-Word Gate` checked (`true`), Settings closes on `Escape`, `.dock-input` placeholder `"Message Aether..."`, typed `"thank you"` with `wake_word_enabled: true` replied `"Understood, Commander."` (`sawIgnored: false`, `stuckListening: false`).
  - Checks `5–9`: Typed `"show me my ship upgrades"` showed `"Thinking..."`, transitioned to Shipyard (`0px` overlap: `.ambient-sub` vs `.shipyard-top-ribbon` vs `.shipyard-drawer`), callouts showed all 7 buyable upgrades, Ship Picker closed on `Escape` and outside click, Hologram stage showed subtitle (`0` top-pill overlaps), dock Mute Voice toggled & persisted `tts_enabled: false -> true`, **`0` console errors**, **`0` page errors**.
- Clean teardown & Python regression: Restored original `llm_provider: "openrouter"`, `tts_enabled: true`, `wake_word_enabled: true`, stopped `:8786` daemon cleanly (`0` listeners on `8785, 8786`), ran `cd backend; .venv\Scripts\python.exe -m pytest -v` -> **exit `0`, `30 passed, 1 warning in 9.77s`**.

REVIEW:
- Typing vs Wake-Word & Whisper-noise decoupling -> `done (evidenced)`.
- Legacy Python `aether_memory.db` auto-migration & Python compatibility -> `done (evidenced across 147 active DB rows + 30/30 pytest)`.
- Shipyard buyable upgrade prioritization, popover/modal dismissal, Mute persistence, Hologram/Shipyard subtitles, and empty-chat API guards -> `done (evidenced)`.
- Push-to-Talk async `InputSource` race fix -> `done (evidenced at parseWakeWord/callback boundary + TypeScript build; live physical microphone recording not triggered in headless Chromium)`.
- Fresh-eyes diff check: Zero stray temp/artifact files in repo; `git status` clean relative to baseline.

CLOSE:
- All v0.5.2 deliverables packaged into `dist/AETHER.exe` (`14.63 MB`) and verified end-to-end.
- Suggested commit title: `fix(input,store,shipyard): decouple typed/PTT input from wake-word gate, auto-migrate legacy Python SQLite DB, prioritize buyable upgrades, and polish UI`.

AAR:
- Triggers: Initial Rust test compilation failed once due to struct field mismatch (`shop_name`/`class`/`description` vs `terminal_id`/`location_name`/`class_name` and private `components` field -> fixed via `upsert_cached_components` + `load_from_sqlite`); subagent history hit context truncation mid-checklist (resolved cleanly via concise split follow-up).
- Sustain: `PRAGMA table_info` schema reconciliation before coding caught all 4 mismatched legacy Python tables (`memories`, `kos_dossier`, `refinery_jobs`, `security_audit`) plus `NOT NULL` columns (`occurred_at`, `learned_at`, `created_at`, `started_at`, `source`/`reasons_json`/`snippet`) in one pass, avoiding trial-and-error breakage and preserving `30/30` Python `pytest`.
- Improve approach: Inspect actual SQLite column `NOT NULL` constraints and Rust struct definitions directly before authoring test fixtures.
- Improve tools: Use concise numbered subagent checklists when reusing long-running browser subagent sessions so prompts stay well below truncation limits.
- Highest-risk evidenced weakness + fix: Live hardware microphone PCM capture through `AetherMicController` PTT stop path was only verified via TypeScript callback contracts and `wakeWord.ts` assertions rather than real physical microphone audio; recommended user do one quick physical PTT press (`"thank you"` / `"status"`) on desktop mic.
- Lessons banked: Recorded `InputSource` decoupling & additive legacy SQLite migration lessons above.
```

```text
Task: AETHER v0.5.1 — Full Erkul-Parity scunpacked Data, Persistent Per-Ship Hangar Profiles, Live Game.log Ship/Planet Tracking & True 2-Turn LLM Tool Loop
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- v0.5.0 Rust `AETHER.exe` (`14.2 MB`) VERIFIED (`13 passed` Rust tests in `0.04s`; `30 passed` Python pytest in `10.69s`).
- Live `api.star-citizen.wiki/api/v2` verified for `Missile` (65), `MissileLauncher` (148), `WeaponMining` (21), `SalvageModifier` (`Abrade`), `JumpDrive` (5), `Radar` (66), 311 vehicles (`last_page=7`), agility, fuel, quantum, weaponry, and emissions.
- External `AETHER-latest.exe` (`v0.3.0`, PID 51632) observed running on `:8785` and left untouched; isolated runtime verification conducted on free port `:8786`.

RECONCILE:
- Closing 5 real gaps audited in v0.5.0: (1) wire live `gamelog.detected_ship` & `gamelog.detected_planet`; (2) persist 3-layer per-ship profiles (`Factory Default -> Installed Ship Profile -> Planned Preview`) + persistent reminder dedup in SQLite; (3) upgrade `router.rs` to a true 2-turn tool loop + deterministic intent guard so `shipyard_command` and shopping list updates always fire reliably and speak real parts; (4) expand `ShipyardCatalog` to 11 categories + ~300-ship index + sustained DPS, alpha, missile damage, PIP velocity mismatch warning, QT max range, pitch/yaw/roll, and EM/IR signatures; (5) sleek searchable all-ship + My Hangar picker, weapon-subtype chips, `+15m` reminder button, and checkoff auto-install in `ShipBay3D.tsx`.
- Capability-map delta: Upgrades Shipyard capability with persistent multi-ship Hangar Profiles (`ship_installed_profile`), live `Game.log` ship/planet sync, ~298-ship picker (`sc_vehicle_index`), and hardened Player2 Turn-2 tool grounding.
- Hazard sweep: Zero Erkul scraping or `Data.p4k`/process probing (100% EAC-safe); strict slot size/category validation applies to both `install` and `preview` writes; `PRAGMA busy_timeout=5000;` enabled for SQLite WAL safety.

PLAN:
- Lock `SPECIFIED` contract -> SQLite tables/CRUD (`store.rs`) -> 11-cat/311-ship `ShipyardCatalog` & 3-layer profiles (`shipyard.rs`) -> `main.rs` + `compiler.rs` + `router.rs` 2-turn loop & hardening -> React `ShipBay3D.tsx` + `types.ts` + `styles.css` -> `cargo test`, `.\build-exe.ps1`, live `:8786` Player2 4-prompt suite, browser subagent UI + overlap check, clean reset, Python `30/30` pytest, closeout.

IMPLEMENT:
- `backend-rs/src/rag/store.rs`: Added `PRAGMA busy_timeout=5000;`, `sc_vehicle_index`, `ship_installed_profile`, `shopping_reminder_sent` tables + CRUD helpers (`upsert_vehicle_index`, `list_vehicle_index`, `set_installed_profile_slot`, `reset_installed_profile`, `get_installed_profile`, `list_saved_ship_profiles`, `commit_planned_to_installed`, `has_shopping_reminder_sent`, `mark_shopping_reminder_sent`, `clear_shopping_reminder_sent`).
- `backend-rs/src/integrations/shipyard.rs`: Added concurrent 11-category live sync (`741` total / `737` live), concurrent 7-page vehicle index sync (`298` non-display hulls), `clean_component_query`, `category_matches` early-return ordering fix, 3-layer `enrich_spec_with_loadout_and_upgrades`, `validate_and_save_installed`, `"main weapons"` -> `pilot_guns`/`nose_guns` mapping, PIP mismatch warning, sustained DPS, QT range (capped cleanly to realistic GM), agility/EM/IR metrics, rich `build_prompt_summary`, and fixed temporary `MutexGuard` self-deadlock in `build_spec_from_scw_vehicle`.
- `backend-rs/src/rag/compiler.rs`: Updated Rule #2 for immediate `save_installed_profile` and `commit_loadout`.
- `backend-rs/src/llm/router.rs`: Added `save_installed_profile` / `commit_loadout`, `sanitize_sub_type` (CoT filter), utterance-fallback item extraction in `swap_loadout`, `detect_shipyard_fallback_tool`, Turn-2 disambiguation skip, and Player2-compatible `[LIVE SYSTEM TOOL DATA — GROUND TRUTH]` Turn-2 streaming grounding.
- `backend-rs/src/main.rs`: Added `active_ship_name`/`active_planet` (`Game.log` preferred), simulator mirroring, SQLite 15-min reminder cooldown, `GET /api/shipyard/hangar`, `mode: "install"`, `commit_all`, `reset_installed`, `install_on_ship` on shopping-list purchase checkoff, concurrent startup index warm-up, plus v0.5.1 unit/negative/regression tests.
- `frontend/src/types.ts`, `frontend/src/components/ShipBay3D.tsx`, `frontend/src/styles.css`, `docs/STAR_CITIZEN_AND_AETHER_API.md`: Searchable `MY HANGAR PROFILES` + `ALL SHIPS` popover, centered single-line top ribbon (`BURST/SUST`, `SHIELD`, `QT·GM`, `P/Y/R`, `SPLIT PIPs`, `Save Fit`, `Revert`, `Factory`), weapon-subtype pills, `Owned` button, `+15m` reminder & auto-install checkoff, and updated API docs.
- Deliberately unchanged: Python `backend/` unmodified (`30/30` green); external `AETHER-latest.exe` PID 51632 on `:8785` untouched.

VALIDATE:
- Rust tests: `cd backend-rs; cargo test --quiet` -> exit `0`, **13 passed, 0 failed, 0 warnings** (`0.04s`).
- Frontend bundle: `cd frontend; npm run build` (`tsc -b && vite build` inside `.\build-exe.ps1`) -> exit `0` (`4.46s`, 1590 modules, `0` TS errors).
- Release binary + Smoke: `.\build-exe.ps1` -> exit `0`, `dist\AETHER.exe` (`14.59 MB`), `--headless-smoke` exit `0` (`engine: rust-axum`, `root_status: 200`, `spa_dist_ready: true`, `api_doc_ready: true`).
- Live `:8786` Sync & Categories: `POST /api/shipyard/sync` (`680ms`) -> `total_catalog=741`, `live_fetched=737`, `vehicles=298`; `GET /api/shipyard/state?ship=Zeus Mk II ES&planet=Crusader` (`29ms`); verified live `Missile`, `MissileLauncher`, `WeaponMining` (`17`), `SalvageModifier` (`6`), `JumpDrive` (`5`), `Radar` (`20+`), `WeaponGun`.
- Live Player2 (`gpt-oss-120b`) 4-Prompt SSE Suite (`task-3389`):
  - P1 (`I already put FR-76 shields and an XL-1 on my Zeus`) -> `INSTALLED=2 [shields=FR-76, quantum_drive=XL-1]`, grounded Turn-2 voice reply.
  - P2 (`Show me what ballistic cannons I can get for my ship at this planet we're at`) -> `sub_type="Ballistic Cannon"`, `planet="Crusader"`, Turn-2 listed all 4 real Crusader Ballistic Cannons + prices/shops.
  - P3 (`Swap the turret guns to laser cannons`) -> disambiguation skip returned real S3 options without self-answering.
  - P4 (`Put Deadbolt IV Cannons on my main weapons and add them to my shopping list`) -> `PLANNED=1`, `PILOT_GUNS=Deadbolt IV Cannon`, `PIP_WARN=Split PIPs: 1152 vs 1480 m/s`, `CART_UNPURCH=1`, Turn-2 confirmed stats + Orison cart item.
- Browser Subagent (`0975f4fa-fe5e-4e97-9e52-720117bca848` & `BROWSER_HOST_FACTS` `final_step_305.png` / `final_step_313.png` at `1280×800`):
  - `0` console errors, `0` uncaught page errors, `0px` overlap everywhere (`.ambient-sub` `x=[46,234.64]`, `.shipyard-top-ribbon` `x=[246,926]`, `.shipyard-drawer` `x=[944,1258]`, `topRibbonHeight=37px`, center click on `.shipyard-picker-btn` opens popover cleanly, Corsair search filters cleanly, `Guns`->`Ballistic Can`, `+15m`, and purchase-checkoff auto-install all verified `HTTP 200`).
- Clean reset & Python regression: `RESET_OK inst=0 plan=0 cart=0 prov=openrouter`; `cd backend; .venv\Scripts\python.exe -m pytest -v` -> **30 passed in 9.02s**.

REVIEW:
- All v0.5.1 requirements classified `done (evidenced)`: live `scunpacked` 11-category + 298-ship catalog, 3-layer per-ship Hangar Profiles, `Game.log` ship/planet wiring, Player2-compatible 2-turn tool loop + CoT sanitization + intent guard, sleek single-line top ribbon + searchable ship picker + subtype pills + `+15m` + auto-install checkoff UI, and `Erkul` vs open `scunpacked` architectural candor.

CLOSE:
- Clean workspace (`installed_slots=0`, `planned_slots=0`, `cart=0`, `:8786` daemon stopped).
- Remaining minor notes: external `AETHER-latest.exe` (`v0.3.0`) on `:8785` was left running untouched; per-user `%LOCALAPPDATA%\AETHER\data` will automatically migrate/sync on next desktop launch.
- Suggested commit title: `feat(shipyard): v0.5.1 11-cat scunpacked sync, 298-ship hangar profiles, Player2 2-turn loop, and overlap-free ribbon UI`

AAR:
- Triggers: Real catches during validation — `category_matches` `"WeaponMining"` substring fallthrough, temporary-`MutexGuard` self-deadlock on `build_spec_from_scw_vehicle`, Player2 `HTTP 422` on Turn-2 `content: null` + CoT `sub_type` leakage + self-answering disambiguation, and `70×14px` top-ribbon vs `.ambient-sub` overlap at `1280×800`.
- Sustain: Incremental API latency isolation + unit/negative regression tests + real Player2 SSE streaming + `1280×800` browser bounding-rect + screenshot inspection caught every backend and UI defect before closeout.
- Improve approach: Inspect live LLM providers' strict JSON schemas (`HTTP 422`) and rendered viewport widths at `1280×800` up front before assuming OpenAI schema or pill wrapping parity.
- Improve tools: Banked all 3 Rust/Player2 hazards above into Project Lessons.
- Highest-risk evidenced weakness: Small-model CoT leakage in tool JSON args when models lack constrained decoding -> mitigated via deterministic `sanitize_sub_type`, `clean_component_query`, and utterance fallback extraction (`verified` in unit + live tests).
```

```text
Task: AETHER v0.5.0 — Sleek 3D Ship Viewer, Live scunpacked Component Library, Conversational Loadout Swapper & Location-Aware Shopping List
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Phase 1-3 Rust `AETHER.exe` (`13.21 MB`) VERIFIED (`12 passed` Rust tests in `0.03s`; `30 passed` Python pytest).
- Python `backend/` intact and unmodified; live `https://api.star-citizen.wiki/api/v2` verified reachable (`462` components across 5 categories, `311` vehicles with hierarchical `ports` and `uex_prices.purchase`).

RECONCILE:
- `erkul.games/data?cat=ships` returns an 18 KB Angular shell (obfuscated/rotatable backend; unsuitable for scraping). Local `Data.p4k` lacks server-side shop pricing. Using `api.star-citizen.wiki/api/v2` + UEX `purchase` listings cached in SQLite (`24h` TTL) + curated offline seed provides identical `scunpacked` game data in `<2 ms`.
- Critical schema couplings reconciled: `WeaponGun` subtype lives at `vehicle_weapon.type` (`"Ballistic Cannon"`, `"Laser Cannon"`, etc.); vehicle turret hierarchy is 3 levels deep (`TurretBase -> Turret VariPuck -> WeaponGun`); showcase props (`_Display` / `-display`) filtered out during name resolution; duplicate live vs `seed-*` deduplicated via `canonical_comp_key` + `S1..=S5` default pilot-size cap.
- Capability-map delta: Added 3D Ship Viewer & Component Upgrade Advisor capability (`stageMode="shipyard"`, `/api/shipyard/*`, 2 new LLM tools, SQLite catalog + shopping list + arrival/time reminder loop).
- Hazard sweep: Zero `Data.p4k`/process probing (100% EAC-safe); incompatible slot sizes rejected deterministically (`S5` on `S3` -> HTTP 400); virtual loadout swaps isolated in `ship_custom_loadout`.

IMPLEMENT:
- Persistence (`backend-rs/src/rag/store.rs`): Added `sc_components_cache`, `sc_ships_cache`, `ship_custom_loadout`, `ship_shopping_list` tables + transactional cache upserts (clearing stale `seed-%` entries on full live sync), virtual loadout slots, and shopping list CRUD + timed reminder popper.
- Backend Engine (`backend-rs/src/integrations/shipyard.rs`, `mod.rs`): Implemented `ShipyardCatalog` with curated S1-S5 offline seed, live `api.star-citizen.wiki/api/v2` sync, `canonical_comp_key` deduplication, 3-level vehicle `ports` parser, chassis archetype classifier, size/category swap validator, and planet upgrade advisor.
- APIs, Prompt Context, LLM Tools & Loop (`main.rs`, `rag/compiler.rs`, `llm/router.rs`): Added `GET /api/shipyard/state`, `GET /api/shipyard/components`, `POST /api/shipyard/swap`, `GET/POST /api/shipyard/cart`, `POST /api/shipyard/sync`; `<ship_loadout_and_cart>` compiler block; `inspect_ship_and_upgrades` + `manage_shopping_list` tools with conversational disambiguation & natural-language tool replies + Demo fallback; arrival & timed shopping reminder check in the 17 Hz background loop.
- UI & Docs (`frontend/src/components/ShipBay3D.tsx`, `types.ts`, `App.tsx`, `styles.css`, `docs/STAR_CITIZEN_AND_AETHER_API.md`): Built procedural multi-chassis Three.js spinning 3D ship renderer (`delta_wedge` arrow-delta fixed flat via `ExtrudeGeometry`), SVG elbow leader lines to non-overlapping callout boxes, top whisper stat ribbon, sleek `314px` right drawer (`Upgrades`/`Catalog`, `@ Planet`), and non-overlapping `bottom: 112px` collapsible `UPGRADE SHOPPING LIST` panel above the `84×84` corner orb PIP.

VALIDATE:
- Frontend build (`cd frontend; npm run build`): **exit 0** (`5.04s`, 0 TypeScript errors).
- Rust unit & negative tests (`cd backend-rs; cargo test --quiet`): **exit 0, `13 passed; 0 failed` in `0.04s`** (verified `UEES Aetherion (Zeus Mk II ES)` resolution, Crusader `Ballistic Cannon` filter, `Deadbolt IV` swap DPS increase, negative oversize `S5` on `S3` rejection, reset to stock, and shopping cart CRUD/timers).
- Release packaging (`.\build-exe.ps1`): **exit 0** — built `dist/AETHER.exe` (**`14.2 MB`**) and passed `--headless-smoke` on port `18890` (`ok: true`, `root_status: 200`, `engine: "rust-axum"`, `codex_count: 20`).
- Live `:8785` verification (`task-2870` / `task-2902`): `POST /api/shipyard/sync` -> `live=442, total=445`; `/api/shipyard/components?sub_type=Ballistic Cannon&category=WeaponGun` -> `BALLISTIC_COUNT=12`, `DUP_DEADBOLT4=1`, `OVER_S5=0`; live Player2 `gpt-oss-120b` swapped `pilot_guns` to `Deadbolt IV Cannon` (`3125` vs `2731` base DPS); live Crusader arrival reminder fired automatically in UI (`2× AD4B Ballistic Gatling` at `Ship Weapons - Crusader Showroom - Orison`).
- Real Browser Host (`final_step_285.png`, `final_step_291.png`): Visually inspected & verified flat `delta_wedge` 3D silhouette, 6 crisp callouts + SVG leader lines, `Guns` + `@ Crusader` cards with zero duplicates, expanded `UPGRADE SHOPPING LIST` with `CRUSADER` + `Route` + checkbox + bell with **`0px` overlap** (`84×84` orb clear below), and **0** console/page errors.
- Python reference suite (`cd backend; .venv\Scripts\python.exe -m pytest -v`): **exit 0, `30 passed, 1 warning in 10.69s`**.

REVIEW:
- All requested capabilities `done (evidenced)`. Test loadout/cart reset clean (`MOD_SLOTS=0`, `CART_CNT=0`) and temporary daemon killed so port `8785` is free. Caveat: non-deterministic single-turn `gpt-oss-120b` occasionally answers catalog queries in prose directly from `<ship_loadout_and_cart>` without emitting a tool call (can be invoked anytime via chat prompt or clicking the `Wrench` dock button).

CLOSE:
- Remaining risks/notes: Live sync depends on community-maintained `api.star-citizen.wiki/api/v2` schema stability (curated offline seed + SQLite 24h cache protect against outages); procedural 3D meshes are holographic silhouettes rather than ripped CIG meshes. Suggested commit title: `feat(shipyard): add procedural 3D ship viewer, live scunpacked library, and shopping list`.

AAR:
- Triggers: 2 runtime/visual defects caught during live LLM + Chromium screenshot validation (seed/live duplicate cards + S8 capital gun in unsorted list; `orb-corner-pip` overlapping expanded `UPGRADE SHOPPING LIST` and sideways `delta_wedge` pyramid).
- Sustain: Probing live external API schemas (`vehicle_weapon.type`, 3-level `ports`, `_Display` variants) and visually inspecting rendered Chromium PNGs caught real bugs invisible to compilation.
- Improve approach: Deduplicate fallback seed entries against live API items by normalized `(category, size, canonical_name)` from day 1, and always return conversational prose from single-turn tool handlers rather than raw JSON.
- Improve tools: Inspect Three.js `ExtrudeGeometry` rotation signs explicitly on coordinate axes before building.
- Highest-risk evidenced weakness + fix: Bottom-left corner PIP collision & `delta_wedge` silhouette orientation caught in `final_step_285.png`; fixed cleanly via dedicated `.shipyard-orb-pip` sizing + `ExtrudeGeometry` delta shape and re-verified with `0px` overlap in `final_step_291.png`.
- Lessons banked: Recorded `canonical_comp_key` live-vs-seed deduplication and `scunpacked` capital-size (`<=5`) capping in project ledger.
```

```text
Task: Full Phased Rust Rewrite — Phase 2 (100% Backend API/WS Parity, 22-Tool Streaming LLM, Voice TTS/STT, OpenRouter Catalog/PKCE, Spotify, UEX, Encrypted Lobby) & Phase 3 (Native Single-File Rust AETHER.exe via rust-embed + tao/wry WebView2, VKB HOSAS UI & Click-Through HUD Overlay)
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Phase 1 Rust backend VERIFIED (`6 passed` in 0.04s, `cargo 1.92.0`, `rustc 1.92.0`, `backend-rs/target/release/aether-backend.exe` = `8.81 MB`, `525 ms` cold boot).
- Python `backend/` intact (`30/30` pytest green); uncommitted working tree changes preserved.

RECONCILE:
- Audited all 60+ Python FastAPI routes & WebSocket channels in `backend/app/main.py` and exact JSON keys consumed by `frontend/src/App.tsx`, `LauncherExperience.tsx`, and `InspectorPanel.tsx` (`total_distance_gm`, `fuel_required_pct`, `current_fuel_pct`, `can_complete_nonstop`, `can_crack_current_ship`, `estimated_pure_scu`, `estimated_payout_auec`, `o2_kiosk_missions`, `asop_claims`, `player2_status.client_version`/`joules`/`mcp_online`).
- Lobby wire compatibility (`lobby.py` -> `lobby.rs`): `SHA-256("aether-lobby-room-v1:" + norm)[..32]`, `HKDF-SHA256`, `AES-256-GCM` with `aad=room_token`, `#[serde(deny_unknown_fields)]` on `SquadStatePacket`, 30s + 256-nonce replay guard.
- Capability-map / Hazard sweep: 100% EAC-safe (zero `OpenProcess`/`ReadProcessMemory`/DLL injection); strictly Star Citizen companion scope; `PROTECTED_SETTING_KEYS` safeguard & hard `PENDING_CONFIRMATION` model-switch gate; Spotify URI scheme guard blocking shell metacharacters & non-`spotify:` protocols. Updated capability baseline to single-file `0.4.0` native Rust (`rust-embed` + `tao`/`wry`) + VKB HOSAS UI + `/?overlay=1` HUD overlay.

PLAN:
- Locked `SPECIFIED` contract before edits across Frontend (`types.ts`, `App.tsx`, `styles.css`, `InspectorPanel.tsx`), Cargo/Icon (`Cargo.toml`, `build.rs`), Phase 2A/2B Rust parity (`rag/`, `telemetry/`, `network/`, `integrations/`, `voice/`, `llm/`, `main.rs`), and Phase 3 native `desktop.rs` WebView2 + click-through overlay + `build-exe.ps1`.
- Post-lock polish (scope-preserving correctness fix after live browser verification): added `cached_probe` + `"local"` version fallback in `voice/tts.rs` (resolving `API: ONLINE (vundefined)`), immediate startup `probe_player2` off the boot path in `main.rs`, and `PARTIAL_MOOD_RE` / `strip_partial_mood` in `llm/router.rs` (eliminating empty SSE `token` frames and partial `[MOOD:` flashes).

IMPLEMENT:
- Frontend (`frontend/src/{types.ts,styles.css,App.tsx,components/InspectorPanel.tsx}`): Added `/?overlay=1` click-through HUD overlay, bottom-dock overlay toggle, Card `3B. Native VKB / HOSAS Stick PTT & HUD Overlay` binder (`LISTEN FOR STICK BUTTON`, `REFRESH STICKS`, `CLEAR`, `SHOW CLICK-THROUGH HUD OVERLAY`), and `aether-hosas-button` event bridge.
- Rust Phase 2 (`backend-rs/src/`): Completed `rag/{store,compiler}.rs`, `telemetry/{tactical,simulator,actions,sandbox_ops,triggers}.rs`, `network/lobby.rs`, `integrations/{uex,spotify}.rs`, `voice/tts.rs`, `llm/{catalog,router}.rs`, `installer.rs`, and all 60+ HTTP routes + `/ws/telemetry` + `/ws/fleet` + `/ws/lobby/{room_token}` + 17Hz background loops in `main.rs`.
- Rust Phase 3 (`backend-rs/src/desktop.rs`, `Cargo.toml`, `build.rs`, `build-exe.ps1`): Embedded React production `frontend/dist` & `docs/STAR_CITIZEN_AND_AETHER_API.md` via `rust-embed`, built `tao 0.38` + `wry 0.58` WebView2 desktop shell with Win32 `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` overlay window + Edge `--app=` fallback, `--headless-server`, and `--headless-smoke`. Kept Python `backend/` completely untouched.

VALIDATE:
- Rust unit & negative suite (`cd backend-rs; cargo test --quiet`): **exit 0, `12 passed; 0 failed` in `0.03s`**, 0 warnings (verified prompt injection sanitizer, hybrid RAG, Codex trigger locks, clock/Windows safeguard, model-switch `PENDING_CONFIRMATION`, lobby `deny_unknown_fields`/replay guard, NAV shield suppression, OpenRouter tagger, Spotify URI guard, `rust-embed` SPA/API docs, fixer/macros/radio, and `strip_partial_mood`).
- Release packaging (`.\build-exe.ps1`): **exit 0** — built `frontend/dist` (`4.41s`), `packaging/aether.ico` (`105,359` bytes), release `dist\AETHER.exe` (**`13.21 MB`**, `1m 56s`), and passed `--headless-smoke` on port `18890` (`ok: true`, `root_status: 200`, `engine: "rust-axum"`, `codex_count: 20`, `demo_ping_ok: true`, `hosas_listener_running: true`).
- Live `:8785` Rust runtime checks (PID `47644`): `GET /api/config` & `/api/launcher/preflight` returned `engine: "rust-axum"`, `P2_ONLINE=True`, `P2_VER=0.10.96`, `P2_JOULES=5452`, `MCP=True`; `POST /api/timers` `stop_quantanium` -> `QUANTANIUM_ACTIVE=False`; live Player2 (`gpt-oss-120b`) `POST /api/chat/stream` -> `SSE_TOKENS=45`, `EMPTY_TOKENS=0`, `PARTIAL_MOOD_TOKENS=0`, `DONE_MOOD=CALM`; negative `Origin: https://evil.com` CSRF check -> `HTTP 403`; resident RAM **`19.11 MB`**.
- Real Browser Host (`final_step_264.png`, `final_step_273.png`): Verified `/` Launcher -> Core Stage -> Settings -> Config (`API: ONLINE (v0.10.96) · Heartbeat: #2 (every 60s)`, `5452 Joules`, `MCP: player2-developer v1.0.0`, `106` voices, Card `3B`), Tactical & Log, and `/?overlay=1` HUD Overlay with **0** console/page errors.
- Python reference suite (`cd backend; .venv\Scripts\python.exe -m pytest -v`): **exit 0, `30 passed, 1 warning in 10.93s`**.

REVIEW:
- Every Phase 2 & Phase 3 requirement: `done (evidenced)`. Python oracle preserved (`30/30`). Notice interactive desktop WebView2/DirectX fullscreen overlay visual layering over a running `StarCitizen.exe` process remains subject to borderless windowed game mode (documented cleanly; in-app toggle verified via `/?overlay=1` + API).

CLOSE:
- Remaining notes: Port `8785` test daemon cleanly terminated after validation so `dist\AETHER.exe` launches cleanly on `:8785`. Suggested commit title: `feat(rust): complete Phase 2 parity and Phase 3 single-file AETHER.exe desktop shell`.

AAR:
- Triggers: Post-lock UI polish fixes caught by real browser screenshot inspection (`vundefined` header & partial `[MO` token flash) + PowerShell GUI subsystem daemon teardown behavior.
- Sustain: Reconciling exact frontend/Python JSON keys before coding prevented runtime schema mismatches across all 60+ endpoints; browser host screenshot inspection caught UI edge cases invisible to unit tests.
- Improve approach: Populate initial external service probe state (`probe_player2`) once off the boot path rather than waiting 60s on bare heartbeat fields; strip partial control tags incrementally during SSE token emission.
- Improve tools: Remember `windows_subsystem = "windows"` release binaries detach immediately in `pwsh` unless waited via `Start-Process -PassThru; Wait-Process`, and use PowerShell `Invoke-RestMethod` instead of `curl.exe` for nested JSON.
- Highest-risk evidenced weakness + fix: Live SSE token streaming could momentarily flash partial `[MO` control suffix or empty frames; mitigated and locked with `strip_partial_mood` + unit test coverage and live 45-token Player2 verification.
- Lessons banked: Recorded PowerShell `Wait-Process` GUI daemon idiom & incremental SSE control-tag stripping in project ledger.
```

```text
Task: Full Phased Rust Rewrite — Phase 1: `backend-rs/` Core Server (`Axum` + `Tokio`), Native Win32 DPAPI/Security, SQLite FTS5 Hybrid RAG + Immutable Codex, Native VKB HOSAS HID Listener, Star Citizen Telemetry/Tactical/Survival Engines & Custom Directory Installer
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Python `backend/` untouched and green (`30/30` pytest passing); `dist/AETHER-latest.exe` (`22.70 MB`) kept intact as working reference.
- Host toolchain verified: `rustc 1.92.0 (stable-x86_64-pc-windows-msvc)`, `cargo 1.92.0`, Visual Studio 2022 Build Tools.

RECONCILE:
- Frontend (`frontend/`) communicates exclusively via localhost HTTP + WebSockets, enabling a non-breaking `backend-rs/` rewrite in parallel without disrupting existing Python functionality.
- Native VKB HOSAS reader built directly on Win32 Raw Input (`RIDEV_INPUTSINK`) + HID (`HidP_GetUsages`, up to 128 buttons per stick even when Star Citizen runs fullscreen, 100% EAC-safe read-only).

IMPLEMENT:
- Created `backend-rs/` crate (`Cargo.toml` + 14 modules):
  - `src/security.rs`, `src/config.rs`: Native Win32 DPAPI (`CryptProtectData`/`CryptUnprotectData`), localhost CSRF/CORS (`8785..8799`, `5173`), SSRF loopback guard, sliding-window rate limiter, TARS birth personas, portable vault resolution.
  - `src/rag/` (`store.rs`, `codex.rs`, `sanitizer.rs`, `lie_detector.rs`): Bundled SQLite FTS5 BM25 + 512d hash-vector RRF, 20-entry trigger-locked immutable Star Citizen Codex (`BEFORE UPDATE`/`BEFORE DELETE` abort triggers), prompt-injection neutralizer, ground-truth vessel/location/flip-flop lie detector.
  - `src/telemetry/` (`hosas.rs`, `gamelog.rs`, `keybinds.rs`, `grpc_bridge.rs`, `simulator.rs`, `tactical.rs`): Native Win32 HID VKB HOSAS background listener + `/api/hosas/*`, real `Game.log` forensics (30k exclusion of `SC_Frontend` `cause=30010`, elevator autopsy, 25s boarding debounce, KOS stowaway alert), `actionmaps.xml` dual-HOSAS importer + `kb1_ ` unbind guard, Win32 `StarCitizen.exe` watcher, 17 Hz simulator, mining/combat/Quantum route/Mo.Trader 0.5% tax splitter/Klescher parole/Quantanium timer.
  - `src/installer.rs` & `src/main.rs`: Custom directory validator + Windows folder picker + self-installer + HKCU gRPC env helper + `Axum 0.8` server with non-blocking startup warm-up.
- Updated `.gitignore` (`backend-rs/target/`).
- Post-lock contract changes: None.

VALIDATE:
- Rust Unit & Negative Suite (`cd backend-rs; cargo test`): Exit `0`, **`6 passed; 0 failed`** in **`0.03s`** (0 compiler warnings). Covers DPAPI roundtrip + CSRF/SSRF/rate-limiter, immutable Codex SQLite trigger rejection (`UPDATE`/`DELETE` aborted) + hybrid RAG scope isolation, injection sanitizer + lie/flip-flop detector, `Game.log` `SC_Frontend` exclusion + 30k + elevator autopsy + debounced KOS stowaway, `actionmaps.xml` dual-VKB + `kb1_ ` unbind guard + tactical/Mo.Trader/Klescher math, and custom directory installer safety rejections (`""`, relative, `C:\`, `C:\Windows`, `C:\Windows\System32`) + isolated copy.
- Release Binary Build (`cd backend-rs; cargo build --release`): Exit `0` (0 warnings) -> `backend-rs/target/release/aether-backend.exe` = **`8.81 MB`**.
- Live Binary & Hardware Verification (`aether-backend.exe --port 8789`):
  - Cold boot to HTTP 200: **`525 ms`**; Idle Working-Set RAM: **`13.93 MB`**.
  - `GET /api/health` -> `200 OK` (`engine: "rust-axum"`, `codex_count: 20`).
  - `GET /api/hosas/devices` -> `listener_running: true` (host PnP check confirmed VKB sticks currently unplugged; `actionmaps.xml` imported both `VKBsim Gladiator NXT L` & `VKBsim Gladiator NXT R`, `9` custom binds).
  - `POST /api/launcher/ping-llm` -> `demo: true`, live `player2` (`gpt-oss-120b`, `1079 ms`, `ok: true`), negative missing `openrouter` key (`ok: false`, `status_code: 401`).
  - `GET /` -> `200 OK` serving compiled React SPA; `GET /api/does_not_exist` -> `404`; negative CSRF `Origin: https://evil.example` -> `403`.

REVIEW:
- Phase 1 Rust core server + native VKB HID listener + SQLite RAG/Codex + SC telemetry/tactical + custom installer -> done (evidenced across `cargo test`, `cargo build --release`, and live port `8789` probe).
- Python `backend/` left completely intact & untouched until Phase 2/3 full parity -> done.

CLOSE:
- Remaining work in subsequent phases:
  - **Phase 2:** Port LLM SSE streaming router (`/api/chat/stream`, `/api/chat`, all 21 voice tools, hard confirmation gate), OpenRouter 470-model catalog/OAuth PKCE, ElevenLabs TTS/Whisper STT + Player2 60s heartbeat, Spotify PKCE, UEX live trade fetch, and AES-256-GCM Encrypted Squad Lobby (`/ws/lobby/{room_token}`).
  - **Phase 3:** Tauri v2 native desktop shell (`~10 MB`, `<0.3s` launch), VKB HOSAS live button-bind UI for PTT/macros, system tray, and optional click-through Star Citizen HUD overlay.
- Suggested commit title: `feat(rust-phase1): native Axum backend, Win32 HID VKB HOSAS listener, SQLite FTS5 RAG/Codex & 8.8MB release binary`

AAR:
- Triggers: (1) Initial `cargo test` hit 4 Win32 FFI feature/type errors (`LocalFree` module path, `Win32_Graphics_Gdi` feature for `WNDCLASSEXW`, generic closure annotation, `*mut u8` pointer in `HidP_GetUsages`); (2) initial release cold boot was `1091 ms` due to synchronous startup `sync_api_reference_doc` + `180 ms` gRPC port probe.
- Sustain: Benchmarking the actual release binary on live Windows exposed the startup blocking call immediately and brought cold boot down from `1091 ms` to `525 ms` with `13.93 MB` idle RAM.
- Improve approach: Always keep startup `AppState::new()` strictly lazy/non-blocking (defer disk indexing and TCP probes to `spawn_blocking` after bind).
- Improve tools: `windows-sys` 0.59 compiled cleanly with zero external C/libusb dependencies and direct access to Win32 Raw Input (`RIDEV_INPUTSINK`) + HID button parsing.
- Highest-risk evidenced weakness: Live VKB stick button-press parsing in `run_win32_raw_input_loop` was compiled & verified to register `RIDEV_INPUTSINK` (`listener_running: true`), but VKB sticks were physically unplugged during host test — user should plug in VKB sticks and hit `GET /api/hosas/devices` to confirm live button detection end-to-end.
```

```text
Task: User-Selectable Install Directory, Native Windows Folder Browser, Self-Installer & Portable Data Vault (`AETHER.exe`)
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Prior `dist/AETHER.exe` (`22.68 MB`) + Guided Launcher VERIFIED (`29/29` pytest green, Vite build green, frozen `--headless-smoke` exit 0, host-verified `final_step_231.png`).
- User opened `dist/AETHER.exe` live on Windows (confirmed Edge WebView2 child `msedgewebview2.exe` running) and requested choosing where AETHER installs.

RECONCILE:
- Audited `backend/app/config.py`, `backend/app/main.py`, `packaging/aether_desktop.py`, `build-exe.ps1`, `frontend/src/components/LauncherExperience.tsx`, and `frontend/src/types.ts`.
- Standing-hazard sweep: Path validator blocks empty/relative paths, drive roots, Windows system folders, shared user profile roots, and read-only directories before writing; native folder picker passes initial path via env var (`AETHER_BROWSE_INIT`, zero shell interpolation); HKCU-only registry & uninstaller require zero admin UAC elevation.

IMPLEMENT:
- Created `backend/app/installer.py`: `validate_install_dir`, `pick_folder_windows` (STA TopMost `FolderBrowserDialog` auto-appending `\AETHER` to non-empty parent dirs), `install_aether_to_directory` (atomic copy to `<dir>\AETHER.exe`, optional `portable_data.flag` + `<dir>\data` migration, `Uninstall-AETHER.cmd`, Desktop/Start Menu `.lnk` shortcuts, HKCU Installed Apps + `HKCU\Software\AETHER` registration), `get_install_status`, and `open_folder_in_explorer`.
- Updated `backend/app/config.py`: Frozen `resolve_data_dir()` checks `<exe_dir>\portable_data.flag` first before falling back to `%LOCALAPPDATA%\AETHER\data`.
- Updated `backend/app/main.py`: Added `POST /api/launcher/browse-folder`, `POST /api/launcher/validate-install-dir`, `POST /api/launcher/install`, `POST /api/launcher/open-folder`, and `install` metadata in `GET /api/launcher/preflight`.
- Updated `frontend/src/components/LauncherExperience.tsx` & `types.ts`: Replaced static shortcut card with full "Choose Installation Location" UI (editable path input, native `Browse...`, live Executable & Vault preview, 4 option checkboxes, animated `Install AETHER to Selected Folder` & `Open Installed Folder`, and clickable left-sidebar `Install Folder` badge).
- Updated `packaging/aether_desktop.py` (self-owned port `8785..8799`, eliminating dev split-brain) and `build-exe.ps1` (detects locked running `dist\AETHER.exe` before building and outputs cleanly to `dist\AETHER-latest.exe` + runs frozen smoke test).
- Updated `docs/STAR_CITIZEN_AND_AETHER_API.md` & `backend/tests/test_rag_and_actions.py`.
- Post-lock contract changes: Added self-owned port fix in `aether_desktop.py` and locked-exe fallback in `build-exe.ps1` after discovering user's live `dist\AETHER.exe` process holding `[WinError 5]` lock (AAR triggered).

VALIDATE:
- Unit & Negative Gate (`pytest`): `cd backend; .venv\Scripts\python.exe -m pytest -v` -> exit `0` (`30 passed`), proving real isolated install copy, `portable_data.flag` + settings/DB migration with rewritten `db_path`, `Uninstall-AETHER.cmd` creation, frozen `resolve_data_dir()` portable detection, and negative rejections (`""`, relative, `C:\`, `C:\Windows`, `C:\Windows\System32`, API HTTP 400).
- Frontend Static & Bundle Gate: `tsc -b && vite build` -> exit `0` (`built in 5.52s`).
- Packaged Standalone Executable Gate (`build-exe.ps1`): Built `dist/AETHER-latest.exe` (`22.7 MB`, preserving user's running `dist/AETHER.exe`) and ran `--headless-smoke` -> exit `0` (`"ok": true`, `"frozen": true`, `"spa_has_root": true`, `"api_doc_ready": true`, `"codex_count": 20`).
- Live Runtime API Gate (`http://127.0.0.1:8785`, `task-2127`): Verified `GET /api/launcher/preflight` (`recommended_install_dir`), `POST /api/launcher/validate-install-dir` blocking `C:\Windows` (`ok=False`) and accepting writable custom folder (`ok=True`).
- Rendered WebGL UI Gate (`http://127.0.0.1:8785/`): Host-verified via `BROWSER_HOST_FACTS` screenshot `final_step_245.png` — 0 console/WebGL errors, left sidebar `Install Folder: CHOOSE PATH`, Install & Setup tab `Choose Installation Location` card, live portable/AppData vault toggle, negative `C:\Windows` crimson HTTP 400 banner verified, and clean `G:\Games\AETHER` preview.

REVIEW:
- User-selectable install directory + native Windows `Browse...` folder dialog -> done (evidenced in `installer.py`, `LauncherExperience.tsx`, `final_step_245.png`).
- Actual copy/install + optional portable `<install_dir>\data` vault + shortcuts + Windows Installed Apps & uninstaller -> done (evidenced in `installer.py`, `config.py`, `30/30` pytest).
- Path safety guard against OS/system/unwritable directories -> done (evidenced in pytest + live UI `C:\Windows` HTTP 400 check).

CLOSE:
- Note for user: Because your previous `dist/AETHER.exe` window was open during rebuild, the updated binary was written cleanly to `dist/AETHER-latest.exe` (`22.7 MB`). Close the old window and either launch `dist/AETHER-latest.exe` directly to install to your preferred folder (it installs cleanly as `<your_folder>\AETHER.exe`), or re-run `.\build-exe.ps1` once closed to overwrite `dist/AETHER.exe`.
- Suggested commit title: `feat(installer): user-selectable install directory, Windows folder picker, portable vault & HKCU uninstaller`

AAR:
- Triggers: (1) PyInstaller hit `[WinError 5]` overwriting `dist\AETHER.exe` because user had launched it live; (2) investigating that process revealed frozen `AETHER.exe` had piggybacked onto dev `:8785`.
- Sustain: Never force-killing the user's running app process and checking `Win32_Process` children confirmed native Edge WebView2 (`msedgewebview2.exe`) works cleanly in production AND caught the port-reuse split-brain bug.
- Improve approach: Packaged desktop executables should always own their embedded localhost server port instead of silently attaching to a dev port.
- Improve tools: Added pre-build file-lock detection to `build-exe.ps1` so builds never waste 75s before failing on a locked `.exe`.
- Highest-risk evidenced weakness: Native OS `FolderBrowserDialog` (`POST /api/launcher/browse-folder`) was validated via PowerShell syntax/env design rather than automated GUI click (modal OS dialogs block headless browsers) — user should click `Browse...` once interactively to confirm dialog UX.
```

```text
Task: Standalone Windows Executable (`AETHER.exe`) + Animated Avatar-Themed Guided Installer/Setup Launcher (AI Provider Ping, Live Voice Test, Capabilities/Boundaries, Use Cases & Launch)
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Prior survival/crew milestone VERIFIED (`27/27` pytest green, Vite build green, Vite `task-1208` on `localhost:5173`, FastAPI `task-1882` on `127.0.0.1:8785`).
- Toolchain verified on host: `uv`, `node`/`npm`, Windows Edge WebView2 runtime (`WEBVIEW2_REG: True`), Python `3.11.13` venv in `backend\.venv`.

RECONCILE:
- Audited `config.py`, `security.py`, `main.py`, `App.tsx`, `JarvisCore3D.tsx`, `styles.css`, `frontend/vite.config.ts`, and `backend/requirements.txt`.
- Separated frozen read-only bundled assets (`sys._MEIPASS`) from persistent writable user vault (`%LOCALAPPDATA%\AETHER\data`) so DPAPI secrets and SQLite memory survive `--onefile` temp cleanup and `.exe` upgrades.
- Standing-hazard sweep: Desktop/Start Menu shortcut creation and HKCU `GRPC_CLIENT_SERVER_ENABLED=true` are strictly explicit user-click actions (zero admin elevation); `POST /api/launcher/ping-llm` is protected by `SlidingWindowRateLimiter`; localhost-only CORS/CSRF extended cleanly across `127.0.0.1:8785..8799`.

IMPLEMENT:
- Backend (`backend/app/config.py`, `security.py`, `main.py`): Added `is_frozen_exe()`, `resolve_resource_path()`, `resolve_data_dir()`, `show_launcher_on_startup`, dynamic OpenRouter PKCE callback port, `GET /api/launcher/preflight`, `POST /api/launcher/ping-llm`, `POST /api/launcher/install-shortcut`, `POST /api/launcher/enable-grpc-env`, and path-traversal-guarded SPA static serving (`frontend_dist`) mounted strictly after `/api/*` & `/ws/*`.
- Frontend (`frontend/src/components/LauncherExperience.tsx`, `App.tsx`, `styles.css`, `types.ts`): Built 5-tab Guided Launcher (`Pre-Flight & Ping`, `Install & Setup`, `How It Works`, `Can & Cannot Do`, `Use Cases`) hosting the live 3D `JarvisCore3D` Dissolved Atomic Orb avatar, repeating orbital-radar & atomic-mote background animations, avatar-themed conic plasma-rim & wave-shimmer buttons (`.avatar-btn`, `.avatar-launch-btn`, `.avatar-tab`), live timed AI Provider Ping, live Web Audio FFT Voice Test, and Rocket dock trigger to reopen anytime.
- Packaging (`packaging/generate_icon.py`, `packaging/aether_desktop.py`, `packaging/AETHER.spec`, `build-exe.ps1`, `.gitignore`): Built custom multi-size Dissolved Atomic Orb `.ico`, native Edge WebView2 (`pywebview`) desktop wrapper with embedded uvicorn, fallback `--app=` browser mode, `--headless-smoke` self-verification, and 1-command `build-exe.ps1`.
- Docs & Tests (`docs/STAR_CITIZEN_AND_AETHER_API.md`, `backend/tests/test_rag_and_actions.py`): Documented `/api/launcher/*` endpoints (and deduplicated earlier table entries) and added frozen-path, origin-port, preflight, negative ping, and SPA routing tests.
- Post-lock contract changes: None.

VALIDATE:
- Unit & Negative Gate (`pytest`): `cd backend; .venv\Scripts\python.exe -m pytest -v` -> exit `0` (`29 passed`, verifying frozen `_MEIPASS`/`LOCALAPPDATA` split, `8785..8799` loopback origin allowlist + external origin block, `/api/launcher/preflight`, `demo` ping `0ms`, negative missing OpenRouter key `ok=False` HTTP 401 guidance, invalid provider HTTP 400, SPA `/` HTML vs `/api/*` 404).
- Frontend Type & Production Bundle Gate: `cd frontend; npm run build` (`tsc -b && vite build`) -> exit `0` (`built in 8.06s`, 0 TypeScript errors).
- Packaged Standalone Executable Gate (`build-exe.ps1`): Built `dist/AETHER.exe` (`22.68 MB`) and executed `dist\AETHER.exe --headless-smoke` -> exit `0`: `{"ok": true, "port": 8790, "frozen": true, "health_name": "AETHER", "codex_count": 20, "root_status": 200, "spa_has_root": true, "spa_dist_ready": true, "api_doc_ready": true, "is_frozen_exe": true, "data_dir": "%LOCALAPPDATA%\\AETHER\\data"}`.
- Live Runtime Ping (`http://127.0.0.1:8785`, `task-2013`): `POST /api/launcher/ping-llm` (`player2`) returned `200 OK` (`ok=True`, `gpt-oss-120b`, `1379 ms`).
- Rendered WebGL UI Gate (`http://127.0.0.1:8785/`): Host-verified via `BROWSER_HOST_FACTS` screenshots `final_step_218.png` (Core Stage + new Rocket dock icon) and `final_step_231.png` (Guided Launcher with live 3D Dissolved Atomic Cloud orb, orbital rings, 5 clean tabs, green `ONLINE · 3080MS` AI Ping card, live Voice Test driving FFT, and glowing `LAUNCH AETHER` button; 0 console/WebGL errors). Fixed `.launcher-badge` line-wrap observed in `final_step_231.png` and rebuilt `dist/AETHER.exe`.

REVIEW:
- Standalone Windows `.exe` (`dist/AETHER.exe`) with reproducible build script -> done (evidenced: `22.68 MB` binary + `--headless-smoke` exit 0).
- Guided Installation, Setup, How It Works, Can & Cannot Do, and Use Cases -> done (evidenced in `LauncherExperience.tsx` & browser inspection across all 5 tabs).
- Live AI Provider Ping + Voice Test + Launch button before launch -> done (evidenced in live `1379ms`/`3080ms` pings, `106` ElevenLabs voices FFT test, and `Launch AETHER` transition).
- Repeating animations & avatar-themed animated buttons consistent with main screen -> done (evidenced in `styles.css` conic plasma rims, wave sweeps, orbital rings, atomic motes, and `final_step_231.png`).

CLOSE:
- Remaining honest operational caveats: (1) Unsigned local `.exe` triggers one-time Windows SmartScreen ("More info -> Run anyway") if shared to another PC; (2) PyInstaller `--onefile` has a ~3–5s cold startup unpack pause before the window appears; (3) Interactive Edge WebView2 GUI window was validated via compiled SPA in Chromium + `--headless-smoke` inside the frozen `.exe` (actual desktop window launch is ready for the user to double-click `dist/AETHER.exe`).
- Suggested commit title: `feat(packaging): standalone AETHER.exe desktop binary + animated avatar-themed guided pre-flight launcher`

AAR:
- Triggers: Visual inspection of `final_step_231.png` caught `ONLINE · 3080MS` wrapping inside `.launcher-badge`, requiring a 2-line CSS fix (`white-space: nowrap; flex-shrink: 0`) and final rebuild.
- Sustain: Designing `--headless-smoke --smoke-out` directly into `packaging/aether_desktop.py` enabled deterministic, zero-hang end-to-end verification of the frozen PyInstaller binary (`_MEIPASS`, FastAPI, Codex, SPA) on every build.
- Improve approach: Always add `white-space: nowrap; flex-shrink: 0` to status pill/badge classes up front when placing them inside flex card headers.
- Improve tools: `build-exe.ps1` now automates Vite build -> `.ico` generation -> PyInstaller packaging -> standalone `.exe` smoke verification in one command.
- Highest-risk evidenced weakness: Unverified physical GUI window launch on a machine lacking Edge WebView2 runtime -> mitigated by automatic Edge/Chrome `--app=` + default browser fallback in `packaging/aether_desktop.py`.
```

```text
Task: Star Citizen Survival, Emergent Gameplay & Crew Suite — 30k/Bug Autopsy Guard, Live Ship Boarding & KOS Dossier, Procedural Fixer Ops, Mo.Trader Loot Splitter, ASOP/Klescher Calculators, Quantum Bridge Radio & Cockpit Macros
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Prior `/goal` milestone VERIFIED (`23/23` pytest green, Vite build green, Vite `task-1208` on `localhost:5173`, FastAPI on `127.0.0.1:8785`).
- Real `%STAR_CITIZEN_ROOT%\LIVE\Game.log` reconciled for multiplayer channel & disconnect syntax (`cause=30010` `SC_Frontend` menu teardown vs PU disconnects, and `WingmanBeta has joined the channel 'RSI Perseus : PilotAlpha'`).

RECONCILE:
- Extended `QuantaniumTimerManager` in `timers.py` with ASOP Ship Claim timers + Klescher Parole calculator rather than creating duplicate timer loops.
- Extended `MemoryStore` in `store.py` with `kos_dossier` SQLite table, `SquadStatePacket` in `lobby.py` with sanitized `kos_alert_handle`, and `StarCitizenGameLogWatcher` in `gamelog.py` with 30k/stall stopwatch, `"Star Citizen'd"` elevator/physics autopsy, and `aboard_crew` channel tracking.
- Created `backend/app/telemetry/sandbox_ops.py` for procedural Fixer contracts, Mo.Trader `0.5%`-fee crew payout math, chained safe cockpit macros, and Quantum Bridge trivia/lore radio.

IMPLEMENT:
- Created `backend/app/telemetry/sandbox_ops.py`.
- Updated `backend/app/telemetry/gamelog.py`, `timers.py`, `models.py`, `backend/app/rag/store.py`, `compiler.py`, `backend/app/network/lobby.py`, `backend/app/llm/router.py`, `backend/app/main.py`, `frontend/src/App.tsx`, `frontend/src/components/InspectorPanel.tsx`, `docs/STAR_CITIZEN_AND_AETHER_API.md`, and `backend/tests/test_rag_and_actions.py`.
- Post-lock contract changes: None.

VALIDATE:
- Unit & Negative Gate (`pytest`): `cd backend; .venv\Scripts\python.exe -m pytest -v` -> exit `0` (`27 passed in 5.74s`, 2026-11-25T12:53-05:00). Proves `SC_Frontend` `cause=30010` negative filter, live PU `cause=30000` -> `SERVER_STALL_DETECTED` -> `SERVER_RECOVERED`, `TransitCarriage` elevator death autopsy vs PvP player kill, `WingmanBeta` 3-toast debounce + `PadRammer99` `KOS_STOWAWAY_ALERT`, Fixer auto-waypoint completion, Mo.Trader `0.5%` tax + principal reimbursement + unprofitable negative check, `red_alert` 4-step macro, ASOP claim ready alert, Klescher merits, and Quantum trivia answer grading.
- Frontend Static & Bundle Gate: `cd frontend; npm run build` (`tsc -b && vite build`) -> exit `0` (`built in 3.98s`, 0 TypeScript errors).
- Live Runtime Gate (`http://127.0.0.1:8785`, `task-1882`): Verified `/api/kos`, `/api/crew/split` (`net=700,000`, `send=348,258 + 1,742 tax`, `cap_keeps=600,000`), `/api/fixer` (`Operation Black-Ice Blockade Run`), `/api/macros/execute` (`red_alert`), `/api/klescher/calc` (`5,400 merits / 9 Hadanite / 1 O2`), and `/api/radio/next` (`Pyro Gang Politics`).
- Rendered WebGL Browser UI Gate (`http://localhost:5173/`): Host-verified via `BROWSER_HOST_FACTS` screenshot `final_step_205.png` — 0 JS/WebGL errors, clean Core Stage when no stall/Quantanium timer is active, single-row 7-tab header with zero scrollbar, and interactive `AI Fixer`, `KOS & Grudge Dossier`, `Mo.Trader (0.5% Tax) Splitter`, `ASOP & Klescher`, and `Cockpit Macros & Quantum Radio` cards verified live.

REVIEW:
- 30k / Replication-Stall survival guard & `"Star Citizen'd"` physics/elevator death autopsy -> done (evidenced in `gamelog.py`, `App.tsx`, and pytest).
- Persistent KOS & Grudge Dossier + live `aboard_crew` boarding & stowaway radar + Squad Lobby KOS sync -> done (evidenced in `store.py`, `gamelog.py`, `lobby.py`, `main.py`, and pytest).
- AI Fixer procedural sandbox contracts when CIG missions break -> done (evidenced in `sandbox_ops.py`, `InspectorPanel.tsx`, and `final_step_205.png`).
- Multi-Crew Mo.Trader `0.5%` Loot Splitter + ASOP Claim / Klescher Calculators + Quantum Bridge Trivia/Lore + Cockpit Macros -> done (evidenced in `sandbox_ops.py`, `timers.py`, live API & `final_step_205.png`).

CLOSE:
- Test KOS & Fixer entries cleared so runtime sits clean; Vite (`task-1208`) and FastAPI (`task-1882`) running live.
- Suggested commit title: `feat(survival): 30k guard & bug autopsy, KOS stowaway radar, procedural Fixer ops, Mo.Trader crew splitter, ASOP/Klescher & cockpit macros`

AAR:
- Triggers: (1) Duplicate route paste in `main.py` caught during post-edit inspection and removed cleanly before test run; (2) Stale uvicorn process briefly held `:8785` (`Errno 10048`) before recycling cleanly into `task-1882`.
- Sustain: Grepping `%STAR_CITIZEN_ROOT%\LIVE\Game.log` before writing regexes revealed both `SC_Frontend` `cause=30010` menu disconnects and the 5-line comms channel toast burst (`WingmanBeta has joined the channel 'RSI Perseus : PilotAlpha'`), preventing noisy false alarms in live play.
- Improve approach: Check `manage_task` / port listeners before spawning a replacement uvicorn daemon.
- Improve tools: No external tool blockers.
- Highest-risk evidenced weakness: None remaining (`No evidenced risk delta`).
```

---

## Task History

```text
Task: Ultimate Star Citizen Co-Pilot (/goal) — Real actionmaps.xml HOSAS/Keybind Importer, Expanded Cockpit Controls, Game.log Shard/Quantum/Death Forensics, Tactical Calculators & Logbook, and Multi-System (Stanton/Pyro/Nyx) 3D Route Holo-Deck
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Git HEAD: a1078e0 (20/20 pytest green, Vite production build green, uvicorn on 127.0.0.1:8785, Vite on localhost:5173).
- Live retail files verified read-only on disk:
  - `%STAR_CITIZEN_ROOT%\LIVE\Game.log` (SC Alpha 4.10.0 `pub-sc-alpha-4100-13165946`, shard `pub_use1b_13165946_160`, handle `PilotAlpha`, ship `RSI Galaxy`, `[QuantumTravel]` navigation traces).
  - `%STAR_CITIZEN_ROOT%\LIVE\user\client\0\Profiles\default\actionmaps.xml` (dual `VKBsim Gladiator NXT L/R`, custom `kb1_pgup` doors, `kb1_mouse4`/`kb1_mouse5` decoy/noise, and explicit `kb1_ ` keyboard unbinds).
- Rollback target: existing workspace files prior to Phase 1-5 edits; isolated SQLite temp DBs in pytest.

RECONCILE:
- Audited `keybinds.py`, `actions.py`, `simulator.py`, `models.py`, `gamelog.py`, `lobby.py`, `store.py`, `compiler.py`, `router.py`, `main.py`, `HoloDeck3D.tsx`, `App.tsx`, `SettingsModal.tsx`, `InspectorPanel.tsx`, and `types.ts`.
- `[REPRODUCED]` in `actionmaps.xml`: `<rebind input="kb1_ "/>` (trailing space) represents an explicitly unbound keyboard key in Star Citizen (while `js1_...`/`js2_...` holds the HOSAS bind), whereas `kb1_mouse4` binds Decoy Launch & Lean Left (creating a real conflict if `global_ptt_key="mouse4"`).
- `[REPRODUCED]` in `Game.log`: `<Join PU> ... shard[pub_use1b_13165946_160]` logs the real PU shard (distinct from `ShardId[local_shard]` in `SC_Frontend`), and `SquadStatePacket.shard_id` already exists on the encrypted wire schema (`lobby.py:75`) waiting to be populated.
- Capability-map delta: Added `StarCitizenActionMapsProfile` + PTT conflict detector, 12 new flight/power/countermeasure/mining cockpit actions (22 total), `telemetry/tactical.py` (Stanton/Pyro/Nyx Quantum Route + Jump Gate planner, Mining Crack calculator, 28-hull Combat Threat advisor), SQLite `pilot_logbook` ledger, `Game.log` shard/quantum/corpse forensics, and Multi-System (`Stanton`/`Pyro`/`Nyx`) 3D Holo-Deck with live Quantum Route beams & Corpse Recovery markers.
- Standing-hazard sweep: 100% EAC-safe read-only XML/log access + foreground-PID-gated `SendInput`; zero memory reads, zero unapproved network/spend/git mutations.

IMPLEMENT:
- Created `backend/app/telemetry/tactical.py`.
- Updated `backend/app/telemetry/keybinds.py`, `actions.py`, `simulator.py`, `models.py`, `gamelog.py`, `backend/app/rag/store.py`, `compiler.py`, `backend/app/llm/router.py`, `backend/app/main.py`, `frontend/src/types.ts`, `frontend/src/styles.css`, `frontend/src/components/HoloDeck3D.tsx`, `frontend/src/App.tsx`, `frontend/src/components/SettingsModal.tsx`, `frontend/src/components/InspectorPanel.tsx`, `docs/STAR_CITIZEN_AND_AETHER_API.md`, and `backend/tests/test_rag_and_actions.py`.
- Post-lock contract changes: None.

VALIDATE:
- Unit & Negative Gate (`pytest`): `cd backend; .venv\Scripts\python.exe -m pytest -v` -> exit `0` (`23 passed in 5.14s`, 2026-11-25T04:33-05:00). Covers custom `kb1_pgup` / `kb1_mouse4` XML overrides, negative `kb1_ ` explicit-unbind rejection, `mouse4` PTT conflict detection, 12 new cockpit actions, PU shard vs `local_shard` filtering + corpse beacon parsing, S1 vs S3 cross-system Pyro fuel math, solo Prospector vs MOLE rock fracture math, combat hull matchups, and SQLite `pilot_logbook` net aUEC ledger.
- Frontend Static & Bundle Gate: `cd frontend; npm run build` (`tsc -b && vite build`) -> exit `0` (`built in 3.42s`, 0 TypeScript errors).
- Live Runtime & Real Retail Data Gate (`http://127.0.0.1:8785`):
  - `GET /api/keybinds/profile` -> auto-imported `%STAR_CITIZEN_ROOT%\LIVE\user\client\0\Profiles\default\actionmaps.xml`: `devices=["VKBsim Gladiator NXT L", "VKBsim Gladiator NXT R"]`, `custom=3`, `unbound=1`, `ptt_conflicts=["player.leanleft", "spaceship_defensive.v_weapon_countermeasure_decoy_launch"]`.
  - `GET /api/gamelog/status` -> auto-extracted `handle=PilotAlpha`, `shard=pub_use1b_13165946_160 (US-East · Shard 160)`, `build=pub-sc-alpha-4100-13165946`, `ship=RSI Galaxy`.
  - Live `/api/chat`: `"Full power to shields and launch a decoy!"` -> `CONFIRMED`; `"Plot a quantum route from Orison to Bloom in Pyro."` -> `98.0 Gm, ETA 10m 11s, INSUFFICIENT QUANTUM FUEL (64% vs 96% required)` + `ui_command=plot_route:Pyro`; `"Can my Prospector crack a 9200 mass Quantanium rock with 42 percent resistance?"` -> `15,862 effective mass, Sabir (-50% Res) + Helix I + Surge, 48.9 SCU (~1,359,420 aUEC)`.
- Rendered WebGL Browser UI Gate (`http://localhost:5173/`): Host-verified via `BROWSER_HOST_FACTS` screenshot `final_step_191.png` — 0 JS/WebGL errors, pure uncluttered Core Stage when Quantanium timer is inactive, all 5 cards in `Tactical & Log` rendered with live VKB sticks & PTT conflict warning, 1-click `Plot on 3D Holo-Map` auto-switched to `Pyro` (`PYRO M-TYPE FLARE DWARF`, `STANTON GATEWAY` purple wormhole ring, `MONOX`, `PYRO I`, `PYRO V` + 6 moons, `BLOOM`, golden curved Quantum Route arc + `QUANTUM ROUTE · VIA JUMP GATE` card + top-right `QUANTANIUM 14:43 (32 SCU)` pill), and `Nyx` system verified clean.

REVIEW:
- Real `actionmaps.xml` auto-importer + 22 Star Citizen cockpit actions -> done (evidenced in `keybinds.py`, `actions.py`, live VKB profile readout & pytest).
- Deep `Game.log` PU shard matcher, Quantum state & Corpse Recovery marker -> done (evidenced in `gamelog.py`, `main.py`, and live `US-East · Shard 160` readout).
- Tactical calculators (Quantum Route + Jump Gate fuel planner, Mining Crack calculator, 28-hull Combat Threat advisor) & persistent SQLite `pilot_logbook` -> done (evidenced in `tactical.py`, `store.py`, `router.py`, live `/api/chat` & pytest).
- Multi-System (`Stanton` | `Pyro` | `Nyx`) 3D Holo-Deck + Quantum Route Vector + Corpse Beacon + `Tactical & Log` UI + conditional Quantanium HUD pill -> done (evidenced in `HoloDeck3D.tsx`, `InspectorPanel.tsx`, and host-verified `final_step_191.png`).

CLOSE:
- Remaining notes: All test timers reset cleanly; workspace changes left uncommitted per Git authorization policy.
- Suggested commit title: `feat(copilot): multi-system Pyro/Nyx 3D route holodeck, real actionmaps HOSAS importer, tactical calculators & Game.log shard/corpse forensics`

AAR:
- Triggers: (1) Live `Game.log` check caught `<Join PU> shard[pub_use1b_13165946_160]` occurring past the initial `96 KB` header window -> expanded header scan to `1.5 MB` + fast `shard[` fallback scan (`gamelog.py:213`). (2) Browser inspection at `1016px` spotted a horizontal scrollbar on the 7-tab Settings header -> widened `.modal-panel` to `850px` and hid `.tabs` scrollbar (`styles.css:759`).
- Sustain: Inspecting the user's actual `actionmaps.xml` and `Game.log` before writing code caught two critical real-world dual-VKB HOSAS behaviors (`kb1_ ` explicit keyboard unbinds and `mouse4` decoy/PTT collision) that synthetic assumptions would have missed completely.
- Improve approach: When bootstrapping session state from large game logs (`5–50 MB`), always scan past initial engine/menu trace spam for matchmaking lines like `<Join PU>`.
- Improve tools: No external tool blockers.
- Highest-risk evidenced weakness: Accidental PTT keypress firing in-game countermeasures (`kb1_mouse4` bound to `v_weapon_countermeasure_decoy_launch` in user's `actionmaps.xml`) -> mitigated with deterministic `detect_ptt_conflicts()` surfaced prominently in `Tactical & Log` and `/api/keybinds/profile`.
```

---

## Task History

```text
Task: OpenRouter Full Catalog Multi-Tagger + OAuth PKCE/Key Auth, Honest ElevenLabs Guided Auth/Quota Verify & System-Enforced Model-Switch Confirmation Gate
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Prior v0.4.0 milestone VERIFIED (19/19 pytest green, Vite build green, uvicorn on 127.0.0.1:8785, Vite on localhost:5173).
- External API truth verified: ElevenLabs has NO public third-party OAuth2 user authorize endpoint (strictly `xi-api-key` or Player2's OAuth-backed proxy); OpenRouter provides BOTH `sk-or-v1-...` API keys AND public OAuth 2.0 PKCE (`https://openrouter.ai/auth` -> `POST /api/v1/auth/keys`) + full unauthenticated model catalog at `GET https://openrouter.ai/api/v1/models`.

RECONCILE:
- Closed `_execute_control_settings` direct model-write path (`router.py:1521`) so LLM has ZERO unconfirmed way to mutate `openrouter_model`, `player2_model`, or `llm_provider`.
- Extended `ActionExecutor` (`actions.py:80-134, 208-238`) with `queue_model_switch_confirmation` + deterministic Python confirmation/rejection handler in `main.py`.
- Capability-map delta: Added 472-model live OpenRouter catalog retriever + 13-tag deterministic classifier (`catalog.py`), OpenRouter OAuth 2.0 PKCE S256 login, ElevenLabs `/v1/user/subscription` verifier, and hard Python System Confirmation Gate for all model switches.

IMPLEMENT:
- Created `backend/app/llm/catalog.py`.
- Updated `backend/app/telemetry/actions.py`, `backend/app/voice/tts.py`, `backend/app/rag/compiler.py`, `backend/app/llm/router.py`, `backend/app/main.py`, `frontend/src/types.ts`, `frontend/src/App.tsx`, `frontend/src/components/InspectorPanel.tsx`, and `backend/tests/test_rag_and_actions.py`.

VALIDATE:
- Unit & Negative Gate (`pytest`): `20 passed in 5.70s` — proves `propose_model_switch` and `control_settings(openrouter_model=...)` both return `PENDING_CONFIRMATION` without mutating `config.openrouter_model`, `approve=False` rejects cleanly without mutation, and `approve=True` commits the switch.
- Frontend Build: `tsc -b && vite build` exited `0` (`built in 3.51s`).
- Live Runtime (`127.0.0.1:8785`): Retrieved & tagged `472` live OpenRouter models (`181` tagged `ultra-fast`); verified live PKCE S256 URL; verified live chat `PENDING_CONFIRMATION` -> `Abort` (`REJECTED`) -> `Confirm` (`CONFIRMED`).
- Rendered Browser UI (`http://localhost:5173/`): Host-verified via `final_step_179.png` — 0 console/UI errors, 472-model tagged Config browser + PKCE/ElevenLabs panels verified, and top-center `Confirm Switch Model -> Qwen: Qwen3.7 Flash?` confirmation gate pill rendered live.

REVIEW:
- Honest ElevenLabs OAuth reality check + best available auth flows -> done (Player2 OAuth proxy + 1-click ElevenLabs scoped key launcher + DPAPI + live quota check, plus real 1-click OpenRouter OAuth 2.0 PKCE + API key).
- Retrieve ALL OpenRouter models + categorize/tag by strengths -> done (`472` live models stamped across 13 capability/speed/cost tags).
- Hard system-enforced confirmation before any LLM model change -> done (enforced deterministically in Python `ActionExecutor`, zero LLM bypass paths).

CLOSE:
- Suggested commit title: `feat(llm): 472-model tagged OpenRouter catalog, OAuth PKCE & hard Python model-switch confirmation gate`

AAR:
- Triggers: Alphabetical tie on equal tag scores initially ranked obscure `aion-labs` above major low-cost Flash models -> added vendor/cost tie-breaker in `catalog.py:343`.
- Sustain: Checking `_execute_control_settings` before running tests caught the sneaky backdoor where an LLM could have bypassed `propose_model_switch` via `control_settings`.
- Improve approach: Always audit all existing writer functions on `AetherConfig` whenever gating a field behind human confirmation.
- Improve tools: No external tool blockers.
- Highest-risk evidenced weakness: Choosing a non-`tool-calling` OpenRouter model disables AETHER's voice actions -> mitigated by scoring `+9.0` for `supports_tools=True` and speaking an explicit heads-up warning in the confirmation prompt whenever a non-tool model is requested.
```

---

## Task History

```text
Task: Security Hardening, Persistent Birth Persona + TARS Sliders, Anti-Hallucination Lie Detector, Live Game.log/Keybinds/Timers/UEX, and Soft Dissolved Atomic Orb Variants
Lane: FULL | Status: SPECIFIED -> VERIFIED

BASELINE:
- Base git rev: a1078e0 on main (pre-existing uncommitted Codex/Clock/Icon-Dock milestone changes preserved intact).
- Baseline tests: 16/16 pytest passing; frontend Vite build passing.
- Live Game.log verified at `%STAR_CITIZEN_ROOT%\LIVE\Game.log` (`PilotAlpha`, `RSI Galaxy`, `Orison (Crusader)`).

RECONCILE:
- Searched & audited `main.py`, `config.py`, `lobby.py`, `sanitizer.py`, `spotify.py`, `router.py`, `compiler.py`, `JarvisCore3D.tsx`, `App.tsx`, `InspectorPanel.tsx`, and live `%STAR_CITIZEN_ROOT%\LIVE\Game.log`.
- Reproduced 3D yelling clip (`1.42 + 0.79 = 2.21 > 1.669` frustum half-height at `z=4.35`), epistemic guessing on unknown `favorite_ship`, sycophancy on `"Idris"` lie, and 6 concrete security findings.
- Capability-map delta: Added `security.py` (DPAPI + CSRF/SSRF + spend rate limiter), `rag/lie_detector.py`, `telemetry/gamelog.py`, `telemetry/keybinds.py`, `telemetry/timers.py`, `integrations/uex.py`, TARS `0-100%` sliders + birth soul lock, and 4 soft WebGL orb variants.
- Standing-hazard sweep: Clean after hardening — spend (`45/min` rate limiter), network (`is_loopback_endpoint` + `ws://`/`wss://` validator), credentials (Windows DPAPI `dpapi:` encryption on disk), deletion (SQLite `BEFORE DELETE`/`UPDATE` abort triggers on Codex), permissions (opt-in foreground PID gate on `SendInput`).

IMPLEMENT:
- Created `backend/app/security.py`, `backend/app/rag/lie_detector.py`, `backend/app/telemetry/gamelog.py`, `backend/app/telemetry/keybinds.py`, `backend/app/telemetry/timers.py`, `backend/app/integrations/uex.py`.
- Updated `config.py`, `lobby.py`, `sanitizer.py`, `spotify.py`, `store.py`, `compiler.py`, `router.py`, `main.py`, `JarvisCore3D.tsx`, `App.tsx`, `InspectorPanel.tsx`, `styles.css`, `types.ts`, `docs/STAR_CITIZEN_AND_AETHER_API.md`, and `backend/tests/test_rag_and_actions.py`.
- Post-lock contract changes: None (disabled `tools` during `lie_detected` turns inside locked scope to prevent dramatic tool misfires).

VALIDATE:
- Unit & Security (`pytest`): `cd backend; .venv\Scripts\python.exe -m pytest -v` -> exit 0 (`19 passed in 3.84s`, 2026-11-25T03:36-05:00). Covers DPAPI roundtrip, 403 CSRF block, 400 SSRF block, 30s + nonce lobby replay rejection, `<tag>` stripping, Spotify URI validation, birth soul lock, TARS sliders, epistemic guard, live vessel/location lie detector, real `Game.log` parsing, Quantanium/refinery timers, and UEX route math.
- Frontend Static & Bundle: `cd frontend; npm run build` (`tsc -b && vite build`) -> exit 0 (`built in 4.03s`).
- Live Runtime & Negative Checks (`127.0.0.1:8785`):
  - `GET /api/gamelog/status` -> auto-detected `%STAR_CITIZEN_ROOT%\LIVE\Game.log` (`PilotAlpha`, `RSI Galaxy`, `Orison (Crusader)`).
  - `POST /api/calibrate` -> locked birth soul `Stoic Anvil Tactical Sentinel` (`seed_locked=True`), persisted across uvicorn restart.
  - `POST /api/chat` (`"What is my favorite ship?"`) -> `"You haven't told me your favorite ship yet. What is it?"` (zero hallucination).
  - `POST /api/chat` (`"No, I am flying an Idris right now."`) -> `FOCUSED: "Your sensors say otherwise, Commander—this is the UEES Aetherion (Zeus Mk II ES), not an Idris. Stop pretending you've upgraded on a whim."` (`receipts=[]`).
  - `POST /api/chat` (`"Crank your humor up to 85 percent and sass to 80 percent."`) -> `CONFIRMED` single-turn slider update.
  - `POST /api/chat` (`"What is the best cargo trade route for 128 SCU with 600000 aUEC?"`) -> live UEX + curated Beryl/Taranite profit readout.
  - Negative CSRF check (`Origin: https://evil.example`) -> `HTTP 403`.
- Rendered WebGL UI (`http://localhost:5173/`): Host-verified screenshot `final_step_167.png` — 0 console/WebGL errors, soft 5,600-particle `Dissolved Atomic Cloud` orb + cycling across all 4 variants via bottom-dock `Atom` icon, zero edge clipping while speaking `"Sensors confirm we're in the UEES Aetherion (Zeus Mk II ES), not an Idris. Stop the bluff."`, plus TARS 0-100% sliders and `Game.log` status verified in Settings.

REVIEW:
- Soft dissolved atomic orb + multiple variants + fix yelling edge cutoff -> done (evidenced in `JarvisCore3D.tsx` & `final_step_167.png`).
- Anti-hallucination & pushback on pilot lies -> done (evidenced in `lie_detector.py`, unit test, and live `Idris` test).
- Random persistent birth personality on calibration + TARS 0-100% overrides -> done (evidenced in `config.py`, `router.py`, `InspectorPanel.tsx`, and live restart check).
- All 6 security fixes (DPAPI, CORS/CSRF, SSRF, lobby replay + sanitization, XML sanitizer, Spotify URI, upload/rate limits) -> done (evidenced in `security.py`, `lobby.py`, `main.py`, and pytest).
- Recommended Star Citizen features (`Game.log` tailer, foreground `StarCitizen.exe` keybind bridge, global Mouse4 PTT, Quantanium 15m timer & refinery tracker, live UEX trade advisor) -> done (evidenced in live `PilotAlpha` `Game.log` readout & trade tests).

CLOSE:
- Remaining risks / notes: If hosting an encrypted squad lobby for friends over the internet (outside Tailscale/LAN), run a dedicated standalone `/ws/lobby` relay rather than port-forwarding `:8785` directly.
- Suggested commit title: `feat(v0.4): dissolved atomic orb variants, TARS soul & lie-catcher, live Game.log/keybinds/UEX & DPAPI/CSRF hardening`

AAR:
- Triggers: (1) Python 3.11 nested f-string quote `SyntaxError` in `timers.py`; (2) `refinery_jobs` 0.1-min clamp vs 0.0001-min test; (3) live verification caught `gpt-oss-120b` calling `self_destruct` on a `PILOT_LIE_DETECTED` turn when tools remained enabled.
- Sustain: Testing against the user's real `%STAR_CITIZEN_ROOT%\LIVE\Game.log` and running live multi-turn LLM checks exposed real model behavior (`self_destruct` drama) that unit mocks alone would never catch.
- Improve approach: Avoid nested quotes inside f-strings upfront for Python 3.11 compatibility; gate tool availability (`allow_tools=False`) whenever injecting confrontational epistemic/lie alerts.
- Improve tools: Added deterministic `parse_raw_lines_for_test` on `StarCitizenGameLogWatcher` for fast offline regression testing.
- Highest-risk evidenced weakness: Unconstrained tool access during high-sass/high-alert prompt overrides -> fixed immediately by disabling `tools` when `lie_detected` or `flipflop_detected` is active (`router.py:752,1196`).
```
