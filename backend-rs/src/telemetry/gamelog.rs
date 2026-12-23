//! Read-Only Real-Time Star Citizen `Game.log` Forensics Parser (Shard, Ship, Zone, 30k Guard, Autopsy & Crew Boarding).

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const COMMON_GAMELOG_RELS: &[&str] = &[
    r"Roberts Space Industries\StarCitizen\LIVE\Game.log",
    r"StarCitizen\LIVE\Game.log",
    r"Program Files\Roberts Space Industries\StarCitizen\LIVE\Game.log",
    r"Games\StarCitizen\LIVE\Game.log",
    r"Games\Roberts Space Industries\StarCitizen\LIVE\Game.log",
    r"Roberts Space Industries\StarCitizen\PTU\Game.log",
];

static SHARD_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"shard\[(pub_[A-Za-z0-9_]+)\]").unwrap());
static BUILD_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"Branch:\s*([A-Za-z0-9._\-]+)").unwrap());
static LOC_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"Player\[([A-Za-z0-9_\-]+)\]\s+requested inventory for Location\[([A-Za-z0-9_\-]+)\]").unwrap()
});
static CHANNEL_JOIN_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"([A-Za-z0-9_\-]+)\s+has\s+(joined|left)\s+the\s+channel\s+'([^':]+?)\s*:\s*([A-Za-z0-9_\-]+)'").unwrap()
});
static DEATH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"<Actor Death>\s+CActor::Kill:\s+'([^']+)'\s+\[\d+\]\s+in zone\s+'([^']+)'\s+killed by\s+'([^']+)'").unwrap()
});
static MISSION_END_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"<EndMission>.*CompletionType\[([A-Za-z0-9_]+)\]").unwrap()
});
static VEHICLE_DESTROY_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)<Vehicle Destruction>.*?Vehicle\s+'([^']+)'[^']*?in\s+zone\s+'([^']*)'.*?to\s+level\s+(\d+)").unwrap()
});
static DRIVEN_BY_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)driven\s+by\s+'([^']+)'").unwrap()
});
static CAUSED_BY_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)caused\s+by\s+'([^']+)'").unwrap()
});

pub fn normalize_sc_vehicle_class(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(pos) = trimmed.rfind('_') {
        let suffix = &trimmed[pos + 1..];
        if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()) {
            return trimmed[..pos].to_string();
        }
    }
    trimmed.to_string()
}

fn vehicle_class_matches_ship(vehicle_class: &str, ship_name: &str) -> bool {
    let v_norm = vehicle_class.to_lowercase().replace('_', " ");
    let s_norm = ship_name.to_lowercase().replace('_', " ");
    if v_norm.is_empty() || s_norm.is_empty() {
        return false;
    }
    if v_norm == s_norm || v_norm.contains(&s_norm) || s_norm.contains(&v_norm) {
        return true;
    }
    let toks: Vec<&str> = s_norm.split_whitespace().filter(|t| t.len() >= 3).collect();
    !toks.is_empty() && toks.iter().all(|t| v_norm.contains(t))
}

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn discover_gamelog_path(configured_exe: &str) -> Option<PathBuf> {
    let trimmed = configured_exe.trim().trim_matches('"');
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        for cand in [
            p.parent().and_then(Path::parent).map(|d| d.join("Game.log")),
            p.parent().map(|d| d.join("Game.log")),
            Some(p.join("Game.log")),
        ]
        .into_iter()
        .flatten()
        {
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for dir in crate::telemetry::grpc_bridge::candidate_sc_install_dirs() {
        let cand = dir.join("Game.log");
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn friendly_shard_label(shard: &str) -> String {
    let low = shard.to_lowercase();
    let region = if low.contains("_use1") || low.contains("_usw") {
        if low.contains("_usw") { "US-West" } else { "US-East" }
    } else if low.contains("_euw") || low.contains("_euc") {
        "EU"
    } else if low.contains("_ap") {
        "APAC"
    } else {
        "PU"
    };
    let num = shard.rsplit('_').next().unwrap_or("");
    if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
        format!("{region} · Shard {num}")
    } else {
        shard.to_string()
    }
}

pub fn map_raw_location(raw: &str) -> (String, String) {
    let low = raw.to_lowercase();
    // Build 13165946+ Jump Points, Nyx, & LEO orbital hubs (specific matches first)
    if low.contains("rr_jp_nyxpyro") {
        return ("Nyx".into(), "Nyx–Pyro Jump Point".into());
    }
    if low.contains("rr_jp_nyxcastra") {
        return ("Nyx".into(), "Nyx–Castra Jump Point".into());
    }
    if low.contains("rr_jp_stantonmagnus") {
        return ("Stanton".into(), "Stanton–Magnus Jump Point".into());
    }
    if low.contains("rr_jp_") {
        if low.contains("pyro") {
            return ("Pyro".into(), raw.to_string());
        }
        if low.contains("nyx") {
            return ("Nyx".into(), raw.to_string());
        }
        return ("Stanton".into(), raw.to_string());
    }
    if low.contains("levski") {
        return ("Nyx".into(), "Levski (Nyx)".into());
    }
    if low.contains("keeger") && low.contains("nyx") {
        return ("Nyx".into(), "Keeger Asteroid Base (Nyx)".into());
    }
    if low.contains("orison") {
        return ("Crusader".into(), "Orison (Crusader)".into());
    }
    if low.contains("grimhex") || low.contains("grim_hex") {
        return ("Crusader".into(), "Grim HEX (Yela Belt)".into());
    }
    if low.contains("seraphim") {
        return ("Crusader".into(), "Seraphim Station".into());
    }
    if low.contains("lorville") || low.contains("hurston") {
        return ("Hurston".into(), "Lorville (Hurston)".into());
    }
    if low.contains("area18") || low.contains("arccorp") {
        return ("ArcCorp".into(), "Area18 (ArcCorp)".into());
    }
    if low.contains("newbabbage") || low.contains("microtech") {
        return ("microTech".into(), "New Babbage (microTech)".into());
    }
    if low.contains("bloom") {
        return ("Bloom".into(), "Bloom (Pyro III)".into());
    }
    if low.contains("checkmate") {
        return ("Checkmate".into(), "Checkmate Station (Pyro)".into());
    }
    if low.contains("ruin") {
        return ("Ruin Station".into(), "Ruin Station (Pyro VI)".into());
    }
    if low.contains("rr_arc_leo") || low.contains("baijini") {
        return ("ArcCorp".into(), "Baijini Point (ArcCorp LEO)".into());
    }
    if low.contains("rr_arc") {
        return ("ArcCorp".into(), format!("ArcCorp Station ({raw})"));
    }
    if low.contains("rr_hur_leo") || low.contains("everus") {
        return ("Hurston".into(), "Everus Harbor (Hurston LEO)".into());
    }
    if low.contains("rr_hur") {
        return ("Hurston".into(), format!("Hurston Station ({raw})"));
    }
    if low.contains("rr_cru") {
        return ("Crusader".into(), format!("Crusader Station ({raw})"));
    }
    if low.contains("rr_mic_leo") || low.contains("tressler") {
        return ("microTech".into(), "Port Tressler (microTech LEO)".into());
    }
    if low.contains("rr_mic") {
        return ("microTech".into(), format!("microTech Station ({raw})"));
    }
    if low.contains("nyx") {
        return ("Nyx".into(), raw.to_string());
    }
    if low.contains("pyro") {
        return ("Pyro".into(), raw.to_string());
    }
    if low.contains("castra") {
        return ("Castra".into(), raw.to_string());
    }
    if low.contains("magnus") {
        return ("Magnus".into(), raw.to_string());
    }
    if low == "crusader" {
        return ("Crusader".into(), "Crusader".into());
    }
    ("Stanton".into(), raw.to_string())
}

fn classify_death_autopsy(killer: &str, raw_zone: &str) -> (&'static str, bool) {
    let k = killer.to_lowercase();
    let z = raw_zone.to_lowercase();
    if k.contains("transitcarriage") || z.contains("elevator") || z.contains("transit") {
        return ("ELEVATOR_GLITCH", false);
    }
    if k.contains("unknown") || k.contains("collision") || k.contains("physics") || k.contains("world") {
        return ("PHYSICS_BUG", false);
    }
    if k.contains("npc") || k.contains("pu_ai") || k.contains("turret") {
        return ("NPC_COMBAT", false);
    }
    ("PVP_COMBAT", true)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeathMarker {
    pub planet: String,
    pub zone: String,
    pub raw_zone: String,
    pub killer: String,
    pub autopsy_kind: String,
    pub timestamp: f64,
}

#[derive(Default)]
pub struct GameLogWatcher {
    pub configured_exe_path: String,
    pub log_path: Option<PathBuf>,
    pub offset: u64,
    pub pilot_handle: String,
    pub detected_shard: String,
    pub detected_build: String,
    pub detected_ship: String,
    pub detected_planet: String,
    pub detected_zone: String,
    pub in_quantum: bool,
    pub server_stall_active: bool,
    pub server_stall_started: f64,
    pub server_stall_reason: String,
    pub last_death: Option<DeathMarker>,
    pub aboard_crew: Vec<String>,
    pub recent_combat_events: VecDeque<Value>,
    pub events_parsed: u64,
    channel_debounce: HashMap<String, f64>,
}

impl GameLogWatcher {
    fn push_combat_event(&mut self, ev: Value) {
        self.recent_combat_events.push_front(ev);
        while self.recent_combat_events.len() > 25 {
            self.recent_combat_events.pop_back();
        }
    }
    pub fn new(configured_exe: &str) -> Self {
        let mut w = Self {
            configured_exe_path: configured_exe.to_string(),
            ..Default::default()
        };
        w.log_path = discover_gamelog_path(configured_exe);
        w.bootstrap_from_file();
        w
    }

    pub fn bootstrap_from_file(&mut self) {
        let Some(ref path) = self.log_path.clone() else {
            return;
        };
        let Ok(mut f) = File::open(path) else {
            return;
        };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        // Scan up to 1.5 MB from the start for `<Join PU> shard[...]` + Branch
        let head_len = len.min(1_500_000) as usize;
        let mut head_buf = vec![0u8; head_len];
        if f.read_exact(&mut head_buf).is_ok() {
            let head_str = String::from_utf8_lossy(&head_buf);
            for line in head_str.lines() {
                if self.detected_build.is_empty() {
                    if let Some(cap) = BUILD_RE.captures(line) {
                        self.detected_build = cap[1].to_string();
                    }
                }
                if line.contains("shard[") {
                    if let Some(cap) = SHARD_RE.captures(line) {
                        self.detected_shard = cap[1].to_string();
                    }
                }
            }
        }
        // Scan last 256 KB for recent ship, zone, boarding & death
        let tail_start = len.saturating_sub(262_144);
        if f.seek(SeekFrom::Start(tail_start)).is_ok() {
            let mut tail_buf = Vec::new();
            if f.read_to_end(&mut tail_buf).is_ok() {
                let tail_str = String::from_utf8_lossy(&tail_buf);
                let lines: Vec<&str> = tail_str.lines().collect();
                let _ = self.parse_lines::<fn(&str) -> Option<Value>>(&lines, false, None);
            }
        }
        self.offset = len;
    }

    pub fn poll_new_events<F>(&mut self, kos_lookup: Option<F>) -> Vec<Value>
    where
        F: Fn(&str) -> Option<Value>,
    {
        if self.log_path.is_none() {
            self.log_path = discover_gamelog_path(&self.configured_exe_path);
        }
        let Some(ref path) = self.log_path.clone() else {
            return Vec::new();
        };
        let Ok(mut f) = File::open(path) else {
            return Vec::new();
        };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            self.offset = 0;
        }
        if len == self.offset {
            return Vec::new();
        }
        if f.seek(SeekFrom::Start(self.offset)).is_err() {
            return Vec::new();
        }
        let mut buf = Vec::new();
        if f.read_to_end(&mut buf).is_err() {
            return Vec::new();
        }
        self.offset = len;
        let text = String::from_utf8_lossy(&buf);
        let lines: Vec<&str> = text.lines().collect();
        self.parse_lines(&lines, true, kos_lookup.as_ref())
    }

    pub fn parse_lines<F>(&mut self, lines: &[&str], emit_events: bool, kos_lookup: Option<&F>) -> Vec<Value>
    where
        F: Fn(&str) -> Option<Value>,
    {
        let mut events = Vec::new();
        let now = now_epoch();

        for &line in lines {
            self.events_parsed += 1;

            if line.contains("shard[") {
                if let Some(cap) = SHARD_RE.captures(line) {
                    self.detected_shard = cap[1].to_string();
                }
            }

            // 30k / Replication Layer stall guard — strictly ignore SC_Frontend menu disconnects!
            if line.contains("<Channel Disconnected>") && line.contains("cause=300") {
                let is_frontend = line.contains("SC_Frontend") || line.contains("remoteAddr=<local>");
                if !is_frontend && !self.server_stall_active {
                    self.server_stall_active = true;
                    self.server_stall_started = now;
                    self.server_stall_reason = "PU Replication Layer disconnect (30k)".to_string();
                    if emit_events {
                        events.push(json!({
                            "kind": "SERVER_STALL_DETECTED",
                            "summary": "Warning: Star Citizen server stall detected! Do NOT Alt+F4 — hold steady while the Replication Layer stows your ship and cargo.",
                        }));
                    }
                }
            } else if self.server_stall_active
                && (line.contains("<Join PU>") || line.contains("ServerRecovered") || line.contains("CReplicationSession::Connected"))
            {
                let elapsed = (now - self.server_stall_started).max(1.0).round() as u64;
                self.server_stall_active = false;
                self.server_stall_reason.clear();
                if emit_events {
                    events.push(json!({
                        "kind": "SERVER_RECOVERED",
                        "elapsed_sec": elapsed,
                        "summary": format!("Server shard recovered after {elapsed} seconds — your ship is intact."),
                    }));
                }
            }

            if let Some(cap) = LOC_RE.captures(line) {
                self.pilot_handle = cap[1].to_string();
                let (planet, zone) = map_raw_location(&cap[2]);
                let changed = self.detected_zone != zone;
                self.detected_planet = planet.clone();
                self.detected_zone = zone.clone();
                if emit_events && changed {
                    events.push(json!({
                        "kind": "LOCATION_CHANGED",
                        "planet": planet,
                        "zone": zone,
                        "summary": format!("Arrived at {zone}."),
                    }));
                }
            }

            if let Some(cap) = CHANNEL_JOIN_RE.captures(line) {
                let handle = cap[1].to_string();
                let action = cap[2].to_lowercase();
                let ship = cap[3].trim().to_string();
                let owner = cap[4].to_string();

                if self.pilot_handle.is_empty() {
                    self.pilot_handle = owner.clone();
                }
                let pilot_is_owner = !self.pilot_handle.is_empty() && owner.eq_ignore_ascii_case(&self.pilot_handle);
                if !ship.is_empty() && (pilot_is_owner || self.detected_ship.is_empty()) {
                    let ship_changed = self.detected_ship != ship;
                    self.detected_ship = ship.clone();
                    if emit_events && ship_changed {
                        events.push(json!({
                            "kind": "SHIP_DETECTED",
                            "ship_name": ship,
                            "owner": owner,
                            "pilot_is_owner": pilot_is_owner,
                            "summary": format!("Live Game.log confirmed active vessel: {}.", self.detected_ship),
                        }));
                    }
                }

                // 25s debounce prevents SC's 5-line comms toast spam!
                let key = format!("{}:{action}", handle.to_lowercase());
                let prev = self.channel_debounce.get(&key).copied().unwrap_or(0.0);
                if now - prev >= 25.0 {
                    self.channel_debounce.insert(key, now);
                    if handle.to_lowercase() != self.pilot_handle.to_lowercase() {
                        if action == "joined" {
                            if !self.aboard_crew.iter().any(|h| h.eq_ignore_ascii_case(&handle)) {
                                self.aboard_crew.push(handle.clone());
                            }
                            if emit_events {
                                if let Some(kos_hit) = kos_lookup.and_then(|f| f(&handle)) {
                                    let reason = kos_hit["reason"].as_str().unwrap_or("Hostile");
                                    let ev = json!({
                                        "id": format!("cbt_{}", self.events_parsed),
                                        "kind": "KOS_STOWAWAY_ALERT",
                                        "handle": handle,
                                        "killer": handle,
                                        "zone": self.detected_zone,
                                        "planet": self.detected_planet,
                                        "is_player_killer": true,
                                        "timestamp": now,
                                        "summary": format!("RED ALERT! KOS hostile {} just boarded your ship channel ({})!", handle, reason),
                                    });
                                    self.push_combat_event(ev.clone());
                                    events.push(ev);
                                } else {
                                    events.push(json!({
                                        "kind": "CREW_BOARDED",
                                        "handle": handle,
                                        "summary": format!("{} joined your ship channel ({}).", handle, self.detected_ship),
                                    }));
                                }
                            }
                        } else {
                            self.aboard_crew.retain(|h| !h.eq_ignore_ascii_case(&handle));
                        }
                    }
                }
            }

            if let Some(cap) = DEATH_RE.captures(line) {
                let victim = &cap[1];
                let raw_zone = &cap[2];
                let killer = &cap[3];
                if self.pilot_handle.is_empty() || victim.eq_ignore_ascii_case(&self.pilot_handle) {
                    let (autopsy_kind, is_pvp) = classify_death_autopsy(killer, raw_zone);
                    let zone_label = if self.detected_zone.is_empty() {
                        raw_zone.to_string()
                    } else {
                        self.detected_zone.clone()
                    };
                    let planet_label = if self.detected_planet.is_empty() {
                        "Stanton".to_string()
                    } else {
                        self.detected_planet.clone()
                    };
                    self.last_death = Some(DeathMarker {
                        planet: planet_label.clone(),
                        zone: zone_label.clone(),
                        raw_zone: raw_zone.to_string(),
                        killer: killer.to_string(),
                        autopsy_kind: autopsy_kind.to_string(),
                        timestamp: now,
                    });
                    if emit_events {
                        let summary = match autopsy_kind {
                            "ELEVATOR_GLITCH" => format!("Star Citizen'd by an elevator/transit glitch ({killer}) at {zone_label}. Corpse marker logged."),
                            "PHYSICS_BUG" => format!("Downed by Star Citizen physics ({killer}) at {zone_label}. Corpse marker logged."),
                            _ => format!("Pilot downed at {zone_label} by {killer}. Corpse recovery marker saved."),
                        };
                        let ev = json!({
                            "id": format!("cbt_{}", self.events_parsed),
                            "kind": "PLAYER_DEATH",
                            "zone": zone_label,
                            "planet": planet_label,
                            "killer": killer,
                            "raw_killer": killer,
                            "autopsy_kind": autopsy_kind,
                            "is_player_killer": is_pvp,
                            "timestamp": now,
                            "summary": summary,
                        });
                        self.push_combat_event(ev.clone());
                        events.push(ev);
                    }
                }
            }

            if let Some(cap) = MISSION_END_RE.captures(line) {
                if emit_events && cap[1].eq_ignore_ascii_case("complete") {
                    events.push(json!({
                        "kind": "MISSION_COMPLETE",
                        "summary": "Mission complete confirmed in Game.log.",
                    }));
                }
            }

            if let Some(cap) = VEHICLE_DESTROY_RE.captures(line) {
                let raw_veh = cap[1].trim().to_string();
                let raw_zone = cap[2].trim().to_string();
                let level: u32 = cap[3].parse().unwrap_or(0);
                if level >= 2 {
                    let veh_class = normalize_sc_vehicle_class(&raw_veh);
                    let driven_by = DRIVEN_BY_RE.captures(line).map(|c| c[1].trim().to_string()).unwrap_or_default();
                    let caused_by = CAUSED_BY_RE.captures(line).map(|c| c[1].trim().to_string()).unwrap_or_else(|| "destruction".into());
                    let is_pilot = (!driven_by.is_empty()
                        && !self.pilot_handle.is_empty()
                        && driven_by.eq_ignore_ascii_case(&self.pilot_handle))
                        || (!self.detected_ship.is_empty() && vehicle_class_matches_ship(&veh_class, &self.detected_ship))
                        || (driven_by.is_empty() && self.pilot_handle.is_empty() && self.detected_ship.is_empty());
                    if emit_events && is_pilot {
                        let (_, mapped_zone) = if raw_zone.is_empty() {
                            ("".to_string(), self.detected_zone.clone())
                        } else {
                            map_raw_location(&raw_zone)
                        };
                        let eff_zone = if mapped_zone.is_empty() { "Unknown Zone".to_string() } else { mapped_zone };
                        let ev = json!({
                            "id": format!("cbt_{}", self.events_parsed),
                            "kind": "VEHICLE_DESTROYED",
                            "vehicle_raw": raw_veh,
                            "vehicle_class": veh_class,
                            "zone": eff_zone,
                            "planet": self.detected_planet,
                            "cause": caused_by,
                            "killer": caused_by,
                            "destroy_level": level,
                            "is_player_killer": false,
                            "timestamp": now,
                            "summary": format!("Vessel destroyed at {} ({}) — unclaimed.", eff_zone, caused_by),
                        });
                        self.push_combat_event(ev.clone());
                        events.push(ev);
                    }
                }
            }
        }
        events
    }

    pub fn status_json(&self) -> Value {
        let elapsed_stall = if self.server_stall_active {
            (now_epoch() - self.server_stall_started).max(0.0).round() as u64
        } else {
            0
        };
        json!({
            "available": self.log_path.is_some(),
            "path": self.log_path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            "pilot_handle": self.pilot_handle,
            "detected_shard": self.detected_shard,
            "shard_label": if self.detected_shard.is_empty() { String::new() } else { friendly_shard_label(&self.detected_shard) },
            "detected_build": self.detected_build,
            "detected_ship": self.detected_ship,
            "detected_planet": self.detected_planet,
            "detected_zone": self.detected_zone,
            "in_quantum": self.in_quantum,
            "last_death": self.last_death,
            "aboard_crew": self.aboard_crew,
            "recent_combat_events": self.recent_combat_events,
            "events_parsed": self.events_parsed,
            "server_stall": {
                "active": self.server_stall_active,
                "elapsed_sec": elapsed_stall,
                "reason": self.server_stall_reason,
            },
        })
    }
}
