# SPEC-007: Live CIG `127.0.0.1:2942` gRPC `TelemetryStream` Decoder

- **Component:** Live Telemetry Bridge (`backend-rs/src/telemetry/grpc_stream.rs`, `backend-rs/src/telemetry/grpc_bridge.rs`, `backend-rs/src/main.rs`)
- **Problem Statement:** `GrpcBridge` probed TCP reachability on `127.0.0.1:2942` (`proto_loaded: false`) without decoding CIG's `sc.game.telemetry.v1.GameTelemetryService/TelemetryStream` wire messages extracted from `StarCitizen.exe`.
- **Invariants:** 100% EAC-safe (`TcpStream` to loopback `127.0.0.1` / `localhost` only), zero new third-party crates, zero `OpenProcess` or memory reads.

## 1. HTTP/2 Cleartext (h2c) gRPC Client & Protobuf Wire Decoder
1. **Loopback SSRF Enforcement:** Rejects non-loopback `grpc_target` via `is_loopback_endpoint(target)` prior to `TcpStream::connect`.
2. **Minimal HTTP/2 Frame Engine (`stream_once_over_h2c`):** Sends HTTP/2 preface + `SETTINGS` + `WINDOW_UPDATE` + unindexed HPACK `HEADERS` (`POST /sc.game.telemetry.v1.GameTelemetryService/TelemetryStream`, `content-type: application/grpc`, `te: trailers`) + empty 5-byte `DATA` request; handles server `SETTINGS` ACK, `PING` ACK, automatic `WINDOW_UPDATE` flow control, 5-byte gRPC frame framing (`compressed == 0`, `<= 1 MiB`), and clean `GOAWAY`/`RST_STREAM`/`END_STREAM` exit.
3. **Exact `sc.game.telemetry.v1` Wire Schema (`decode_telemetry_stream_response`):**
   - `TelemetryStreamResponse`: `vehicle` (`3`), `weapons` (`4`), `events` (`5`), `actor` (`6`), `turret` (`8`), enforcing `MAX_PROTO_DEPTH = 8` and strict bounds checking.
   - `apply_cig_delta_to_ship` overlays live speed, vertical speed, radar altitude, heading, G-force, hydrogen/quantum fuel, gear/VTOL/doors/lights, coupled/cruise/gimbal modes, decoy/noise counts, annunciator threat levels (`hit`/`misl`/`prox`/`qdrv`), `ActorVitals`, locomotion, seat, and `ActorFrame.state.uec_balance` onto `ShipTelemetry` (`source = "cig_grpc_live"`).
   - Falls back seamlessly to the `17 Hz` simulator + `Game.log` telemetry whenever `StarCitizen.exe` or `127.0.0.1:2942` is offline.

## 2. API & Telemetry Surface
- `GET /api/grpc/stream-status` -> `{ proto_loaded: true, proto_schema, stream_connected, live_recent, frames_received, last_frame_epoch, last_error, last_vehicle_name, last_uec_balance }`.
- `effective_game_link()` merges `stream_connected`, `frames_received`, `last_vehicle_name`, and `last_uec_balance` into `/api/config`, `/api/health`, and `telemetry_frame`.
