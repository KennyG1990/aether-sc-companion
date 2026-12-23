//! Star Citizen 5.0 Native HTTP/2 Cleartext (h2c) gRPC Client & Exact `sc.game.telemetry.v1` Wire Codec.
//!
//! 100% EAC-Safe: connects strictly to loopback (`127.0.0.1:2942` / `localhost`) over CIG's official
//! local gRPC Telemetry Server (`TelemetryStream`, `ListTriggerableActions`, `TriggerGameAction`),
//! authenticating with `authorization: Bearer <passphrase>` and decoding RFC 7541 HPACK headers.

use crate::security::is_loopback_endpoint;
use crate::telemetry::gamelog::map_raw_location;
use crate::telemetry::simulator::ShipTelemetry;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const MAX_PROTO_DEPTH: usize = 8;
pub const MAX_GRPC_FRAME_BYTES: usize = 1_048_576;
pub const TELEMETRY_SERVICE_PATH: &str = "/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream";
pub const LIST_ACTIONS_SERVICE_PATH: &str = "/sc.game.telemetry.v1.GameTelemetryService/ListTriggerableActions";
pub const TRIGGER_ACTION_SERVICE_PATH: &str = "/sc.game.telemetry.v1.GameTelemetryService/TriggerGameAction";

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn sanitize_token(raw: &str, max_len: usize) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_control() {
            continue;
        }
        out.push(ch);
        if out.chars().count() >= max_len {
            break;
        }
    }
    out.trim().to_string()
}

pub fn validate_telemetry_passphrase(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.len() > 128 {
        return Err("Star Citizen 5.0 telemetry passphrase must be at most 128 ASCII characters.".into());
    }
    if !trimmed.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return Err("Telemetry passphrase must contain printable ASCII characters with no spaces at ends.".into());
    }
    Ok(trimmed.to_string())
}

// =========================================================================
// Protobuf Wire Codec
// =========================================================================

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64, String> {
    let mut val = 0u64;
    let mut shift = 0u32;
    for _ in 0..10 {
        if *pos >= buf.len() {
            return Err("truncated protobuf varint".into());
        }
        let b = buf[*pos];
        *pos += 1;
        val |= ((b & 0x7f) as u64) << shift;
        if (b & 0x80) == 0 {
            return Ok(val);
        }
        shift += 7;
    }
    Err("malformed 10+ byte varint".into())
}

fn push_varint(mut v: u64, out: &mut Vec<u8>) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

fn read_f32(buf: &[u8], pos: &mut usize) -> Result<f32, String> {
    if *pos + 4 > buf.len() {
        return Err("truncated protobuf fixed32".into());
    }
    let v = f32::from_le_bytes([buf[*pos], buf[*pos + 1], buf[*pos + 2], buf[*pos + 3]]);
    *pos += 4;
    Ok(if v.is_finite() { v } else { 0.0 })
}

fn read_f64(buf: &[u8], pos: &mut usize) -> Result<f64, String> {
    if *pos + 8 > buf.len() {
        return Err("truncated protobuf fixed64".into());
    }
    let v = f64::from_le_bytes([
        buf[*pos],
        buf[*pos + 1],
        buf[*pos + 2],
        buf[*pos + 3],
        buf[*pos + 4],
        buf[*pos + 5],
        buf[*pos + 6],
        buf[*pos + 7],
    ]);
    *pos += 8;
    Ok(if v.is_finite() { v } else { 0.0 })
}

fn read_len_delimited<'a>(buf: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    let len = read_varint(buf, pos)? as usize;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| "protobuf length overflow".to_string())?;
    if end > buf.len() {
        return Err("truncated length-delimited field".into());
    }
    let slice = &buf[*pos..end];
    *pos = end;
    Ok(slice)
}

fn skip_field(wire_type: u8, buf: &[u8], pos: &mut usize) -> Result<(), String> {
    match wire_type {
        0 => {
            let _ = read_varint(buf, pos)?;
        }
        1 => {
            if *pos + 8 > buf.len() {
                return Err("truncated fixed64".into());
            }
            *pos += 8;
        }
        2 => {
            let _ = read_len_delimited(buf, pos)?;
        }
        5 => {
            if *pos + 4 > buf.len() {
                return Err("truncated fixed32".into());
            }
            *pos += 4;
        }
        _ => return Err(format!("unsupported wire_type {wire_type}")),
    }
    Ok(())
}

// =========================================================================
// Star Citizen 5.0 `sc.game.telemetry.v1` Domain Structs
// =========================================================================

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigGauge {
    pub current: f64,
    pub max: f64,
}

impl CigGauge {
    pub fn normalized_pct(&self) -> f64 {
        if !self.current.is_finite() {
            return 0.0;
        }
        if self.max.is_finite() && self.max > 0.0 {
            ((self.current / self.max) * 100.0).clamp(0.0, 100.0)
        } else {
            self.current.clamp(0.0, 100.0)
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigAnnunciators {
    pub pwr: i32,
    pub wpn: i32,
    pub thr: i32,
    pub shld: i32,
    pub cool: i32,
    pub qdrv: i32,
    pub radr: i32,
    pub prox: i32,
    pub hit: i32,
    pub misl: i32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigVehiclePowerState {
    pub powerplants: bool,
    pub engines: bool,
    pub weapons: bool,
    pub coolers: bool,
    pub life_support: bool,
    pub gravity_generators: bool,
    pub sensors: bool,
    pub shield_generators: bool,
    pub shield_emitters: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigVehicleShields {
    pub level: f64,
    pub faces: Vec<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigMasterModeState {
    pub mode: i32,
    pub spooled: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigLocationName {
    pub id: String,
    pub display_name: String,
}

impl CigLocationName {
    fn best_label(&self) -> String {
        if !self.display_name.is_empty() {
            self.display_name.clone()
        } else {
            self.id.clone()
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigQuantumTravelState {
    pub state: i32,
    pub spool_ratio: f64,
    pub calibration_ratio: f64,
    pub destination: Option<CigLocationName>,
    pub eta_seconds: Option<f64>,
    pub remaining_distance_m: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigWeaponState {
    pub name: String,
    pub is_powered: bool,
    pub ready_to_fire: bool,
    pub contained_in_preset: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigActorLocation {
    pub hierarchy: Vec<CigLocationName>,
    pub jurisdiction: Option<CigLocationName>,
    pub armistice_zone: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigTrackedContract {
    pub revision: u32,
    pub contract_id: String,
    pub title: String,
    pub giver_name: String,
    pub current_objective: String,
    pub objectives_completed: u32,
    pub objectives_total: u32,
    pub ends_at_unix_ms: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigActorEnvironment {
    pub external_temperature_c: Option<f64>,
    pub ambient_radiation_rate: Option<f64>,
    pub breathable_atmosphere: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigGameDebugInfo {
    pub fps: Option<f64>,
    pub server_fps: Option<f64>,
    pub ping_ms: Option<f64>,
    pub packet_loss_percent: Option<f64>,
    pub shard_id: Option<String>,
    pub shard_name: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigGameFrame {
    pub state: i32,
    pub menu_open: bool,
    pub game_mode: String,
    pub debug: Option<CigGameDebugInfo>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigTriggerableAction {
    pub action_name: String,
    pub category: String,
    pub holdable: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigTriggerActionResult {
    pub ok: bool,
    pub status_code: i32,
    pub status_label: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CigLiveTelemetryDelta {
    pub frame_sequence: Option<u64>,
    pub game_time_unix_ms: Option<i64>,
    pub vehicle_name: Option<String>,
    pub vehicle_class: Option<String>,
    pub manufacturer: Option<String>,
    pub vehicle_type: Option<i32>,
    pub lights_enabled: Option<bool>,
    pub doors_open: Option<bool>,
    pub doors_locked: Option<bool>,
    pub is_landed: Option<bool>,
    pub gear_state: Option<i32>,
    pub vtol_state: Option<i32>,
    pub ifcs_coupled: Option<bool>,
    pub ifcs_cruise: Option<bool>,
    pub speed: Option<f64>,
    pub hydrogen_fuel: Option<f64>,
    pub quantum_fuel: Option<f64>,
    pub g_force: Option<f64>,
    pub boost_engaged: Option<bool>,
    pub altitude: Option<f64>,
    pub radar_altitude: Option<f64>,
    pub vertical_speed: Option<f64>,
    pub atmospheric_density: Option<f64>,
    pub heading: Option<f64>,
    pub annunciators: Option<CigAnnunciators>,
    pub vehicle_power: Option<CigVehiclePowerState>,
    pub vehicle_shields: Option<CigVehicleShields>,
    pub vehicle_health: Option<f64>,
    pub master_mode: Option<CigMasterModeState>,
    pub quantum_travel: Option<CigQuantumTravelState>,
    pub weapons_preset_index: Option<u32>,
    pub weapons_preset_name: Option<String>,
    pub weapons: Vec<CigWeaponState>,
    pub gimbals_locked: Option<bool>,
    pub decoy_count: Option<u32>,
    pub noise_count: Option<u32>,
    pub events: Vec<i32>,
    pub health: Option<CigGauge>,
    pub oxygen: Option<CigGauge>,
    pub hunger: Option<CigGauge>,
    pub thirst: Option<CigGauge>,
    pub body_temperature_c: Option<f64>,
    pub heart_rate: Option<f64>,
    pub gravity: Option<f64>,
    pub pressure: Option<f64>,
    pub intoxication_level: Option<i32>,
    pub locomotion: Option<i32>,
    pub crew_role: Option<i32>,
    pub seat_name: Option<String>,
    pub uec_balance: Option<i64>,
    pub operator_mode: Option<i32>,
    pub location: Option<CigActorLocation>,
    pub tracked_contract: Option<CigTrackedContract>,
    pub crime_stat: Option<u32>,
    pub player_name: Option<String>,
    pub environment: Option<CigActorEnvironment>,
    pub light_amplification: Option<bool>,
    pub game: Option<CigGameFrame>,
}

// =========================================================================
// Nested Protobuf Decoders
// =========================================================================

fn decode_gauge(buf: &[u8], depth: usize) -> Result<CigGauge, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut g = CigGauge::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = (tag >> 3) as u32;
        let wire = (tag & 0x07) as u8;
        match (field, wire) {
            (1, 5) => g.current = read_f32(buf, &mut pos)? as f64,
            (2, 5) => g.max = read_f32(buf, &mut pos)? as f64,
            _ => skip_field(wire, buf, &mut pos)?,
        }
    }
    Ok(g)
}

fn decode_availability_active(buf: &[u8], depth: usize) -> Result<Option<bool>, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut pos = 0;
    let mut enabled: Option<bool> = None;
    let mut active: Option<bool> = None;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = (tag >> 3) as u32;
        let wire = (tag & 0x07) as u8;
        match (field, wire) {
            (1, 0) => enabled = Some(read_varint(buf, &mut pos)? != 0),
            (2, 0) => active = Some(read_varint(buf, &mut pos)? != 0),
            _ => skip_field(wire, buf, &mut pos)?,
        }
    }
    Ok(active.or(enabled))
}

fn decode_location_name(buf: &[u8], depth: usize) -> Result<CigLocationName, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut loc = CigLocationName::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 2) => loc.id = sanitize_token(&String::from_utf8_lossy(read_len_delimited(buf, &mut pos)?), 96),
            (2, 2) => loc.display_name = sanitize_token(&String::from_utf8_lossy(read_len_delimited(buf, &mut pos)?), 96),
            (_, w) => skip_field(w, buf, &mut pos)?,
        }
    }
    Ok(loc)
}

fn decode_vehicle_power_state(buf: &[u8], depth: usize) -> Result<CigVehiclePowerState, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut p = CigVehiclePowerState::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 0) => p.powerplants = read_varint(buf, &mut pos)? != 0,
            (2, 0) => p.engines = read_varint(buf, &mut pos)? != 0,
            (3, 0) => p.weapons = read_varint(buf, &mut pos)? != 0,
            (4, 0) => p.coolers = read_varint(buf, &mut pos)? != 0,
            (5, 0) => p.life_support = read_varint(buf, &mut pos)? != 0,
            (6, 0) => p.gravity_generators = read_varint(buf, &mut pos)? != 0,
            (7, 0) => p.sensors = read_varint(buf, &mut pos)? != 0,
            (8, 0) => p.shield_generators = read_varint(buf, &mut pos)? != 0,
            (9, 0) => p.shield_emitters = read_varint(buf, &mut pos)? != 0,
            (_, w) => skip_field(w, buf, &mut pos)?,
        }
    }
    Ok(p)
}

fn decode_vehicle_shields(buf: &[u8], depth: usize) -> Result<CigVehicleShields, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut s = CigVehicleShields::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 5) => s.level = read_f32(buf, &mut pos)? as f64,
            // Proto3 repeated float uses packed wire=2 by default, but also handle unpacked wire=5.
            (2, 2) => {
                let packed = read_len_delimited(buf, &mut pos)?;
                let mut pp = 0;
                while pp + 4 <= packed.len() && s.faces.len() < 16 {
                    s.faces.push(read_f32(packed, &mut pp)? as f64);
                }
            }
            (2, 5) => {
                let v = read_f32(buf, &mut pos)? as f64;
                if s.faces.len() < 16 {
                    s.faces.push(v);
                }
            }
            (_, w) => skip_field(w, buf, &mut pos)?,
        }
    }
    Ok(s)
}

fn decode_quantum_travel(buf: &[u8], depth: usize) -> Result<CigQuantumTravelState, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut qt = CigQuantumTravelState::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 0) => qt.state = read_varint(buf, &mut pos)? as i32,
            (2, 5) => qt.spool_ratio = read_f32(buf, &mut pos)? as f64,
            (3, 5) => qt.calibration_ratio = read_f32(buf, &mut pos)? as f64,
            (4, 2) => qt.destination = Some(decode_location_name(read_len_delimited(buf, &mut pos)?, depth + 1)?),
            (5, 5) => qt.eta_seconds = Some(read_f32(buf, &mut pos)? as f64),
            (6, 1) => qt.remaining_distance_m = Some(read_f64(buf, &mut pos)?),
            (_, w) => skip_field(w, buf, &mut pos)?,
        }
    }
    Ok(qt)
}

fn decode_vehicle_state(buf: &[u8], delta: &mut CigLiveTelemetryDelta, depth: usize) -> Result<(), String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = (tag >> 3) as u32;
        let wire = (tag & 0x07) as u8;
        match (field, wire) {
            (1, 2) => {
                let s = sanitize_token(&String::from_utf8_lossy(read_len_delimited(buf, &mut pos)?), 96);
                if !s.is_empty() {
                    delta.vehicle_name = Some(s);
                }
            }
            (2, 2) => {
                let s = sanitize_token(&String::from_utf8_lossy(read_len_delimited(buf, &mut pos)?), 96);
                if !s.is_empty() {
                    delta.vehicle_class = Some(s);
                }
            }
            (3, 2) => {
                let s = sanitize_token(&String::from_utf8_lossy(read_len_delimited(buf, &mut pos)?), 64);
                if !s.is_empty() {
                    delta.manufacturer = Some(s);
                }
            }
            (4, 0) => delta.vehicle_type = Some(read_varint(buf, &mut pos)? as i32),
            (5, 0) => delta.lights_enabled = Some(read_varint(buf, &mut pos)? != 0),
            (6, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut sp = 0;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 0) => {
                            let v = read_varint(sub, &mut sp)? as i32;
                            if v == 1 {
                                delta.doors_open = Some(true);
                            } else if v == 2 {
                                delta.doors_open = Some(false);
                            }
                        }
                        (2, 0) => {
                            let v = read_varint(sub, &mut sp)? as i32;
                            if v == 2 {
                                delta.doors_locked = Some(true);
                            } else if v == 1 {
                                delta.doors_locked = Some(false);
                            }
                        }
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            (7, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut ann = delta.annunciators.clone().unwrap_or_default();
                let mut sp = 0;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 0) => ann.pwr = read_varint(sub, &mut sp)? as i32,
                        (2, 0) => ann.wpn = read_varint(sub, &mut sp)? as i32,
                        (3, 0) => ann.thr = read_varint(sub, &mut sp)? as i32,
                        (4, 0) => ann.shld = read_varint(sub, &mut sp)? as i32,
                        (5, 0) => ann.cool = read_varint(sub, &mut sp)? as i32,
                        (6, 0) => ann.qdrv = read_varint(sub, &mut sp)? as i32,
                        (7, 0) => ann.radr = read_varint(sub, &mut sp)? as i32,
                        (8, 0) => ann.prox = read_varint(sub, &mut sp)? as i32,
                        (9, 0) => ann.hit = read_varint(sub, &mut sp)? as i32,
                        (10, 0) => ann.misl = read_varint(sub, &mut sp)? as i32,
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
                delta.annunciators = Some(ann);
            }
            (8, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                decode_vehicle_flight(sub, delta, depth + 1)?;
            }
            (9, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                delta.vehicle_power = Some(decode_vehicle_power_state(sub, depth + 1)?);
            }
            (10, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                delta.vehicle_shields = Some(decode_vehicle_shields(sub, depth + 1)?);
            }
            (11, 5) => delta.vehicle_health = Some(read_f32(buf, &mut pos)? as f64),
            (12, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut mm = CigMasterModeState::default();
                let mut mp = 0;
                while mp < sub.len() {
                    let t = read_varint(sub, &mut mp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 0) => mm.mode = read_varint(sub, &mut mp)? as i32,
                        (2, 0) => mm.spooled = read_varint(sub, &mut mp)? != 0,
                        (_, w) => skip_field(w, sub, &mut mp)?,
                    }
                }
                delta.master_mode = Some(mm);
            }
            (13, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                delta.quantum_travel = Some(decode_quantum_travel(sub, depth + 1)?);
            }
            _ => skip_field(wire, buf, &mut pos)?,
        }
    }
    Ok(())
}

fn decode_vehicle_flight(buf: &[u8], delta: &mut CigLiveTelemetryDelta, depth: usize) -> Result<(), String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = (tag >> 3) as u32;
        let wire = (tag & 0x07) as u8;
        match (field, wire) {
            (1, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut sp = 0;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 0) => delta.is_landed = Some(read_varint(sub, &mut sp)? != 0),
                        (2, 0) => delta.gear_state = Some(read_varint(sub, &mut sp)? as i32),
                        (3, 0) => delta.vtol_state = Some(read_varint(sub, &mut sp)? as i32),
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            (2, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut sp = 0;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 2) => {
                            let av = read_len_delimited(sub, &mut sp)?;
                            delta.ifcs_coupled = decode_availability_active(av, depth + 1)?;
                        }
                        (5, 2) => {
                            let av = read_len_delimited(sub, &mut sp)?;
                            delta.ifcs_cruise = decode_availability_active(av, depth + 1)?;
                        }
                        (19, 0) => delta.light_amplification = Some(read_varint(sub, &mut sp)? != 0),
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            (3, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut sp = 0;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 5) => delta.speed = Some(read_f32(sub, &mut sp)? as f64),
                        (2, 5) => delta.hydrogen_fuel = Some(read_f32(sub, &mut sp)? as f64),
                        (3, 5) => delta.quantum_fuel = Some(read_f32(sub, &mut sp)? as f64),
                        (4, 2) => {
                            let gm = decode_gauge(read_len_delimited(sub, &mut sp)?, depth + 1)?;
                            delta.g_force = Some(gm.current);
                        }
                        (5, 2) => {
                            let bst = read_len_delimited(sub, &mut sp)?;
                            let mut bp = 0;
                            while bp < bst.len() {
                                let bt = read_varint(bst, &mut bp)?;
                                match ((bt >> 3) as u32, (bt & 0x07) as u8) {
                                    (1, 0) => delta.boost_engaged = Some(read_varint(bst, &mut bp)? != 0),
                                    (_, w) => skip_field(w, bst, &mut bp)?,
                                }
                            }
                        }
                        (6, 5) => delta.altitude = Some(read_f32(sub, &mut sp)? as f64),
                        (7, 5) => delta.radar_altitude = Some(read_f32(sub, &mut sp)? as f64),
                        (8, 5) => delta.vertical_speed = Some(read_f32(sub, &mut sp)? as f64),
                        (9, 5) => delta.atmospheric_density = Some(read_f32(sub, &mut sp)? as f64),
                        (10, 5) => delta.heading = Some(read_f32(sub, &mut sp)? as f64),
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            _ => skip_field(wire, buf, &mut pos)?,
        }
    }
    Ok(())
}

fn decode_weapons_frame(buf: &[u8], delta: &mut CigLiveTelemetryDelta, depth: usize) -> Result<(), String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = (tag >> 3) as u32;
        let wire = (tag & 0x07) as u8;
        match (field, wire) {
            (1, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut sp = 0;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (8, 0) => delta.gimbals_locked = Some(read_varint(sub, &mut sp)? != 0),
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            (2, 0) => delta.weapons_preset_index = Some(read_varint(buf, &mut pos)? as u32),
            (3, 2) => {
                let s = sanitize_token(&String::from_utf8_lossy(read_len_delimited(buf, &mut pos)?), 64);
                if !s.is_empty() {
                    delta.weapons_preset_name = Some(s);
                }
            }
            (4, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                if delta.weapons.len() < 32 {
                    let mut ws = CigWeaponState::default();
                    let mut wp = 0;
                    while wp < sub.len() {
                        let t = read_varint(sub, &mut wp)?;
                        match ((t >> 3) as u32, (t & 0x07) as u8) {
                            (1, 2) => ws.name = sanitize_token(&String::from_utf8_lossy(read_len_delimited(sub, &mut wp)?), 64),
                            (2, 0) => ws.is_powered = read_varint(sub, &mut wp)? != 0,
                            (3, 0) => ws.ready_to_fire = read_varint(sub, &mut wp)? != 0,
                            (4, 0) => ws.contained_in_preset = read_varint(sub, &mut wp)? != 0,
                            (_, w) => skip_field(w, sub, &mut wp)?,
                        }
                    }
                    if !ws.name.is_empty() {
                        delta.weapons.push(ws);
                    }
                }
            }
            (5, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut sp = 0;
                let mut cm_type = 0i32;
                let mut amount = 0u32;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 0) => cm_type = read_varint(sub, &mut sp)? as i32,
                        (2, 0) => amount = read_varint(sub, &mut sp)? as u32,
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
                if cm_type == 1 {
                    delta.decoy_count = Some(amount);
                } else if cm_type == 2 {
                    delta.noise_count = Some(amount);
                }
            }
            _ => skip_field(wire, buf, &mut pos)?,
        }
    }
    Ok(())
}

fn decode_actor_location(buf: &[u8], depth: usize) -> Result<CigActorLocation, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut loc = CigActorLocation::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                if loc.hierarchy.len() < 16 {
                    loc.hierarchy.push(decode_location_name(sub, depth + 1)?);
                }
            }
            (2, 2) => loc.jurisdiction = Some(decode_location_name(read_len_delimited(buf, &mut pos)?, depth + 1)?),
            (3, 0) => loc.armistice_zone = read_varint(buf, &mut pos)? != 0,
            (_, w) => skip_field(w, buf, &mut pos)?,
        }
    }
    Ok(loc)
}

fn decode_actor_contract(buf: &[u8], depth: usize) -> Result<CigTrackedContract, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut c = CigTrackedContract::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 0) => c.revision = read_varint(buf, &mut pos)? as u32,
            (2, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut dp = 0;
                while dp < sub.len() {
                    let dt = read_varint(sub, &mut dp)?;
                    match ((dt >> 3) as u32, (dt & 0x07) as u8) {
                        (1, 2) => c.contract_id = sanitize_token(&String::from_utf8_lossy(read_len_delimited(sub, &mut dp)?), 64),
                        (2, 2) => c.title = sanitize_token(&String::from_utf8_lossy(read_len_delimited(sub, &mut dp)?), 120),
                        (3, 2) => c.giver_name = sanitize_token(&String::from_utf8_lossy(read_len_delimited(sub, &mut dp)?), 64),
                        (4, 2) => {
                            let obj = read_len_delimited(sub, &mut dp)?;
                            let mut op = 0;
                            while op < obj.len() {
                                let ot = read_varint(obj, &mut op)?;
                                match ((ot >> 3) as u32, (ot & 0x07) as u8) {
                                    (1, 2) => c.current_objective = sanitize_token(&String::from_utf8_lossy(read_len_delimited(obj, &mut op)?), 160),
                                    (_, w) => skip_field(w, obj, &mut op)?,
                                }
                            }
                        }
                        (5, 0) => c.objectives_completed = read_varint(sub, &mut dp)? as u32,
                        (6, 0) => c.objectives_total = read_varint(sub, &mut dp)? as u32,
                        (7, 0) => c.ends_at_unix_ms = Some(read_varint(sub, &mut dp)? as i64),
                        (_, w) => skip_field(w, sub, &mut dp)?,
                    }
                }
            }
            (_, w) => skip_field(w, buf, &mut pos)?,
        }
    }
    Ok(c)
}

fn decode_actor_frame(buf: &[u8], delta: &mut CigLiveTelemetryDelta, depth: usize) -> Result<(), String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = (tag >> 3) as u32;
        let wire = (tag & 0x07) as u8;
        match (field, wire) {
            (1, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut sp = 0;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 2) => delta.health = Some(decode_gauge(read_len_delimited(sub, &mut sp)?, depth + 1)?),
                        (2, 2) => delta.oxygen = Some(decode_gauge(read_len_delimited(sub, &mut sp)?, depth + 1)?),
                        (3, 2) => delta.hunger = Some(decode_gauge(read_len_delimited(sub, &mut sp)?, depth + 1)?),
                        (4, 2) => delta.thirst = Some(decode_gauge(read_len_delimited(sub, &mut sp)?, depth + 1)?),
                        (5, 2) => {
                            let bt = decode_gauge(read_len_delimited(sub, &mut sp)?, depth + 1)?;
                            delta.body_temperature_c = Some(bt.current);
                        }
                        (7, 5) => delta.heart_rate = Some(read_f32(sub, &mut sp)? as f64),
                        (8, 5) => delta.gravity = Some(read_f32(sub, &mut sp)? as f64),
                        (9, 5) => delta.pressure = Some(read_f32(sub, &mut sp)? as f64),
                        (10, 0) => delta.intoxication_level = Some(read_varint(sub, &mut sp)? as i32),
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            (2, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut sp = 0;
                while sp < sub.len() {
                    let t = read_varint(sub, &mut sp)?;
                    match ((t >> 3) as u32, (t & 0x07) as u8) {
                        (1, 0) => delta.locomotion = Some(read_varint(sub, &mut sp)? as i32),
                        (2, 0) => delta.crew_role = Some(read_varint(sub, &mut sp)? as i32),
                        (3, 2) => {
                            let s = sanitize_token(&String::from_utf8_lossy(read_len_delimited(sub, &mut sp)?), 64);
                            if !s.is_empty() {
                                delta.seat_name = Some(s);
                            }
                        }
                        (4, 0) => delta.uec_balance = Some(read_varint(sub, &mut sp)? as i64),
                        (5, 0) => delta.operator_mode = Some(read_varint(sub, &mut sp)? as i32),
                        (6, 2) => delta.location = Some(decode_actor_location(read_len_delimited(sub, &mut sp)?, depth + 1)?),
                        (7, 2) => delta.tracked_contract = Some(decode_actor_contract(read_len_delimited(sub, &mut sp)?, depth + 1)?),
                        (8, 0) => delta.crime_stat = Some(read_varint(sub, &mut sp)? as u32),
                        (9, 2) => {
                            let s = sanitize_token(&String::from_utf8_lossy(read_len_delimited(sub, &mut sp)?), 64);
                            if !s.is_empty() {
                                delta.player_name = Some(s);
                            }
                        }
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            (3, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut env = CigActorEnvironment::default();
                let mut ep = 0;
                while ep < sub.len() {
                    let et = read_varint(sub, &mut ep)?;
                    match ((et >> 3) as u32, (et & 0x07) as u8) {
                        (1, 5) => env.external_temperature_c = Some(read_f32(sub, &mut ep)? as f64),
                        (2, 5) => env.ambient_radiation_rate = Some(read_f32(sub, &mut ep)? as f64),
                        (3, 0) => env.breathable_atmosphere = Some(read_varint(sub, &mut ep)? != 0),
                        (_, w) => skip_field(w, sub, &mut ep)?,
                    }
                }
                delta.environment = Some(env);
            }
            _ => skip_field(wire, buf, &mut pos)?,
        }
    }
    Ok(())
}

fn decode_game_frame(buf: &[u8], depth: usize) -> Result<CigGameFrame, String> {
    if depth >= MAX_PROTO_DEPTH {
        return Err("protobuf max depth exceeded".into());
    }
    let mut gf = CigGameFrame::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 0) => gf.state = read_varint(buf, &mut pos)? as i32,
            (2, 0) => gf.menu_open = read_varint(buf, &mut pos)? != 0,
            (3, 2) => gf.game_mode = sanitize_token(&String::from_utf8_lossy(read_len_delimited(buf, &mut pos)?), 64),
            (5, 2) => {
                let sub = read_len_delimited(buf, &mut pos)?;
                let mut dbg = CigGameDebugInfo::default();
                let mut dp = 0;
                while dp < sub.len() {
                    let dt = read_varint(sub, &mut dp)?;
                    match ((dt >> 3) as u32, (dt & 0x07) as u8) {
                        (1, 5) => dbg.fps = Some(read_f32(sub, &mut dp)? as f64),
                        (7, 2) => {
                            let net = read_len_delimited(sub, &mut dp)?;
                            let mut np = 0;
                            while np < net.len() {
                                let nt = read_varint(net, &mut np)?;
                                match ((nt >> 3) as u32, (nt & 0x07) as u8) {
                                    (1, 5) => dbg.ping_ms = Some(read_f32(net, &mut np)? as f64),
                                    (2, 5) => dbg.packet_loss_percent = Some(read_f32(net, &mut np)? as f64),
                                    (_, w) => skip_field(w, net, &mut np)?,
                                }
                            }
                        }
                        (8, 2) => {
                            let srv = read_len_delimited(sub, &mut dp)?;
                            let mut sp = 0;
                            while sp < srv.len() {
                                let st = read_varint(srv, &mut sp)?;
                                match ((st >> 3) as u32, (st & 0x07) as u8) {
                                    (1, 5) => dbg.server_fps = Some(read_f32(srv, &mut sp)? as f64),
                                    (_, w) => skip_field(w, srv, &mut sp)?,
                                }
                            }
                        }
                        (10, 2) => dbg.shard_id = Some(sanitize_token(&String::from_utf8_lossy(read_len_delimited(sub, &mut dp)?), 64)),
                        (11, 2) => dbg.shard_name = Some(sanitize_token(&String::from_utf8_lossy(read_len_delimited(sub, &mut dp)?), 64)),
                        (_, w) => skip_field(w, sub, &mut dp)?,
                    }
                }
                gf.debug = Some(dbg);
            }
            (_, w) => skip_field(w, buf, &mut pos)?,
        }
    }
    Ok(gf)
}

/// Decodes a single `sc.game.telemetry.v1.TelemetryStreamResponse` protobuf payload cleanly.
pub fn decode_telemetry_stream_response(buf: &[u8]) -> Result<CigLiveTelemetryDelta, String> {
    let mut delta = CigLiveTelemetryDelta::default();
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_varint(buf, &mut pos)?;
        let field = (tag >> 3) as u32;
        let wire = (tag & 0x07) as u8;
        match (field, wire) {
            (1, 2) => {
                // FrameHeader
                let hf = read_len_delimited(buf, &mut pos)?;
                let mut hp = 0;
                while hp < hf.len() {
                    let ht = read_varint(hf, &mut hp)?;
                    match ((ht >> 3) as u32, (ht & 0x07) as u8) {
                        (1, 0) => delta.frame_sequence = Some(read_varint(hf, &mut hp)?),
                        (2, 0) => delta.game_time_unix_ms = Some(read_varint(hf, &mut hp)? as i64),
                        (_, w) => skip_field(w, hf, &mut hp)?,
                    }
                }
            }
            (3, 2) => {
                // VehicleFrame { VehicleState state = 2; }
                let vf = read_len_delimited(buf, &mut pos)?;
                let mut vp = 0;
                while vp < vf.len() {
                    let vt = read_varint(vf, &mut vp)?;
                    match ((vt >> 3) as u32, (vt & 0x07) as u8) {
                        (2, 2) => decode_vehicle_state(read_len_delimited(vf, &mut vp)?, &mut delta, 1)?,
                        (_, w) => skip_field(w, vf, &mut vp)?,
                    }
                }
            }
            (4, 2) => decode_weapons_frame(read_len_delimited(buf, &mut pos)?, &mut delta, 1)?,
            (5, 2) => {
                let ef = read_len_delimited(buf, &mut pos)?;
                let mut ep = 0;
                while ep < ef.len() {
                    let et = read_varint(ef, &mut ep)?;
                    match ((et >> 3) as u32, (et & 0x07) as u8) {
                        (1, 2) => {
                            let ge = read_len_delimited(ef, &mut ep)?;
                            let mut gp = 0;
                            while gp < ge.len() {
                                let gt = read_varint(ge, &mut gp)?;
                                match ((gt >> 3) as u32, (gt & 0x07) as u8) {
                                    (1, 0) => delta.events.push(read_varint(ge, &mut gp)? as i32),
                                    (_, w) => skip_field(w, ge, &mut gp)?,
                                }
                            }
                        }
                        (_, w) => skip_field(w, ef, &mut ep)?,
                    }
                }
            }
            (6, 2) => decode_actor_frame(read_len_delimited(buf, &mut pos)?, &mut delta, 1)?,
            (8, 2) => {
                let tf = read_len_delimited(buf, &mut pos)?;
                let mut tp = 0;
                while tp < tf.len() {
                    let tt = read_varint(tf, &mut tp)?;
                    match ((tt >> 3) as u32, (tt & 0x07) as u8) {
                        (1, 0) => delta.light_amplification = Some(read_varint(tf, &mut tp)? != 0),
                        (_, w) => skip_field(w, tf, &mut tp)?,
                    }
                }
            }
            (9, 2) => delta.game = Some(decode_game_frame(read_len_delimited(buf, &mut pos)?, 1)?),
            _ => skip_field(wire, buf, &mut pos)?,
        }
    }
    Ok(delta)
}

fn normalize_fuel_pct(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    if (0.0..=1.0).contains(&v) {
        (v * 100.0).clamp(0.0, 100.0)
    } else {
        v.clamp(0.0, 100.0)
    }
}

pub fn event_type_label(ev: i32) -> &'static str {
    match ev {
        1 => "ACTOR_SPAWN",
        2 => "ACTOR_DEAD",
        3 => "ACTOR_ENTER_SEAT",
        4 => "ACTOR_LEAVE_SEAT",
        5 => "ACTOR_RESPAWN",
        6 => "ACTOR_DOWNED",
        _ => "UNKNOWN_EVENT",
    }
}

pub fn quantum_state_label(code: i32) -> &'static str {
    match code {
        1 => "OFF",
        2 => "IDLE",
        3 => "ALIGNING",
        4 => "TRAVELING",
        5 => "COOLDOWN",
        _ => "UNKNOWN",
    }
}

pub fn operator_mode_label(code: i32) -> &'static str {
    match code {
        1 => "INACTIVE",
        2 => "FLIGHT",
        3 => "COMBAT",
        4 => "TURRET",
        5 => "MISSILE",
        6 => "SCANNING",
        7 => "MINING",
        8 => "QUANTUM_NAV",
        9 => "REFUEL",
        11 => "SALVAGE",
        _ => "UNKNOWN",
    }
}

pub fn trigger_status_label(code: i32) -> &'static str {
    match code {
        1 => "OK",
        2 => "UNKNOWN_ACTION",
        3 => "MAP_INACTIVE",
        4 => "RATE_LIMITED",
        5 => "FAILED",
        6 => "HOLD_NOT_ALLOWED",
        7 => "FILTERED",
        _ => "UNSPECIFIED",
    }
}

/// Overlay live CIG 5.0 gRPC decoded fields onto `ShipTelemetry` cleanly (`source = "cig_grpc_live"`).
pub fn apply_cig_delta_to_ship(ship: &mut ShipTelemetry, delta: &CigLiveTelemetryDelta) -> Vec<Value> {
    ship.timestamp = now_epoch();
    ship.source = "cig_grpc_live".to_string();
    ship.sc50.api_schema_version = "5.0".to_string();

    if let Some(spd) = delta.speed {
        ship.speed_mps = spd.max(0.0);
    }
    if let Some(vs) = delta.vertical_speed {
        ship.vertical_speed_mps = vs;
    }
    if let Some(ralt) = delta.radar_altitude {
        ship.radar_altitude_m = ralt.max(0.0);
    } else if let Some(alt) = delta.altitude {
        ship.radar_altitude_m = alt.max(0.0);
    }
    if let Some(hdg) = delta.heading {
        ship.yaw_deg = hdg.rem_euclid(360.0);
    }
    if let Some(gf) = delta.g_force {
        ship.g_force = gf;
    }
    if let Some(h2) = delta.hydrogen_fuel {
        ship.hydrogen_fuel_pct = normalize_fuel_pct(h2);
    }
    if let Some(qt) = delta.quantum_fuel {
        ship.quantum_fuel_pct = normalize_fuel_pct(qt);
    }
    if let Some(lights) = delta.lights_enabled {
        ship.exterior_lights_on = lights;
    }
    if let Some(doors) = delta.doors_open {
        ship.doors_open = doors;
    }
    if let Some(gear) = delta.gear_state {
        if gear == 2 || gear == 3 {
            ship.landing_gear_down = true;
        } else if gear == 1 || gear == 4 {
            ship.landing_gear_down = false;
        }
    }
    if let Some(vtol) = delta.vtol_state {
        if vtol == 2 || vtol == 3 {
            ship.vtol_enabled = true;
        } else if vtol == 1 || vtol == 4 {
            ship.vtol_enabled = false;
        }
    }
    if let Some(coupled) = delta.ifcs_coupled {
        ship.flight_assist = coupled;
    }
    if let Some(cruise) = delta.ifcs_cruise {
        ship.cruise_control = cruise;
    }
    if let Some(locked) = delta.gimbals_locked {
        ship.gimbal_mode = if locked { "LOCKED" } else { "AUTO" }.to_string();
    }
    if let Some(d) = delta.decoy_count {
        ship.decoy_count = d;
    }
    if let Some(n) = delta.noise_count {
        ship.noise_count = n;
    }
    if let Some(vh) = delta.vehicle_health {
        ship.hull_pct = normalize_fuel_pct(vh);
    }
    if let Some(ref sh) = delta.vehicle_shields {
        if sh.faces.len() >= 4 {
            ship.shields.front = normalize_fuel_pct(sh.faces[0]);
            ship.shields.back = normalize_fuel_pct(sh.faces[1]);
            ship.shields.left = normalize_fuel_pct(sh.faces[2]);
            ship.shields.right = normalize_fuel_pct(sh.faces[3]);
        } else if sh.faces.len() == 2 {
            let f = normalize_fuel_pct(sh.faces[0]);
            let b = normalize_fuel_pct(sh.faces[1]);
            let side = ((f + b) * 0.5).clamp(0.0, 100.0);
            ship.shields.front = f;
            ship.shields.back = b;
            ship.shields.left = side;
            ship.shields.right = side;
        } else if sh.faces.len() == 1 {
            let v = normalize_fuel_pct(sh.faces[0]);
            ship.shields.front = v;
            ship.shields.back = v;
            ship.shields.left = v;
            ship.shields.right = v;
        } else {
            let v = normalize_fuel_pct(sh.level);
            ship.shields.front = v;
            ship.shields.back = v;
            ship.shields.left = v;
            ship.shields.right = v;
        }
    }
    if let Some(ref vp) = delta.vehicle_power {
        ship.power_state.master_on = vp.powerplants;
        ship.power_state.thrusters_on = vp.engines;
        ship.power_state.weapons_on = vp.weapons;
        ship.power_state.shields_on = vp.shield_generators && vp.shield_emitters;
        ship.power_state.coolers_on = vp.coolers;
        ship.power_state.life_support_on = vp.life_support;
        ship.power_state.gravity_generators_on = vp.gravity_generators;
        ship.power_state.sensors_on = vp.sensors;
        ship.power_state.shield_emitters_on = vp.shield_emitters;
        ship.power_state.telemetry_authority = "cig_grpc_5_0_live".to_string();
    }
    if let Some(ref ann) = delta.annunciators {
        ship.power_state.annunciators.pwr = ann.pwr;
        ship.power_state.annunciators.wpn = ann.wpn;
        ship.power_state.annunciators.thr = ann.thr;
        ship.power_state.annunciators.shld = ann.shld;
        ship.power_state.annunciators.cool = ann.cool;
        ship.power_state.annunciators.qdrv = ann.qdrv;
        if delta.vehicle_power.is_none() {
            ship.power_state.telemetry_authority = "cig_grpc_annunciators+commanded".to_string();
        }
        ship.quantum_spooling = ann.qdrv == 3 || ann.qdrv == 4;
        if ann.hit >= 5 || ann.misl >= 5 {
            ship.under_fire = true;
            ship.alert_level = "CRITICAL".to_string();
        } else if ann.hit >= 3 || ann.misl >= 3 || ann.prox >= 3 {
            ship.under_fire = true;
            ship.alert_level = "WARNING".to_string();
        } else {
            ship.under_fire = false;
            ship.alert_level = "NOMINAL".to_string();
        }
    }
    if let Some(ref mm) = delta.master_mode {
        ship.master_mode = match mm.mode {
            1 => "NAV",
            2 => "SCM",
            3 => "STEALTH",
            _ => "SCM",
        }
        .to_string();
        if mm.spooled {
            ship.quantum_spooling = true;
        }
    }
    if let Some(ref qt) = delta.quantum_travel {
        ship.sc50.quantum_state = quantum_state_label(qt.state).to_string();
        ship.sc50.quantum_spool_pct = normalize_fuel_pct(qt.spool_ratio);
        ship.sc50.quantum_calibration_pct = normalize_fuel_pct(qt.calibration_ratio);
        if let Some(ref dst) = qt.destination {
            ship.sc50.quantum_destination = dst.best_label();
        }
        ship.sc50.quantum_eta_sec = qt.eta_seconds;
        ship.sc50.quantum_remaining_m = qt.remaining_distance_m;
        ship.quantum_spooling = qt.state == 3 || qt.spool_ratio > 0.05;
        ship.in_quantum = qt.state == 4;
    } else if delta.master_mode.is_none() {
        if ship.speed_mps > 5000.0 {
            ship.in_quantum = true;
            ship.master_mode = "NAV".to_string();
        } else if ship.in_quantum && !ship.quantum_spooling {
            ship.in_quantum = false;
        }
    }

    if let Some(op) = delta.operator_mode {
        ship.sc50.operator_mode = operator_mode_label(op).to_string();
        ship.mining_mode = op == 7;
    }
    if let Some(ref loc) = delta.location {
        let labels: Vec<String> = loc
            .hierarchy
            .iter()
            .map(CigLocationName::best_label)
            .filter(|s| !s.is_empty())
            .collect();
        ship.sc50.location_hierarchy = labels.clone();
        ship.sc50.jurisdiction = loc
            .jurisdiction
            .as_ref()
            .map(CigLocationName::best_label)
            .unwrap_or_default();
        ship.sc50.armistice_zone = loc.armistice_zone;

        if let Some(deepest) = labels.last() {
            ship.zone = deepest.clone();
        }
        // Resolve celestial planet/system from hierarchy or raw IDs using canonical location mapper.
        let mut resolved_planet: Option<String> = None;
        for entry in loc.hierarchy.iter().rev() {
            for cand in [&entry.display_name, &entry.id] {
                if !cand.is_empty() {
                    let (pl, mapped_zone) = map_raw_location(cand);
                    if !pl.eq_ignore_ascii_case("Stanton") || cand.eq_ignore_ascii_case("Stanton") {
                        resolved_planet = Some(pl);
                        if labels.last().is_some_and(|d| d == cand) && mapped_zone != *cand {
                            ship.zone = mapped_zone;
                        }
                        break;
                    }
                }
            }
            if resolved_planet.is_some() {
                break;
            }
        }
        if let Some(pl) = resolved_planet {
            ship.planet = pl;
        } else if let Some(ref jur) = loc.jurisdiction {
            let (pl, _) = map_raw_location(&jur.best_label());
            if !pl.is_empty() {
                ship.planet = pl;
            }
        }
    }
    if let Some(cs) = delta.crime_stat {
        ship.sc50.crime_stat = cs;
    }
    if let Some(ref tc) = delta.tracked_contract {
        ship.sc50.tracked_contract_title = tc.title.clone();
        ship.sc50.tracked_contract_objective = tc.current_objective.clone();
        ship.sc50.tracked_contract_progress = if tc.objectives_total > 0 {
            format!("{}/{}", tc.objectives_completed, tc.objectives_total)
        } else {
            String::new()
        };
    }
    if let Some(ref env) = delta.environment {
        ship.sc50.external_temp_c = env.external_temperature_c;
        ship.sc50.radiation_rate = env.ambient_radiation_rate;
        ship.sc50.breathable_atmosphere = env.breathable_atmosphere;
    }
    if let Some(ref game) = delta.game {
        ship.sc50.game_state = match game.state {
            1 => "FRONT_END",
            2 => "LOADING",
            3 => "IN_GAME",
            _ => "UNSPECIFIED",
        }
        .to_string();
        ship.sc50.menu_open = game.menu_open;
        ship.sc50.game_mode = game.game_mode.clone();
        if let Some(ref dbg) = game.debug {
            ship.sc50.client_fps = dbg.fps;
            ship.sc50.server_fps = dbg.server_fps;
            ship.sc50.ping_ms = dbg.ping_ms;
            if let Some(ref sid) = dbg.shard_id {
                ship.sc50.shard_id = sid.clone();
            }
            if let Some(ref sname) = dbg.shard_name {
                ship.sc50.shard_name = sname.clone();
            }
        }
    }

    if let Some(ref g) = delta.health {
        ship.vitals.health_pct = g.normalized_pct();
    }
    if let Some(ref g) = delta.oxygen {
        ship.vitals.oxygen_pct = g.normalized_pct();
    }
    if let Some(ref g) = delta.hunger {
        ship.vitals.hunger_pct = g.normalized_pct();
    }
    if let Some(ref g) = delta.thirst {
        ship.vitals.hydration_pct = g.normalized_pct();
    }
    if let Some(temp) = delta.body_temperature_c {
        ship.vitals.body_temp_c = temp;
    }
    if let Some(hr) = delta.heart_rate {
        ship.vitals.heart_rate_bpm = hr.clamp(20.0, 240.0);
    }
    if let Some(loco) = delta.locomotion {
        ship.vitals.locomotion = match loco {
            1 => "ON_FOOT",
            2 => "EVA",
            3 => "PILOT_SEAT",
            _ => "UNKNOWN",
        }
        .to_string();
    }

    delta
        .events
        .iter()
        .map(|&ev| {
            json!({
                "kind": "GRPC_GAME_EVENT",
                "event_code": ev,
                "event_type": event_type_label(ev),
                "source": "cig_grpc_live",
                "timestamp": now_epoch(),
            })
        })
        .collect()
}

// =========================================================================
// Live Runtime State & Action Mapping
// =========================================================================

#[derive(Clone, Debug, Default)]
pub struct LiveGrpcTelemetryState {
    pub stream_connected: bool,
    pub auth_status: String,
    pub frames_received: u64,
    pub last_frame_epoch: f64,
    pub last_error: String,
    pub last_delta: Option<CigLiveTelemetryDelta>,
    pub triggerable_actions: Vec<CigTriggerableAction>,
    pub pending_events: VecDeque<CigLiveTelemetryDelta>,
}

impl LiveGrpcTelemetryState {
    pub fn record_delta(&mut self, delta: CigLiveTelemetryDelta) {
        self.stream_connected = true;
        self.auth_status = "AUTHENTICATED".to_string();
        self.frames_received = self.frames_received.saturating_add(1);
        self.last_frame_epoch = now_epoch();
        self.last_error.clear();
        if !delta.events.is_empty() {
            if self.pending_events.len() >= 32 {
                self.pending_events.pop_front();
            }
            self.pending_events.push_back(delta.clone());
        }
        self.last_delta = Some(delta);
    }

    pub fn is_live_recent(&self, max_age_sec: f64) -> bool {
        self.frames_received > 0 && (now_epoch() - self.last_frame_epoch) <= max_age_sec
    }

    pub fn resolve_sc50_action_name(&self, aether_action_id: &str) -> Option<String> {
        let cands = sc50_action_candidates_for_aether_action(aether_action_id);
        if cands.is_empty() {
            return None;
        }
        if !self.triggerable_actions.is_empty() {
            for &cand in cands {
                if self
                    .triggerable_actions
                    .iter()
                    .any(|a| a.action_name.eq_ignore_ascii_case(cand))
                {
                    return Some(cand.to_string());
                }
            }
            return None;
        }
        Some(cands[0].to_string())
    }

    pub fn status_json(&self) -> Value {
        let recent = self.is_live_recent(3.0);
        let d = self.last_delta.as_ref();
        let last_loc = d.and_then(|x| x.location.as_ref()).and_then(|loc| {
            let parts: Vec<String> = loc
                .hierarchy
                .iter()
                .map(CigLocationName::best_label)
                .filter(|s| !s.is_empty())
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" -> "))
            }
        });
        let auth_str = if self.auth_status.is_empty() {
            "OFFLINE".to_string()
        } else {
            self.auth_status.clone()
        };
        json!({
            "proto_loaded": true,
            "api_version": "5.0",
            "proto_schema": "sc.game.telemetry.v1.GameTelemetryService/TelemetryStream",
            "stream_connected": self.stream_connected,
            "live_recent": recent,
            "auth_status": auth_str,
            "frames_received": self.frames_received,
            "last_frame_epoch": self.last_frame_epoch,
            "last_error": self.last_error,
            "triggerable_actions_count": self.triggerable_actions.len(),
            "last_vehicle_name": d.and_then(|x| x.vehicle_name.clone()),
            "last_uec_balance": d.and_then(|x| x.uec_balance),
            "last_crime_stat": d.and_then(|x| x.crime_stat),
            "last_location": last_loc,
            "last_contract_title": d.and_then(|x| x.tracked_contract.as_ref()).map(|c| c.title.clone()).filter(|s| !s.is_empty()),
            "last_shard_name": d.and_then(|x| x.game.as_ref()).and_then(|g| g.debug.as_ref()).and_then(|dbg| dbg.shard_name.clone().or_else(|| dbg.shard_id.clone())),
            "server_fps": d.and_then(|x| x.game.as_ref()).and_then(|g| g.debug.as_ref()).and_then(|dbg| dbg.server_fps),
            "client_fps": d.and_then(|x| x.game.as_ref()).and_then(|g| g.debug.as_ref()).and_then(|dbg| dbg.fps),
        })
    }
}

pub fn sc50_action_candidates_for_aether_action(action_id: &str) -> &'static [&'static str] {
    match action_id {
        "toggle_landing_gear" => &["v_toggle_landing_system"],
        "toggle_lights" => &["v_lights"],
        "toggle_doors" => &["v_toggle_all_doors"],
        "request_landing" => &["v_atc_request_landing"],
        "set_master_mode_scm" => &["v_master_mode_set_scm", "v_master_mode_cycle_long"],
        "set_master_mode_nav" => &["v_master_mode_set_nav", "v_master_mode_cycle_long"],
        "spool_quantum" => &["v_toggle_qdrive_engagement"],
        "toggle_cruise_control" => &["v_ifcs_toggle_cruise_control"],
        "toggle_vtol" => &["v_ifcs_toggle_vtol", "v_toggle_vtol"],
        "power_master_toggle" => &["v_power_toggle"],
        "power_master_on" => &["v_power_toggle_on", "v_power_toggle"],
        "power_master_off" => &["v_power_toggle_off", "v_power_toggle"],
        "power_weapons_toggle" => &["v_power_toggle_weapons"],
        "power_weapons_on" => &["v_power_toggle_weapons_on", "v_power_toggle_weapons"],
        "power_weapons_off" => &["v_power_toggle_weapons_off", "v_power_toggle_weapons"],
        "power_thrusters_toggle" => &["v_power_toggle_thrusters"],
        "power_thrusters_on" => &["v_power_toggle_thrusters_on", "v_power_toggle_thrusters"],
        "power_thrusters_off" => &["v_power_toggle_thrusters_off", "v_power_toggle_thrusters"],
        "power_shields_toggle" => &["v_power_toggle_shields"],
        "power_shields_on" => &["v_power_toggle_shields_on", "v_power_toggle_shields"],
        "power_shields_off" => &["v_power_toggle_shields_off", "v_power_toggle_shields"],
        "power_focus_weapons" => &["v_engineering_assignment_weapons_max", "v_engineering_assignment_weapons_increase"],
        "power_focus_thrusters" => &["v_engineering_assignment_engine_max", "v_engineering_assignment_engine_increase"],
        "power_focus_shields" => &["v_engineering_assignment_shields_max", "v_engineering_assignment_shields_increase"],
        "power_reset_focus" => &["v_engineering_assignment_reset"],
        "power_weapons_inc" => &["v_engineering_assignment_weapons_increase"],
        "power_weapons_dec" => &["v_engineering_assignment_weapons_decrease"],
        "power_thrusters_inc" => &["v_engineering_assignment_engine_increase"],
        "power_thrusters_dec" => &["v_engineering_assignment_engine_decrease"],
        "power_shields_inc" => &["v_engineering_assignment_shields_increase"],
        "power_shields_dec" => &["v_engineering_assignment_shields_decrease"],
        "shield_raise_front" => &["v_shield_raise_level_forward"],
        "shield_raise_back" => &["v_shield_raise_level_back"],
        "shield_raise_left" => &["v_shield_raise_level_left"],
        "shield_raise_right" => &["v_shield_raise_level_right"],
        "equalize_shields" => &["v_shield_reset_level"],
        "radar_ping" => &["v_invoke_ping"],
        "toggle_mining_mode" => &["v_toggle_mining_mode"],
        "cycle_gimbal_mode" => &["v_weapon_gimbal_mode_cycle_all"],
        "launch_decoy" => &["v_weapon_countermeasure_decoy_launch"],
        "launch_noise" => &["v_weapon_countermeasure_noise_launch"],
        "target_nearest_hostile" => &["v_target_cycle_hostile_reset"],
        _ => &[],
    }
}

// =========================================================================
// RFC 7541 HPACK Static/Dynamic Table & Appendix B Huffman Codec
// =========================================================================

const HPACK_STATIC_TABLE: &[(&str, &str)] = &[
    (":authority", ""),
    (":method", "GET"),
    (":method", "POST"),
    (":path", "/"),
    (":path", "/index.html"),
    (":scheme", "http"),
    (":scheme", "https"),
    (":status", "200"),
    (":status", "204"),
    (":status", "206"),
    (":status", "304"),
    (":status", "400"),
    (":status", "404"),
    (":status", "500"),
    ("accept-charset", ""),
    ("accept-encoding", "gzip, deflate"),
    ("accept-language", ""),
    ("accept-ranges", ""),
    ("accept", ""),
    ("access-control-allow-origin", ""),
    ("age", ""),
    ("allow", ""),
    ("authorization", ""),
    ("cache-control", ""),
    ("content-disposition", ""),
    ("content-encoding", ""),
    ("content-language", ""),
    ("content-length", ""),
    ("content-location", ""),
    ("content-range", ""),
    ("content-type", ""),
    ("cookie", ""),
    ("date", ""),
    ("etag", ""),
    ("expect", ""),
    ("expires", ""),
    ("from", ""),
    ("host", ""),
    ("if-match", ""),
    ("if-modified-since", ""),
    ("if-none-match", ""),
    ("if-range", ""),
    ("if-unmodified-since", ""),
    ("last-modified", ""),
    ("link", ""),
    ("location", ""),
    ("max-forwards", ""),
    ("proxy-authenticate", ""),
    ("proxy-authorization", ""),
    ("range", ""),
    ("referer", ""),
    ("refresh", ""),
    ("retry-after", ""),
    ("server", ""),
    ("set-cookie", ""),
    ("strict-transport-security", ""),
    ("transfer-encoding", ""),
    ("user-agent", ""),
    ("vary", ""),
    ("via", ""),
    ("www-authenticate", ""),
];

#[rustfmt::skip]
const HPACK_HUFFMAN_CODES: [(u32, u8); 257] = [
    (0x1ff8,13), (0x7fffd8,23), (0xfffffe2,28), (0xfffffe3,28), (0xfffffe4,28), (0xfffffe5,28), (0xfffffe6,28), (0xfffffe7,28),
    (0xfffffe8,28), (0xffffea,24), (0x3ffffffc,30), (0xfffffe9,28), (0xfffffea,28), (0x3ffffffd,30), (0xfffffeb,28), (0xfffffec,28),
    (0xfffffed,28), (0xfffffee,28), (0xfffffef,28), (0xffffff0,28), (0xffffff1,28), (0xffffff2,28), (0x3ffffffe,30), (0xffffff3,28),
    (0xffffff4,28), (0xffffff5,28), (0xffffff6,28), (0xffffff7,28), (0xffffff8,28), (0xffffff9,28), (0xffffffa,28), (0xffffffb,28),
    (0x14,6), (0x3f8,10), (0x3f9,10), (0xffa,12), (0x1ff9,13), (0x15,6), (0xf8,8), (0x7fa,11),
    (0x3fa,10), (0x3fb,10), (0xf9,8), (0x7fb,11), (0xfa,8), (0x16,6), (0x17,6), (0x18,6),
    (0x0,5), (0x1,5), (0x2,5), (0x19,6), (0x1a,6), (0x1b,6), (0x1c,6), (0x1d,6),
    (0x1e,6), (0x1f,6), (0x5c,7), (0xfb,8), (0x7ffc,15), (0x20,6), (0xffb,12), (0x3fc,10),
    (0x1ffa,13), (0x21,6), (0x5d,7), (0x5e,7), (0x5f,7), (0x60,7), (0x61,7), (0x62,7),
    (0x63,7), (0x64,7), (0x65,7), (0x66,7), (0x67,7), (0x68,7), (0x69,7), (0x6a,7),
    (0x6b,7), (0x6c,7), (0x6d,7), (0x6e,7), (0x6f,7), (0x70,7), (0x71,7), (0x72,7),
    (0xfc,8), (0x73,7), (0xfd,8), (0x1ffb,13), (0x7fff0,19), (0x1ffc,13), (0x3ffc,14), (0x22,6),
    (0x7ffd,15), (0x3,5), (0x23,6), (0x4,5), (0x24,6), (0x5,5), (0x25,6), (0x26,6),
    (0x27,6), (0x6,5), (0x74,7), (0x75,7), (0x28,6), (0x29,6), (0x2a,6), (0x7,5),
    (0x2b,6), (0x76,7), (0x2c,6), (0x8,5), (0x9,5), (0x2d,6), (0x77,7), (0x78,7),
    (0x79,7), (0x7a,7), (0x7b,7), (0x7ffe,15), (0x7fc,11), (0x3ffd,14), (0x1ffd,13), (0xffffffc,28),
    (0xfffe6,20), (0x3fffd2,22), (0xfffe7,20), (0xfffe8,20), (0x3fffd3,22), (0x3fffd4,22), (0x3fffd5,22), (0x7fffd9,23),
    (0x3fffd6,22), (0x7fffda,23), (0x7fffdb,23), (0x7fffdc,23), (0x7fffdd,23), (0x7fffde,23), (0xffffeb,24), (0x7fffdf,23),
    (0xffffec,24), (0xffffed,24), (0x3fffd7,22), (0x7fffe0,23), (0xffffee,24), (0x7fffe1,23), (0x7fffe2,23), (0x7fffe3,23),
    (0x7fffe4,23), (0x1fffdc,21), (0x3fffd8,22), (0x7fffe5,23), (0x3fffd9,22), (0x7fffe6,23), (0x7fffe7,23), (0xffffef,24),
    (0x3fffda,22), (0x1fffdd,21), (0xfffe9,20), (0x3fffdb,22), (0x3fffdc,22), (0x7fffe8,23), (0x7fffe9,23), (0x1fffde,21),
    (0x7fffea,23), (0x3fffdd,22), (0x3fffde,22), (0xfffff0,24), (0x1fffdf,21), (0x3fffdf,22), (0x7fffeb,23), (0x7fffec,23),
    (0x1fffe0,21), (0x1fffe1,21), (0x3fffe0,22), (0x1fffe2,21), (0x7fffed,23), (0x3fffe1,22), (0x7fffee,23), (0x7fffef,23),
    (0xfffea,20), (0x3fffe2,22), (0x3fffe3,22), (0x3fffe4,22), (0x7ffff0,23), (0x3fffe5,22), (0x3fffe6,22), (0x7ffff1,23),
    (0x3ffffe0,26), (0x3ffffe1,26), (0xfffeb,20), (0x7fff1,19), (0x3fffe7,22), (0x7ffff2,23), (0x3fffe8,22), (0x1ffffec,25),
    (0x3ffffe2,26), (0x3ffffe3,26), (0x3ffffe4,26), (0x7ffffde,27), (0x7ffffdf,27), (0x3ffffe5,26), (0xfffff1,24), (0x1ffffed,25),
    (0x7fff2,19), (0x1fffe3,21), (0x3ffffe6,26), (0x7ffffe0,27), (0x7ffffe1,27), (0x3ffffe7,26), (0x7ffffe2,27), (0xfffff2,24),
    (0x1fffe4,21), (0x1fffe5,21), (0x3ffffe8,26), (0x3ffffe9,26), (0xffffffd,28), (0x7ffffe3,27), (0x7ffffe4,27), (0x7ffffe5,27),
    (0xfffec,20), (0xfffff3,24), (0xfffed,20), (0x1fffe6,21), (0x3fffe9,22), (0x1fffe7,21), (0x1fffe8,21), (0x7ffff3,23),
    (0x3fffea,22), (0x3fffeb,22), (0x1ffffee,25), (0x1ffffef,25), (0xfffff4,24), (0xfffff5,24), (0x3ffffea,26), (0x7ffff4,23),
    (0x3ffffeb,26), (0x7ffffe6,27), (0x3ffffec,26), (0x3ffffed,26), (0x7ffffe7,27), (0x7ffffe8,27), (0x7ffffe9,27), (0x7ffffea,27),
    (0x7ffffeb,27), (0xffffffe,28), (0x7ffffec,27), (0x7ffffed,27), (0x7ffffee,27), (0x7ffffef,27), (0x7fffff0,27), (0x3ffffee,26),
    (0x3fffffff,30),
];

fn decode_hpack_huffman(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 2);
    let mut acc: u64 = 0;
    let mut nbits: u8 = 0;
    for &byte in input {
        acc = (acc << 8) | (byte as u64);
        nbits += 8;
        while nbits >= 5 {
            let mut matched = None;
            for (sym, &(code, len)) in HPACK_HUFFMAN_CODES.iter().enumerate() {
                if nbits >= len {
                    let shift = nbits - len;
                    if ((acc >> shift) as u32) & ((1u32 << len) - 1) == code {
                        matched = Some((sym, len));
                        break;
                    }
                }
            }
            let Some((sym, len)) = matched else {
                break;
            };
            if sym == 256 {
                return None;
            }
            out.push(sym as u8);
            nbits -= len;
            acc &= if nbits == 0 { 0 } else { (1u64 << nbits) - 1 };
        }
    }
    if nbits > 7 {
        return None;
    }
    if nbits > 0 {
        let mask = (1u64 << nbits) - 1;
        if (acc & mask) != mask {
            return None;
        }
    }
    Some(out)
}

fn push_hpack_int(buf: &mut Vec<u8>, prefix_bits: u8, prefix_mask: u8, mut val: usize) {
    let max_prefix = (1usize << prefix_bits) - 1;
    if val < max_prefix {
        buf.push(prefix_mask | (val as u8));
    } else {
        buf.push(prefix_mask | (max_prefix as u8));
        val -= max_prefix;
        while val >= 128 {
            buf.push(((val & 0x7f) as u8) | 0x80);
            val >>= 7;
        }
        buf.push(val as u8);
    }
}

fn push_hpack_literal(buf: &mut Vec<u8>, name: &str, value: &str) {
    // Unindexed literal header field representation (0x00, no Huffman bit so raw lengths >= 127 encode cleanly).
    buf.push(0x00);
    let nb = name.as_bytes();
    push_hpack_int(buf, 7, 0x00, nb.len());
    buf.extend_from_slice(nb);
    let vb = value.as_bytes();
    push_hpack_int(buf, 7, 0x00, vb.len());
    buf.extend_from_slice(vb);
}

pub fn encode_grpc_request_headers(path: &str, authority: &str, passphrase: &str) -> Vec<u8> {
    let mut hpack = Vec::with_capacity(256);
    push_hpack_literal(&mut hpack, ":method", "POST");
    push_hpack_literal(&mut hpack, ":scheme", "http");
    push_hpack_literal(&mut hpack, ":path", path);
    push_hpack_literal(&mut hpack, ":authority", authority);
    push_hpack_literal(&mut hpack, "content-type", "application/grpc");
    push_hpack_literal(&mut hpack, "te", "trailers");
    let clean_pass = passphrase.trim();
    if !clean_pass.is_empty() {
        push_hpack_literal(&mut hpack, "authorization", &format!("Bearer {clean_pass}"));
    }
    hpack
}

struct HpackDecoder {
    dynamic_table: VecDeque<(String, String)>,
    max_table_bytes: usize,
    cur_table_bytes: usize,
}

impl HpackDecoder {
    fn new() -> Self {
        Self {
            dynamic_table: VecDeque::new(),
            max_table_bytes: 4096,
            cur_table_bytes: 0,
        }
    }

    fn evict(&mut self) {
        while self.cur_table_bytes > self.max_table_bytes {
            if let Some((n, v)) = self.dynamic_table.pop_back() {
                self.cur_table_bytes = self.cur_table_bytes.saturating_sub(n.len() + v.len() + 32);
            } else {
                self.cur_table_bytes = 0;
                break;
            }
        }
    }

    fn insert(&mut self, name: String, value: String) {
        let sz = name.len() + value.len() + 32;
        if sz > self.max_table_bytes {
            self.dynamic_table.clear();
            self.cur_table_bytes = 0;
            return;
        }
        self.dynamic_table.push_front((name, value));
        self.cur_table_bytes += sz;
        self.evict();
    }

    fn lookup(&self, idx: usize) -> Option<(String, String)> {
        if idx == 0 {
            return None;
        }
        if idx <= HPACK_STATIC_TABLE.len() {
            let (n, v) = HPACK_STATIC_TABLE[idx - 1];
            return Some((n.to_string(), v.to_string()));
        }
        let d_idx = idx - HPACK_STATIC_TABLE.len() - 1;
        self.dynamic_table.get(d_idx).cloned()
    }

    fn read_int(buf: &[u8], pos: &mut usize, prefix_bits: u8) -> Option<usize> {
        if *pos >= buf.len() {
            return None;
        }
        let max_prefix = (1usize << prefix_bits) - 1;
        let mut val = (buf[*pos] as usize) & max_prefix;
        *pos += 1;
        if val < max_prefix {
            return Some(val);
        }
        let mut m = 0usize;
        for _ in 0..5 {
            if *pos >= buf.len() {
                return None;
            }
            let b = buf[*pos];
            *pos += 1;
            val = val.checked_add(((b & 0x7f) as usize) << m)?;
            if (b & 0x80) == 0 {
                return Some(val);
            }
            m += 7;
        }
        None
    }

    fn read_str(buf: &[u8], pos: &mut usize) -> Option<String> {
        if *pos >= buf.len() {
            return None;
        }
        let huffman = (buf[*pos] & 0x80) != 0;
        let len = Self::read_int(buf, pos, 7)?;
        if *pos + len > buf.len() {
            return None;
        }
        let raw = &buf[*pos..*pos + len];
        *pos += len;
        let decoded = if huffman {
            decode_hpack_huffman(raw)?
        } else {
            raw.to_vec()
        };
        Some(String::from_utf8_lossy(&decoded).to_string())
    }

    fn decode_block(&mut self, buf: &[u8]) -> Result<Vec<(String, String)>, String> {
        let mut out = Vec::new();
        let mut pos = 0;
        while pos < buf.len() {
            let b = buf[pos];
            if (b & 0x80) != 0 {
                let idx = Self::read_int(buf, &mut pos, 7)
                    .ok_or_else(|| "invalid HPACK indexed int".to_string())?;
                let (n, v) = self
                    .lookup(idx)
                    .ok_or_else(|| format!("invalid HPACK index {idx}"))?;
                out.push((n, v));
            } else if (b & 0x40) != 0 || (b & 0xf0) == 0x10 || (b & 0xf0) == 0x00 {
                let incremental = (b & 0x40) != 0;
                let prefix = if incremental { 6 } else { 4 };
                let idx = Self::read_int(buf, &mut pos, prefix)
                    .ok_or_else(|| "invalid HPACK literal name index".to_string())?;
                let name = if idx == 0 {
                    Self::read_str(buf, &mut pos)
                        .ok_or_else(|| "invalid HPACK literal header name".to_string())?
                } else {
                    self.lookup(idx)
                        .ok_or_else(|| format!("invalid HPACK name index {idx}"))?
                        .0
                };
                let val = Self::read_str(buf, &mut pos)
                    .ok_or_else(|| "invalid HPACK header value".to_string())?;
                if incremental {
                    self.insert(name.clone(), val.clone());
                }
                out.push((name, val));
            } else if (b & 0xe0) == 0x20 {
                let new_sz = Self::read_int(buf, &mut pos, 5)
                    .ok_or_else(|| "invalid HPACK table size update".to_string())?;
                self.max_table_bytes = new_sz.min(65_536);
                self.evict();
            } else {
                return Err(format!("unexpected HPACK prefix byte 0x{b:02x}"));
            }
        }
        Ok(out)
    }
}

// =========================================================================
// Shared HTTP/2 Cleartext (h2c) gRPC Client Engine
// =========================================================================

fn build_h2_frame(frame_type: u8, flags: u8, stream_id: u32, payload: &[u8]) -> Vec<u8> {
    let len = payload.len();
    let mut out = Vec::with_capacity(9 + len);
    out.push(((len >> 16) & 0xff) as u8);
    out.push(((len >> 8) & 0xff) as u8);
    out.push((len & 0xff) as u8);
    out.push(frame_type);
    out.push(flags);
    out.extend_from_slice(&(stream_id & 0x7fff_ffff).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

async fn read_h2_frame(
    stream: &mut TcpStream,
    idle_timeout: Duration,
) -> Result<Option<(u8, u8, u32, Vec<u8>)>, String> {
    let mut hdr = [0u8; 9];
    match tokio::time::timeout(idle_timeout, stream.read_exact(&mut hdr)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Ok(Err(e)) => return Err(format!("HTTP/2 read error: {e}")),
        Err(_) => return Err("HTTP/2 stream idle timeout".into()),
    }
    let len = ((hdr[0] as usize) << 16) | ((hdr[1] as usize) << 8) | (hdr[2] as usize);
    if len > MAX_GRPC_FRAME_BYTES + 64 {
        return Err(format!("HTTP/2 frame length {len} exceeds limit"));
    }
    let frame_type = hdr[3];
    let flags = hdr[4];
    let stream_id = u32::from_be_bytes([hdr[5], hdr[6], hdr[7], hdr[8]]) & 0x7fff_ffff;
    let mut payload = vec![0u8; len];
    if len > 0 {
        tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut payload))
            .await
            .map_err(|_| "HTTP/2 payload timeout".to_string())?
            .map_err(|e| format!("HTTP/2 payload read error: {e}"))?;
    }
    Ok(Some((frame_type, flags, stream_id, payload)))
}

fn normalize_loopback_socket_target(target: &str) -> Result<String, String> {
    if !is_loopback_endpoint(target) {
        return Err("Refusing non-loopback CIG gRPC target (strictly 127.0.0.1 / localhost).".into());
    }
    let clean = target
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("")
        .to_string();
    if clean.parse::<SocketAddr>().is_ok() || clean.contains(':') {
        Ok(clean)
    } else {
        Ok(format!("{clean}:2942"))
    }
}

fn check_grpc_trailers(headers: &[(String, String)]) -> Result<(), String> {
    let mut grpc_status: Option<i32> = None;
    let mut grpc_message = String::new();
    let mut http_status: Option<String> = None;
    for (k, v) in headers {
        if k.eq_ignore_ascii_case("grpc-status") {
            grpc_status = v.trim().parse::<i32>().ok();
        } else if k.eq_ignore_ascii_case("grpc-message") {
            grpc_message = sanitize_token(v, 180);
        } else if k == ":status" {
            http_status = Some(v.clone());
        }
    }
    if let Some(code) = grpc_status {
        if code != 0 {
            if code == 16 || grpc_message.to_lowercase().contains("passphrase") {
                return Err(format!(
                    "gRPC UNAUTHENTICATED (status {code}): {}. Set the Star Citizen 5.0 telemetry passphrase in Settings -> Config.",
                    if grpc_message.is_empty() { "missing or wrong Bearer passphrase" } else { &grpc_message }
                ));
            }
            return Err(format!(
                "gRPC error (status {code}): {}",
                if grpc_message.is_empty() { "unknown error" } else { &grpc_message }
            ));
        }
    } else if let Some(hs) = http_status {
        if hs != "200" {
            return Err(format!("gRPC HTTP/2 status {hs}"));
        }
    }
    Ok(())
}

async fn h2_grpc_call<F>(
    target: &str,
    passphrase: &str,
    path: &str,
    req_pb: &[u8],
    idle_timeout: Duration,
    mut on_message: F,
) -> Result<u64, String>
where
    F: FnMut(&[u8]) -> Result<(), String>,
{
    let authority = normalize_loopback_socket_target(target)?;
    let mut tcp = tokio::time::timeout(Duration::from_secs(2), TcpStream::connect(&authority))
        .await
        .map_err(|_| "gRPC connect timeout".to_string())?
        .map_err(|e| format!("gRPC connect failed: {e}"))?;
    let _ = tcp.set_nodelay(true);

    let mut req_grpc = Vec::with_capacity(5 + req_pb.len());
    req_grpc.push(0u8);
    req_grpc.extend_from_slice(&(req_pb.len() as u32).to_be_bytes());
    req_grpc.extend_from_slice(req_pb);

    let mut preface_and_req = Vec::with_capacity(384 + req_grpc.len());
    preface_and_req.extend_from_slice(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n");
    preface_and_req.extend_from_slice(&build_h2_frame(0x4, 0x0, 0, &[]));
    preface_and_req.extend_from_slice(&build_h2_frame(0x8, 0x0, 0, &1_048_576u32.to_be_bytes()));
    let hpack = encode_grpc_request_headers(path, &authority, passphrase);
    preface_and_req.extend_from_slice(&build_h2_frame(0x1, 0x04, 1, &hpack));
    preface_and_req.extend_from_slice(&build_h2_frame(0x0, 0x01, 1, &req_grpc));
    tcp.write_all(&preface_and_req)
        .await
        .map_err(|e| format!("gRPC write preface failed: {e}"))?;

    let mut grpc_buf: Vec<u8> = Vec::with_capacity(4096);
    let mut unacked_flow: u32 = 0;
    let mut decoded_count: u64 = 0;
    let mut hpack_dec = HpackDecoder::new();
    let mut pending_hdr_block: Option<(bool, Vec<u8>)> = None;

    loop {
        let Some((ftype, flags, sid, payload)) = read_h2_frame(&mut tcp, idle_timeout).await? else {
            break;
        };
        match ftype {
            0x4 => {
                if (flags & 0x01) == 0 {
                    let _ = tcp.write_all(&build_h2_frame(0x4, 0x01, 0, &[])).await;
                }
            }
            0x6 => {
                if (flags & 0x01) == 0 && payload.len() == 8 {
                    let _ = tcp.write_all(&build_h2_frame(0x6, 0x01, 0, &payload)).await;
                }
            }
            0x1 | 0x9 if sid == 1 => {
                let mut slice = payload.as_slice();
                if ftype == 0x1 {
                    if (flags & 0x08) != 0 {
                        if slice.is_empty() {
                            return Err("malformed padded HTTP/2 HEADERS frame".into());
                        }
                        let pad = slice[0] as usize;
                        if 1 + pad > slice.len() {
                            return Err("HTTP/2 HEADERS padding exceeds frame length".into());
                        }
                        slice = &slice[1..slice.len() - pad];
                    }
                    if (flags & 0x20) != 0 {
                        if slice.len() < 5 {
                            return Err("malformed priority HTTP/2 HEADERS frame".into());
                        }
                        slice = &slice[5..];
                    }
                    pending_hdr_block = Some(((flags & 0x01) != 0, slice.to_vec()));
                } else if let Some((_, ref mut acc)) = pending_hdr_block {
                    acc.extend_from_slice(slice);
                }
                if (flags & 0x04) != 0 {
                    if let Some((end_stream, block)) = pending_hdr_block.take() {
                        let hdrs = hpack_dec.decode_block(&block)?;
                        check_grpc_trailers(&hdrs)?;
                        if end_stream && grpc_buf.len() < 5 {
                            break;
                        }
                    }
                }
            }
            0x0 if sid == 1 => {
                let mut data_slice = payload.as_slice();
                if (flags & 0x08) != 0 {
                    if data_slice.is_empty() {
                        return Err("malformed padded HTTP/2 DATA frame".into());
                    }
                    let pad = data_slice[0] as usize;
                    if 1 + pad > data_slice.len() {
                        return Err("HTTP/2 padding exceeds DATA frame length".into());
                    }
                    data_slice = &data_slice[1..data_slice.len() - pad];
                }
                if grpc_buf.len() + data_slice.len() > MAX_GRPC_FRAME_BYTES * 2 {
                    return Err("gRPC receive buffer limit exceeded".into());
                }
                grpc_buf.extend_from_slice(data_slice);
                unacked_flow = unacked_flow.saturating_add(payload.len() as u32);

                if unacked_flow >= 32_768 {
                    let mut win = build_h2_frame(0x8, 0x0, 0, &unacked_flow.to_be_bytes());
                    win.extend_from_slice(&build_h2_frame(0x8, 0x0, 1, &unacked_flow.to_be_bytes()));
                    let _ = tcp.write_all(&win).await;
                    unacked_flow = 0;
                }

                while grpc_buf.len() >= 5 {
                    let compressed = grpc_buf[0];
                    if compressed != 0 {
                        return Err(format!("unsupported gRPC compression flag {compressed}"));
                    }
                    let msg_len =
                        u32::from_be_bytes([grpc_buf[1], grpc_buf[2], grpc_buf[3], grpc_buf[4]]) as usize;
                    if msg_len > MAX_GRPC_FRAME_BYTES {
                        return Err(format!("gRPC message length {msg_len} exceeds 1 MiB"));
                    }
                    if grpc_buf.len() < 5 + msg_len {
                        break;
                    }
                    let frame_bytes = grpc_buf[5..5 + msg_len].to_vec();
                    grpc_buf.drain(..5 + msg_len);
                    on_message(&frame_bytes)?;
                    decoded_count += 1;
                }

                if (flags & 0x01) != 0 {
                    break;
                }
            }
            0x3 => {
                if payload.len() == 4 {
                    let err_code = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                    if err_code != 0 && decoded_count == 0 {
                        return Err(format!("HTTP/2 RST_STREAM code {err_code}"));
                    }
                }
                break;
            }
            0x7 => break,
            _ => {}
        }
    }
    Ok(decoded_count)
}

/// Connects to loopback CIG gRPC h2c server without auth passphrase (backwards-compatible helper).
pub async fn stream_once_over_h2c(
    target: &str,
    shared: Arc<Mutex<LiveGrpcTelemetryState>>,
    idle_timeout: Duration,
) -> Result<u64, String> {
    stream_once_over_h2c_with_auth(target, "", shared, idle_timeout).await
}

/// Connects to loopback CIG 5.0 gRPC h2c server with `authorization: Bearer <passphrase>`,
/// opens `TelemetryStream`, and decodes incoming frames cleanly.
pub async fn stream_once_over_h2c_with_auth(
    target: &str,
    passphrase: &str,
    shared: Arc<Mutex<LiveGrpcTelemetryState>>,
    idle_timeout: Duration,
) -> Result<u64, String> {
    let res = h2_grpc_call(
        target,
        passphrase,
        TELEMETRY_SERVICE_PATH,
        &[],
        idle_timeout,
        |frame_bytes| {
            let delta = decode_telemetry_stream_response(frame_bytes)?;
            shared.lock().unwrap_or_else(|e| e.into_inner()).record_delta(delta);
            Ok(())
        },
    )
    .await;

    if let Ok(mut s) = shared.lock() {
        s.stream_connected = false;
        if let Err(ref e) = res {
            if e.contains("UNAUTHENTICATED") {
                s.auth_status = "UNAUTHENTICATED".to_string();
            } else {
                s.auth_status = "ERROR".to_string();
            }
            s.last_error = e.clone();
        }
    }
    res
}

/// Calls CIG 5.0 `/sc.game.telemetry.v1.GameTelemetryService/ListTriggerableActions`.
pub async fn list_triggerable_actions_over_h2c(
    target: &str,
    passphrase: &str,
    timeout: Duration,
) -> Result<Vec<CigTriggerableAction>, String> {
    let mut resp_bytes: Option<Vec<u8>> = None;
    h2_grpc_call(
        target,
        passphrase,
        LIST_ACTIONS_SERVICE_PATH,
        &[],
        timeout,
        |msg| {
            if resp_bytes.is_none() {
                resp_bytes = Some(msg.to_vec());
            }
            Ok(())
        },
    )
    .await?;

    let raw = resp_bytes.unwrap_or_default();
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < raw.len() {
        let tag = read_varint(&raw, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 2) => {
                let item = read_len_delimited(&raw, &mut pos)?;
                let mut act = CigTriggerableAction::default();
                let mut ip = 0;
                while ip < item.len() {
                    let it = read_varint(item, &mut ip)?;
                    match ((it >> 3) as u32, (it & 0x07) as u8) {
                        (1, 2) => act.action_name = sanitize_token(&String::from_utf8_lossy(read_len_delimited(item, &mut ip)?), 96),
                        (2, 2) => act.category = sanitize_token(&String::from_utf8_lossy(read_len_delimited(item, &mut ip)?), 64),
                        (3, 0) => act.holdable = read_varint(item, &mut ip)? != 0,
                        (_, w) => skip_field(w, item, &mut ip)?,
                    }
                }
                if !act.action_name.is_empty() && out.len() < 512 {
                    out.push(act);
                }
            }
            (_, w) => skip_field(w, &raw, &mut pos)?,
        }
    }
    Ok(out)
}

/// Calls CIG 5.0 `/sc.game.telemetry.v1.GameTelemetryService/TriggerGameAction`.
pub async fn trigger_game_action_over_h2c(
    target: &str,
    passphrase: &str,
    action_name: &str,
    hold_ms: Option<u32>,
    timeout: Duration,
) -> Result<CigTriggerActionResult, String> {
    let clean_name = sanitize_token(action_name, 96);
    if clean_name.is_empty() {
        return Err("TriggerGameAction requires a non-empty action_name.".into());
    }
    let mut req_pb = Vec::with_capacity(clean_name.len() + 12);
    push_varint((1 << 3) | 2, &mut req_pb);
    push_varint(clean_name.len() as u64, &mut req_pb);
    req_pb.extend_from_slice(clean_name.as_bytes());
    if let Some(hms) = hold_ms {
        push_varint(2 << 3, &mut req_pb);
        push_varint(hms as u64, &mut req_pb);
    }

    let mut resp_bytes: Option<Vec<u8>> = None;
    h2_grpc_call(
        target,
        passphrase,
        TRIGGER_ACTION_SERVICE_PATH,
        &req_pb,
        timeout,
        |msg| {
            if resp_bytes.is_none() {
                resp_bytes = Some(msg.to_vec());
            }
            Ok(())
        },
    )
    .await?;

    let raw = resp_bytes.unwrap_or_default();
    let mut res = CigTriggerActionResult::default();
    let mut pos = 0;
    while pos < raw.len() {
        let tag = read_varint(&raw, &mut pos)?;
        match ((tag >> 3) as u32, (tag & 0x07) as u8) {
            (1, 0) => res.status_code = read_varint(&raw, &mut pos)? as i32,
            (2, 2) => res.message = sanitize_token(&String::from_utf8_lossy(read_len_delimited(&raw, &mut pos)?), 180),
            (_, w) => skip_field(w, &raw, &mut pos)?,
        }
    }
    res.status_label = trigger_status_label(res.status_code).to_string();
    res.ok = res.status_code == 1;
    Ok(res)
}
