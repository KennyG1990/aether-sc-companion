# Star Citizen Telemetry API & AETHER Companion API Reference

> **Canonical Reference Document** — Formatted for human inspection inside **AETHER Settings -> API Docs** AND automatically chunked into AETHER's SQLite Auto-RAG (`domain="api_canon"`, `truth_class="lore_canon"`) so you can ask AETHER directly about any endpoint, gRPC service, or exposed function.

---

## 1. Star Citizen 5.0 Native Local gRPC Telemetry API (`127.0.0.1:2942`)

Cloud Imperium Games (CIG) embeds an official local gRPC server directly inside `StarCitizen.exe` (verified against `5.0.205.33738`, 100% EAC-clean, zero memory reading, zero screen scraping).

- **Host / Port:** `127.0.0.1:2942` (loopback HTTP/2 cleartext `h2c`, unencrypted local socket)
- **Proto Package & Service:** `sc.game.telemetry.v1.GameTelemetryService` (`sc/game/telemetry/v1/api.proto`, `sc/game/telemetry/v1/types.proto`)
- **Authentication (New in 5.0):** Every gRPC call must include metadata header `authorization: Bearer <passphrase>` (case-sensitive `"Bearer "`, up to 128 printable ASCII chars with no leading/trailing spaces). Missing or mismatched passphrases return gRPC `UNAUTHENTICATED` (`16`) and are rate-limited (`1s` retry delay). Regenerating the passphrase disconnects active streams cleanly.
- **How to Enable & Configure:**
  - **In-Game (5.0 Public+):** Open *Options -> Comms, FOIP, VR & Head Tracking*, enable **Game Telemetry**, copy the **Game Telemetry Passphrase**, and paste it into **AETHER Settings -> Config** (stored encrypted via Windows DPAPI, never exposed in plaintext).
  - **CVar / Env Helpers:** `server.game.telemetry.enabled`, `server.game.telemetry.passphrase`, `server.game.telemetry.stream.interval.ms`, `server.game.telemetry.trigger.actions.enabled`, `grpc.client.server.enabled`, or `GRPC_CLIENT_SERVER_ENABLED=true`.
- **Schema Verification:** Embedded `FileDescriptorProto` descriptors are automatically scanned read-only by AETHER's `api_watcher.rs` (`GET /api/cig-api/proto`).

### Exposed Star Citizen 5.0 gRPC Functions (RPCs)

| RPC Function | Request / Response | Purpose & Data Exposed |
| --- | --- | --- |
| `TelemetryStream` | `TelemetryStreamRequest` -> `stream TelemetryStreamResponse` | Real-time telemetry stream containing: `FrameHeader` (`sequence`, `game_time_unix_ms`); `VehicleFrame` (`VehicleState`: `name`, `class_name`, `manufacturer`, `type`, `lights_enabled`, `doors`, `annunciators`, `flight`, `VehiclePowerState` 9-subsystem flags, `VehicleShields` `level` + per-face `faces[]`, live hull `health`, `VehicleMasterModeState` `NAVIGATION`/`SCM`/`STEALTH`, `VehicleQuantumTravel` state/`spool_ratio`/`calibration_ratio`/`destination`/`eta_seconds`/`remaining_distance_m`); `WeaponsFrame` (preset index/name, `WeaponState[]`, decoy/noise countermeasures); `EventsFrame`; `ActorFrame` (vitals, gravity/pressure/intoxication, `operator_mode`, `ActorLocation` hierarchy/`jurisdiction`/`armistice_zone`, `ActorContract` tracked contract/objective progress, `crime_stat`, `player_name`, `ActorEnvironment` external temp/radiation/breathable atmo); `TurretFrame`; and `GameFrame` (`state`, `menu_open`, `game_mode`, FPS, server FPS, network ping/loss, `shard_id`/`shard_name`). |
| `ListTriggerableActions` | `ListTriggerableActionsRequest` -> `ListTriggerableActionsResponse` | Queries the dynamic list of non-combat actions currently permitted in the player's context (`repeated TriggerableAction`: `action_name`, `category`, `holdable`). |
| `TriggerGameAction` | `TriggerGameActionRequest { action_name, optional hold_ms }` -> `TriggerGameActionResponse { status, message }` | Executes permitted cockpit and character actions natively inside `StarCitizen.exe`, returning `TriggerGameActionStatus` (`OK=1`, `UNKNOWN_ACTION=2`, `MAP_INACTIVE=3`, `RATE_LIMITED=4`, `FAILED=5`, `HOLD_NOT_ALLOWED=6`, `FILTERED=7`). AETHER routes safe actions through `TriggerGameAction` when connected and falls back cleanly to foreground `actionmaps.xml` `SendInput`. |

### CIG Anti-ESP Boundaries
- Star Citizen's local gRPC API **never** exposes raw 3D coordinates of *other* players or hostile ships (anti-ESP protection).
- Cooperative friend tracking in AETHER solves this cleanly via consenting teammates running AETHER's **AES-256-GCM Encrypted Squad Lobbies** (sharing only their own verified game state).

---

## 2. AETHER Local Backend REST & WebSocket API (`http://127.0.0.1:8785`)

Powered in **v0.4.0** by the native Rust runtime (`engine: "rust-axum"`, `rust-embed` SPA bundle, `tao` + `wry` WebView2 desktop shell, and raw Win32 HID VKB/HOSAS listener). All endpoints run locally on `127.0.0.1:8785` (proxied in dev by Vite at `http://localhost:5173/api` and `/ws`).

### 2.1 Health, Config & StarCitizen.exe Game Link

| Method & Route | Exposed Function & Behavior |
| --- | --- |
| `GET /api/health` | Returns backend version, active AI/pilot names, LLM/TTS providers, Player2 60s heartbeat state, gRPC status, memory count, and fleet count. |
| `GET /api/config` | Returns current non-secret configuration, `game_link` (Red/Yellow/Green `StarCitizen.exe` + `127.0.0.1:2942` status), `spotify_status`, `player2_status`, `persona`, and active `mood`. |
| `POST /api/config` | Saves local settings (`llm_provider`, `player2_model`, `openrouter_model`, `tts_provider`, `elevenlabs_voice_id`, `elevenlabs_model_id`, `telemetry_mode`, `star_citizen_exe_path`, `wake_word_enabled`, API keys) to gitignored `backend/data/aether_settings.json`. |
| `GET /api/game-link` | Polls Win32 `CreateToolhelp32Snapshot` for `StarCitizen.exe`, checks `GRPC_CLIENT_SERVER_ENABLED`, probes `127.0.0.1:2942`, and returns `state: "red" \| "yellow" \| "green"`. |
| `POST /api/game-link/test` | Previews `red` / `yellow` / `green` beacon transitions or returns to `auto` live `.exe` detection. |
| `GET /api/docs/reference` | Returns this formatted Star Citizen Telemetry & AETHER API Reference document (markdown + structured sections) for UI inspection. |

### 2.2 Conversational AI, Streaming & Mood

| Method & Route | Exposed Function & Behavior |
| --- | --- |
| `POST /api/chat/stream` | **Primary real-time SSE chat endpoint.** Compiles compact SPEC-416 v2 / SPEC-912 prompt with Living Personality + local RAG, executes tool calls in a single turn (`spoken_reply`), streams live `token` events, flushes `sentence` events for parallel ElevenLabs TTS, broadcasts instant `ui_command` packets, and returns final `done` metadata. |
| `POST /api/chat` | Non-streaming JSON equivalent of `/api/chat/stream` (used by automated test harness & scripts). |
| `POST /api/mood` | Updates AETHER's live orb emotional mood (`CALM`, `HAPPY`, `PLAYFUL`, `CURIOUS`, `FOCUSED`, `ALERT`, `SOLEMN`, `CALIBRATING`) and broadcasts `mood_update` to UI clients. |
| `POST /api/calibrate` | Runs the 5-step live hardware & systems Startup Calibration (Player2 Heartbeat/MCP -> ElevenLabs -> SQLite RAG -> Ship Telemetry -> Spoken LLM readiness report). |

### 2.3 Voice (ElevenLabs TTS & Player2 Whisper STT) & Player2 Compliance

| Method & Route | Exposed Function & Behavior |
| --- | --- |
| `GET /api/player2/status` | Probes Player2 Local API (`127.0.0.1:4315`), 60s heartbeat count, Joules balance, Patron tier, voice count, and local MCP (`127.0.0.1:9847/mcp`). |
| `POST /api/player2/heartbeat` | Manually triggers an official Player2 heartbeat (`GET /v1/health` with `player2-game-key: 01a21115-8912-7b68-a847-f7b8e80a6afc`). Also runs automatically every 60s. |
| `GET /api/llm/models` | Lists available LLM models from live Player2 catalog (`/v1/catalog/models?kind=llm`) or OpenRouter catalog. |
| `GET /api/tts/voices` | Lists live voices from either your **Own ElevenLabs Account** (`api.elevenlabs.io/v1/voices`) or **Player2 ElevenLabs Proxy** (106+ voices). |
| `POST /api/tts/speak` | Synthesizes spoken text into `audio/mpeg` MP3 bytes using the active ElevenLabs provider (`eleven_flash_v2_5` default) for Web Audio FFT orb visualization. |
| `POST /api/stt/transcribe` | Transcribes 16 kHz PCM WAV voice recordings via Player2 local Whisper (`/v1/stt/whisper/audio/transcriptions`). |
| `POST /api/stt/p2/start` & `POST /api/stt/p2/stop` | Starts/stops Player2 App's native OS microphone STT fallback with Star Citizen keyterms. |

### 2.4 Ship Actions, Safety Gate & Telemetry Streams

| Method & Route | Exposed Function & Behavior |
| --- | --- |
| `GET /api/actions` | Lists all triggerable ship actions (with `destructive` flags), recent Transition Authority SQLite receipts, and pending Safety Gate confirmations. |
| `POST /api/actions/execute` | Executes a validated ship action (`toggle_landing_gear`, `toggle_doors`, `toggle_lights`, `toggle_vtol`, `set_master_mode_scm`, `set_master_mode_nav`, `request_landing`, `spool_quantum`, `eject`, `self_destruct`). Prefers native Star Citizen 5.0 gRPC `TriggerGameAction` when connected and falls back cleanly to foreground `actionmaps.xml` `SendInput`. Destructive actions hold at the Safety Gate (`PENDING_CONFIRMATION`). |
| `GET /api/grpc/stream-status`, `GET /api/grpc/actions`, `POST /api/grpc/trigger` | **Star Citizen 5.0 gRPC Control:** Reports live 5.0 stream & `auth_status` (`AUTHENTICATED` / `UNAUTHENTICATED` / `OFFLINE`), queries live permitted actions via `ListTriggerableActions`, and fires individual `TriggerGameAction` calls with `hold_ms` support and Safety Gate checks. |
| `POST /api/actions/confirm` | Approves or aborts a pending Safety Gate confirmation token (`CONFIRMED` or `REJECTED`) and logs a prose receipt. |
| `POST /api/scenario` | Triggers simulator test scenarios (`incoming_missile`, `radar_lock`, `mining_scan`, `mining_overcharge`, `enemy_radar`, `incoming_call`, `ally_critical`, `combat_ambush`, `ally_distress`, `low_fuel`, `all_clear`). |
| `WS /ws/telemetry` | 17 Hz real-time WebSocket stream pushing `telemetry_frame` (ship vitals, shields, radar locks, incoming missiles, radar contacts, scanner/mining signatures, incoming comms calls, fleet allies, context-aware proactive alerts, `clock`, `game_link`, `heartbeat`), `proactive_followup`, `mood_update`, `ui_command`, and `calibration_progress`. |

### 2.5 Encrypted Private Squad Lobbies (`AES-256-GCM`, Pure Game State — Zero Chat)

| Method & Route | Exposed Function & Behavior |
| --- | --- |
| `GET /api/lobby/status` | Returns active encrypted lobby state, invite code (if active), peer count, sent/received/rejected packet counters, and connected peers. |
| `POST /api/lobby/create` | Generates a high-entropy invite code (`AETHER-XXXX-XXXX-XXXX`), derives a local `AES-256-GCM` key via `HKDF-SHA256`, and joins `/ws/lobby/{room_token}` as host. |
| `POST /api/lobby/join` | Joins a friend's encrypted squad lobby using their invite code + relay URL. Rejects invalid packets or unauthorized fields (`extra="forbid"`). |
| `POST /api/lobby/leave` | Disconnects from the squad lobby and wipes the local encryption key from memory. |
| `WS /ws/lobby/{room_token}` | Zero-knowledge relay hub: forwards opaque `AES-256-GCM` game-state ciphertexts between peers in the same room without ever seeing keys or plaintext. Shares **only** numeric/enum ship & vital states — zero chat, voice, or prompts. |
| `WS /ws/fleet` | Legacy local relay endpoint for `relay/aether_relay.py`. |

### 2.6 Auto-RAG Memory, Immutable Star Citizen Codex, Internal Clock & Spotify

| Method & Route | Exposed Function & Behavior |
| --- | --- |
| `GET /api/memories` & `POST /api/memories` | Lists/searches SQLite Hybrid BM25 + Vector RRF memories (`?q=...`, `?domain=...`) and security audit logs, or manually captures a prompt-injection-sanitized memory. |
| `GET /api/codex` | Searches (`?q=...`) or lists the pre-baked, SQLite trigger-locked immutable Star Citizen Codex (Stanton/Pyro/Nyx planets & moons, 65+ flyable ships, Mining ores/Quantanium/lasers/refineries, Radar RS signatures). Nobody can delete or modify Codex entries. |
| `GET /api/clock` & `POST /api/clock` | Reads or sets AETHER's own internal clock (`system`, `utc`, custom UTC offset, or `HH:MM`) plus lists time-stamped friend crisis incidents (`friend_incidents`). Strictly safeguarded — never alters Windows OS system time. |
| `POST /api/followup/test` | Logs a 1-hour-old buddy crisis incident and immediately broadcasts AETHER's autonomous time-aware check-in (`PROACTIVE_FOLLOWUP`). |
| `GET /api/persona`, `POST /api/persona` & `POST /api/persona/sliders` | Reads/updates persona profile, locked birth archetype, and live TARS-style `0–100%` sliders (`humor_pct`, `honesty_pct`, `sass_pct`, `skepticism_pct`, `verbosity_pct`, `loyalty_pct`, or `reroll_random`). |
| `GET /api/timers` & `POST /api/timers` | Starts/stops the 15-minute volatile Quantanium cargo countdown (`10m`, `5m`, `2m`, `60s` voice alerts) and tracks Star Citizen refinery jobs (`refinery_jobs`). |
| `GET /api/trade/routes` & `GET /api/gamelog/status` | Live UEX Corp 2.0 commodity/cargo trade route calculator + read-only `StarCitizen\LIVE\Game.log` live handle, PU shard (`pub_use1b_...`), ship, Quantum state, location/ATC, and black-box corpse marker status. |
| `GET /api/economy/status`, `POST /api/economy/sync`, `GET /api/economy/prices`, `POST /api/economy/observe`, `GET/POST /api/economy/plan` | **v0.7.0 Local Economy Price Database & Voice-First Trade Planner:** Caches per-terminal UEX Corp 2.0 buy/sell prices (`economy_prices`) + terminal metadata (`economy_terminals`) with exact update timestamps in SQLite; layers pilot-observed price overrides & transactions (`economy_observations`) without ever overwriting them on UEX re-syncs; and builds/tracks persistent multi-leg cargo plans (`trade_plans`) with realistic turnaround + QT travel `aUEC/hr` estimates. |
| `GET /api/keybinds/profile` | Auto-imports Star Citizen's `user\client\0\Profiles\default\actionmaps.xml` (read-only), enumerating connected HOSAS sticks, custom `kb1_` scan-code/XButton rebinds, explicit `kb1_ ` keyboard unbinds, and Global PTT key conflicts. |
| `GET /api/tactical/route`, `POST /api/tactical/mining`, `GET /api/tactical/combat` | Multi-system Stanton/Pyro/Nyx Quantum Route + Jump Point fuel planner (`plot_on_holo=true` draws 3D route vector), Mining Rock Fracture & Sabir/Helix/MOLE payout calculator, and 28-hull Combat Threat & Blindspot matchup advisor. |
| `GET /api/logbook` & `POST /api/logbook` | Persistent SQLite pilot career & session ledger (`pilot_logbook`) tracking cargo buys/sells, bounties, contracts, deaths, SCU moved, and net aUEC balance. |
| `GET /api/kos`, `POST /api/kos`, `POST /api/kos/remove` | Persistent SQLite KOS (Kill-on-Sight) & Grudge Dossier + live `Game.log` `aboard_crew` boarding radar; auto-alerts on stowaways or kill-feed sightings and syncs KOS threat handles across Encrypted Squad Lobbies. |
| `GET /api/fixer` & `POST /api/fixer` | AI Fixer Procedural Sandbox Operations (`smuggling`, `combat_patrol`, `dead_reckoning`, `industrial_heist`, `pyro_gauntlet`) when CIG missions break — auto-advances stages via `Game.log` arrival and plots vectors on the 3D Holo-Map! |
| `POST /api/crew/split`, `GET /api/macros`, `POST /api/macros/execute`, `POST /api/klescher/calc`, `POST /api/timers/asop`, `POST /api/radio/next` | Multi-crew Mo.Trader (`0.5%` tax) payout splitter (reimbursing upfront capital first), 5 chained safe cockpit macros (`red_alert`, `evade_torpedo`, `prepare_dustoff`, `landing_configuration`, `mining_rig_hot`), Klescher Aberdeen merit calculator, ASOP ship claim countdowns, and Quantum Bridge trivia/lore radio. |
| `GET /api/launcher/preflight`, `POST /api/launcher/ping-llm`, `POST /api/launcher/browse-folder`, `POST /api/launcher/validate-install-dir`, `POST /api/launcher/install`, `POST /api/launcher/open-folder`, `POST /api/launcher/enable-grpc-env` | Desktop `.exe` Guided Launcher & Self-Installer endpoints: pre-flight environment/vault/install snapshot, live timed (`ms`) AI Provider Ping (`player2`, `openrouter`, `demo`), native Windows Folder Browser dialog, user-selectable directory installer (with optional portable `<install_dir>\data` vault, Desktop/Start Menu `.lnk` shortcuts, `Uninstall-AETHER.cmd`, and HKCU Installed Apps registration), Explorer folder opener, and 1-click HKCU `GRPC_CLIENT_SERVER_ENABLED=true` setup. |
| `GET /api/llm/models`, `GET /api/llm/openrouter/status`, `GET /api/llm/openrouter/auth/start` | Retrieves & stamps all 470+ live OpenRouter models across 13 capability/speed/cost tags and provides 1-click OpenRouter OAuth 2.0 PKCE (`S256`) login. |
| `POST /api/persona/interview/complete` | Synthesizes a calibrated persona profile + spoken greeting from the 5-question Person-to-AI Personality Interview. |
| `GET /api/spotify/status`, `GET /api/spotify/auth/start`, `GET /api/spotify/callback`, `POST /api/spotify/action`, `POST /api/spotify/disconnect` | Dual-mode Spotify Connector: strictly validated `spotify:` URI & virtual media keys + optional OAuth 2.0 PKCE Spotify Web API playback & volume control. |
| `GET /api/hosas/status`, `POST /api/hosas/listen`, `POST /api/hosas/bind` | Native Win32 Raw Input HID VKB / HOSAS flight-stick PTT engine (zero `OpenProcess` / zero EAC footprint): enumerates connected `HID\VID_*` flight sticks, enters one-shot capture mode to detect any physical stick button press, binds `vid_pid`/`button_index`/`device_name`, and broadcasts `hosas_ptt` (`pressed: true/false`) + `hosas_captured` WebSocket events. |
| `GET /api/overlay/status`, `POST /api/overlay/toggle` & `/?overlay=1` | Hardware-transparent, always-on-top, click-through (`WS_EX_LAYERED \| WS_EX_TRANSPARENT \| WS_EX_TOOLWINDOW \| WS_EX_NOACTIVATE`) Star Citizen HUD Overlay window inside `AETHER.exe` (also previewable in-browser at `/?overlay=1`), displaying live `SCM`/`NAV` telemetry, shield/fuel readouts, Quantanium countdown, and HOSAS PTT status. |
| `GET /api/shipyard/state`, `GET/POST /api/shipyard/hangar`, `GET /api/shipyard/components`, `POST /api/shipyard/swap`, `GET/POST /api/shipyard/cart`, `POST /api/shipyard/sync`, `GET /api/shipyard/capabilities` | **v0.6.0–v1.0.0 3D Ship Viewer, `scunpacked` Component Library & Carrier Fitment Engine:** Live concurrent sync of 11 component categories + UEX/Wiki vehicle specs into SQLite (`universe_vehicles`), Hangar Fleet Lifecycle, exact hardpoint compatibility, and multi-bay ship-in-ship / vehicle-in-ship fitment (`Carrack`, `Liberator`, `Idris`, `Polaris`, `C2/M2/A2`, `Odyssey`, `Galaxy`, `Ironclad`, `Kraken`, `Starlancer TAC`, `Constellation`, etc.) + medical bed & carrier traits. |
| `GET /api/party/status`, `POST /api/party/create`, `POST /api/party/join`, `POST /api/party/leave`, `POST /api/party/friends`, `POST /api/party/invite`, `POST /api/party/invites/respond` | **Zero-Signup In-App Party & Friend Code Map Sync:** Generates a persistent unique Friend Code (`FRIEND-XXXX-XXXX-XXXX`) stored in SQLite (`party_friends`) with zero third-party signups required. Shares live `Game.log` planet/moon/station positions + optional shard/corpse state E2E-encrypted (`AES-256-GCM` / `HKDF-SHA256`) over MQTT-WS (`internet_free`) or UDP P2P mesh directly onto the 3D Holo-Deck StarMap with 1-click wingman invites and HUD accept/decline toast pills. |
| `GET /api/power/status`, `POST /api/power/control` | **Full Ship Power Distribution MFD & SC 4.x Keybinds:** Live reactor output throttle, Weapons/Thrusters/Shields pip & percentage allocation, presets (`BALANCED`, `WEAPONS`, `THRUSTERS`, `SHIELDS`, `STEALTH`, `ALL_ON`, `COLD_DARK`), subsystem power toggles, and directional shield bias via `actionmaps.xml` foreground `SendInput` (`spaceship_power` / `spaceship_defensive`) + gRPC annunciators. |
| `GET /api/universe/locations`, `POST /api/universe/sync` | **Star Citizen Universe Location Atlas:** Scrubs & caches all Star Citizen systems, planets, moons, LEO stations (`Everus Harbor`, `Baijini Point`, `Port Tressler`, `Seraphim Station`, `Grim HEX`), Lagrange stations (`HUR-L1..L5`, `CRU-L1..L5`, `ARC-L1..L5`, `MIC-L1..L5`), cities, distribution centers, outposts, jump gateways, and POIs from UEX 2.0 spatial APIs into SQLite (`universe_locations`) with phonetic/fuzzy STT resolution (`"Herston"` -> `Hurston`, `"Everest Harbor"` -> `Everus Harbor`) and 3D Holo-Deck POI focus & dossier cards. |
| `POST /api/llm/jev/test` | **Parallel OpenRouter `Jev` (`typesafe/jev-1.14`) Decision Router:** Runs OpenRouter's fast `POST /api/alpha/decisions` structured System-1 intent classifier in parallel alongside Player2 (or OpenRouter) to prevent tool routing drift between locations, ship capabilities/fitment, loadouts, power, party, industrial, and trade turns. |

---

## 3. AETHER Autonomous LLM Tool Functions (Voice-Executable)

These are the exact functions exposed directly to AETHER's LLM brain during conversation:

1. **`trigger_game_action(action_id, spoken_reply)`** — Executes 22 validated Star Citizen cockpit actions (`toggle_landing_gear`, `toggle_doors`, `toggle_lights`, `toggle_vtol`, `set_master_mode_scm`, `set_master_mode_nav`, `request_landing`, `spool_quantum`, `toggle_cruise_control`, `power_focus_shields`, `power_focus_weapons`, `power_focus_thrusters`, `power_reset_focus`, `launch_decoy`, `launch_noise`, `equalize_shields`, `target_nearest_hostile`, `cycle_gimbal_mode`, `toggle_mining_mode`, `radar_ping`, plus Safety-Gated `eject` & `self_destruct`), resolving custom `actionmaps.xml` keybinds when foreground `StarCitizen.exe` dispatch is enabled.
2. **`save_memory(content, domain, spoken_reply)`** — Saves durable memories into SQLite. Using `domain="personality"` injects traits/rules directly into AETHER's core Living Personality prompt on every turn.
3. **`set_personality_sliders(humor_pct, honesty_pct, sass_pct, skepticism_pct, verbosity_pct, loyalty_pct, reroll_random, spoken_reply)`** — TARS-style live `0–100%` personality parameter tuning (*"Knock humor down to 60%"*, *"Crank honesty to 100%"*) or explicit random personality reroll.
4. **`manage_timers(action, scu, station, ore_name, method, duration_minutes, spoken_reply)`** — Starts/stops the 15-minute Quantanium volatility countdown or logs/lists Star Citizen refinery orders.
5. **`query_trade_routes(cargo_scu, budget_auec, commodity_filter, include_high_risk)`** — Calculates top Star Citizen cargo trade runs using live UEX Corp 2.0 commodity prices + curated 4.x trade margins.
6. **`propose_model_switch(query, desired_tags, provider, reason)`** — Searches the 470+ model tagged OpenRouter / Player2 catalog and queues a **system-enforced** `PENDING_CONFIRMATION` gate (never switches models without explicit human approval).
7. **`plan_quantum_route(origin, destination, drive_size)`** — Plots Stanton/Pyro/Nyx Quantum routes across Jump Point Gateways, checks Quantum Fuel sufficiency, and automatically projects the animated 3D Quantum Route Vector onto the Holographic Map.
8. **`analyze_mining_rock(ore_name, mass, resistance_pct, instability, composition_pct, ship_type)`** — Evaluates Star Citizen rock fracture physics (`1 / (1 - R)`), Sabir gadget / Helix I / ARGO MOLE crack thresholds, and refined SCU aUEC payout.
9. **`analyze_combat_threat(enemy_ship)`** — Delivers a tactical combat matchup callout (shields, blindspots, turn-fight vs decoupled kite, and decoy/noise discipline) against 28 Star Citizen hulls.
10. **`manage_pilot_logbook(action, category, summary, auec_delta, scu, location)`** — Logs or summarizes persistent pilot career & session aUEC earnings, cargo hauls, bounties, and deaths.
11. **`change_voice(query, tts_provider, spoken_reply)`** — Searches live ElevenLabs / Player2 voices (accent, gender, name, or `choose_for_myself`) and switches voices on the fly.
12. **`control_hologram(action, target, steps, view_mode, spoken_reply)`** — Controls the Multi-System (`Stanton`, `Pyro`, `Nyx`) 3D Holographic Map: switches star systems (`switch_system`), snaps to corpse recovery markers (`focus_corpse`), focuses own grid (`focus_self`), allies (`focus_ally`), or planets/moons/gateways (`focus_planet`), and zooms smoothly.
13. **`control_settings(ui_action, tab, updates, spoken_reply)`** — Opens/closes Settings tabs (`config`, `persona`, `tactical`, `systems`, `rag`, `receipts`, `api`), switches 3D `orb_style`, and writes safe settings (`BLOCKED_SAFEGUARD` protects all keys, URLs, and `StarCitizen.exe`; model switches are routed through `PENDING_CONFIRMATION`).
14. **`spotify_control(command, query, media_type, volume_pct, spoken_reply)`** — Launches Spotify and plays songs/artists/playlists or controls pause, resume, next, previous, volume, and now playing.
15. **`set_clock(mode, utc_offset_hours, set_time_hhmm, target_windows_os, spoken_reply)`** — Configures AETHER's own internal clock (`system`, `utc`, UTC offset, or `HH:MM`). **OS Safeguard (`BLOCKED_SAFEGUARD`):** refuses any attempt to alter the user's Windows OS computer clock.
16. **`manage_kos_list(action, handle, reason, threat_level, last_ship)`** — Adds, checks, lists, or clears handles on your persistent Star Citizen KOS & Grudge Dossier (syncing active threat handles to your Encrypted Squad Lobby).
17. **`generate_fixer_contract(action, style)`** — Spins up, advances, or clears multi-stage Sandbox Fixer Operations when Star Citizen's in-game contracts bug out, projecting the op vector onto the 3D Holo-Deck.
18. **`split_crew_payout(gross_revenue_auec, upfront_cost_auec, crew_handles, captain_hull_bonus_pct)`** — Calculates exact Mo.Trader (`0.5%` fee) crew transfers after reimbursing upfront capital first (auto-detecting aboard `Game.log` crew + Squad Lobby peers).
19. **`run_cockpit_macro(macro)`** — Runs chained cockpit readiness macros (`red_alert`, `evade_torpedo`, `prepare_dustoff`, `landing_configuration`, `mining_rig_hot`).
20. **`manage_asop_and_klescher(mode, ship_name, expedited, sentence_hours, sentence_minutes, current_merits)`** — Starts hull-specific ASOP insurance claim timers or computes Klescher Aberdeen prison Hadanite/O2 merits.
21. **`quantum_bridge_entertainment(mode, guess)`** — Interactive Star Citizen Quantum Trivia (with answer grading) & Galactapedia / Pyro Faction audio briefings during long Quantum transits.
22. **`inspect_ship_and_upgrades(action, ship_name, slot, category, sub_type, planet_filter, item_name, items, add_to_shopping_list, spoken_reply)`** — Opens the sleek spinning 3D Ship Viewer (`stageMode="shipyard"`), saves the pilot's currently fitted gear into their persistent Hangar Profile (`action="save_installed_profile"` / `"commit_loadout"`), filters 11 categories (`Ballistic Cannon`, `Laser Cannon`, shields, drives, missiles, mining heads, etc.) overall or at the active `Game.log` planet, recommends upgrade hubs relative to installed gear, or virtually previews swaps (disambiguating when only a class is named), backed by AETHER's True 2-Turn LLM tool loop & Deterministic Shipyard Intent Guard.
23. **`manage_shopping_list(action, ship_name, item_name, slot, quantity, planet, install_on_ship, remind_on_arrival, remind_in_minutes, spoken_reply)`** — Adds, lists, marks purchased (optionally auto-installing onto `ship_installed_profile`), or clears ship upgrades grouped by planet/terminal, and arms persistent planet-arrival or timed reminders.
24. **`manage_hangar_fleet(action, ship_name, status, claimed, location, destroyed_zone, destroyed_reason, expedited, category, requested_size, item_name, spoken_reply)`** — Adds bought ships (`add_ship`), removes sold/melted ships (`remove_ship`), tracks `ACTIVE`/`STORED`/`DESTROYED` (unclaimed) / `CLAIMING` states (`set_ship_status`, `ship_status`, `start_claim`, `list_fleet`), and deterministically validates exact component/size fit against `scunpacked` hardpoints (`check_compatibility`).
25. **`economy_market_data(action, commodity, terminal_or_location, planet, price_buy, price_sell, scu, notes, force_sync, spoken_reply)`** — Queries local SQLite commodity buy/sell prices with UEX + pilot update timestamps (`check_price`), logs pilot-verified price overrides (`log_price`), records actual terminal buy/sell cargo transactions that auto-advance the active trade plan (`log_trade_transaction`), or triggers a fresh UEX 2.0 sync (`sync_uex`).
26. **`manage_trade_plan(action, ship_name, cargo_scu, budget_auec, starting_location, system_filter, allow_illegal, max_risk, commodity_preference, num_legs, actual_price, actual_scu, spoken_reply)`** — Voice-first multi-leg trade session planner: enters interactive interview (`start_planning`), computes & locks realistic profit/hr multi-hop routes (`generate_and_activate`), reads the active leg when asked *"what's our next route?"* (`next_route`), and tracks `PENDING -> BOUGHT -> SOLD` progress (`mark_leg_bought`, `mark_leg_sold`, `cancel`).
27. **`plan_industrial_operation(operation, ship_name, system_hint, method_hint, spoken_reply)`** — Instant Mining & Salvage Game Plan generator (evaluates ship readiness including fleet carriers like `Liberator`/`Idris`/`Polaris` and rover carriers, best local asteroid/moon/Lagrange debris zone, target materials, refinery/TDD hub, and route offer).
28. **`manage_ship_power(action, preset, master_on, weapons_on, thrusters_on, shields_on, weapons_pct, thrusters_pct, shields_pct, throttle_pct, shield_bias, spoken_reply)`** — Full ship power MFD distribution, subsystem toggles, presets, directional shields, and reactor throttle via `actionmaps.xml` keybinds.
29. **`inspect_universe_location(location, action, system_hint, spoken_reply)`** — Resolves any Star Citizen planet, moon, LEO station (`Everus Harbor`, `Baijini Point`, `Port Tressler`, `Seraphim Station`), Lagrange station, city, outpost, or POI from SQLite `universe_locations`, focuses its body/orbit on the 3D Holo-Deck StarMap, and opens its HUD Location Dossier card.
30. **`query_ship_capabilities(ship_name, payload_craft, spoken_reply)`** — Queries full ship & ground vehicle dimensions, cargo SCU, medical bed tiers, flight-ready/concept status, carrier bays/pads, and exact ship-in-ship / vehicle-in-ship fitment (`Carrack`, `Liberator`, `Idris`, `Polaris`, `C2`, `Odyssey`, `Galaxy`, `Ironclad`, `Kraken`, `Starlancer TAC`, `Constellation`, etc.).
31. **`manage_party(action, spoken_reply)`** — Explains AETHER's zero-signup E2E-encrypted In-App Party & Friend Code map sync system, reports the pilot's `FRIEND-XXXX-XXXX-XXXX` code and saved wingman friends, or opens the Party HUD modal.
