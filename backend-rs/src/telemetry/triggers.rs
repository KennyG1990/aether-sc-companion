//! Context-Aware 17Hz Star Citizen Trigger Engine (Master Mode NAV Suppression, Hysteresis Latches & Ally Alerts).

use crate::telemetry::simulator::{AllyShipState, ShipTelemetry};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn plain_distance_phrase(distance_m: f64) -> &'static str {
    if distance_m <= 600.0 {
        "right on top of us"
    } else if distance_m <= 1600.0 {
        "very close"
    } else if distance_m <= 3600.0 {
        "close"
    } else if distance_m <= 7500.0 {
        "mid-range"
    } else {
        "way out"
    }
}

fn plain_speed_phrase(speed_mps: f64) -> &'static str {
    if speed_mps >= 800.0 {
        "screaming in"
    } else if speed_mps >= 520.0 {
        "coming in fast"
    } else if speed_mps >= 260.0 {
        "closing fast"
    } else {
        "closing in"
    }
}

fn fmt_range_tactical(distance_m: f64) -> String {
    if distance_m >= 1000.0 {
        format!("{:.1} klicks", distance_m / 1000.0)
    } else {
        format!("{distance_m:.0} meters")
    }
}

pub fn prefers_plain_speech(personality_memories: &[String], tone: &str) -> bool {
    let mut plain = false;
    let plain_markers = [
        "plain", "plainly", "no stats", "no statistics", "don't give me statistics",
        "without statistics", "no numbers", "no percentages", "avoid percentages",
        "avoid numbers", "natural language", "talk normal", "casual", "human way",
    ];
    let stats_markers = [
        "exact numbers", "give me statistics", "use percentages",
        "full telemetry numbers", "back to stats", "give me exact stats",
    ];
    for line in std::iter::once(&tone.to_string()).chain(personality_memories.iter()) {
        let low = line.to_lowercase();
        if stats_markers.iter().any(|m| low.contains(m)) {
            plain = false;
        }
        if plain_markers.iter().any(|m| low.contains(m)) {
            plain = true;
        }
    }
    plain
}

pub fn extract_suppressed_alerts(personality_memories: &[String]) -> HashSet<&'static str> {
    let mut suppressed: HashSet<&'static str> = HashSet::new();
    let mute_verbs = [
        "stop mentioning", "stop warning", "stop telling me about", "don't mention",
        "do not mention", "don't warn", "do not warn", "never mention", "ignore ",
        "shut up about", "mute ", "quit mentioning", "stop reminding",
        "don't bug me about", "don't alert", "not mention", "avoid mentioning",
    ];
    let unmute_verbs = [
        "start mentioning", "start warning", "warn me about", "tell me about",
        "unmute ", "re-enable", "resume warning", "back to warning",
    ];
    let topics: &[(&'static str, &[&'static str])] = &[
        ("shields", &["shield", "shields"]),
        ("fuel", &["fuel", "hydrogen", "h2"]),
        ("oxygen", &["oxygen", "o2", "air"]),
        ("radar_lock", &["radar lock", "target lock", "lock-on", "lock on"]),
        ("missile", &["missile", "missiles"]),
        ("ally", &["ally", "allies", "buddy", "friend", "squad"]),
        ("all_alerts", &["all alerts", "all warnings", "stop all warnings", "stay quiet", "radio silence"]),
    ];

    for line in personality_memories {
        let low = line.to_lowercase();
        let is_mute = mute_verbs.iter().any(|v| low.contains(v));
        let is_unmute = !is_mute && unmute_verbs.iter().any(|v| low.contains(v));
        if !is_mute && !is_unmute {
            continue;
        }
        for &(topic, kws) in topics {
            if kws.iter().any(|k| low.contains(k)) {
                if is_mute {
                    suppressed.insert(topic);
                } else if is_unmute {
                    suppressed.remove(topic);
                    suppressed.remove("all_alerts");
                }
            }
        }
    }
    suppressed
}

fn friend_naming_mode(personality_memories: &[String]) -> &'static str {
    let mut mode = "name";
    for line in personality_memories {
        let low = line.to_lowercase();
        if ["name of his ship", "name of their ship", "by their ship", "by ship name", "use ship name", "tell me his ship"]
            .iter()
            .any(|k| low.contains(k))
        {
            mode = "ship";
        } else if ["just tell me his name", "just his name", "just their name", "only their name", "by name only", "use their name"]
            .iter()
            .any(|k| low.contains(k))
        {
            mode = "name";
        } else if low.contains("name and ship") || low.contains("both name and ship") {
            mode = "both";
        }
    }
    mode
}

fn fmt_friend_label(ally: &AllyShipState, mode: &str) -> String {
    let display = if !ally.pilot_name.is_empty() && ally.pilot_name != "Pilot" {
        &ally.pilot_name
    } else {
        &ally.callsign
    };
    match mode {
        "ship" => format!("the {}", ally.ship_name),
        "both" => format!("{display} ({})", ally.ship_name),
        _ => display.to_string(),
    }
}

pub struct ProactiveTriggerEngine {
    pub cooldown_seconds: f64,
    last_fired: HashMap<String, f64>,
    prev_under_fire: bool,
    seen_missile_ids: HashSet<String>,
    seen_radar_ids: HashSet<String>,
    seen_scan_ids: HashSet<String>,
    seen_overcharge_ids: HashSet<String>,
    seen_call_ids: HashSet<String>,
    had_radar_lock: bool,
    shields_latched: bool,
    fuel_low_latched: bool,
    fuel_crit_latched: bool,
    oxygen_latched: bool,
    prev_distress_allies: HashSet<String>,
    prev_critical_allies: HashSet<String>,
    prev_incap_allies: HashSet<String>,
    prev_no_ammo_allies: HashSet<String>,
    prev_missile_allies: HashSet<String>,
}

impl Default for ProactiveTriggerEngine {
    fn default() -> Self {
        Self::new(25.0)
    }
}

impl ProactiveTriggerEngine {
    pub fn new(cooldown_seconds: f64) -> Self {
        Self {
            cooldown_seconds,
            last_fired: HashMap::new(),
            prev_under_fire: false,
            seen_missile_ids: HashSet::new(),
            seen_radar_ids: HashSet::new(),
            seen_scan_ids: HashSet::new(),
            seen_overcharge_ids: HashSet::new(),
            seen_call_ids: HashSet::new(),
            had_radar_lock: false,
            shields_latched: false,
            fuel_low_latched: false,
            fuel_crit_latched: false,
            oxygen_latched: false,
            prev_distress_allies: HashSet::new(),
            prev_critical_allies: HashSet::new(),
            prev_incap_allies: HashSet::new(),
            prev_no_ammo_allies: HashSet::new(),
            prev_missile_allies: HashSet::new(),
        }
    }

    pub fn mark_radar_seen(&mut self, ids: &[String]) {
        for id in ids {
            if !id.trim().is_empty() {
                self.seen_radar_ids.insert(id.clone());
            }
        }
    }

    fn can_fire(&mut self, key: &str, now: f64, cooldown_override: Option<f64>) -> bool {
        let cd = cooldown_override.unwrap_or(self.cooldown_seconds);
        let last = self.last_fired.get(key).copied().unwrap_or(0.0);
        if now - last >= cd {
            self.last_fired.insert(key.to_string(), now);
            true
        } else {
            false
        }
    }

    pub fn evaluate(
        &mut self,
        ship: &ShipTelemetry,
        fleet: &[AllyShipState],
        personality_memories: &[String],
        persona_tone: &str,
        pilot_name: &str,
    ) -> Vec<Value> {
        let now = now_epoch();
        let mut events = Vec::new();
        let plain = prefers_plain_speech(personality_memories, persona_tone);
        let suppressed = extract_suppressed_alerts(personality_memories);
        let friend_mode = friend_naming_mode(personality_memories);

        if suppressed.contains("all_alerts") {
            return events;
        }

        let in_nav_or_quantum =
            ship.master_mode.eq_ignore_ascii_case("NAV") || ship.quantum_spooling || ship.in_quantum;
        let landed_idle = ship.landing_gear_down && ship.speed_mps < 25.0 && !ship.under_fire;
        let shields_expected_online = !in_nav_or_quantum && !landed_idle;

        // 1. Incoming Missile
        let active_msl_ids: HashSet<String> = ship.incoming_missiles.iter().map(|m| m.missile_id.clone()).collect();
        if !suppressed.contains("missile") {
            for msl in &ship.incoming_missiles {
                if !self.seen_missile_ids.contains(&msl.missile_id)
                    && self.can_fire(&format!("missile_{}", msl.missile_id), now, Some(3.0))
                {
                    self.seen_missile_ids.insert(msl.missile_id.clone());
                    let summary = if plain {
                        format!(
                            "Incoming missile! {}, {} and {} — pop decoys!",
                            msl.bearing_clock,
                            plain_distance_phrase(msl.distance_m),
                            plain_speed_phrase(msl.speed_mps)
                        )
                    } else {
                        format!(
                            "Incoming {} missile! {}, {} out, {:.0} meters per second — {:.1} seconds!",
                            msl.missile_type,
                            msl.bearing_clock,
                            fmt_range_tactical(msl.distance_m),
                            msl.speed_mps,
                            msl.eta_sec
                        )
                    };
                    events.push(json!({
                        "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                        "event_type": "INCOMING_MISSILE",
                        "severity": "CRITICAL",
                        "summary": summary,
                        "timestamp": now,
                    }));
                }
            }
        }
        self.seen_missile_ids.retain(|id| active_msl_ids.contains(id));

        // 2. Radar / Missile Lock
        let has_lock = !ship.radar_locks.is_empty();
        if !suppressed.contains("radar_lock")
            && has_lock
            && !self.had_radar_lock
            && self.can_fire("radar_lock", now, Some(8.0))
        {
            let lk = &ship.radar_locks[0];
            let lock_word = if lk.lock_type == "MISSILE_LOCK" { "Missile lock" } else { "Radar lock" };
            let summary = if plain {
                format!(
                    "{lock_word}! {} on your {}, {} and {}.",
                    lk.source_name,
                    lk.bearing_clock,
                    plain_distance_phrase(lk.distance_m),
                    plain_speed_phrase(lk.closing_speed_mps)
                )
            } else {
                format!(
                    "{lock_word} from {}, {}, {} out, closing at {:.0} meters per second.",
                    lk.source_name,
                    lk.bearing_clock,
                    fmt_range_tactical(lk.distance_m),
                    lk.closing_speed_mps
                )
            };
            events.push(json!({
                "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                "event_type": "RADAR_LOCK",
                "severity": if lk.lock_type == "MISSILE_LOCK" { "CRITICAL" } else { "CAUTION" },
                "summary": summary,
                "timestamp": now,
            }));
        }
        self.had_radar_lock = has_lock;

        // 3. Shields Critical (SUPPRESSED in NAV / Quantum / Landed!)
        let min_shield = ship
            .shields
            .front
            .min(ship.shields.back)
            .min(ship.shields.left)
            .min(ship.shields.right);

        if !shields_expected_online {
            self.shields_latched = false;
        } else if min_shield >= 55.0 {
            self.shields_latched = false;
        } else if !suppressed.contains("shields")
            && min_shield < 30.0
            && !self.shields_latched
            && self.can_fire("shields_critical", now, None)
        {
            self.shields_latched = true;
            let summary = if plain {
                format!("Shields are almost gone, {pilot_name}! Break off!")
            } else {
                format!("Shield quadrant critical at {min_shield:.0}%. Recommend evasive maneuvers or power to shields.")
            };
            events.push(json!({
                "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                "event_type": "SHIELDS_CRITICAL",
                "severity": "CRITICAL",
                "summary": summary,
                "timestamp": now,
            }));
        }

        // 4. Under Fire Transition
        if ship.under_fire && !self.prev_under_fire && self.can_fire("combat_start", now, None) {
            let summary = if in_nav_or_quantum {
                format!("Taking fire in NAV mode with shields offline, {pilot_name} — drop to SCM!")
            } else if plain {
                format!("Taking fire in {}!", ship.zone)
            } else {
                format!("Hostile fire detected in {}! Current mode: {}.", ship.zone, ship.master_mode)
            };
            events.push(json!({
                "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                "event_type": "UNDER_FIRE",
                "severity": "CRITICAL",
                "summary": summary,
                "timestamp": now,
            }));
        }
        self.prev_under_fire = ship.under_fire;

        // 5. Low Hydrogen Fuel Hysteresis
        if ship.hydrogen_fuel_pct >= 28.0 {
            self.fuel_low_latched = false;
            self.fuel_crit_latched = false;
        } else if !suppressed.contains("fuel") {
            if ship.hydrogen_fuel_pct < 8.0 && !self.fuel_crit_latched && self.can_fire("crit_h2", now, None) {
                self.fuel_crit_latched = true;
                self.fuel_low_latched = true;
                let summary = if plain {
                    format!("Hydrogen's practically empty, {pilot_name} — find a pad now!")
                } else {
                    format!("Hydrogen fuel emergency at {:.0}%! Immediate refuel required.", ship.hydrogen_fuel_pct)
                };
                events.push(json!({
                    "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    "event_type": "LOW_HYDROGEN_FUEL",
                    "severity": "CRITICAL",
                    "summary": summary,
                    "timestamp": now,
                }));
            } else if ship.hydrogen_fuel_pct < 18.0 && !self.fuel_low_latched && self.can_fire("low_h2", now, None) {
                self.fuel_low_latched = true;
                let summary = if plain {
                    format!("Hydrogen's running dry, {pilot_name} — we'll need a refuel soon.")
                } else {
                    format!("Hydrogen fuel critically low at {:.0}%. Nearest refuel pad advised.", ship.hydrogen_fuel_pct)
                };
                events.push(json!({
                    "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    "event_type": "LOW_HYDROGEN_FUEL",
                    "severity": "CAUTION",
                    "summary": summary,
                    "timestamp": now,
                }));
            }
        }

        // 6. Low Oxygen Hysteresis
        if ship.vitals.oxygen_pct >= 60.0 {
            self.oxygen_latched = false;
        } else if !suppressed.contains("oxygen")
            && ship.vitals.oxygen_pct < 35.0
            && !self.oxygen_latched
            && self.can_fire("low_o2", now, None)
        {
            self.oxygen_latched = true;
            let summary = if plain {
                "Suit air is getting dangerously low.".to_string()
            } else {
                format!("Pilot suit oxygen dropping ({:.0}%).", ship.vitals.oxygen_pct)
            };
            events.push(json!({
                "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                "event_type": "LOW_OXYGEN",
                "severity": "CRITICAL",
                "summary": summary,
                "timestamp": now,
            }));
        }

        // 7. Mining scanner signatures & overcharge
        let active_scan_ids: HashSet<String> = ship.scanner_signatures.iter().map(|s| s.scan_id.clone()).collect();
        for sc in &ship.scanner_signatures {
            if sc.overcharge_pct >= 80.0 && !self.seen_overcharge_ids.contains(&sc.scan_id) {
                self.seen_overcharge_ids.insert(sc.scan_id.clone());
                let summary = if plain {
                    format!("Back off the laser, {pilot_name} — that {} rock is overcharging, it's about to blow!", sc.ore_name)
                } else {
                    format!("Mining overcharge alert! {} rock at {:.0}% red zone — cut laser power immediately!", sc.ore_name, sc.overcharge_pct)
                };
                events.push(json!({
                    "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    "event_type": "MINING_OVERCHARGE",
                    "severity": "CRITICAL",
                    "summary": summary,
                    "timestamp": now,
                }));
            } else if !self.seen_scan_ids.contains(&sc.scan_id)
                && self.can_fire(&format!("scan_{}", sc.scan_id), now, Some(6.0))
            {
                self.seen_scan_ids.insert(sc.scan_id.clone());
                let summary = if plain {
                    format!(
                        "Hey {pilot_name}, there's a {} deposit up ahead — {}, {}.",
                        sc.ore_name,
                        sc.bearing_clock,
                        plain_distance_phrase(sc.distance_m)
                    )
                } else {
                    format!(
                        "Scanner contact ahead: {} at {}, {} out (mass {:.0}, instability {:.1}).",
                        sc.label,
                        sc.bearing_clock,
                        fmt_range_tactical(sc.distance_m),
                        sc.mass,
                        sc.instability
                    )
                };
                events.push(json!({
                    "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    "event_type": "SCAN_DETECTED",
                    "severity": "INFO",
                    "summary": summary,
                    "timestamp": now,
                }));
            }
        }
        self.seen_scan_ids.retain(|id| active_scan_ids.contains(id));
        self.seen_overcharge_ids.retain(|id| active_scan_ids.contains(id));

        // 8. Enemy Radar Contacts
        let active_radar_ids: HashSet<String> = ship.radar_contacts.iter().map(|c| c.contact_id.clone()).collect();
        for rc in &ship.radar_contacts {
            if rc.hostile
                && !self.seen_radar_ids.contains(&rc.contact_id)
                && self.can_fire(&format!("rad_{}", rc.contact_id), now, Some(8.0))
            {
                self.seen_radar_ids.insert(rc.contact_id.clone());
                let summary = if plain {
                    format!("Heads up — hostile {} just showed up on radar, {}, {}.", rc.ship_name, rc.bearing_clock, plain_distance_phrase(rc.distance_m))
                } else {
                    format!("Hostile radar contact: {} at {}, {} out, {:.0} meters per second.", rc.ship_name, rc.bearing_clock, fmt_range_tactical(rc.distance_m), rc.speed_mps)
                };
                events.push(json!({
                    "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    "event_type": "ENEMY_RADAR_CONTACT",
                    "severity": "CAUTION",
                    "summary": summary,
                    "timestamp": now,
                }));
            }
        }
        self.seen_radar_ids.retain(|id| active_radar_ids.contains(id));

        // 9. Incoming Calls / ATC Hail
        let active_call_ids: HashSet<String> = ship.incoming_calls.iter().map(|c| c.call_id.clone()).collect();
        for call in &ship.incoming_calls {
            if !self.seen_call_ids.contains(&call.call_id)
                && self.can_fire(&format!("call_{}", call.call_id), now, Some(5.0))
            {
                self.seen_call_ids.insert(call.call_id.clone());
                let summary = if call.caller_type == "ATC" {
                    format!("ATC is hailing us on {}.", call.channel)
                } else {
                    format!("Hey {pilot_name}, {} is calling you.", call.caller_name)
                };
                events.push(json!({
                    "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                    "event_type": "INCOMING_CALL",
                    "severity": "INFO",
                    "summary": summary,
                    "timestamp": now,
                }));
            }
        }
        self.seen_call_ids.retain(|id| active_call_ids.contains(id));

        // 10. Ally State Transitions (zero chat leakage)
        let cur_incap: HashSet<String> = fleet.iter().filter(|a| a.incapacitated).map(|a| a.callsign.clone()).collect();
        let cur_crit: HashSet<String> = fleet.iter().filter(|a| !a.incapacitated && (a.health_pct < 28.0 || a.hull_pct < 28.0)).map(|a| a.callsign.clone()).collect();
        let cur_ammo: HashSet<String> = fleet.iter().filter(|a| a.ammo_pct <= 5.0).map(|a| a.callsign.clone()).collect();
        let cur_msl: HashSet<String> = fleet.iter().filter(|a| a.incoming_missile).map(|a| a.callsign.clone()).collect();
        let cur_distress: HashSet<String> = fleet.iter().filter(|a| a.status == "DISTRESS" || a.under_fire).map(|a| a.callsign.clone()).collect();

        if !suppressed.contains("ally") {
            let new_incap: Vec<String> = cur_incap.difference(&self.prev_incap_allies).cloned().collect();
            for cs in &new_incap {
                if let Some(ally) = fleet.iter().find(|a| &a.callsign == cs) {
                    if self.can_fire(&format!("ally_incap_{cs}"), now, Some(15.0)) {
                        let fl = fmt_friend_label(ally, friend_mode);
                        events.push(json!({
                            "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                            "event_type": "ALLY_INCAPACITATED",
                            "severity": "CRITICAL",
                            "summary": format!("{fl} is down — incapacitated at {}!", ally.zone),
                            "friend_name": fl,
                            "ship_name": ally.ship_name,
                            "zone": ally.zone,
                            "timestamp": now,
                        }));
                    }
                }
            }
            let new_crit: Vec<String> = cur_crit.difference(&self.prev_critical_allies).cloned().collect();
            for cs in &new_crit {
                if let Some(ally) = fleet.iter().find(|a| &a.callsign == cs) {
                    if self.can_fire(&format!("ally_crit_{cs}"), now, Some(15.0)) {
                        let fl = fmt_friend_label(ally, friend_mode);
                        let summary = if plain {
                            format!("{fl} is almost dead over at {}!", ally.zone)
                        } else {
                            format!("Ally critical: {fl} hull at {:.0}%, pilot health {:.0}% at {}!", ally.hull_pct, ally.health_pct, ally.zone)
                        };
                        events.push(json!({
                            "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                            "event_type": "ALLY_CRITICAL",
                            "severity": "CRITICAL",
                            "summary": summary,
                            "friend_name": fl,
                            "ship_name": ally.ship_name,
                            "zone": ally.zone,
                            "timestamp": now,
                        }));
                    }
                }
            }
            let new_ammo: Vec<String> = cur_ammo.difference(&self.prev_no_ammo_allies).cloned().collect();
            for cs in &new_ammo {
                if let Some(ally) = fleet.iter().find(|a| &a.callsign == cs) {
                    if self.can_fire(&format!("ally_ammo_{cs}"), now, Some(20.0)) {
                        let fl = fmt_friend_label(ally, friend_mode);
                        events.push(json!({
                            "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                            "event_type": "ALLY_OUT_OF_AMMO",
                            "severity": "CAUTION",
                            "summary": format!("Squad update: {fl} ballistic ammo depleted ({:.0}%) at {}.", ally.ammo_pct, ally.zone),
                            "timestamp": now,
                        }));
                    }
                }
            }
            let new_msl: Vec<String> = cur_msl.difference(&self.prev_missile_allies).cloned().collect();
            for cs in &new_msl {
                if let Some(ally) = fleet.iter().find(|a| &a.callsign == cs) {
                    if self.can_fire(&format!("ally_msl_{cs}"), now, Some(10.0)) {
                        let fl = fmt_friend_label(ally, friend_mode);
                        events.push(json!({
                            "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                            "event_type": "ALLY_INCOMING_MISSILE",
                            "severity": "CRITICAL",
                            "summary": format!("Fleet threat: incoming missile tracked on {fl} at {}.", ally.zone),
                            "timestamp": now,
                        }));
                    }
                }
            }
            let new_distress: Vec<String> = cur_distress.difference(&self.prev_distress_allies).cloned().collect();
            for cs in &new_distress {
                if cur_incap.contains(cs) || cur_crit.contains(cs) {
                    continue;
                }
                if let Some(ally) = fleet.iter().find(|a| &a.callsign == cs) {
                    if self.can_fire(&format!("ally_distress_{cs}"), now, None) {
                        let fl = fmt_friend_label(ally, friend_mode);
                        let summary = if plain {
                            let sh_txt = if ally.shields_pct < 35.0 { "shields are nearly gone" } else { "taking heavy fire" };
                            format!("{fl} — {sh_txt} near {}!", ally.zone)
                        } else {
                            format!("Fleet alert: {fl} is under fire at {} (Shields {:.0}%, Hull {:.0}%).", ally.zone, ally.shields_pct, ally.hull_pct)
                        };
                        events.push(json!({
                            "event_id": format!("evt_{}", &Uuid::new_v4().simple().to_string()[..8]),
                            "event_type": "ALLY_DISTRESS",
                            "severity": "CRITICAL",
                            "summary": summary,
                            "friend_name": fl,
                            "ship_name": ally.ship_name,
                            "zone": ally.zone,
                            "timestamp": now,
                        }));
                    }
                }
            }
        }

        self.prev_incap_allies = cur_incap;
        self.prev_critical_allies = cur_crit;
        self.prev_no_ammo_allies = cur_ammo;
        self.prev_missile_allies = cur_msl;
        self.prev_distress_allies = cur_distress;

        events
    }
}
