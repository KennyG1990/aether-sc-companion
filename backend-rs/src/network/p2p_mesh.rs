//! SPEC-004: Zero-Server Direct UDP Peer-to-Peer Encrypted Squad Mesh.
//!
//! Hardened for throughput & safety:
//! - Caches `AES-256-GCM` key once at room start (zero per-packet HKDF derivation).
//! - Lock-free `AtomicU64` packet/drop telemetry & unlocked AEAD decryption.
//! - Rejects port 0, unspecified, multicast, and broadcast peer targets (`validate_peer_addr`).
//! - Prunes stale/offline peers (`>90s` idle or `>60s` stalled handshake) to prevent room exhaustion.
//! - Enforces 120 datagrams/sec UDP flood cap in the receiver loop.

use crate::network::lobby::{
    decrypt_state_packet_with_key, derive_lobby_keys, encrypt_state_packet_with_key,
    generate_invite_code, normalize_invite_code, sanitize_squad_token, SquadStatePacket,
    MAX_PEERS_PER_ROOM, MAX_WIRE_BYTES,
};
use crate::telemetry::simulator::AllyShipState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::net::UdpSocket;
use uuid::Uuid;

const STUN_MAGIC_COOKIE: u32 = 0x2112_A442;
const DEFAULT_STUN_SERVER: &str = "stun.l.google.com:19302";
const MAX_UDP_RX_PER_SEC: u32 = 120;
const STALE_PEER_TIMEOUT_SECS: f64 = 90.0;
const STALE_HANDSHAKE_TIMEOUT_SECS: f64 = 60.0;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct P2pPeerRecord {
    pub addr: String,
    pub peer_id: String,
    pub callsign: String,
    pub ship_name: String,
    pub planet: String,
    pub zone: String,
    pub shields_pct: f64,
    pub hull_pct: f64,
    pub fuel_pct: f64,
    pub master_mode: String,
    pub status: String,
    pub packets_rx: u64,
    pub last_seen_epoch: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct P2pInviteInfo {
    pub invite_code: String,
    pub endpoint: SocketAddr,
}

/// Reject dangerous or non-routable UDP peer endpoints (`0.0.0.0`, `:0`, multicast, broadcast).
pub fn validate_peer_addr(addr: SocketAddr) -> Result<SocketAddr, String> {
    if addr.port() == 0 {
        return Err("UDP peer port cannot be 0.".into());
    }
    match addr.ip() {
        IpAddr::V4(v4) => {
            if v4.is_unspecified() {
                return Err("UDP peer IP cannot be unspecified (0.0.0.0).".into());
            }
            if v4.is_multicast() {
                return Err("UDP multicast peer addresses are not allowed.".into());
            }
            if v4.is_broadcast() {
                return Err("UDP broadcast peer addresses are not allowed.".into());
            }
        }
        IpAddr::V6(v6) => {
            if v6.is_unspecified() {
                return Err("UDP peer IP cannot be unspecified (::).".into());
            }
            if v6.is_multicast() {
                return Err("UDP multicast peer addresses are not allowed.".into());
            }
        }
    }
    Ok(addr)
}

pub fn encode_p2p_invite(invite_code: &str, endpoint: SocketAddr) -> String {
    format!("AETHER-P2P:{}@{}", normalize_invite_code(invite_code), endpoint)
}

pub fn decode_p2p_invite(raw: &str) -> Result<P2pInviteInfo, String> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("AETHER-P2P:")
        .ok_or_else(|| "Invalid P2P invite prefix (expected AETHER-P2P:)".to_string())?;
    let (code_raw, addr_raw) = rest
        .split_once('@')
        .ok_or_else(|| "Invalid P2P invite syntax (missing '@')".to_string())?;
    let invite_code = normalize_invite_code(code_raw);
    if invite_code.len() < 8 {
        return Err("P2P invite code too short".into());
    }
    let parsed: SocketAddr = addr_raw
        .trim()
        .parse()
        .map_err(|_| "Invalid P2P endpoint address".to_string())?;
    let endpoint = validate_peer_addr(parsed)?;
    Ok(P2pInviteInfo {
        invite_code,
        endpoint,
    })
}

/// Build a 20-byte RFC 5389 STUN Binding Request with the provided 12-byte transaction ID.
pub fn build_stun_binding_request(tx_id: [u8; 12]) -> [u8; 20] {
    let mut buf = [0u8; 20];
    buf[0..2].copy_from_slice(&0x0001u16.to_be_bytes());
    buf[2..4].copy_from_slice(&0x0000u16.to_be_bytes());
    buf[4..8].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
    buf[8..20].copy_from_slice(&tx_id);
    buf
}

/// Parse an RFC 5389 STUN Binding Response extracting IPv4 `XOR-MAPPED-ADDRESS` (or `MAPPED-ADDRESS`).
pub fn parse_stun_binding_response(packet: &[u8], expected_tx_id: &[u8; 12]) -> Result<SocketAddr, String> {
    if packet.len() < 20 {
        return Err("STUN packet shorter than 20-byte header".into());
    }
    let msg_type = u16::from_be_bytes([packet[0], packet[1]]);
    if msg_type != 0x0101 {
        return Err(format!("Unexpected STUN message type: 0x{msg_type:04x}"));
    }
    let msg_len = u16::from_be_bytes([packet[2], packet[3]]) as usize;
    let cookie = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    if cookie != STUN_MAGIC_COOKIE {
        return Err("STUN magic cookie mismatch".into());
    }
    if &packet[8..20] != expected_tx_id {
        return Err("STUN transaction ID mismatch".into());
    }
    if packet.len() < 20 + msg_len {
        return Err("Truncated STUN attribute payload".into());
    }

    let mut pos = 20usize;
    let end = 20 + msg_len;
    while pos + 4 <= end {
        let attr_type = u16::from_be_bytes([packet[pos], packet[pos + 1]]);
        let attr_len = u16::from_be_bytes([packet[pos + 2], packet[pos + 3]]) as usize;
        pos += 4;
        if pos + attr_len > end {
            break;
        }
        let val = &packet[pos..pos + attr_len];
        if attr_type == 0x0020 && attr_len >= 8 && val[1] == 0x01 {
            let xport = u16::from_be_bytes([val[2], val[3]]) ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
            let xip = u32::from_be_bytes([val[4], val[5], val[6], val[7]]) ^ STUN_MAGIC_COOKIE;
            let ip = Ipv4Addr::from(xip);
            return Ok(SocketAddr::V4(SocketAddrV4::new(ip, xport)));
        }
        if attr_type == 0x0001 && attr_len >= 8 && val[1] == 0x01 {
            let port = u16::from_be_bytes([val[2], val[3]]);
            let ip = Ipv4Addr::new(val[4], val[5], val[6], val[7]);
            return Ok(SocketAddr::V4(SocketAddrV4::new(ip, port)));
        }
        let padded = (attr_len + 3) & !3;
        pos += padded;
    }

    Err("No IPv4 MAPPED/XOR-MAPPED attribute in STUN response".into())
}

pub async fn discover_public_udp_endpoint(sock: &UdpSocket, stun_server: Option<&str>) -> Option<SocketAddr> {
    let srv = stun_server
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(DEFAULT_STUN_SERVER);
    let mut tx_id = [0u8; 12];
    let u = Uuid::new_v4();
    tx_id.copy_from_slice(&u.as_bytes()[..12]);
    let req = build_stun_binding_request(tx_id);

    if sock.send_to(&req, srv).await.is_err() {
        return None;
    }
    let mut buf = [0u8; 512];
    match tokio::time::timeout(Duration::from_millis(1200), sock.recv_from(&mut buf)).await {
        Ok(Ok((n, _))) => parse_stun_binding_response(&buf[..n], &tx_id).ok(),
        _ => None,
    }
}

pub struct P2pMeshInner {
    pub active: bool,
    pub peer_id: String,
    pub callsign: String,
    pub invite_code: String,
    pub room_token: String,
    pub aes_key: [u8; 32],
    pub local_addr: String,
    pub external_addr: String,
    pub peers: HashMap<String, P2pPeerRecord>,
    pub peer_allies: HashMap<String, AllyShipState>,
    pub seen_nonces: VecDeque<(String, f64)>,
    pub last_error: Option<String>,
    pub stop_flag: Option<Arc<AtomicBool>>,
}

impl Default for P2pMeshInner {
    fn default() -> Self {
        Self {
            active: false,
            peer_id: Uuid::new_v4().to_string()[..12].to_string(),
            callsign: "ALPHA-LEAD".into(),
            invite_code: String::new(),
            room_token: String::new(),
            aes_key: [0u8; 32],
            local_addr: String::new(),
            external_addr: String::new(),
            peers: HashMap::new(),
            peer_allies: HashMap::new(),
            seen_nonces: VecDeque::new(),
            last_error: None,
            stop_flag: None,
        }
    }
}

pub struct P2pSquadMesh {
    pub inner: Mutex<P2pMeshInner>,
    pub packets_sent: AtomicU64,
    pub packets_received: AtomicU64,
    pub auth_rejections: AtomicU64,
    pub replay_rejections: AtomicU64,
    pub rate_drop_count: AtomicU64,
}

impl Default for P2pSquadMesh {
    fn default() -> Self {
        Self {
            inner: Mutex::new(P2pMeshInner::default()),
            packets_sent: AtomicU64::new(0),
            packets_received: AtomicU64::new(0),
            auth_rejections: AtomicU64::new(0),
            replay_rejections: AtomicU64::new(0),
            rate_drop_count: AtomicU64::new(0),
        }
    }
}

pub fn prune_stale_peers_locked(g: &mut P2pMeshInner, now: f64) {
    g.peers.retain(|_, r| {
        let age = now - r.last_seen_epoch;
        if r.packets_rx == 0 {
            age <= STALE_HANDSHAKE_TIMEOUT_SECS
        } else {
            age <= STALE_PEER_TIMEOUT_SECS
        }
    });
    g.peer_allies.retain(|_, a| now - a.last_seen <= 20.0);
}

/// Process a single raw encrypted UDP datagram from `from_addr` against an active `P2pSquadMesh`.
/// Decrypts outside the state mutex using cached HKDF key material to prevent lock contention.
pub fn process_incoming_udp_datagram(
    mesh: &Arc<P2pSquadMesh>,
    from_addr: SocketAddr,
    bytes: &[u8],
) -> Result<SquadStatePacket, String> {
    if bytes.is_empty() || bytes.len() > MAX_WIRE_BYTES {
        mesh.auth_rejections.fetch_add(1, Ordering::Relaxed);
        return Err("datagram size out of bounds".into());
    }
    let val: Value = serde_json::from_slice(bytes).map_err(|_| {
        mesh.auth_rejections.fetch_add(1, Ordering::Relaxed);
        "invalid JSON datagram".to_string()
    })?;
    let nonce_b64 = val["n"].as_str().unwrap_or("").trim().to_string();
    let ts_now = now_epoch();

    // 1. Snapshot key + early replay check under short mutex lock
    let (room_token, aes_key, self_peer_id) = {
        let g = mesh.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !g.active || g.room_token.is_empty() {
            return Err("P2P mesh is not active".into());
        }
        if !nonce_b64.is_empty()
            && g.seen_nonces
                .iter()
                .any(|(s, ts)| s == &nonce_b64 && ts_now - *ts <= 35.0)
        {
            mesh.replay_rejections.fetch_add(1, Ordering::Relaxed);
            return Err("Replayed packet nonce rejected.".into());
        }
        (g.room_token.clone(), g.aes_key, g.peer_id.clone())
    };

    // 2. AEAD decrypt + schema validate completely off the lock
    let pkt = match decrypt_state_packet_with_key(&val, &room_token, &aes_key, 30.0, None) {
        Ok(p) => p,
        Err(e) => {
            if e.to_ascii_lowercase().contains("replay") {
                mesh.replay_rejections.fetch_add(1, Ordering::Relaxed);
            } else {
                mesh.auth_rejections.fetch_add(1, Ordering::Relaxed);
            }
            return Err(e);
        }
    };

    if pkt.peer_id == self_peer_id {
        return Err("ignored self loopback packet".into());
    }

    // 3. Atomic commit of nonce + peer table under lock
    let addr_str = from_addr.to_string();
    let mut g = mesh.inner.lock().unwrap_or_else(|e| e.into_inner());
    if !g.active {
        return Err("P2P mesh stopped during packet decode".into());
    }
    if g.seen_nonces
        .iter()
        .any(|(s, ts)| s == &nonce_b64 && ts_now - *ts <= 35.0)
    {
        mesh.replay_rejections.fetch_add(1, Ordering::Relaxed);
        return Err("Replayed packet nonce rejected.".into());
    }
    while let Some((_, front_ts)) = g.seen_nonces.front() {
        if ts_now - *front_ts > 35.0 || g.seen_nonces.len() >= 4096 {
            g.seen_nonces.pop_front();
        } else {
            break;
        }
    }
    g.seen_nonces.push_back((nonce_b64, ts_now));

    prune_stale_peers_locked(&mut g, ts_now);
    if !g.peers.contains_key(&addr_str) && g.peers.len() >= MAX_PEERS_PER_ROOM {
        return Err("P2P room peer cap reached".into());
    }

    mesh.packets_received.fetch_add(1, Ordering::Relaxed);
    let prev_rx = g.peers.get(&addr_str).map(|r| r.packets_rx).unwrap_or(0);
    g.peers.insert(
        addr_str.clone(),
        P2pPeerRecord {
            addr: addr_str,
            peer_id: pkt.peer_id.clone(),
            callsign: pkt.callsign.clone(),
            ship_name: pkt.ship_name.clone(),
            planet: pkt.planet.clone(),
            zone: pkt.zone.clone(),
            shields_pct: pkt.shields_pct,
            hull_pct: pkt.hull_pct,
            fuel_pct: pkt.fuel_pct,
            master_mode: pkt.master_mode.clone(),
            status: pkt.status.clone(),
            packets_rx: prev_rx + 1,
            last_seen_epoch: ts_now,
        },
    );
    g.peer_allies.insert(
        pkt.peer_id.clone(),
        AllyShipState {
            callsign: pkt.callsign.clone(),
            pilot_name: pkt.pilot_name.clone(),
            ship_name: pkt.ship_name.clone(),
            ship_class: pkt.ship_class.clone(),
            squad: pkt.squad.clone(),
            role: pkt.role.clone(),
            planet: pkt.planet.clone(),
            zone: pkt.zone.clone(),
            orbit_angle_rad: pkt.orbit_angle_rad,
            orbit_radius: pkt.orbit_radius,
            shields_pct: pkt.shields_pct,
            hull_pct: pkt.hull_pct,
            fuel_pct: pkt.fuel_pct,
            quantum_fuel_pct: pkt.quantum_fuel_pct,
            shield_front_pct: pkt.shield_front_pct,
            shield_back_pct: pkt.shield_back_pct,
            shield_left_pct: pkt.shield_left_pct,
            shield_right_pct: pkt.shield_right_pct,
            ammo_pct: pkt.ammo_pct,
            health_pct: pkt.health_pct,
            oxygen_pct: pkt.oxygen_pct,
            missiles_remaining: pkt.missiles_remaining,
            missiles_max: pkt.missiles_max,
            weapons_summary: pkt.weapons_summary.clone(),
            missiles_summary: pkt.missiles_summary.clone(),
            shields_summary: pkt.shields_summary.clone(),
            power_summary: pkt.power_summary.clone(),
            telemetry_authority: pkt.telemetry_authority.clone(),
            status: pkt.status.clone(),
            under_fire: pkt.under_fire,
            incoming_missile: pkt.incoming_missile,
            incapacitated: pkt.incapacitated,
            shard_id: pkt.shard_id.clone(),
            kos_alert_handle: pkt.kos_alert_handle.clone(),
            rally_planet: pkt.rally_planet.clone(),
            rally_zone: pkt.rally_zone.clone(),
            rally_note: pkt.rally_note.clone(),
            last_seen: ts_now,
            relay_source: "p2p_udp_mesh".into(),
        },
    );

    Ok(pkt)
}

impl P2pSquadMesh {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn is_active(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).active
    }

    pub fn live_peer_allies(&self) -> Vec<AllyShipState> {
        let now = now_epoch();
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        prune_stale_peers_locked(&mut g, now);
        g.peer_allies.values().cloned().collect()
    }

    pub fn add_peer(&self, raw_peer: &str) -> Result<String, String> {
        let trimmed = raw_peer.trim();
        let addr = if trimmed.starts_with("AETHER-P2P:") {
            decode_p2p_invite(trimmed)?.endpoint
        } else {
            let parsed = trimmed
                .parse::<SocketAddr>()
                .map_err(|_| "Invalid UDP peer endpoint (expected ip:port or AETHER-P2P:...)".to_string())?;
            validate_peer_addr(parsed)?
        };
        let now = now_epoch();
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !g.active {
            return Err("P2P mesh is not active".into());
        }
        prune_stale_peers_locked(&mut g, now);
        let key = addr.to_string();
        if !g.peers.contains_key(&key) && g.peers.len() >= MAX_PEERS_PER_ROOM {
            return Err("P2P room peer cap reached (24 peers).".into());
        }
        g.peers.entry(key.clone()).or_insert_with(|| P2pPeerRecord {
            addr: key.clone(),
            peer_id: String::new(),
            callsign: "PENDING".into(),
            ship_name: "Handshaking...".into(),
            planet: "Crusader".into(),
            zone: "Stanton".into(),
            shields_pct: 100.0,
            hull_pct: 100.0,
            fuel_pct: 100.0,
            master_mode: "SCM".into(),
            status: "HANDSHAKING".into(),
            packets_rx: 0,
            last_seen_epoch: now,
        });
        Ok(key)
    }

    pub fn stop(&self) -> Value {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref f) = g.stop_flag {
            f.store(true, Ordering::Relaxed);
        }
        g.active = false;
        g.stop_flag = None;
        g.aes_key = [0u8; 32];
        g.peers.clear();
        g.peer_allies.clear();
        g.seen_nonces.clear();
        json!({"ok": true, "active": false})
    }

    pub fn status_json(&self, reveal_invite: bool) -> Value {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let peers: Vec<&P2pPeerRecord> = g.peers.values().collect();
        let endpoint = if !g.external_addr.is_empty() {
            g.external_addr.as_str()
        } else {
            g.local_addr.as_str()
        };
        let p2p_token = if reveal_invite && g.active && !endpoint.is_empty() && !g.invite_code.is_empty() {
            endpoint
                .parse::<SocketAddr>()
                .map(|sa| encode_p2p_invite(&g.invite_code, sa))
                .unwrap_or_default()
        } else {
            String::new()
        };
        json!({
            "active": g.active,
            "room_token": g.room_token,
            "invite_code": if reveal_invite { g.invite_code.clone() } else { String::new() },
            "p2p_invite_token": p2p_token,
            "local_addr": g.local_addr,
            "external_addr": g.external_addr,
            "peer_id": g.peer_id,
            "callsign": g.callsign,
            "peer_count": peers.len(),
            "peers": peers,
            "packets_sent": self.packets_sent.load(Ordering::Relaxed),
            "packets_received": self.packets_received.load(Ordering::Relaxed),
            "auth_rejections": self.auth_rejections.load(Ordering::Relaxed),
            "replay_rejections": self.replay_rejections.load(Ordering::Relaxed),
            "rate_drop_count": self.rate_drop_count.load(Ordering::Relaxed),
            "last_error": g.last_error,
        })
    }

    pub async fn start_mesh<F>(
        mesh: Arc<Self>,
        invite_or_token: Option<&str>,
        bind_ip: Option<&str>,
        bind_port: Option<u16>,
        callsign: &str,
        use_stun: bool,
        initial_peer: Option<&str>,
        packet_provider: F,
    ) -> Value
    where
        F: Fn(&str, &str) -> SquadStatePacket + Send + Sync + 'static,
    {
        mesh.stop();

        let (code, maybe_peer_from_token) = if let Some(raw) = invite_or_token.filter(|s| !s.trim().is_empty()) {
            if raw.trim().starts_with("AETHER-P2P:") {
                match decode_p2p_invite(raw) {
                    Ok(info) => (info.invite_code, Some(info.endpoint.to_string())),
                    Err(e) => return json!({"ok": false, "detail": e}),
                }
            } else {
                (normalize_invite_code(raw), None)
            }
        } else {
            (generate_invite_code(), None)
        };

        let (room_token, aes_key) = match derive_lobby_keys(&code) {
            Ok(v) => v,
            Err(e) => return json!({"ok": false, "detail": e}),
        };

        let ip = bind_ip.filter(|s| !s.trim().is_empty()).unwrap_or("0.0.0.0");
        if ip.parse::<IpAddr>().is_err() {
            return json!({"ok": false, "detail": "Invalid bind_ip address."});
        }
        let port = bind_port.unwrap_or(0);
        let sock = match UdpSocket::bind(format!("{ip}:{port}")).await {
            Ok(s) => s,
            Err(e) => {
                let mut g = mesh.inner.lock().unwrap_or_else(|e| e.into_inner());
                g.last_error = Some(format!("UDP bind failed: {e}"));
                return json!({"ok": false, "detail": format!("UDP bind failed: {e}")});
            }
        };

        let local_addr = sock.local_addr().map(|a| a.to_string()).unwrap_or_default();
        let external_addr = if use_stun {
            discover_public_udp_endpoint(&sock, None)
                .await
                .map(|a| a.to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };

        let stop = Arc::new(AtomicBool::new(false));
        let peer_id = Uuid::new_v4().to_string()[..12].to_string();
        let clean_callsign = sanitize_squad_token(callsign, 20);
        let final_callsign = if clean_callsign.is_empty() {
            "ALPHA-LEAD".to_string()
        } else {
            clean_callsign
        };

        {
            let mut g = mesh.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.active = true;
            g.peer_id = peer_id.clone();
            g.callsign = final_callsign.clone();
            g.invite_code = code.clone();
            g.room_token = room_token;
            g.aes_key = aes_key;
            g.local_addr = local_addr;
            g.external_addr = external_addr;
            g.last_error = None;
            g.stop_flag = Some(Arc::clone(&stop));
        }
        mesh.packets_sent.store(0, Ordering::Relaxed);
        mesh.packets_received.store(0, Ordering::Relaxed);
        mesh.auth_rejections.store(0, Ordering::Relaxed);
        mesh.replay_rejections.store(0, Ordering::Relaxed);
        mesh.rate_drop_count.store(0, Ordering::Relaxed);

        if let Some(p) = maybe_peer_from_token.as_deref().or(initial_peer) {
            if !p.trim().is_empty() {
                if let Err(e) = mesh.add_peer(p) {
                    mesh.stop();
                    return json!({"ok": false, "detail": e});
                }
            }
        }

        let mesh_loop = Arc::clone(&mesh);
        let sock = Arc::new(sock);
        let sock_rx = Arc::clone(&sock);
        let mesh_rx = Arc::clone(&mesh);
        let stop_rx = Arc::clone(&stop);

        // Receiver loop with per-second flood cap (120 datagrams/sec)
        tokio::spawn(async move {
            let mut buf = [0u8; MAX_WIRE_BYTES + 128];
            let mut win_start = Instant::now();
            let mut win_count = 0u32;
            while !stop_rx.load(Ordering::Relaxed) {
                match tokio::time::timeout(Duration::from_millis(250), sock_rx.recv_from(&mut buf)).await {
                    Ok(Ok((n, from_addr))) => {
                        if win_start.elapsed() >= Duration::from_secs(1) {
                            win_start = Instant::now();
                            win_count = 0;
                        }
                        win_count += 1;
                        if win_count > MAX_UDP_RX_PER_SEC {
                            mesh_rx.rate_drop_count.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                        let _ = process_incoming_udp_datagram(&mesh_rx, from_addr, &buf[..n]);
                    }
                    Ok(Err(_)) => break,
                    Err(_) => continue,
                }
            }
        });

        // 1 Hz encrypted telemetry & hole-punch keepalive sender loop using cached AEAD key
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(850));
            while !stop.load(Ordering::Relaxed) {
                ticker.tick().await;
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let now = now_epoch();
                let (peer_addrs, rtoken, cached_key, pid, cs) = {
                    let mut g = mesh_loop.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if !g.active {
                        break;
                    }
                    prune_stale_peers_locked(&mut g, now);
                    let addrs: Vec<String> = g.peers.keys().cloned().collect();
                    (addrs, g.room_token.clone(), g.aes_key, g.peer_id.clone(), g.callsign.clone())
                };
                if peer_addrs.is_empty() {
                    continue;
                }
                let pkt = packet_provider(&pid, &cs);
                let Ok(enc) = encrypt_state_packet_with_key(&pkt, &rtoken, &cached_key) else {
                    continue;
                };
                let bytes = match serde_json::to_vec(&enc) {
                    Ok(b) if b.len() <= MAX_WIRE_BYTES => b,
                    _ => continue,
                };
                for raw_addr in peer_addrs {
                    if let Ok(dest) = raw_addr.parse::<SocketAddr>() {
                        if sock.send_to(&bytes, dest).await.is_ok() {
                            mesh_loop.packets_sent.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            }
        });

        let mut st = mesh.status_json(true);
        st["ok"] = json!(true);
        st
    }
}
