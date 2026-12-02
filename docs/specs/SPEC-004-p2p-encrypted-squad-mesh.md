# SPEC-004: Zero-Server Direct UDP P2P Encrypted Squad Mesh

- **Component:** Direct Peer-to-Peer Squad Mesh (`backend-rs/src/network/p2p_mesh.rs`, `backend-rs/src/network/lobby.rs`, `backend-rs/src/main.rs`)
- **Problem Statement:** Standard AETHER Squad Lobbies require hosting or reaching a central WebSocket relay URL. Two friends on home routers should be able to link directly over encrypted UDP without renting a relay server.

## 1. Cryptography & Wire Compatibility
- Reuses `derive_lobby_keys(invite_code)` (`HKDF-SHA256`), `encrypt_state_packet`, and `decrypt_state_packet` (`AES-256-GCM`) from `lobby.rs`, preserving strict `SquadStatePacket` (`#[serde(deny_unknown_fields)]`) wire schema: pure telemetry only, zero arbitrary chat text, and `4096`-byte sliding-window timestamped `seen_nonces` replay protection (`<= 30s` skew).
- **Compact Invite Token:** `AETHER-P2P:<INVITE_CODE>@<IP:PORT>` (`encode_p2p_invite` / `decode_p2p_invite`).

## 2. RFC 5389 STUN & NAT Traversal Strategy
- **Pure-Rust STUN Client (`build_stun_binding_request`, `parse_stun_binding_response`, `discover_public_udp_endpoint`):** Zero heavy WebRTC dependencies—constructs a minimal 20-byte RFC 5389 Binding Request over the active `UdpSocket` and decodes `XOR-MAPPED-ADDRESS` (IPv4) into `<public_ip>:<mapped_port>` when `p2p_auto_stun` (or `use_stun: true`) is requested.
- **Mesh Keepalive & Bidirectional Hole-Punch Loop:** Binds `0.0.0.0:0` (or loopback `127.0.0.1:0` for local isolation), sends encrypted keepalive/telemetry datagrams every `1s` to registered peers, measures packet counters/RTT, and merges peer `AllyShipState` records into `ws_telemetry` so P2P wingmen render identically on the 3D HoloDeck.
- **Symmetric CGNAT Boundary (Honest Fallback):** Asymmetric/cone NATs traverse via mutual UDP packets; double-symmetric carrier-grade NAT still falls back cleanly to AETHER's existing encrypted WebSocket relay (`/ws/lobby/{room_token}`).

## 3. API Contract
- **Config Key (`AetherConfig`):** `p2p_auto_stun: bool` (default `false`, preventing unrequested outbound STUN traffic).
- **Endpoints:**
  - `GET /api/p2p/status` -> `{active, room_token, local_addr, external_addr, invite_token, peer_count, peers, packets_sent, packets_received, auth_rejections, replay_rejections}`
  - `POST /api/p2p/start` -> `{invite_code?, bind_ip?, bind_port?, callsign?, use_stun?, peer_addr?}`
  - `POST /api/p2p/add-peer` -> `{peer: "<ip:port>" | "AETHER-P2P:..."}`
  - `POST /api/p2p/stop` -> tears down UDP socket & clears peer telemetry.

## 4. Verification Requirements
1. Unit test (`test_v010_p2p_udp_mesh_encrypted_exchange_and_tamper_replay_guard`) testing RFC 5389 STUN packet encode/decode, invite encode/decode, real 2-socket encrypted UDP telemetry exchange, AEAD ciphertext tamper rejection (`auth_rejections`), and duplicate-nonce replay rejection (`replay_rejections`).
2. Live 2-process QA test between isolated `:8786` and `:8787` `AETHER.exe` daemons verifying end-to-end encrypted P2P telemetry delivery.
