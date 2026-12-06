//! SPEC-007: Native HTTP/2 Cleartext (h2c) gRPC Telemetry Client & Exact `sc.game.telemetry.v1` Wire Decoder.
//!
//! 100% EAC-Safe: connects strictly to loopback (`127.0.0.1:2942` / `localhost`) over CIG's official
//! local gRPC Telemetry Server (`GRPC_CLIENT_SERVER_ENABLED=true`). Zero `OpenProcess` or memory reads.

use crate::security::is_loopback_endpoint;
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

fn read_f32(buf: &[u8], pos: &mut usize) -> Result<f32, String> {
    if *pos + 4 > buf.len() {
        return Err("truncated protobuf fixed32".into());
    }
    let v = f32::from_le_bytes([buf[*pos], buf[*pos + 1], buf[*pos + 2], buf[*pos + 3]]);
    *pos += 4;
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
pub struct CigLiveTelemetryDelta {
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
    pub heading: Option<f64>,
    pub annunciators: Option<CigAnnunciators>,
    pub weapons_preset_name: Option<String>,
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
    pub locomotion: Option<i32>,
    pub crew_role: Option<i32>,
    pub seat_name: Option<String>,
    pub uec_balance: Option<i64>,
    pub light_amplification: Option<bool>,
}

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
                // VehicleFlightState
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
                // VehicleFlightSettings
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
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            (3, 2) => {
                // VehicleFlightInstruments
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
            (3, 2) => {
                let s = sanitize_token(&String::from_utf8_lossy(read_len_delimited(buf, &mut pos)?), 64);
                if !s.is_empty() {
                    delta.weapons_preset_name = Some(s);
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
                // ActorVitals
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
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            (2, 2) => {
                // ActorState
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
                        (_, w) => skip_field(w, sub, &mut sp)?,
                    }
                }
            }
            _ => skip_field(wire, buf, &mut pos)?,
        }
    }
    Ok(())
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
                // EventsFrame { repeated GameEvent events = 1; }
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

/// Overlay live CIG gRPC decoded fields onto `ShipTelemetry` cleanly (`source = "cig_grpc_live"`).
pub fn apply_cig_delta_to_ship(ship: &mut ShipTelemetry, delta: &CigLiveTelemetryDelta) -> Vec<Value> {
    ship.timestamp = now_epoch();
    ship.source = "cig_grpc_live".to_string();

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
    if let Some(ref ann) = delta.annunciators {
        ship.power_state.annunciators.pwr = ann.pwr;
        ship.power_state.annunciators.wpn = ann.wpn;
        ship.power_state.annunciators.thr = ann.thr;
        ship.power_state.annunciators.shld = ann.shld;
        ship.power_state.annunciators.cool = ann.cool;
        ship.power_state.annunciators.qdrv = ann.qdrv;
        ship.power_state.telemetry_authority = "cig_grpc_annunciators+commanded".to_string();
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
    if ship.speed_mps > 5000.0 {
        ship.in_quantum = true;
        ship.master_mode = "NAV".to_string();
    } else if ship.in_quantum && !ship.quantum_spooling {
        ship.in_quantum = false;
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

#[derive(Clone, Debug, Default)]
pub struct LiveGrpcTelemetryState {
    pub stream_connected: bool,
    pub frames_received: u64,
    pub last_frame_epoch: f64,
    pub last_error: String,
    pub last_delta: Option<CigLiveTelemetryDelta>,
    pub pending_events: VecDeque<CigLiveTelemetryDelta>,
}

impl LiveGrpcTelemetryState {
    pub fn record_delta(&mut self, delta: CigLiveTelemetryDelta) {
        self.stream_connected = true;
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

    pub fn status_json(&self) -> Value {
        let recent = self.is_live_recent(3.0);
        json!({
            "proto_loaded": true,
            "proto_schema": "sc.game.telemetry.v1.GameTelemetryService/TelemetryStream",
            "stream_connected": self.stream_connected,
            "live_recent": recent,
            "frames_received": self.frames_received,
            "last_frame_epoch": self.last_frame_epoch,
            "last_error": self.last_error,
            "last_vehicle_name": self.last_delta.as_ref().and_then(|d| d.vehicle_name.clone()),
            "last_uec_balance": self.last_delta.as_ref().and_then(|d| d.uec_balance),
        })
    }
}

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

fn push_hpack_literal(buf: &mut Vec<u8>, name: &str, value: &str) {
    // Unindexed literal header field representation (0x00, no Huffman compression)
    buf.push(0x00);
    let nb = name.as_bytes();
    buf.push(nb.len() as u8);
    buf.extend_from_slice(nb);
    let vb = value.as_bytes();
    buf.push(vb.len() as u8);
    buf.extend_from_slice(vb);
}

fn encode_grpc_telemetry_request_headers(authority: &str) -> Vec<u8> {
    let mut hpack = Vec::with_capacity(192);
    push_hpack_literal(&mut hpack, ":method", "POST");
    push_hpack_literal(&mut hpack, ":scheme", "http");
    push_hpack_literal(&mut hpack, ":path", TELEMETRY_SERVICE_PATH);
    push_hpack_literal(&mut hpack, ":authority", authority);
    push_hpack_literal(&mut hpack, "content-type", "application/grpc");
    push_hpack_literal(&mut hpack, "te", "trailers");
    hpack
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

/// Connects to loopback CIG gRPC HTTP/2 cleartext (h2c) server, opens `TelemetryStream`, and decodes incoming frames.
pub async fn stream_once_over_h2c(
    target: &str,
    shared: Arc<Mutex<LiveGrpcTelemetryState>>,
    idle_timeout: Duration,
) -> Result<u64, String> {
    let authority = normalize_loopback_socket_target(target)?;
    let mut tcp = tokio::time::timeout(Duration::from_secs(2), TcpStream::connect(&authority))
        .await
        .map_err(|_| "gRPC connect timeout".to_string())?
        .map_err(|e| format!("gRPC connect failed: {e}"))?;
    let _ = tcp.set_nodelay(true);

    let mut preface_and_req = Vec::with_capacity(320);
    preface_and_req.extend_from_slice(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n");
    preface_and_req.extend_from_slice(&build_h2_frame(0x4, 0x0, 0, &[])); // client SETTINGS
    preface_and_req.extend_from_slice(&build_h2_frame(0x8, 0x0, 0, &1_048_576u32.to_be_bytes())); // conn WINDOW_UPDATE
    let hpack = encode_grpc_telemetry_request_headers(&authority);
    preface_and_req.extend_from_slice(&build_h2_frame(0x1, 0x04, 1, &hpack)); // HEADERS (END_HEADERS)
    preface_and_req.extend_from_slice(&build_h2_frame(0x0, 0x01, 1, &[0u8; 5])); // DATA (END_STREAM, empty req)
    tcp.write_all(&preface_and_req)
        .await
        .map_err(|e| format!("gRPC write preface failed: {e}"))?;

    let mut grpc_buf: Vec<u8> = Vec::with_capacity(4096);
    let mut unacked_flow: u32 = 0;
    let mut decoded_count: u64 = 0;

    loop {
        let Some((ftype, flags, sid, payload)) = read_h2_frame(&mut tcp, idle_timeout).await? else {
            break;
        };
        match ftype {
            0x4 => {
                // SETTINGS
                if (flags & 0x01) == 0 {
                    let ack = build_h2_frame(0x4, 0x01, 0, &[]);
                    let _ = tcp.write_all(&ack).await;
                }
            }
            0x6 => {
                // PING
                if (flags & 0x01) == 0 && payload.len() == 8 {
                    let pong = build_h2_frame(0x6, 0x01, 0, &payload);
                    let _ = tcp.write_all(&pong).await;
                }
            }
            0x1 => {
                // HEADERS / trailers on stream 1
                if sid == 1 && (flags & 0x01) != 0 && grpc_buf.len() < 5 {
                    break;
                }
            }
            0x0 if sid == 1 => {
                // DATA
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
                    let delta = decode_telemetry_stream_response(&frame_bytes)?;
                    decoded_count += 1;
                    shared.lock().unwrap_or_else(|e| e.into_inner()).record_delta(delta);
                }

                if (flags & 0x01) != 0 {
                    break;
                }
            }
            0x3 | 0x7 => break, // RST_STREAM / GOAWAY
            _ => {}
        }
    }

    if let Ok(mut s) = shared.lock() {
        s.stream_connected = false;
    }
    Ok(decoded_count)
}
