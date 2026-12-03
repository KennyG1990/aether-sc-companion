# SPEC-006: Live CIG / Star Citizen API Drift Watcher, Embedded Protobuf Extractor & API Updates Window

**Status:** `VERIFIED (Local Binary Scanner, Diff Engine, SQLite/Auto-RAG, Mock HTTP & 1280×800 UI)` · `PARTIAL (Live Remote HTTPS Probes Subject to Sandbox Proxy)`  
**Target Modules:** `backend-rs/src/telemetry/api_watcher.rs`, `backend-rs/src/rag/store.rs`, `backend-rs/src/config.rs`, `backend-rs/src/main.rs`, `frontend/src/components/ApiUpdatesModal.tsx`, `frontend/src/App.tsx`, `frontend/src/components/InspectorPanel.tsx`, `frontend/src/types.ts`, `frontend/src/styles.css`  
**Invariants:** `100% EAC-Safe` (disk-only `std::fs::File::open`, zero `OpenProcess`/`ReadProcessMemory`), Zero External Dependencies (`cargo test --offline` + `+crt-static`), Public-Repo Privacy Compliant.

> **Verification Summary (`v0.10.0` + `SPEC-006`):** `64/64` Rust tests pass (`0` warnings, incl. concurrent `busy` deadlock regression test & mock HTTP Wiki/UEX schema diffing), `30/30` Python parity tests pass, Vite build `0` TS errors (`ApiUpdatesModal` chunk `10.10 kB`), static-CRT `dist\AETHER.exe` (`17.58 MB`, `0` CRT DLL imports) scans retail `175 MB` `StarCitizen.exe` (`4.10.201.48085`) in `0.162s` extracting `132` `sc/*.proto` paths and `5` full game descriptors (`GameTelemetryService.TelemetryStream`, `26` types messages, `4` enums), `Game.log` build parser detects `4.10.201.48085 · Build 13220821 (LIVE)`, synthetic v2 binary diff triggers `13` unread / `7` breaking events, and `1280×800` Chromium QA verifies `0` errors, `0px` HUD overlap, modal diff + `.proto` sub-tabs, and `Mark All Read` badge clear. Live HTTPS calls to `api.star-citizen.wiki` and `api.uexcorp.space` gracefully report `OFFLINE` inside sandbox proxy environments (`PARTIAL`).

---

## 1. Honest Engineering Premise & Threat Model

Cloud Imperium Games (CIG / Roberts Space Industries) **does not publish an official public REST API or public API changelog**. AETHER therefore monitors all **4 authoritative Star Citizen data/API surfaces**, plus AETHER's own verified GitHub Releases (`SPEC-005`):

1. **Local `StarCitizen.exe` Embedded Protobuf Descriptors (`100% EAC-Safe`):**  
   CIG embeds serialized `google.protobuf.FileDescriptorProto` binaries inside `StarCitizen.exe` on disk (covering `sc/game/telemetry/v1/api.proto`, `types.proto`, and 130+ `sc/*.proto` descriptors). AETHER scans the binary passively on disk via read-only buffered chunked file I/O (`4 MB` chunks, `128 KB` overlap) with `(file_size, modified_epoch)` caching so unchanged executables are skipped in `< 1 ms`.
2. **`Game.log` Build & Channel Header:**  
   Parses `FileVersion:`, `ProductVersion:`, `Build(<digits>)`, `Branch:`, and inferred channel (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`) from the first `16 KB`.
3. **Star Citizen Wiki (`scunpacked`) v2 API (`https://api.star-citizen.wiki/api/v2`):**  
   Tracks patch/game-version metadata and JSON response schema keys (`meta.game_version`, top-level keys, item keys).
4. **UEX Corp 2.0 Economy API (`https://api.uexcorp.space/2.0/game_versions`):**  
   Tracks live/PTU version markers and economy endpoint schema keys.
5. **AETHER Release Auto-Updater (`SPEC-005`):**  
   A compiled native executable cannot safely self-rewrite and hot-recompile arbitrary Rust bindings at runtime (which triggers AV/EDR false positives and breaks deterministic verification). When breaking binary/gRPC schema shifts occur, AETHER notifies the pilot immediately and surfaces one-click `CHECK AETHER APP UPDATE` / `STAGE VERIFIED UPDATE` right inside the API Monitor window.

---

## 2. Structural Diff Taxonomy & Live Auto-Sync

- **Severities:** `BREAKING`, `MINOR`, `INFO`
- **Change Kinds:** `ADDED`, `MODIFIED`, `REMOVED`, `BUILD_UPDATE`
- **Classification Rules:**
  - Removed `sc/game/telemetry/` proto file, removed RPC method, changed RPC input/output types or streaming flags, removed message field, changed field number/type/label, removed enum value or changed enum number, or missing expected remote API schema key -> **`BREAKING`**.
  - Added proto file, added RPC method, added message field, new remote API schema key, or Star Citizen build/game-version shift -> **`MINOR`**.
  - Added enum value, non-game `sc/*.proto` descriptor list delta summary, or initial baseline capture -> **`INFO`**.
- **Automatic Non-Breaking Self-Updates:**
  - Whenever a diff updates the local gRPC protobuf schema, AETHER automatically updates Auto-RAG `api_canon` (`semantic_key = "api_canon.cig_live_proto"`) with sanitized schema docs so conversational telemetry grounding reflects the current patch.
  - Whenever `cig_gamelog_build` or `sc_wiki_api` versions shift, AETHER triggers a non-blocking refresh of `ShipyardCatalog`; whenever `uex_economy_api` shifts, AETHER triggers a non-blocking `UexTradeAdvisor` sync.

---

## 3. Security & Stability Hardening

- **SSRF & Open-Redirect Prevention:** Outbound remote probes enforce `redirect::Policy::none()`, disallow embedded URL credentials, and restrict HTTPS targets strictly to `api.star-citizen.wiki` and `api.uexcorp.space` (loopback `http://127.0.0.1` / `localhost` permitted solely in unit tests when `allow_loopback_test == true`).
- **OOM & Malformed Binary Protection:** Remote JSON responses are stream-capped at `512 KB`. The protobuf wire parser caps recursion depth at `MAX_PROTO_DEPTH = 6`, enforces strict varint bounds, deduplicates descriptors cleanly, and never panics on arbitrary PE binary bytes.
- **Prompt-Injection Sanitization:** All extracted identifiers, version strings, and schema keys pass through `sanitize_api_token` (stripping control characters and adversarial markers like `<|`, `|>`, `SYSTEM:`, `IGNORE PREVIOUS`) before persisting into SQLite or `api_canon`.

---

## 4. Persistence, API & UI Contract

- **SQLite Tables (`MemoryStore`):** `api_schema_snapshots` (keyed by `source`), `api_change_events` (indexed by `(acknowledged, detected_at DESC)`).
- **Config Fields (`AetherConfig`):** `api_watch_enabled: bool` (default `true`), `api_watch_interval_minutes: u32` (default `60`, clamped `5..=1440`).
- **REST Endpoints:**
  - `GET /api/cig-api/status`
  - `POST /api/cig-api/check` (rate-limited; optional `{ "force_rescan": bool, "include_remote": bool }`)
  - `GET /api/cig-api/history` (query `?limit=...&unread_only=...`)
  - `POST /api/cig-api/ack` (optional `{ "id": "..." }` or `{}` for all)
  - `GET /api/cig-api/proto` (reconstructed `proto3` definition + structured `game_protos` metadata)
- **WebSocket Events (`ws_tx`):** `api_changes_detected` when `new_changes_count > 0`; `api_changes_updated` on acknowledgment.
- **UI Surfaces (`1280×800`, `0px` overlap):**
  - `.api-watch-fab` (`bottom: 22px; right: 70px;`) + unread counter badge beside `.gear-fab`.
  - Conditional `.api-update-hud-pill` (`top: 22px; right: 26px;`, shifted to `top: 62px` if Quantanium timer is active) when `unread_count > 0`.
  - `ApiUpdatesModal`: 2×2 Watched Sources grid, Auto-Watch interval & AETHER binary update strip, filterable `API Changes` diff feed with per-item & bulk `Mark All Read`, and `Extracted CIG .proto` viewer with copy support.
