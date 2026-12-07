//! End-to-End Encrypted Private Squad Lobbies (AES-256-GCM + HKDF-SHA256 + 30s Nonce Replay Guard).
//! Wire-compatible with Python `backend/app/network/lobby.py`.

use crate::security::is_valid_relay_url;
use crate::telemetry::simulator::AllyShipState;
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_util::{SinkExt, StreamExt};
use hkdf::Hkdf;
use once_cell::sync::Lazy;
use rand::RngCore;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::{
    client::IntoClientRequest,
    http::HeaderValue,
    Message as WsMessage,
};
use uuid::Uuid;

const CODE_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
pub const MAX_WIRE_BYTES: usize = 4096;
pub const MAX_PEERS_PER_ROOM: usize = 36;
pub const MAX_LOBBY_ROOMS: usize = 64;
pub const MAX_PENDING_INVITES: usize = 8;
pub const DEFAULT_FREE_MQTT_BROKERS: &[&str] = &[
    "mqtt+wss://broker.emqx.io:8084/mqtt",
    "mqtt+wss://broker.hivemq.com:8884/mqtt",
    "mqtt+wss://test.mosquitto.org:8081",
];

static TAG_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\[(?:SYSTEM|RECEIPT|ADMIN|OVERRIDE)[^\]]*\]").unwrap());

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn sanitize_squad_token(raw: &str, max_len: usize) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|&c| !matches!(c, '<' | '>' | '\r' | '\n' | '\t' | '\0' | '\x7f') && (c as u32) >= 32)
        .collect();
    let stripped = TAG_RE.replace_all(&cleaned, "");
    stripped.trim().chars().take(max_len).collect()
}

/// STRICT WHITELIST: Game-state telemetry ONLY (`deny_unknown_fields` blocks chat/prompt injection on the wire).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SquadStatePacket {
    pub peer_id: String,
    pub callsign: String,
    #[serde(default = "def_pilot")]
    pub pilot_name: String,
    #[serde(default = "def_ship")]
    pub ship_name: String,
    #[serde(default = "def_class")]
    pub ship_class: String,
    #[serde(default = "def_squad")]
    pub squad: String,
    #[serde(default = "def_role")]
    pub role: String,
    #[serde(default = "def_planet")]
    pub planet: String,
    #[serde(default = "def_zone")]
    pub zone: String,
    #[serde(default)]
    pub orbit_angle_rad: f64,
    #[serde(default = "def_orbit_r")]
    pub orbit_radius: f64,
    #[serde(default = "def_100")]
    pub shields_pct: f64,
    #[serde(default = "def_100")]
    pub hull_pct: f64,
    #[serde(default = "def_100")]
    pub fuel_pct: f64,
    #[serde(default = "def_100")]
    pub quantum_fuel_pct: f64,
    #[serde(default = "def_100")]
    pub shield_front_pct: f64,
    #[serde(default = "def_100")]
    pub shield_back_pct: f64,
    #[serde(default = "def_100")]
    pub shield_left_pct: f64,
    #[serde(default = "def_100")]
    pub shield_right_pct: f64,
    #[serde(default = "def_100")]
    pub ammo_pct: f64,
    #[serde(default = "def_100")]
    pub health_pct: f64,
    #[serde(default = "def_100")]
    pub oxygen_pct: f64,
    #[serde(default)]
    pub missiles_remaining: u16,
    #[serde(default)]
    pub missiles_max: u16,
    #[serde(default)]
    pub weapons_summary: String,
    #[serde(default)]
    pub missiles_summary: String,
    #[serde(default)]
    pub shields_summary: String,
    #[serde(default)]
    pub power_summary: String,
    #[serde(default)]
    pub telemetry_authority: String,
    #[serde(default = "def_scm")]
    pub master_mode: String,
    #[serde(default = "def_patrol")]
    pub status: String,
    #[serde(default)]
    pub under_fire: bool,
    #[serde(default)]
    pub radar_locked: bool,
    #[serde(default)]
    pub incoming_missile: bool,
    #[serde(default)]
    pub incapacitated: bool,
    #[serde(default)]
    pub shard_id: String,
    #[serde(default)]
    pub kos_alert_handle: String,
    #[serde(default)]
    pub rally_planet: String,
    #[serde(default)]
    pub rally_zone: String,
    #[serde(default)]
    pub rally_note: String,
    #[serde(default = "now_epoch")]
    pub timestamp: f64,
}

impl Default for SquadStatePacket {
    fn default() -> Self {
        Self {
            peer_id: String::new(),
            callsign: String::new(),
            pilot_name: def_pilot(),
            ship_name: def_ship(),
            ship_class: def_class(),
            squad: def_squad(),
            role: def_role(),
            planet: def_planet(),
            zone: def_zone(),
            orbit_angle_rad: 0.0,
            orbit_radius: def_orbit_r(),
            shields_pct: 100.0,
            hull_pct: 100.0,
            fuel_pct: 100.0,
            quantum_fuel_pct: 100.0,
            shield_front_pct: 100.0,
            shield_back_pct: 100.0,
            shield_left_pct: 100.0,
            shield_right_pct: 100.0,
            ammo_pct: 100.0,
            health_pct: 100.0,
            oxygen_pct: 100.0,
            missiles_remaining: 0,
            missiles_max: 0,
            weapons_summary: String::new(),
            missiles_summary: String::new(),
            shields_summary: String::new(),
            power_summary: String::new(),
            telemetry_authority: String::new(),
            master_mode: def_scm(),
            status: def_patrol(),
            under_fire: false,
            radar_locked: false,
            incoming_missile: false,
            incapacitated: false,
            shard_id: String::new(),
            kos_alert_handle: String::new(),
            rally_planet: String::new(),
            rally_zone: String::new(),
            rally_note: String::new(),
            timestamp: now_epoch(),
        }
    }
}

fn def_pilot() -> String { "Pilot".into() }
fn def_ship() -> String { "Unknown Vessel".into() }
fn def_class() -> String { "Fighter".into() }
fn def_squad() -> String { "Squad".into() }
fn def_role() -> String { "PILOT".into() }
fn def_planet() -> String { "Crusader".into() }
fn def_zone() -> String { "Stanton".into() }
fn def_orbit_r() -> f64 { 2.6 }
fn def_100() -> f64 { 100.0 }
fn def_scm() -> String { "SCM".into() }
fn def_patrol() -> String { "PATROL".into() }

impl SquadStatePacket {
    pub fn sanitized(mut self) -> Result<Self, String> {
        self.peer_id = sanitize_squad_token(&self.peer_id, 32);
        self.callsign = sanitize_squad_token(&self.callsign, 32);
        if self.peer_id.len() < 4 || self.callsign.is_empty() {
            return Err("Invalid peer_id or callsign length.".into());
        }
        self.pilot_name = sanitize_squad_token(&self.pilot_name, 40);
        self.ship_name = sanitize_squad_token(&self.ship_name, 64);
        self.ship_class = sanitize_squad_token(&self.ship_class, 24);
        self.squad = sanitize_squad_token(&self.squad, 24);
        self.role = sanitize_squad_token(&self.role, 24);
        self.planet = sanitize_squad_token(&self.planet, 32);
        self.zone = sanitize_squad_token(&self.zone, 64);
        self.master_mode = sanitize_squad_token(&self.master_mode, 12);
        self.status = sanitize_squad_token(&self.status, 24);
        self.shard_id = sanitize_squad_token(&self.shard_id, 48);
        self.kos_alert_handle = sanitize_squad_token(&self.kos_alert_handle, 32);
        self.rally_planet = sanitize_squad_token(&self.rally_planet, 32);
        self.rally_zone = sanitize_squad_token(&self.rally_zone, 64);
        self.rally_note = sanitize_squad_token(&self.rally_note, 80);
        self.weapons_summary = sanitize_squad_token(&self.weapons_summary, 140);
        self.missiles_summary = sanitize_squad_token(&self.missiles_summary, 120);
        self.shields_summary = sanitize_squad_token(&self.shields_summary, 80);
        self.power_summary = sanitize_squad_token(&self.power_summary, 48);
        self.telemetry_authority = sanitize_squad_token(&self.telemetry_authority, 32);
        self.missiles_remaining = self.missiles_remaining.min(512);
        self.missiles_max = self.missiles_max.min(512);
        for v in [
            self.shields_pct,
            self.hull_pct,
            self.fuel_pct,
            self.quantum_fuel_pct,
            self.shield_front_pct,
            self.shield_back_pct,
            self.shield_left_pct,
            self.shield_right_pct,
            self.ammo_pct,
            self.health_pct,
            self.oxygen_pct,
        ] {
            if !(0.0..=100.0).contains(&v) {
                return Err("Telemetry percentage out of [0, 100] bounds.".into());
            }
        }
        Ok(self)
    }
}

pub fn normalize_invite_code(code: &str) -> String {
    code.trim()
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}

pub fn generate_invite_code() -> String {
    let mut rng = rand::thread_rng();
    let mut rand_bytes = [0u8; 12];
    rng.fill_bytes(&mut rand_bytes);
    let chars: String = rand_bytes
        .iter()
        .map(|b| CODE_ALPHABET[(*b as usize) % CODE_ALPHABET.len()] as char)
        .collect();
    format!("AETHER-{}-{}-{}", &chars[0..4], &chars[4..8], &chars[8..12])
}

pub fn derive_lobby_keys(invite_code: &str) -> Result<(String, [u8; 32]), String> {
    let norm = normalize_invite_code(invite_code);
    let distinct: HashSet<char> = norm.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if norm.len() < 12 || distinct.len() < 4 {
        return Err("Invite code must be at least 12 characters with sufficient entropy.".into());
    }
    let mut hasher = Sha256::new();
    hasher.update(b"aether-lobby-room-v1:");
    hasher.update(norm.as_bytes());
    let digest = hasher.finalize();
    let room_token: String = digest.iter().map(|b| format!("{b:02x}")).collect::<String>()[..32].to_string();

    let hk = Hkdf::<Sha256>::new(Some(b"aether-squad-e2e-salt-v1"), norm.as_bytes());
    let mut key = [0u8; 32];
    hk.expand(b"aether-squad-state-aes256gcm-v1", &mut key)
        .map_err(|_| "HKDF expansion failed".to_string())?;
    Ok((room_token, key))
}

pub fn encrypt_state_packet_with_key(
    packet: &SquadStatePacket,
    room_token: &str,
    key: &[u8; 32],
) -> Result<Value, String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "AES key init failed".to_string())?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plaintext = serde_json::to_vec(packet).map_err(|e| format!("Serialize error: {e}"))?;
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: &plaintext,
                aad: room_token.as_bytes(),
            },
        )
        .map_err(|_| "AES-GCM encrypt failed".to_string())?;
    Ok(json!({
        "v": 1,
        "n": B64.encode(nonce_bytes),
        "c": B64.encode(ciphertext),
    }))
}

pub fn encrypt_state_packet(packet: &SquadStatePacket, invite_code: &str) -> Result<Value, String> {
    let (room_token, key) = derive_lobby_keys(invite_code)?;
    encrypt_state_packet_with_key(packet, &room_token, &key)
}

pub fn decrypt_state_packet_with_key(
    wire_obj: &Value,
    room_token: &str,
    key: &[u8; 32],
    max_age_sec: f64,
    seen_nonces: Option<&mut VecDeque<(String, f64)>>,
) -> Result<SquadStatePacket, String> {
    if wire_obj["v"].as_u64() != Some(1) {
        return Err("Unsupported encrypted envelope version.".into());
    }
    let nonce_b64 = wire_obj["n"].as_str().unwrap_or("");
    let c_b64 = wire_obj["c"].as_str().unwrap_or("");
    let now = now_epoch();
    let keep_window = if max_age_sec > 0.0 { max_age_sec + 5.0 } else { 35.0 };
    if let Some(ref seen) = seen_nonces {
        if seen.iter().any(|(s, ts)| s == nonce_b64 && now - *ts <= keep_window) {
            return Err("Replayed packet nonce rejected.".into());
        }
    }
    let nonce_bytes = B64.decode(nonce_b64).map_err(|_| "Invalid base64 nonce".to_string())?;
    if nonce_bytes.len() != 12 {
        return Err("Invalid GCM nonce length.".into());
    }
    let ct_bytes = B64.decode(c_b64).map_err(|_| "Invalid base64 ciphertext".to_string())?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "AES key init".to_string())?;
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &ct_bytes,
                aad: room_token.as_bytes(),
            },
        )
        .map_err(|_| "Decryption or authentication failed (GCM tag mismatch)".to_string())?;

    let raw_pkt: SquadStatePacket = serde_json::from_slice(&plaintext)
        .map_err(|e| format!("Schema violation or unauthorized field rejected: {e}"))?;
    let pkt = raw_pkt.sanitized()?;
    if max_age_sec > 0.0 && (now - pkt.timestamp).abs() > max_age_sec {
        return Err("Stale or replayed squad state packet rejected (>30s skew).".into());
    }
    if let Some(seen) = seen_nonces {
        while let Some((_, front_ts)) = seen.front() {
            if now - *front_ts > keep_window || seen.len() >= 4096 {
                seen.pop_front();
            } else {
                break;
            }
        }
        seen.push_back((nonce_b64.to_string(), now));
    }
    Ok(pkt)
}

pub fn decrypt_state_packet(
    wire_obj: &Value,
    invite_code: &str,
    max_age_sec: f64,
    seen_nonces: Option<&mut VecDeque<(String, f64)>>,
) -> Result<SquadStatePacket, String> {
    let (room_token, key) = derive_lobby_keys(invite_code)?;
    decrypt_state_packet_with_key(wire_obj, &room_token, &key, max_age_sec, seen_nonces)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FriendPartyInvite {
    pub invite_id: String,
    pub sender_callsign: String,
    #[serde(default = "def_pilot")]
    pub sender_pilot_name: String,
    pub sender_friend_code: String,
    pub party_invite_code: String,
    #[serde(default = "def_internet_free")]
    pub relay_url: String,
    #[serde(default = "now_epoch")]
    pub timestamp: f64,
}

fn def_internet_free() -> String {
    "internet_free".into()
}

impl FriendPartyInvite {
    pub fn sanitized(mut self) -> Result<Self, String> {
        self.invite_id = sanitize_squad_token(&self.invite_id, 40);
        self.sender_callsign = sanitize_squad_token(&self.sender_callsign, 32);
        self.sender_pilot_name = sanitize_squad_token(&self.sender_pilot_name, 40);
        self.sender_friend_code = normalize_invite_code(&sanitize_squad_token(&self.sender_friend_code, 32));
        self.party_invite_code = normalize_invite_code(&sanitize_squad_token(&self.party_invite_code, 32));
        self.relay_url = sanitize_squad_token(&self.relay_url, 160);
        if self.invite_id.len() < 4 || self.sender_callsign.is_empty() || self.party_invite_code.len() < 12 {
            return Err("Invalid friend invite payload.".into());
        }
        if !self.relay_url.is_empty() && !is_valid_relay_url(&self.relay_url) {
            return Err("Rejected unsafe relay URL in invite.".into());
        }
        Ok(self)
    }
}

pub fn derive_friend_inbox_keys(friend_code: &str) -> Result<(String, [u8; 32]), String> {
    let norm = normalize_invite_code(friend_code);
    let distinct: HashSet<char> = norm.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if norm.len() < 12 || distinct.len() < 4 {
        return Err("Friend code must be at least 12 characters with sufficient entropy.".into());
    }
    let mut hasher = Sha256::new();
    hasher.update(b"aether-friend-inbox-v1:");
    hasher.update(norm.as_bytes());
    let digest = hasher.finalize();
    let inbox_token: String = digest.iter().map(|b| format!("{b:02x}")).collect::<String>()[..32].to_string();

    let hk = Hkdf::<Sha256>::new(Some(b"aether-friend-invite-salt-v1"), norm.as_bytes());
    let mut key = [0u8; 32];
    hk.expand(b"aether-friend-invite-aes256gcm-v1", &mut key)
        .map_err(|_| "HKDF expansion failed".to_string())?;
    Ok((inbox_token, key))
}

pub fn encrypt_friend_invite(inv: &FriendPartyInvite, target_friend_code: &str) -> Result<(String, Value), String> {
    let clean = inv.clone().sanitized()?;
    let (inbox_token, key) = derive_friend_inbox_keys(target_friend_code)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| "AES key init failed".to_string())?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let plaintext = serde_json::to_vec(&clean).map_err(|e| format!("Serialize error: {e}"))?;
    let ct = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &plaintext,
                aad: inbox_token.as_bytes(),
            },
        )
        .map_err(|_| "Invite AES-GCM encrypt failed".to_string())?;
    Ok((
        inbox_token,
        json!({
            "v": 1,
            "kind": "friend_invite",
            "n": B64.encode(nonce_bytes),
            "c": B64.encode(ct),
        }),
    ))
}

pub fn decrypt_friend_invite(
    wire_obj: &Value,
    my_friend_code: &str,
    max_age_sec: f64,
    seen_nonces: Option<&mut VecDeque<(String, f64)>>,
) -> Result<FriendPartyInvite, String> {
    if wire_obj["v"].as_u64() != Some(1) || wire_obj["kind"].as_str() != Some("friend_invite") {
        return Err("Unsupported friend invite envelope.".into());
    }
    let nonce_b64 = wire_obj["n"].as_str().unwrap_or("");
    let c_b64 = wire_obj["c"].as_str().unwrap_or("");
    let now = now_epoch();
    let keep_window = if max_age_sec > 0.0 { max_age_sec + 10.0 } else { 70.0 };
    if let Some(ref seen) = seen_nonces {
        if seen.iter().any(|(s, ts)| s == nonce_b64 && now - *ts <= keep_window) {
            return Err("Replayed friend invite rejected.".into());
        }
    }
    let (inbox_token, key) = derive_friend_inbox_keys(my_friend_code)?;
    let nonce_bytes = B64.decode(nonce_b64).map_err(|_| "Invalid base64 nonce".to_string())?;
    if nonce_bytes.len() != 12 {
        return Err("Invalid GCM nonce length.".into());
    }
    let ct_bytes = B64.decode(c_b64).map_err(|_| "Invalid base64 ciphertext".to_string())?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| "AES key init".to_string())?;
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: &ct_bytes,
                aad: inbox_token.as_bytes(),
            },
        )
        .map_err(|_| "Friend invite decryption/authentication failed".to_string())?;
    let raw: FriendPartyInvite = serde_json::from_slice(&plaintext)
        .map_err(|e| format!("Invite schema violation: {e}"))?;
    let clean = raw.sanitized()?;
    if max_age_sec > 0.0 && (now - clean.timestamp).abs() > max_age_sec {
        return Err("Expired or skewed friend invite rejected.".into());
    }
    if let Some(seen) = seen_nonces {
        while let Some((_, front_ts)) = seen.front() {
            if now - *front_ts > keep_window || seen.len() >= 1024 {
                seen.pop_front();
            } else {
                break;
            }
        }
        seen.push_back((nonce_b64.to_string(), now));
    }
    Ok(clean)
}

fn mqtt_push_remaining_len(out: &mut Vec<u8>, mut len: usize) {
    loop {
        let mut enc = (len % 128) as u8;
        len /= 128;
        if len > 0 {
            enc |= 0x80;
        }
        out.push(enc);
        if len == 0 {
            break;
        }
    }
}

fn mqtt_push_utf8(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    let n = b.len().min(u16::MAX as usize);
    out.extend_from_slice(&(n as u16).to_be_bytes());
    out.extend_from_slice(&b[..n]);
}

pub(crate) fn mqtt_encode_connect(client_id: &str, keep_alive_sec: u16) -> Vec<u8> {
    let mut body = Vec::with_capacity(64);
    mqtt_push_utf8(&mut body, "MQTT");
    body.push(4); // MQTT 3.1.1
    body.push(0x02); // Clean session, anonymous
    body.extend_from_slice(&keep_alive_sec.to_be_bytes());
    mqtt_push_utf8(&mut body, client_id);

    let mut pkt = Vec::with_capacity(4 + body.len());
    pkt.push(0x10);
    mqtt_push_remaining_len(&mut pkt, body.len());
    pkt.extend_from_slice(&body);
    pkt
}

pub(crate) fn mqtt_encode_subscribe(packet_id: u16, topic: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(16 + topic.len());
    body.extend_from_slice(&packet_id.to_be_bytes());
    mqtt_push_utf8(&mut body, topic);
    body.push(0x00); // QoS 0

    let mut pkt = Vec::with_capacity(4 + body.len());
    pkt.push(0x82);
    mqtt_push_remaining_len(&mut pkt, body.len());
    pkt.extend_from_slice(&body);
    pkt
}

pub(crate) fn mqtt_encode_publish(topic: &str, payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(4 + topic.len() + payload.len());
    mqtt_push_utf8(&mut body, topic);
    body.extend_from_slice(payload);

    let mut pkt = Vec::with_capacity(4 + body.len());
    pkt.push(0x30); // QoS 0, retain 0
    mqtt_push_remaining_len(&mut pkt, body.len());
    pkt.extend_from_slice(&body);
    pkt
}

pub(crate) fn mqtt_encode_pingreq() -> [u8; 2] {
    [0xC0, 0x00]
}

/// Decodes zero or more MQTT v3.1.1 frames from a WebSocket binary payload.
/// Returns `(packet_type, topic, payload_bytes)`.
pub(crate) fn mqtt_decode_packets(buf: &[u8]) -> Vec<(u8, String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < buf.len() {
        let hdr = buf[pos];
        let ptype = hdr & 0xF0;
        pos += 1;
        let mut mult = 1usize;
        let mut rem_len = 0usize;
        let mut len_ok = false;
        for _ in 0..4 {
            if pos >= buf.len() {
                break;
            }
            let b = buf[pos];
            pos += 1;
            rem_len += ((b & 0x7F) as usize) * mult;
            mult *= 128;
            if (b & 0x80) == 0 {
                len_ok = true;
                break;
            }
        }
        if !len_ok || pos + rem_len > buf.len() || rem_len > MAX_WIRE_BYTES + 512 {
            break;
        }
        let body = &buf[pos..pos + rem_len];
        pos += rem_len;

        if ptype == 0x30 && body.len() >= 2 {
            let tlen = u16::from_be_bytes([body[0], body[1]]) as usize;
            if 2 + tlen <= body.len() {
                let topic = String::from_utf8_lossy(&body[2..2 + tlen]).to_string();
                let qos = (hdr >> 1) & 0x03;
                let mut payload_off = 2 + tlen;
                if qos > 0 {
                    if payload_off + 2 > body.len() {
                        continue;
                    }
                    payload_off += 2;
                }
                if body.len() - payload_off <= MAX_WIRE_BYTES {
                    out.push((ptype, topic, body[payload_off..].to_vec()));
                }
            }
        } else {
            out.push((ptype, String::new(), body.to_vec()));
        }
    }
    out
}

pub fn resolve_mqtt_broker_pool(target_override: Option<&str>) -> Vec<String> {
    if let Some(raw) = target_override.map(str::trim).filter(|s| !s.is_empty()) {
        if raw.starts_with("mqtt+") {
            return vec![raw.trim_start_matches("mqtt+").to_string()];
        }
    }
    if let Ok(env_b) = std::env::var("AETHER_MQTT_BROKER_URL") {
        let t = env_b.trim();
        if !t.is_empty() && is_valid_relay_url(t) {
            return vec![t.strip_prefix("mqtt+").unwrap_or(t).to_string()];
        }
    }
    DEFAULT_FREE_MQTT_BROKERS
        .iter()
        .map(|s| s.strip_prefix("mqtt+").unwrap_or(s).to_string())
        .collect()
}

pub(crate) async fn connect_mqtt_ws_and_subscribe(
    ws_url: &str,
    client_id: &str,
    topic: &str,
) -> Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>, String> {
    let mut req = ws_url
        .into_client_request()
        .map_err(|e| format!("Invalid broker URL {ws_url}: {e}"))?;
    req.headers_mut()
        .insert("Sec-WebSocket-Protocol", HeaderValue::from_static("mqtt"));

    let (mut ws, _) = tokio::time::timeout(std::time::Duration::from_secs(6), connect_async(req))
        .await
        .map_err(|_| format!("Connect timeout for {ws_url}"))?
        .map_err(|e| format!("WS connect failed ({ws_url}): {e}"))?;

    ws.send(WsMessage::Binary(mqtt_encode_connect(client_id, 25).into()))
        .await
        .map_err(|e| format!("MQTT CONNECT send failed: {e}"))?;

    // Wait for CONNACK (0x20)
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut connacked = false;
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(std::time::Duration::from_secs(4), ws.next()).await {
            Ok(Some(Ok(WsMessage::Binary(b)))) => {
                for (pt, _, body) in mqtt_decode_packets(&b) {
                    if pt == 0x20 {
                        let rc = body.get(1).copied().unwrap_or(255);
                        if rc == 0 {
                            connacked = true;
                            break;
                        } else {
                            return Err(format!("MQTT CONNACK rejected rc={rc}"));
                        }
                    }
                }
                if connacked {
                    break;
                }
            }
            Ok(Some(Ok(_))) => {}
            _ => break,
        }
    }
    if !connacked {
        return Err("MQTT CONNACK timed out".into());
    }

    if !topic.is_empty() {
        ws.send(WsMessage::Binary(mqtt_encode_subscribe(1, topic).into()))
            .await
            .map_err(|e| format!("MQTT SUBSCRIBE send failed: {e}"))?;
    }
    Ok(ws)
}

#[derive(Default)]
pub struct EncryptedLobbyRelayHub {
    rooms: Mutex<HashMap<String, (broadcast::Sender<(String, String)>, HashSet<String>)>>,
}

impl EncryptedLobbyRelayHub {
    pub fn join(&self, room_token: &str) -> Result<(String, broadcast::Receiver<(String, String)>), String> {
        let mut guard = self.rooms.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.contains_key(room_token) && guard.len() >= MAX_LOBBY_ROOMS {
            return Err("Lobby relay hub is at maximum room capacity (64).".into());
        }
        let entry = guard.entry(room_token.to_string()).or_insert_with(|| {
            let (tx, _) = broadcast::channel(64);
            (tx, HashSet::new())
        });
        if entry.1.len() >= MAX_PEERS_PER_ROOM {
            return Err("Lobby room is at capacity (24 peers).".into());
        }
        let cid = Uuid::new_v4().simple().to_string()[..12].to_string();
        entry.1.insert(cid.clone());
        let rx = entry.0.subscribe();
        Ok((cid, rx))
    }

    pub fn leave(&self, room_token: &str, client_id: &str) {
        let mut guard = self.rooms.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_tx, peers)) = guard.get_mut(room_token) {
            peers.remove(client_id);
            if peers.is_empty() {
                guard.remove(room_token);
            }
        }
    }

    pub fn forward_opaque(&self, room_token: &str, sender_id: &str, raw_text: &str) {
        if raw_text.len() > MAX_WIRE_BYTES {
            return;
        }
        let guard = self.rooms.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((tx, _peers)) = guard.get(room_token) {
            let _ = tx.send((sender_id.to_string(), raw_text.to_string()));
        }
    }
}

pub struct EncryptedLobbyClient {
    pub peer_id: String,
    active: AtomicBool,
    connected: AtomicBool,
    pub state: Mutex<LobbyInnerState>,
    pub packets_sent: AtomicU64,
    pub packets_received: AtomicU64,
    pub packets_rejected: AtomicU64,
    stop_tx: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
}

#[derive(Default)]
pub struct LobbyInnerState {
    pub role: String,
    pub invite_code: String,
    pub room_token: String,
    pub relay_url: String,
    pub active_broker: String,
    pub peers: HashMap<String, SquadStatePacket>,
    pub peer_allies: HashMap<String, AllyShipState>,
    pub last_error: Option<String>,
    pub seen_nonces: VecDeque<(String, f64)>,
}

fn ingest_encrypted_wire_bytes(client: &EncryptedLobbyClient, norm_code: &str, raw_bytes: &[u8]) {
    if raw_bytes.is_empty() || raw_bytes.len() > MAX_WIRE_BYTES {
        client.packets_rejected.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let Ok(wire_val) = serde_json::from_slice::<Value>(raw_bytes) else {
        client.packets_rejected.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let mut g = client.state.lock().unwrap_or_else(|e| e.into_inner());
    match decrypt_state_packet(&wire_val, norm_code, 30.0, Some(&mut g.seen_nonces)) {
        Ok(pkt) => {
            if pkt.peer_id == client.peer_id {
                return;
            }
            client.packets_received.fetch_add(1, Ordering::Relaxed);
            let ally = AllyShipState {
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
                last_seen: now_epoch(),
                relay_source: "encrypted_lobby".into(),
            };
            g.peer_allies.insert(pkt.peer_id.clone(), ally);
            g.peers.insert(pkt.peer_id.clone(), pkt);
        }
        Err(_) => {
            client.packets_rejected.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn packet_sync_sig(p: &SquadStatePacket) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        p.planet,
        p.zone,
        p.ship_name,
        p.status,
        p.under_fire,
        p.incapacitated,
        p.shard_id,
        (p.shields_pct as i32) / 3,
        (p.hull_pct as i32) / 3,
        p.missiles_remaining,
        p.weapons_summary,
        p.kos_alert_handle,
        p.rally_planet,
        p.rally_zone,
    )
}

impl EncryptedLobbyClient {
    pub fn new(default_relay_url: String) -> Arc<Self> {
        Arc::new(Self {
            peer_id: format!("peer_{}", &Uuid::new_v4().simple().to_string()[..10]),
            active: AtomicBool::new(false),
            connected: AtomicBool::new(false),
            state: Mutex::new(LobbyInnerState {
                role: "idle".into(),
                relay_url: default_relay_url.trim_end_matches('/').to_string(),
                ..Default::default()
            }),
            packets_sent: AtomicU64::new(0),
            packets_received: AtomicU64::new(0),
            packets_rejected: AtomicU64::new(0),
            stop_tx: Mutex::new(None),
        })
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    fn mask_code(code: &str) -> String {
        let char_count = code.chars().count();
        if char_count < 8 {
            return String::new();
        }
        let tail: String = code
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("AETHER-••••-••••-{tail}")
    }

    pub fn status_json(&self, reveal_code: bool) -> Value {
        let active = self.active.load(Ordering::Relaxed);
        let connected = active && self.connected.load(Ordering::Relaxed);
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_epoch();
        let live_peers: Vec<Value> = guard
            .peers
            .values()
            .filter(|p| now - p.timestamp <= 30.0)
            .map(|p| {
                json!({
                    "peer_id": p.peer_id,
                    "callsign": p.callsign,
                    "pilot_name": p.pilot_name,
                    "ship_name": p.ship_name,
                    "ship_class": p.ship_class,
                    "squad": p.squad,
                    "role": p.role,
                    "planet": p.planet,
                    "zone": p.zone,
                    "shard_id": p.shard_id,
                    "status": p.status,
                    "shields_pct": p.shields_pct,
                    "shield_front_pct": p.shield_front_pct,
                    "shield_back_pct": p.shield_back_pct,
                    "shield_left_pct": p.shield_left_pct,
                    "shield_right_pct": p.shield_right_pct,
                    "hull_pct": p.hull_pct,
                    "fuel_pct": p.fuel_pct,
                    "quantum_fuel_pct": p.quantum_fuel_pct,
                    "ammo_pct": p.ammo_pct,
                    "health_pct": p.health_pct,
                    "oxygen_pct": p.oxygen_pct,
                    "missiles_remaining": p.missiles_remaining,
                    "missiles_max": p.missiles_max,
                    "weapons_summary": p.weapons_summary,
                    "missiles_summary": p.missiles_summary,
                    "shields_summary": p.shields_summary,
                    "power_summary": p.power_summary,
                    "telemetry_authority": p.telemetry_authority,
                    "under_fire": p.under_fire,
                    "incoming_missile": p.incoming_missile,
                    "incapacitated": p.incapacitated,
                    "last_seen": p.timestamp,
                })
            })
            .collect();
        let code_out = if !active {
            String::new()
        } else if reveal_code {
            guard.invite_code.clone()
        } else {
            Self::mask_code(&guard.invite_code)
        };
        json!({
            "active": active,
            "connected": connected,
            "simulated": guard.role == "sim_host",
            "role": guard.role,
            "invite_code": code_out,
            "invite_code_masked": if active { Self::mask_code(&guard.invite_code) } else { String::new() },
            "room_token_short": guard.room_token.chars().take(10).collect::<String>(),
            "relay_url": guard.relay_url,
            "active_broker": guard.active_broker,
            "peer_id": self.peer_id,
            "encryption": "AES-256-GCM + HKDF-SHA256 + 30s Nonce Replay Guard (Game State Only)",
            "peer_count": live_peers.len(),
            "peers": live_peers,
            "packets_sent": self.packets_sent.load(Ordering::Relaxed),
            "packets_received": self.packets_received.load(Ordering::Relaxed),
            "packets_rejected": self.packets_rejected.load(Ordering::Relaxed),
            "last_error": guard.last_error,
        })
    }

    pub fn live_peer_allies(&self) -> Vec<AllyShipState> {
        if !self.active.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let now = now_epoch();
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .peer_allies
            .values()
            .filter(|a| now - a.last_seen <= 30.0)
            .cloned()
            .collect()
    }

    pub fn leave(&self) -> Value {
        self.active.store(false, Ordering::Relaxed);
        self.connected.store(false, Ordering::Relaxed);
        if let Some(tx) = self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(());
        }
        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            g.role = "idle".into();
            g.invite_code.clear();
            g.room_token.clear();
            g.active_broker.clear();
            g.peers.clear();
            g.peer_allies.clear();
            g.seen_nonces.clear();
            g.last_error = None;
        }
        self.status_json(false)
    }

    pub fn start_session<F>(
        self: &Arc<Self>,
        invite_code: &str,
        relay_url: Option<&str>,
        role: &str,
        build_local_packet: F,
    ) -> Result<Value, String>
    where
        F: Fn(&str) -> SquadStatePacket + Send + Sync + 'static,
    {
        self.leave();
        let norm = normalize_invite_code(invite_code);
        let (room_token, _) = derive_lobby_keys(&norm)?;
        let default_relay = self.state.lock().unwrap_or_else(|e| e.into_inner()).relay_url.clone();
        let mut target = relay_url.unwrap_or(&default_relay).trim().trim_end_matches('/').to_string();
        if target.is_empty() || target.eq_ignore_ascii_case("auto") {
            target = "internet_free".to_string();
        } else if let Some(rest) = target.strip_prefix("http://") {
            target = format!("ws://{rest}");
        } else if let Some(rest) = target.strip_prefix("https://") {
            target = format!("wss://{rest}");
        }
        if !is_valid_relay_url(&target) {
            return Err("Invalid lobby relay URL (use internet_free, mqtt+wss://..., or ws:// / wss://).".into());
        }

        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel();
        *self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);
        self.packets_sent.store(0, Ordering::Relaxed);
        self.packets_received.store(0, Ordering::Relaxed);
        self.packets_rejected.store(0, Ordering::Relaxed);
        self.connected.store(false, Ordering::Relaxed);
        self.active.store(true, Ordering::Relaxed);

        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            g.role = role.into();
            g.invite_code = norm.clone();
            g.room_token = room_token.clone();
            g.relay_url = target.clone();
            g.active_broker.clear();
            g.last_error = None;
        }

        let client_arc = Arc::clone(self);
        let is_mqtt_transport = target.eq_ignore_ascii_case("internet_free") || target.starts_with("mqtt+");
        let mqtt_pool = resolve_mqtt_broker_pool(if target.starts_with("mqtt+") { Some(&target) } else { None });
        let mqtt_topic = format!("aether/sc/party/{room_token}");
        let ws_endpoint = format!("{target}/ws/lobby/{room_token}");
        let builder = Arc::new(build_local_packet);

        tokio::spawn(async move {
            let mut broker_idx = 0usize;
            loop {
                if !client_arc.active.load(Ordering::Relaxed) {
                    break;
                }
                client_arc.connected.store(false, Ordering::Relaxed);

                if is_mqtt_transport {
                    let broker_url = mqtt_pool
                        .get(broker_idx % mqtt_pool.len().max(1))
                        .cloned()
                        .unwrap_or_else(|| "wss://broker.emqx.io:8084/mqtt".into());
                    let mqtt_cid = format!("aether_p_{}", &Uuid::new_v4().simple().to_string()[..10]);
                    match connect_mqtt_ws_and_subscribe(&broker_url, &mqtt_cid, &mqtt_topic).await {
                        Ok(ws_stream) => {
                            client_arc.connected.store(true, Ordering::Relaxed);
                            {
                                let mut g = client_arc.state.lock().unwrap_or_else(|e| e.into_inner());
                                g.last_error = None;
                                g.active_broker = broker_url.clone();
                            }
                            let (mut write, mut read) = ws_stream.split();
                            let mut last_sig = None;
                            let mut last_send_ts = 0.0f64;
                            let mut last_ping = tokio::time::Instant::now();
                            let mut tick = tokio::time::interval(std::time::Duration::from_millis(500));

                            loop {
                                tokio::select! {
                                    _ = &mut stop_rx => {
                                        let _ = write.close().await;
                                        return;
                                    }
                                    _ = tick.tick() => {
                                        if !client_arc.active.load(Ordering::Relaxed) {
                                            let _ = write.close().await;
                                            return;
                                        }
                                        let pkt = builder(&client_arc.peer_id);
                                        let sig = packet_sync_sig(&pkt);
                                        let now = now_epoch();
                                        let changed = last_sig.as_ref().map_or(true, |s| s != &sig);
                                        if changed || (now - last_send_ts) >= 2.5 {
                                            if let Ok(wire) = encrypt_state_packet(&pkt, &norm) {
                                                let bytes = wire.to_string().into_bytes();
                                                let frame = mqtt_encode_publish(&mqtt_topic, &bytes);
                                                if write.send(WsMessage::Binary(frame.into())).await.is_err() {
                                                    break;
                                                }
                                                client_arc.packets_sent.fetch_add(1, Ordering::Relaxed);
                                                last_sig = Some(sig);
                                                last_send_ts = now;
                                            }
                                        }
                                        if last_ping.elapsed() >= std::time::Duration::from_secs(20) {
                                            if write.send(WsMessage::Binary(mqtt_encode_pingreq().to_vec().into())).await.is_err() {
                                                break;
                                            }
                                            last_ping = tokio::time::Instant::now();
                                        }
                                    }
                                    msg_res = read.next() => {
                                        match msg_res {
                                            Some(Ok(WsMessage::Binary(b))) => {
                                                for (pt, _top, payload) in mqtt_decode_packets(&b) {
                                                    if pt == 0x30 {
                                                        ingest_encrypted_wire_bytes(&client_arc, &norm, &payload);
                                                    }
                                                }
                                            }
                                            Some(Ok(WsMessage::Close(_))) | Some(Err(_)) | None => break,
                                            Some(Ok(_)) => {}
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            client_arc.state.lock().unwrap_or_else(|e| e.into_inner()).last_error =
                                Some(format!("Free relay reconnect pending ({broker_url}): {e}"));
                        }
                    }
                    broker_idx = broker_idx.wrapping_add(1);
                } else {
                    match connect_async(&ws_endpoint).await {
                        Ok((ws_stream, _)) => {
                            client_arc.connected.store(true, Ordering::Relaxed);
                            {
                                let mut g = client_arc.state.lock().unwrap_or_else(|e| e.into_inner());
                                g.last_error = None;
                                g.active_broker = ws_endpoint.clone();
                            }
                            let (mut write, mut read) = ws_stream.split();
                            let mut tick = tokio::time::interval(std::time::Duration::from_millis(600));
                            loop {
                                tokio::select! {
                                    _ = &mut stop_rx => return,
                                    _ = tick.tick() => {
                                        if !client_arc.active.load(Ordering::Relaxed) {
                                            return;
                                        }
                                        let pkt = builder(&client_arc.peer_id);
                                        if let Ok(wire) = encrypt_state_packet(&pkt, &norm) {
                                            if write.send(WsMessage::Text(wire.to_string().into())).await.is_err() {
                                                break;
                                            }
                                            client_arc.packets_sent.fetch_add(1, Ordering::Relaxed);
                                        }
                                    }
                                    msg_res = read.next() => {
                                        match msg_res {
                                            Some(Ok(WsMessage::Text(txt))) => {
                                                ingest_encrypted_wire_bytes(&client_arc, &norm, txt.as_bytes());
                                            }
                                            Some(Ok(WsMessage::Close(_))) | Some(Err(_)) | None => break,
                                            Some(Ok(_)) => {}
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            client_arc.state.lock().unwrap_or_else(|e| e.into_inner()).last_error =
                                Some(format!("Relay reconnect pending: {e}"));
                        }
                    }
                }
                client_arc.connected.store(false, Ordering::Relaxed);
                tokio::select! {
                    _ = &mut stop_rx => return,
                    _ = tokio::time::sleep(std::time::Duration::from_secs(2)) => {}
                }
            }
        });

        Ok(self.status_json(role == "host"))
    }

    /// Simulates an active encrypted wingman party ("duo", "trio", "org_24") over
    /// real loopback AES-256-GCM packets so pilots can test squad HUD scaling, buddy ship views,
    /// and LLM tactical queries end-to-end without waiting on friends online.
    pub fn start_simulated_party(self: &Arc<Self>, preset: &str, shard_hint: &str) -> Result<Value, String> {
        let mode = preset.trim().to_lowercase();
        if matches!(mode.as_str(), "clear" | "off" | "stop" | "leave") {
            return Ok(self.leave());
        }
        self.leave();

        let code = generate_invite_code();
        let norm = normalize_invite_code(&code);
        let (room_token, _) = derive_lobby_keys(&norm)?;
        let eff_shard = if shard_hint.trim().is_empty() {
            "pub_us_sim_1".to_string()
        } else {
            shard_hint.trim().to_string()
        };

        let mut base_peers = vec![
            SquadStatePacket {
                peer_id: "sim_peer_maverick".into(),
                callsign: "MAVERICK".into(),
                pilot_name: "Alex".into(),
                ship_name: "Aegis Gladius".into(),
                ship_class: "Light Fighter".into(),
                squad: "Alpha Wing".into(),
                role: "WINGMAN".into(),
                planet: "Crusader".into(),
                zone: "Grim HEX Asteroid Belt (Yela)".into(),
                orbit_angle_rad: 0.55,
                orbit_radius: 1.45,
                shields_pct: 68.0,
                shield_front_pct: 52.0,
                shield_back_pct: 84.0,
                shield_left_pct: 68.0,
                shield_right_pct: 68.0,
                hull_pct: 89.0,
                fuel_pct: 76.0,
                quantum_fuel_pct: 81.0,
                ammo_pct: 74.0,
                health_pct: 96.0,
                oxygen_pct: 100.0,
                missiles_remaining: 6,
                missiles_max: 10,
                weapons_summary: "3x CF-337 Panther Laser Repeater (S3)".into(),
                missiles_summary: "4/8 Ignite II (S2 IR) + 2/2 TaskForce I (S1 EM)".into(),
                shields_summary: "2x FR-66 (S1 Military)".into(),
                power_summary: "COMBAT W50/T25/S25".into(),
                telemetry_authority: "party_sim".into(),
                master_mode: "SCM".into(),
                status: "UNDER FIRE".into(),
                under_fire: true,
                radar_locked: true,
                incoming_missile: false,
                incapacitated: false,
                shard_id: eff_shard.clone(),
                ..SquadStatePacket::default()
            },
            SquadStatePacket {
                peer_id: "sim_peer_valkyrie2".into(),
                callsign: "VALKYRIE-2".into(),
                pilot_name: "Jordan".into(),
                ship_name: "Anvil Carrack".into(),
                ship_class: "Expedition Sub-Cap".into(),
                squad: "Alpha Wing".into(),
                role: "SUPPORT".into(),
                planet: "Hurston".into(),
                zone: "Everus Harbor".into(),
                orbit_angle_rad: 2.35,
                orbit_radius: 1.75,
                shields_pct: 100.0,
                shield_front_pct: 100.0,
                shield_back_pct: 100.0,
                shield_left_pct: 100.0,
                shield_right_pct: 100.0,
                hull_pct: 100.0,
                fuel_pct: 91.0,
                quantum_fuel_pct: 94.0,
                ammo_pct: 100.0,
                health_pct: 100.0,
                oxygen_pct: 100.0,
                missiles_remaining: 0,
                missiles_max: 0,
                weapons_summary: "4x Dual M6A Laser Cannon Turrets (S4)".into(),
                missiles_summary: "None (C8X Pisces & Ursa Medivac embarked)".into(),
                shields_summary: "2x Rampart (S3 Industrial)".into(),
                power_summary: "BALANCED W33/T34/S33".into(),
                telemetry_authority: "party_sim".into(),
                master_mode: "SCM".into(),
                status: "PATROL".into(),
                under_fire: false,
                shard_id: eff_shard.clone(),
                ..SquadStatePacket::default()
            },
        ];

        if matches!(mode.as_str(), "trio" | "org_24" | "org" | "24" | "org_30") {
            base_peers.push(SquadStatePacket {
                peer_id: "sim_peer_viper3".into(),
                callsign: "VIPER-3".into(),
                pilot_name: "Sam".into(),
                ship_name: "Drake Cutlass Black".into(),
                ship_class: "Medium Fighter".into(),
                squad: "Alpha Wing".into(),
                role: "GUNSHIP".into(),
                planet: "Bloom".into(),
                zone: "Orbituary (Pyro III)".into(),
                orbit_angle_rad: 4.1,
                orbit_radius: 1.65,
                shields_pct: 41.0,
                shield_front_pct: 28.0,
                shield_back_pct: 52.0,
                shield_left_pct: 42.0,
                shield_right_pct: 42.0,
                hull_pct: 74.0,
                fuel_pct: 64.0,
                quantum_fuel_pct: 58.0,
                ammo_pct: 50.0,
                health_pct: 82.0,
                oxygen_pct: 98.0,
                missiles_remaining: 8,
                missiles_max: 16,
                weapons_summary: "4x Attrition-3 Repeater + 2x CF-227 Badger Turret".into(),
                missiles_summary: "8/16 Arrestor III (S3 Cross-Section)".into(),
                shields_summary: "1x Umbra (S2 Stealth)".into(),
                power_summary: "SHIELD_MAX W25/T25/S50".into(),
                telemetry_authority: "party_sim".into(),
                master_mode: "SCM".into(),
                status: "UNDER FIRE".into(),
                under_fire: true,
                incoming_missile: true,
                shard_id: eff_shard.clone(),
                ..SquadStatePacket::default()
            });
        }

        if matches!(mode.as_str(), "org_24" | "org" | "24" | "org_30") {
            let target_count: usize = if mode == "org_30" { 30 } else { 24 };
            let roster = [
                ("APOLLO", "Drake Corsair", "Gunship", "Bravo Wing", "ESCORT", "Crusader", "Seraphim Station", "4x M7A + 2x M6A Laser Cannon", "8/8 Strikeforce II (S2)", "1x FR-76 (S2)"),
                ("NOVA", "RSI Scorpius", "Heavy Fighter", "Bravo Wing", "INTERCEPT", "Crusader", "Daymar Orbit", "8x CF-337 Panther (S3)", "16/16 Marksman I (S1)", "1x FR-76 (S2)"),
                ("REAPER", "Aegis Vanguard Warden", "Heavy Fighter", "Bravo Wing", "INTERCEPT", "Hurston", "Lorville Airspace", "1x AD5B + 4x GVSR Repeaters", "12/16 Ignite II (S2)", "2x FR-76 (S2)"),
                ("TALON", "Anvil F7A Hornet Mk II", "Medium Fighter", "Heavy Escort", "STRIKER", "Crusader", "Yela Belt", "2x C-788 + 4x CF-337 Panther", "4/8 Thunderbolts (S3)", "2x Palisade (S1)"),
                ("GHOST", "Aegis Eclipse", "Stealth Bomber", "Heavy Escort", "TORP", "Yela", "Grim HEX Vicinity", "2x CF-227 Badger (S2)", "3/3 Argos IX Torpedo (S9)", "2x Mirage (S1)"),
                ("ATLAS-9", "Crusader C2 Hercules", "Heavy Freight", "Logi Wing", "CARGO", "Hurston", "Everus Harbor", "2x M7A Laser Cannon", "None (696 SCU Cargo)", "2x FR-86 (S3)"),
                ("MERLIN-1", "RSI Zeus ES", "Expedition", "Logi Wing", "RECON", "MicroTech", "Port Tressler", "2x M6A Laser Cannon (S4)", "4/4 Viper III (S3)", "3x Trenta (S2)"),
                ("HYDRA-4", "Aegis Redeemer", "Gunship", "Heavy Escort", "GUNSHIP", "ArcCorp", "Baijini Point", "4x M7A Gatling Turrets (S5)", "16/16 Pioneer I (S1)", "2x FR-86 (S3)"),
                ("ORION-2", "ARGO MOLE", "Mining", "Logi Wing", "MINING", "Hurston", "HUR-L1 Halo Belt", "3x Helix II Mining Lasers", "None (96 SCU Ore)", "2x Banu Sukoran (S2)"),
                ("AEGIS-7", "RSI Polaris", "Capital", "Heavy Escort", "FLAGSHIP", "Crusader", "Orison Low Orbit", "1x Dual S6 + 4x Quad S4 Turrets", "24/28 S10 Torpedoes + 32x S3", "4x Capital Citadel"),
                ("KESTREL", "Anvil Arrow", "Light Fighter", "Bravo Wing", "SCOUT", "MicroTech", "New Babbage", "3x CF-337 Panther (S3)", "2/4 Arrow I (S1)", "1x FR-66 (S1)"),
                ("ZEPHYR", "Origin 400i", "Touring", "Logi Wing", "LOGISTICS", "ArcCorp", "Area18 Approach", "2x CF-447 Rhino (S4)", "16/16 Dominator II (S2)", "1x Rampart (S3)"),
                ("RANGER-5", "Anvil Terrapin", "Scanner", "Logi Wing", "DROPSHIP", "Hurston", "Aberdeen Orbit", "2x M4A Laser Cannon", "None", "2x Palisade (S2)"),
                ("SOLARIS", "Aegis Retaliator", "Heavy Bomber", "Heavy Escort", "TORP", "Bloom", "Orbituary Station", "5x Dual CF-337 Turrets", "6/6 Typhoons (S9 Torp)", "2x FR-76 (S2)"),
                ("FROST", "Crusader Ares Ion", "Heavy Fighter", "Bravo Wing", "ANTI-CAP", "Terminus", "Ruin Station", "1x SF7E Laser Cannon (S7)", "12/12 Viper III (S3)", "2x Rampart (S2)"),
                ("WARDEN-6", "Drake Vulture", "Salvage", "Logi Wing", "SALVAGE", "Yela", "Crusader Debris Field", "2x Abrade + 2x Cinch Scrapers", "None", "2x Palisade (S1)"),
                ("ECHO-8", "Aegis Avenger Titan", "Light Freight", "Alpha Wing", "ESCORT", "Hurston", "LOR-L2 Corridor", "1x AD4B + 2x CF-337 Panther", "4/4 TaskForce I (S1)", "2x FR-66 (S1)"),
                ("SPECTRE", "Esperia Talon", "Light Fighter", "Bravo Wing", "SCOUT", "MicroTech", "Calliope Ring", "2x C-788 Ballistic Cannon", "4/4 Pioneer I (S1)", "2x Veils (S1)"),
                ("TITAN-1", "Anvil Liberator", "Carrier", "Logi Wing", "CARRIER", "Hurston", "Everus Orbit", "2x Dual S4 Turret + PDC", "Light Defensive Racks", "3x 7SA Concord (S3)"),
                ("PHOENIX", "RSI Constellation Andromeda", "Gunship", "Heavy Escort", "ESCORT", "Crusader", "Cellin Approach", "4x M7A Laser Cannon (S5)", "24/24 Marksman I + 28/28 Rattler", "1x Citadel (S3)"),
                ("DRIFT-11", "Mirai Guardian", "Heavy Fighter", "Bravo Wing", "INTERCEPT", "Crusader", "Seraphim Holding", "2x M7A Laser Cannon (S5)", "16/16 TaskForce I (S1)", "1x FR-76 (S2)"),
                ("COMET-12", "Misc Prospector", "Mining", "Logi Wing", "MINING", "Yela", "Aaron Halo Sector 4", "1x Helix I Mining Laser", "None", "2x Veils (S1)"),
                ("SIREN-14", "Cutlass Red", "Medical", "Logi Wing", "MEDEVAC", "Crusader", "Yela Asteroid Belt", "2x CF-337 Panther (S3)", "Tier 3 MedBeds Active", "1x FR-76 (S2)"),
                ("BASTION", "Aegis Hammerhead", "Corvette", "Heavy Escort", "AA-SCREEN", "Crusader", "Grim HEX Blockade", "24x CF-447 Rhino (S4 Quad)", "32/32 Thunderbolt III (S3)", "2x Parapet (S3)"),
                ("RAVEN-15", "Crusader Spirit C1", "Cargo", "Logi Wing", "LOGISTICS", "Hurston", "Dupree Industrial", "4x CF-337 Panther (S3)", "8/8 Ignite II (S2)", "1x Palisade (S2)"),
                ("VULCAN-2", "Anvil Carrack Expedition", "Expedition", "Logi Wing", "MEDEVAC", "Pyro", "Stanton-Pyro Jump Gate", "4x Dual M6A Turrets (S4)", "Tier 2 MedBed Active", "2x Rampart (S3)"),
                ("LYNX-19", "Crusader Ares Inferno", "Heavy Fighter", "Heavy Escort", "STRIKER", "Crusader", "Yela Belt", "1x SF7B Ballistic Gatling (S7)", "10/12 Marksman I (S1)", "2x FR-76 (S2)"),
            ];
            for (idx, (cs, ship, cls, sq, rl, pl, zn, wpn, msl, shd)) in roster.into_iter().enumerate() {
                if base_peers.len() >= target_count {
                    break;
                }
                let is_distress = idx == 4;
                let is_incap = idx == 13;
                let sh_pct = if is_distress { 22.0 } else if is_incap { 0.0 } else { 88.0 + ((idx * 3) % 12) as f64 };
                let hl_pct = if is_distress { 61.0 } else if is_incap { 18.0 } else { 94.0 + (idx % 6) as f64 };
                let hp_pct = if is_incap { 0.0 } else if is_distress { 75.0 } else { 100.0 };
                base_peers.push(SquadStatePacket {
                    peer_id: format!("sim_org_{idx:02}"),
                    callsign: cs.into(),
                    pilot_name: format!("Pilot-{:02}", idx + 4),
                    ship_name: ship.into(),
                    ship_class: cls.into(),
                    squad: sq.into(),
                    role: rl.into(),
                    planet: pl.into(),
                    zone: zn.into(),
                    orbit_angle_rad: ((idx as f64) * 0.65) % std::f64::consts::TAU,
                    orbit_radius: 1.45 + ((idx % 4) as f64) * 0.28,
                    shields_pct: sh_pct,
                    shield_front_pct: sh_pct,
                    shield_back_pct: sh_pct,
                    shield_left_pct: sh_pct,
                    shield_right_pct: sh_pct,
                    hull_pct: hl_pct,
                    fuel_pct: 74.0 + ((idx * 5) % 24) as f64,
                    quantum_fuel_pct: 79.0 + ((idx * 7) % 20) as f64,
                    ammo_pct: 82.0,
                    health_pct: hp_pct,
                    oxygen_pct: if is_incap { 44.0 } else { 100.0 },
                    missiles_remaining: if msl.starts_with("None") || msl.starts_with("Tier") { 0 } else { 12 },
                    missiles_max: if msl.starts_with("None") || msl.starts_with("Tier") { 0 } else { 16 },
                    weapons_summary: wpn.into(),
                    missiles_summary: msl.into(),
                    shields_summary: shd.into(),
                    power_summary: "BALANCED W33/T34/S33".into(),
                    telemetry_authority: "party_sim".into(),
                    master_mode: "SCM".into(),
                    status: if is_incap { "INCAPACITATED" } else if is_distress { "DISTRESS" } else { "PATROL" }.into(),
                    under_fire: is_distress || is_incap,
                    incapacitated: is_incap,
                    shard_id: eff_shard.clone(),
                    ..SquadStatePacket::default()
                });
            }
        }

        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel();
        *self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);
        self.packets_sent.store(base_peers.len() as u64, Ordering::Relaxed);
        self.packets_received.store(0, Ordering::Relaxed);
        self.packets_rejected.store(0, Ordering::Relaxed);
        self.connected.store(true, Ordering::Relaxed);
        self.active.store(true, Ordering::Relaxed);

        {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            g.role = "sim_host".into();
            g.invite_code = norm.clone();
            g.room_token = room_token;
            g.relay_url = "internet_free".into();
            g.active_broker = "loopback_aes256gcm_sim".into();
            g.last_error = None;
        }

        // Initial synchronous AES-256-GCM loopback ingestion so HTTP response returns immediately populated
        let now_ts = now_epoch();
        for p in &mut base_peers {
            p.timestamp = now_ts;
            if let Ok(wire) = encrypt_state_packet(p, &norm) {
                let raw = wire.to_string().into_bytes();
                ingest_encrypted_wire_bytes(self, &norm, &raw);
            }
        }

        // Keep simulated encrypted packets refreshing every 4s until stopped
        let client_arc = Arc::clone(self);
        let room_code = norm.clone();
        tokio::spawn(async move {
            let mut iv = tokio::time::interval(std::time::Duration::from_secs(4));
            iv.tick().await;
            loop {
                tokio::select! {
                    _ = &mut stop_rx => break,
                    _ = iv.tick() => {
                        if !client_arc.active.load(Ordering::Relaxed) {
                            break;
                        }
                        let ts = now_epoch();
                        for (idx, p) in base_peers.iter_mut().enumerate() {
                            p.timestamp = ts;
                            p.orbit_angle_rad = (p.orbit_angle_rad + 0.035 + (idx as f64) * 0.002) % std::f64::consts::TAU;
                            if let Ok(wire) = encrypt_state_packet(p, &room_code) {
                                let raw = wire.to_string().into_bytes();
                                ingest_encrypted_wire_bytes(&client_arc, &room_code, &raw);
                            }
                        }
                        client_arc.packets_sent.fetch_add(base_peers.len() as u64, Ordering::Relaxed);
                    }
                }
            }
        });

        Ok(self.status_json(true))
    }
}

pub struct FriendInboxService {
    active: AtomicBool,
    connected: AtomicBool,
    active_broker: Mutex<String>,
    pending_invites: Mutex<VecDeque<FriendPartyInvite>>,
    seen_nonces: Mutex<VecDeque<(String, f64)>>,
    last_error: Mutex<Option<String>>,
    stop_tx: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
}

impl Default for FriendInboxService {
    fn default() -> Self {
        Self {
            active: AtomicBool::new(false),
            connected: AtomicBool::new(false),
            active_broker: Mutex::new(String::new()),
            pending_invites: Mutex::new(VecDeque::new()),
            seen_nonces: Mutex::new(VecDeque::new()),
            last_error: Mutex::new(None),
            stop_tx: Mutex::new(None),
        }
    }
}

impl FriendInboxService {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn is_connected(&self) -> bool {
        self.active.load(Ordering::Relaxed) && self.connected.load(Ordering::Relaxed)
    }

    pub fn status_json(&self) -> Value {
        json!({
            "active": self.active.load(Ordering::Relaxed),
            "connected": self.is_connected(),
            "active_broker": self.active_broker.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            "last_error": self.last_error.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            "pending_count": self.list_invites().len(),
        })
    }

    pub fn list_invites(&self) -> Vec<FriendPartyInvite> {
        let now = now_epoch();
        let mut g = self.pending_invites.lock().unwrap_or_else(|e| e.into_inner());
        g.retain(|i| now - i.timestamp <= 300.0);
        g.iter().cloned().collect()
    }

    pub fn pop_invite(&self, invite_id: &str) -> Option<FriendPartyInvite> {
        let mut g = self.pending_invites.lock().unwrap_or_else(|e| e.into_inner());
        let idx = g.iter().position(|i| i.invite_id == invite_id)?;
        g.remove(idx)
    }

    pub fn stop(&self) {
        self.active.store(false, Ordering::Relaxed);
        self.connected.store(false, Ordering::Relaxed);
        if let Some(tx) = self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = tx.send(());
        }
    }

    pub fn start(
        self: &Arc<Self>,
        my_friend_code: &str,
        broker_override: Option<&str>,
        ws_tx: broadcast::Sender<String>,
    ) {
        self.stop();
        let norm_code = normalize_invite_code(my_friend_code);
        let Ok((inbox_token, _)) = derive_friend_inbox_keys(&norm_code) else {
            return;
        };
        let pool = resolve_mqtt_broker_pool(broker_override);
        let topic = format!("aether/sc/inbox/{inbox_token}");
        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel();
        *self.stop_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop_tx);
        self.active.store(true, Ordering::Relaxed);
        let svc = Arc::clone(self);

        tokio::spawn(async move {
            let mut idx = 0usize;
            loop {
                if !svc.active.load(Ordering::Relaxed) {
                    break;
                }
                svc.connected.store(false, Ordering::Relaxed);
                let broker_url = pool
                    .get(idx % pool.len().max(1))
                    .cloned()
                    .unwrap_or_else(|| "wss://broker.emqx.io:8084/mqtt".into());
                let cid = format!("aether_i_{}", &Uuid::new_v4().simple().to_string()[..10]);
                match connect_mqtt_ws_and_subscribe(&broker_url, &cid, &topic).await {
                    Ok(ws_stream) => {
                        svc.connected.store(true, Ordering::Relaxed);
                        *svc.active_broker.lock().unwrap_or_else(|e| e.into_inner()) = broker_url.clone();
                        *svc.last_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
                        let (mut write, mut read) = ws_stream.split();
                        let mut ping_iv = tokio::time::interval(std::time::Duration::from_secs(20));
                        loop {
                            tokio::select! {
                                _ = &mut stop_rx => {
                                    let _ = write.close().await;
                                    return;
                                }
                                _ = ping_iv.tick() => {
                                    if write.send(WsMessage::Binary(mqtt_encode_pingreq().to_vec().into())).await.is_err() {
                                        break;
                                    }
                                }
                                msg = read.next() => {
                                    match msg {
                                        Some(Ok(WsMessage::Binary(b))) => {
                                            for (pt, _t, payload) in mqtt_decode_packets(&b) {
                                                if pt != 0x30 || payload.len() > MAX_WIRE_BYTES {
                                                    continue;
                                                }
                                                let Ok(wire_val) = serde_json::from_slice::<Value>(&payload) else {
                                                    continue;
                                                };
                                                let parsed = {
                                                    let mut seen = svc.seen_nonces.lock().unwrap_or_else(|e| e.into_inner());
                                                    decrypt_friend_invite(&wire_val, &norm_code, 60.0, Some(&mut seen))
                                                };
                                                if let Ok(inv) = parsed {
                                                    let mut q = svc.pending_invites.lock().unwrap_or_else(|e| e.into_inner());
                                                    let now = now_epoch();
                                                    q.retain(|i| now - i.timestamp <= 300.0 && i.invite_id != inv.invite_id);
                                                    while q.len() >= MAX_PENDING_INVITES {
                                                        q.pop_front();
                                                    }
                                                    q.push_back(inv.clone());
                                                    drop(q);
                                                    let _ = ws_tx.send(json!({
                                                        "type": "party_invite_received",
                                                        "invite": inv,
                                                    }).to_string());
                                                }
                                            }
                                        }
                                        Some(Ok(WsMessage::Close(_))) | Some(Err(_)) | None => break,
                                        Some(Ok(_)) => {}
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        *svc.last_error.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(format!("Inbox reconnect pending ({broker_url}): {e}"));
                    }
                }
                svc.connected.store(false, Ordering::Relaxed);
                idx = idx.wrapping_add(1);
                tokio::select! {
                    _ = &mut stop_rx => return,
                    _ = tokio::time::sleep(std::time::Duration::from_secs(3)) => {}
                }
            }
        });
    }

    pub async fn send_invite(
        target_friend_code: &str,
        inv: &FriendPartyInvite,
        broker_override: Option<&str>,
    ) -> Result<String, String> {
        let (inbox_token, wire) = encrypt_friend_invite(inv, target_friend_code)?;
        let topic = format!("aether/sc/inbox/{inbox_token}");
        let bytes = wire.to_string().into_bytes();
        if bytes.len() > MAX_WIRE_BYTES {
            return Err("Encrypted invite exceeded wire cap.".into());
        }
        let pool = resolve_mqtt_broker_pool(broker_override);
        let mut last_err = String::from("No MQTT broker reachable.");
        for broker_url in &pool {
            let cid = format!("aether_tx_{}", &Uuid::new_v4().simple().to_string()[..10]);
            match connect_mqtt_ws_and_subscribe(broker_url, &cid, "").await {
                Ok(mut ws) => {
                    let frame = mqtt_encode_publish(&topic, &bytes);
                    match ws.send(WsMessage::Binary(frame.into())).await {
                        Ok(_) => {
                            let _ = ws.flush().await;
                            let _ = ws.close(None).await;
                            return Ok(broker_url.clone());
                        }
                        Err(e) => {
                            last_err = format!("Publish failed ({broker_url}): {e}");
                        }
                    }
                }
                Err(e) => {
                    last_err = e;
                }
            }
        }
        Err(last_err)
    }
}
