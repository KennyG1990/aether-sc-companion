//! SPEC-004: Zero-Server Direct UDP Peer-to-Peer Encrypted Squad Mesh.
//!
//! Reuses `derive_lobby_keys`, `encrypt_state_packet`, `decrypt_state_packet` (`AES-256-GCM` + `HKDF-SHA256`),
//! strict telemetry-only `SquadStatePacket`, sliding-window `seen_nonces` replay protection,
//! and pure-Rust RFC 5389 STUN external endpoint discovery.

use crate::network::lobby::{
    decrypt_state_packet, derive_lobby_keys, encrypt_state_packet, generate_invite_code,
    normalize_invite_code, sanitize_squad_token, SquadStatePacket, MAX_PEERS_PER_ROOM,
    MAX_WIRE_BYTES,
};
use crate::telemetry::simulator::AllyShipState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::net::UdpSocket;
use uuid::Uuid;

const STUN_MAGIC_COOKIE: u32 = 0x2112_A442;
const DEFAULT_STUN_SERVER: &str = "stun.l.google.com:19302";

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
    let endpoint: SocketAddr = addr_raw
        .trim()
        .parse()
        .map_err(|_| "Invalid P2P endpoint address".to_string())?;
    Ok(P2pInviteInfo {
        invite_code,
        endpoint,
    })
}

/// Build a 20-byte RFC 5389 STUN Binding Request with the provided 12-byte transaction ID.
pub fn build_stun_binding_request(tx_id: [u8; 12]) -> [u8; 20] {
    let mut buf = [0u8; 20];
    // Binding Request = 0x0001, length = 0x0000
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
        // 0x0020 = XOR-MAPPED-ADDRESS, IPv4 family = 0x01
        if attr_type == 0x0020 && attr_len >= 8 && val[1] == 0x01 {
            let xport = u16::from_be_bytes([val[2], val[3]]) ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
            let xip = u32::from_be_bytes([val[4], val[5], val[6], val[7]]) ^ STUN_MAGIC_COOKIE;
            let ip = Ipv4Addr::from(xip);
            return Ok(SocketAddr::V4(SocketAddrV4::new(ip, xport)));
        }
        // Fallback 0x0001 = MAPPED-ADDRESS, IPv4 family = 0x01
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
    pub local_addr: String,
    pub external_addr: String,
    pub peers: HashMap<String, P2pPeerRecord>,
    pub peer_allies: HashMap<String, AllyShipState>,
    pub seen_nonces: VecDeque<(String, f64)>,
    pub last_error: Option<String>,
    pub stop_flag: Option<Arc<AtomicBool>>,
    pub packets_sent: AtomicU64,
    pub packets_received: AtomicU64,
    pub auth_rejections: AtomicU64,
    pub replay_rejections: AtomicU64,
}

pub struct P2pSquadMesh {
    pub inner: Mutex<P2pMeshInner>,
}

impl Default for P2pSquadMesh {
    fn default() -> Self {
        Self {
            inner: Mutex::new(P2pMeshInner {
                active: false,
                peer_id: Uuid::new_v4().to_string()[..12].to_string(),
                callsign: "ALPHA-LEAD".into(),
                invite_code: String::new(),
                room_token: String::new(),
                local_addr: String::new(),
                external_addr: String::new(),
                peers: HashMap::new(),
                peer_allies: HashMap::new(),
                seen_nonces: VecDeque::new(),
                last_error: None,
                stop_flag: None,
                packets_sent: AtomicU64::new(0),
                packets_received: AtomicU64::new(0),
                auth_rejections: AtomicU64::new(0),
                replay_rejections: AtomicU64::new(0),
            }),
        }
    }
}

/// Process a single raw encrypted UDP datagram from `from_addr` against an active `P2pSquadMesh`.
pub fn process_incoming_udp_datagram(
    mesh: &Arc<P2pSquadMesh>,
    from_addr: SocketAddr,
    bytes: &[u8],
) -> Result<SquadStatePacket, String> {
    if bytes.is_empty() || bytes.len() > MAX_WIRE_BYTES {
        return Err("datagram size out of bounds".into());
    }
    let val: Value = serde_json::from_slice(bytes).map_err(|_| "invalid JSON datagram".to_string())?;
    let addr_str = from_addr.to_string();
    let ts_now = now_epoch();

    let mut g = mesh.inner.lock().unwrap_or_else(|e| e.into_inner());
    if !g.active || g.invite_code.is_empty() {
        return Err("P2P mesh is not active".into());
    }
    let invite_code = g.invite_code.clone();
    let self_peer_id = g.peer_id.clone();

    let pkt = match decrypt_state_packet(&val, &invite_code, 30.0, Some(&mut g.seen_nonces)) {
        Ok(p) => p,
        Err(e) => {
            if e.to_ascii_lowercase().contains("replay") {
                g.replay_rejections.fetch_add(1, Ordering::Relaxed);
            } else {
                g.auth_rejections.fetch_add(1, Ordering::Relaxed);
            }
            return Err(e);
        }
    };

    if pkt.peer_id == self_peer_id {
        return Err("ignored self loopback packet".into());
    }

    if !g.peers.contains_key(&addr_str) && g.peers.len() >= MAX_PEERS_PER_ROOM {
        return Err("P2P room peer cap reached".into());
    }

    g.packets_received.fetch_add(1, Ordering::Relaxed);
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
            ammo_pct: pkt.ammo_pct,
            health_pct: pkt.health_pct,
            oxygen_pct: pkt.oxygen_pct,
            status: pkt.status.clone(),
            under_fire: pkt.under_fire,
            incoming_missile: pkt.incoming_missile,
            incapacitated: pkt.incapacitated,
            shard_id: pkt.shard_id.clone(),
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

    pub fn live_peer_allies(&self) -> Vec<AllyShipState> {
        let now = now_epoch();
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.peer_allies.retain(|_, a| now - a.last_seen < 20.0);
        g.peer_allies.values().cloned().collect()
    }

    pub fn add_peer(&self, raw_peer: &str) -> Result<String, String> {
        let trimmed = raw_peer.trim();
        let addr = if trimmed.starts_with("AETHER-P2P:") {
            decode_p2p_invite(trimmed)?.endpoint
        } else {
            trimmed
                .parse::<SocketAddr>()
                .map_err(|_| "Invalid UDP peer endpoint (expected ip:port or AETHER-P2P:...)".to_string())?
        };
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !g.active {
            return Err("P2P mesh is not active".into());
        }
        if g.peers.len() >= MAX_PEERS_PER_ROOM {
            return Err("P2P room peer cap reached".into());
        }
        let key = addr.to_string();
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
            last_seen_epoch: now_epoch(),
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
            "packets_sent": g.packets_sent.load(Ordering::Relaxed),
            "packets_received": g.packets_received.load(Ordering::Relaxed),
            "auth_rejections": g.auth_rejections.load(Ordering::Relaxed),
            "replay_rejections": g.replay_rejections.load(Ordering::Relaxed),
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

        let (room_token, _) = match derive_lobby_keys(&code) {
            Ok(v) => v,
            Err(e) => return json!({"ok": false, "detail": e}),
        };

        let ip = bind_ip.filter(|s| !s.trim().is_empty()).unwrap_or("0.0.0.0");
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
            g.local_addr = local_addr;
            g.external_addr = external_addr;
            g.last_error = None;
            g.stop_flag = Some(Arc::clone(&stop));
            g.packets_sent.store(0, Ordering::Relaxed);
            g.packets_received.store(0, Ordering::Relaxed);
            g.auth_rejections.store(0, Ordering::Relaxed);
            g.replay_rejections.store(0, Ordering::Relaxed);
        }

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

        // Receiver loop
        tokio::spawn(async move {
            let mut buf = [0u8; MAX_WIRE_BYTES + 128];
            while !stop_rx.load(Ordering::Relaxed) {
                match tokio::time::timeout(Duration::from_millis(250), sock_rx.recv_from(&mut buf)).await {
                    Ok(Ok((n, from_addr))) => {
                        let _ = process_incoming_udp_datagram(&mesh_rx, from_addr, &buf[..n]);
                    }
                    Ok(Err(_)) => break,
                    Err(_) => continue,
                }
            }
        });

        // 1 Hz encrypted telemetry & hole-punch keepalive sender loop
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(850));
            while !stop.load(Ordering::Relaxed) {
                ticker.tick().await;
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let (peer_addrs, inv, pid, cs) = {
                    let g = mesh_loop.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if !g.active {
                        break;
                    }
                    let addrs: Vec<String> = g.peers.keys().cloned().collect();
                    (addrs, g.invite_code.clone(), g.peer_id.clone(), g.callsign.clone())
                };
                if peer_addrs.is_empty() {
                    continue;
                }
                let pkt = packet_provider(&pid, &cs);
                let Ok(enc) = encrypt_state_packet(&pkt, &inv) else {
                    continue;
                };
                let bytes = match serde_json::to_vec(&enc) {
                    Ok(b) if b.len() <= MAX_WIRE_BYTES => b,
                    _ => continue,
                };
                for raw_addr in peer_addrs {
                    if let Ok(dest) = raw_addr.parse::<SocketAddr>() {
                        if sock.send_to(&bytes, dest).await.is_ok() {
                            let g = mesh_loop.inner.lock().unwrap_or_else(|e| e.into_inner());
                            g.packets_sent.fetch_add(1, Ordering::Relaxed);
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
