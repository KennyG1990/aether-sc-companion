//! 17 Hz Star Citizen Ship Telemetry Simulator, Allied Fleet Grid, Threat Scenarios & Cockpit Dispatch.

use crate::telemetry::keybinds::ActionMapsProfile;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShieldQuadrants {
    pub front: f64,
    pub back: f64,
    pub left: f64,
    pub right: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerVitals {
    pub health_pct: f64,
    pub oxygen_pct: f64,
    pub hydration_pct: f64,
    pub hunger_pct: f64,
    pub heart_rate_bpm: f64,
    pub body_temp_c: f64,
    pub locomotion: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IncomingMissile {
    pub missile_id: String,
    pub missile_type: String,
    pub bearing_clock: String,
    pub bearing_deg: f64,
    pub distance_m: f64,
    pub speed_mps: f64,
    pub eta_sec: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RadarLock {
    pub lock_id: String,
    pub source_name: String,
    pub lock_type: String,
    pub bearing_clock: String,
    pub distance_m: f64,
    pub closing_speed_mps: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScannerSignature {
    pub scan_id: String,
    pub kind: String,
    pub label: String,
    pub ore_name: String,
    pub bearing_clock: String,
    pub distance_m: f64,
    pub mass: f64,
    pub instability: f64,
    pub overcharge_pct: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RadarContact {
    pub contact_id: String,
    pub ship_name: String,
    pub hostile: bool,
    pub bearing_clock: String,
    pub distance_m: f64,
    pub speed_mps: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IncomingCall {
    pub call_id: String,
    pub caller_name: String,
    pub caller_type: String,
    pub channel: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShipTelemetry {
    pub timestamp: f64,
    pub source: String,
    pub zone: String,
    pub planet: String,
    pub speed_mps: f64,
    pub vertical_speed_mps: f64,
    pub radar_altitude_m: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub yaw_deg: f64,
    pub g_force: f64,
    pub hydrogen_fuel_pct: f64,
    pub quantum_fuel_pct: f64,
    pub hull_pct: f64,
    pub shields: ShieldQuadrants,
    pub master_mode: String,
    pub landing_gear_down: bool,
    pub exterior_lights_on: bool,
    pub vtol_enabled: bool,
    pub doors_open: bool,
    pub quantum_spooling: bool,
    pub in_quantum: bool,
    pub flight_assist: bool,
    pub cruise_control: bool,
    pub mining_mode: bool,
    pub power_allocation: String,
    pub gimbal_mode: String,
    pub decoy_count: u32,
    pub noise_count: u32,
    pub under_fire: bool,
    pub alert_level: String,
    pub vitals: PlayerVitals,
    #[serde(default)]
    pub incoming_missiles: Vec<IncomingMissile>,
    #[serde(default)]
    pub radar_locks: Vec<RadarLock>,
    #[serde(default)]
    pub scanner_signatures: Vec<ScannerSignature>,
    #[serde(default)]
    pub radar_contacts: Vec<RadarContact>,
    #[serde(default)]
    pub incoming_calls: Vec<IncomingCall>,
}

impl Default for ShipTelemetry {
    fn default() -> Self {
        Self {
            timestamp: now_epoch(),
            source: "rust_simulator".to_string(),
            zone: "Crusader Orbit".to_string(),
            planet: "Crusader".to_string(),
            speed_mps: 185.0,
            vertical_speed_mps: 0.0,
            radar_altitude_m: 4200.0,
            pitch_deg: 0.0,
            roll_deg: 0.0,
            yaw_deg: 140.0,
            g_force: 1.0,
            hydrogen_fuel_pct: 78.0,
            quantum_fuel_pct: 64.0,
            hull_pct: 100.0,
            shields: ShieldQuadrants {
                front: 100.0,
                back: 100.0,
                left: 100.0,
                right: 100.0,
            },
            master_mode: "SCM".to_string(),
            landing_gear_down: false,
            exterior_lights_on: false,
            vtol_enabled: false,
            doors_open: false,
            quantum_spooling: false,
            in_quantum: false,
            flight_assist: true,
            cruise_control: false,
            mining_mode: false,
            power_allocation: "BALANCED".to_string(),
            gimbal_mode: "AUTO".to_string(),
            decoy_count: 48,
            noise_count: 24,
            under_fire: false,
            alert_level: "NOMINAL".to_string(),
            vitals: PlayerVitals {
                health_pct: 100.0,
                oxygen_pct: 100.0,
                hydration_pct: 92.0,
                hunger_pct: 88.0,
                heart_rate_bpm: 72.0,
                body_temp_c: 37.0,
                locomotion: "PILOT_SEAT".to_string(),
            },
            incoming_missiles: Vec::new(),
            radar_locks: Vec::new(),
            scanner_signatures: Vec::new(),
            radar_contacts: Vec::new(),
            incoming_calls: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AllyShipState {
    pub callsign: String,
    pub pilot_name: String,
    pub ship_name: String,
    pub ship_class: String,
    pub squad: String,
    pub role: String,
    pub planet: String,
    pub zone: String,
    pub orbit_angle_rad: f64,
    pub orbit_radius: f64,
    pub shields_pct: f64,
    pub hull_pct: f64,
    pub fuel_pct: f64,
    #[serde(default = "default_100")]
    pub ammo_pct: f64,
    #[serde(default = "default_100")]
    pub health_pct: f64,
    #[serde(default = "default_100")]
    pub oxygen_pct: f64,
    pub status: String,
    pub under_fire: bool,
    #[serde(default)]
    pub incoming_missile: bool,
    #[serde(default)]
    pub incapacitated: bool,
    pub shard_id: String,
    pub last_seen: f64,
    pub relay_source: String,
}

fn default_100() -> f64 {
    100.0
}

pub struct TelemetrySimulator {
    pub ship: ShipTelemetry,
    pub allies: Vec<AllyShipState>,
    tick: u64,
}

impl Default for TelemetrySimulator {
    fn default() -> Self {
        let ts = now_epoch();
        Self {
            ship: ShipTelemetry::default(),
            allies: vec![
                AllyShipState {
                    callsign: "Valkyrie-2".into(),
                    pilot_name: "Steve".into(),
                    ship_name: "Aegis Sabre".into(),
                    ship_class: "Stealth Fighter".into(),
                    squad: "Alpha Wing".into(),
                    role: "ESCORT".into(),
                    planet: "Crusader".into(),
                    zone: "Yela Asteroid Belt".into(),
                    orbit_angle_rad: 0.9,
                    orbit_radius: 1.5,
                    shields_pct: 94.0,
                    hull_pct: 100.0,
                    fuel_pct: 82.0,
                    ammo_pct: 100.0,
                    health_pct: 100.0,
                    oxygen_pct: 100.0,
                    status: "PATROL".into(),
                    under_fire: false,
                    incoming_missile: false,
                    incapacitated: false,
                    shard_id: String::new(),
                    last_seen: ts,
                    relay_source: "simulated".into(),
                },
                AllyShipState {
                    callsign: "Atlas-4".into(),
                    pilot_name: "Elena".into(),
                    ship_name: "Crusader C2 Hercules".into(),
                    ship_class: "Heavy Freight".into(),
                    squad: "Alpha Wing".into(),
                    role: "CARGO".into(),
                    planet: "Hurston".into(),
                    zone: "Everus Harbor".into(),
                    orbit_angle_rad: 2.6,
                    orbit_radius: 1.8,
                    shields_pct: 100.0,
                    hull_pct: 100.0,
                    fuel_pct: 71.0,
                    ammo_pct: 100.0,
                    health_pct: 100.0,
                    oxygen_pct: 100.0,
                    status: "DOCKED".into(),
                    under_fire: false,
                    incoming_missile: false,
                    incapacitated: false,
                    shard_id: String::new(),
                    last_seen: ts,
                    relay_source: "simulated".into(),
                },
            ],
            tick: 0,
        }
    }
}

impl TelemetrySimulator {
    pub fn step(&mut self) {
        self.tick += 1;
        let t = self.tick as f64 * 0.06;
        self.ship.timestamp = now_epoch();
        self.ship.pitch_deg = (t * 0.4).sin() * 1.4;
        self.ship.roll_deg = (t * 0.25).cos() * 2.1;
        self.ship.yaw_deg = (self.ship.yaw_deg + 0.08) % 360.0;
        for m in &mut self.ship.incoming_missiles {
            m.distance_m = (m.distance_m - 60.0).max(120.0);
            m.eta_sec = ((m.distance_m / m.speed_mps.max(1.0)) * 10.0).round() / 10.0;
        }
        for ally in &mut self.allies {
            ally.orbit_angle_rad = (ally.orbit_angle_rad + 0.004) % std::f64::consts::TAU;
            ally.last_seen = self.ship.timestamp;
        }
    }

    pub fn trigger_scenario(&mut self, scenario: &str) -> String {
        match scenario.trim() {
            "combat_ambush" => {
                self.ship.master_mode = "SCM".into();
                self.ship.under_fire = true;
                self.ship.alert_level = "COMBAT".into();
                self.ship.shields.front = 18.0;
                self.ship.shields.left = 24.0;
                self.ship.hull_pct = 86.0;
                self.ship.zone = "Yela Asteroid Belt".into();
                self.ship.planet = "Crusader".into();
                "Simulated hostile pirate ambush — front shields dropped to 18%, under fire!".into()
            }
            "low_fuel" => {
                self.ship.hydrogen_fuel_pct = 14.0;
                self.ship.alert_level = "CAUTION".into();
                "Simulated low hydrogen fuel scenario (14%).".into()
            }
            "nav_quantum" => {
                self.ship.master_mode = "NAV".into();
                self.ship.in_quantum = true;
                self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
                "Switched simulator to NAV Quantum mode (shields dropped normally for Quantum drive).".into()
            }
            "incoming_missile" => {
                self.ship.master_mode = "SCM".into();
                self.ship.under_fire = true;
                self.ship.alert_level = "COMBAT".into();
                self.ship.incoming_missiles = vec![IncomingMissile {
                    missile_id: "msl_sim_1".into(),
                    missile_type: "EM".into(),
                    bearing_clock: "6 o'clock".into(),
                    bearing_deg: 180.0,
                    distance_m: 1450.0,
                    speed_mps: 640.0,
                    eta_sec: 2.3,
                }];
                "Simulated incoming EM missile at 6 o'clock, 1,450 meters!".into()
            }
            "radar_lock" => {
                self.ship.alert_level = "CAUTION".into();
                self.ship.radar_locks = vec![RadarLock {
                    lock_id: "lock_sim_1".into(),
                    source_name: "NineTails F7A Hornet".into(),
                    lock_type: "MISSILE_LOCK".into(),
                    bearing_clock: "4 o'clock".into(),
                    distance_m: 1800.0,
                    closing_speed_mps: 490.0,
                }];
                "Simulated enemy missile lock on your 4 o'clock.".into()
            }
            "mining_scan" => {
                self.ship.mining_mode = true;
                self.ship.scanner_signatures = vec![ScannerSignature {
                    scan_id: "scan_q_1".into(),
                    kind: "MINING_ROCK".into(),
                    label: "Quantanium Cluster (38% purity)".into(),
                    ore_name: "Quantanium".into(),
                    bearing_clock: "12 o'clock".into(),
                    distance_m: 1120.0,
                    mass: 8400.0,
                    instability: 6.4,
                    overcharge_pct: 32.0,
                }];
                "Simulated high-purity Quantanium rock signature ahead at 12 o'clock.".into()
            }
            "mining_overcharge" => {
                self.ship.mining_mode = true;
                self.ship.alert_level = "CAUTION".into();
                self.ship.scanner_signatures = vec![ScannerSignature {
                    scan_id: "scan_q_oc".into(),
                    kind: "MINING_ROCK".into(),
                    label: "Quantanium Rock (Overcharging)".into(),
                    ore_name: "Quantanium".into(),
                    bearing_clock: "12 o'clock".into(),
                    distance_m: 85.0,
                    mass: 8400.0,
                    instability: 8.2,
                    overcharge_pct: 88.0,
                }];
                "Simulated Quantanium laser overcharge (88% red zone)!".into()
            }
            "enemy_radar" => {
                self.ship.alert_level = "CAUTION".into();
                self.ship.radar_contacts = vec![RadarContact {
                    contact_id: "rad_sim_1".into(),
                    ship_name: "Drake Cutlass Blue".into(),
                    hostile: true,
                    bearing_clock: "2 o'clock".into(),
                    distance_m: 2600.0,
                    speed_mps: 320.0,
                }];
                "Simulated hostile Drake Cutlass Blue radar contact at 2 o'clock.".into()
            }
            "incoming_call" => {
                self.ship.incoming_calls = vec![IncomingCall {
                    call_id: "call_sim_1".into(),
                    caller_name: "Orison Spaceport ATC".into(),
                    caller_type: "ATC".into(),
                    channel: "ATC Hailing Freq 121.5".into(),
                }];
                "Simulated incoming ATC hail on Channel 121.5.".into()
            }
            "ally_critical" | "ally_distress" => {
                if let Some(a) = self.allies.first_mut() {
                    a.shields_pct = 12.0;
                    a.hull_pct = 21.0;
                    a.health_pct = 24.0;
                    a.under_fire = true;
                    a.status = "DISTRESS".into();
                    a.zone = "Grim HEX Approaches".into();
                }
                "Simulated wingman critical hull/health emergency at Grim HEX Approaches!".into()
            }
            "all_clear" | "nominal" => {
                self.ship.under_fire = false;
                self.ship.alert_level = "NOMINAL".into();
                self.ship.hydrogen_fuel_pct = 82.0;
                self.ship.quantum_fuel_pct = 68.0;
                self.ship.hull_pct = 100.0;
                self.ship.shields = ShieldQuadrants { front: 100.0, back: 100.0, left: 100.0, right: 100.0 };
                self.ship.incoming_missiles.clear();
                self.ship.radar_locks.clear();
                self.ship.scanner_signatures.clear();
                self.ship.radar_contacts.clear();
                self.ship.incoming_calls.clear();
                for a in &mut self.allies {
                    a.shields_pct = 96.0;
                    a.hull_pct = 100.0;
                    a.health_pct = 100.0;
                    a.under_fire = false;
                    a.incapacitated = false;
                    a.incoming_missile = false;
                    a.status = "PATROL".into();
                }
                "All simulator alerts cleared — ship and allied wing back to NOMINAL.".into()
            }
            other => format!("Unknown scenario '{other}'."),
        }
    }

    pub fn dispatch_game_action(
        &mut self,
        action_id: &str,
        keybind_bridge_enabled: bool,
        profile: &ActionMapsProfile,
    ) -> (bool, String) {
        let (ok, mut sim_msg) = self.apply_action(action_id);
        if ok && keybind_bridge_enabled {
            let resolved = profile.resolve_binding(action_id);
            if resolved["dispatchable"].as_bool() == Some(true) {
                if let Some(combo) = resolved["combo"].as_str() {
                    sim_msg = format!("{sim_msg} [Keybind ready: {combo}]");
                }
            }
        }
        (ok, sim_msg)
    }

    pub fn apply_action(&mut self, action_id: &str) -> (bool, String) {
        match action_id {
            "toggle_landing_gear" => {
                self.ship.landing_gear_down = !self.ship.landing_gear_down;
                (true, format!("Landing gear {}.", if self.ship.landing_gear_down { "deployed" } else { "retracted" }))
            }
            "toggle_doors" => {
                self.ship.doors_open = !self.ship.doors_open;
                (true, format!("Exterior doors {}.", if self.ship.doors_open { "opened" } else { "sealed" }))
            }
            "toggle_lights" => {
                self.ship.exterior_lights_on = !self.ship.exterior_lights_on;
                (true, format!("Exterior lights {}.", if self.ship.exterior_lights_on { "ON" } else { "OFF" }))
            }
            "toggle_vtol" => {
                self.ship.vtol_enabled = !self.ship.vtol_enabled;
                (true, format!("VTOL thrusters {}.", if self.ship.vtol_enabled { "engaged" } else { "stowed" }))
            }
            "set_master_mode_scm" => {
                self.ship.master_mode = "SCM".into();
                self.ship.quantum_spooling = false;
                self.ship.in_quantum = false;
                self.ship.shields = ShieldQuadrants { front: 85.0, back: 85.0, left: 85.0, right: 85.0 };
                (true, "Switched to SCM combat mode; shields recharging.".into())
            }
            "set_master_mode_nav" => {
                self.ship.master_mode = "NAV".into();
                self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
                (true, "Switched to NAV Quantum mode (shields dropped for Q-Drive).".into())
            }
            "spool_quantum" => {
                self.ship.master_mode = "NAV".into();
                self.ship.quantum_spooling = true;
                self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
                (true, "Quantum drive spooling.".into())
            }
            "power_focus_shields" => {
                self.ship.power_allocation = "SHIELDS".into();
                (true, "Power triangle prioritized to SHIELDS.".into())
            }
            "power_focus_weapons" => {
                self.ship.power_allocation = "WEAPONS".into();
                (true, "Power triangle prioritized to WEAPONS.".into())
            }
            "power_focus_thrusters" => {
                self.ship.power_allocation = "THRUSTERS".into();
                (true, "Power triangle prioritized to THRUSTERS.".into())
            }
            "power_reset_focus" => {
                self.ship.power_allocation = "BALANCED".into();
                (true, "Power triangle balanced 33/33/33.".into())
            }
            "launch_decoy" => {
                self.ship.decoy_count = self.ship.decoy_count.saturating_sub(1);
                if !self.ship.incoming_missiles.is_empty() {
                    self.ship.incoming_missiles.remove(0);
                }
                (true, format!("Decoy flare burst deployed ({} remaining).", self.ship.decoy_count))
            }
            "launch_noise" => {
                self.ship.noise_count = self.ship.noise_count.saturating_sub(1);
                self.ship.radar_locks.clear();
                (true, format!("Noise field deployed ({} remaining).", self.ship.noise_count))
            }
            "equalize_shields" => {
                let avg = (self.ship.shields.front + self.ship.shields.back + self.ship.shields.left + self.ship.shields.right) / 4.0;
                self.ship.shields = ShieldQuadrants { front: avg, back: avg, left: avg, right: avg };
                (true, format!("Shield faces equalized to {avg:.0}%."))
            }
            "toggle_cruise_control" => {
                self.ship.cruise_control = !self.ship.cruise_control;
                (true, format!("Cruise control {}.", if self.ship.cruise_control { "ON" } else { "OFF" }))
            }
            "toggle_mining_mode" => {
                self.ship.mining_mode = !self.ship.mining_mode;
                (true, format!("Mining laser mode {}.", if self.ship.mining_mode { "ACTIVE" } else { "STANDBY" }))
            }
            "request_landing" => (true, "Hailed ATC for hangar clearance.".into()),
            "radar_ping" => (true, "Active 360-degree radar ping emitted.".into()),
            "target_nearest_hostile" => (true, "Locked nearest hostile radar contact.".into()),
            "cycle_gimbal_mode" => {
                self.ship.gimbal_mode = if self.ship.gimbal_mode == "AUTO" { "FIXED".into() } else { "AUTO".into() };
                (true, format!("Gimbal mode switched to {}.", self.ship.gimbal_mode))
            }
            "eject" => (true, "EMERGENCY EJECTION SEQUENCE EXECUTED! Canopy blown.".into()),
            "self_destruct" => (true, "SHIP SELF-DESTRUCT ARMED! 15-second core overload initiated.".into()),
            _ => (false, format!("Unknown action '{action_id}'.")),
        }
    }

    pub fn list_actions_json() -> Vec<Value> {
        let safe = [
            ("toggle_landing_gear", "Deploy or retract landing gear", "flight"),
            ("set_master_mode_scm", "Switch Master Mode to SCM", "flight"),
            ("set_master_mode_nav", "Switch Master Mode to NAV", "flight"),
            ("toggle_lights", "Toggle exterior headlights", "utility"),
            ("toggle_vtol", "Toggle VTOL thrusters", "flight"),
            ("toggle_doors", "Open or close exterior doors", "utility"),
            ("request_landing", "Hail local ATC for landing", "comms"),
            ("spool_quantum", "Spool Quantum Drive (NAV)", "flight"),
            ("toggle_cruise_control", "Toggle IFCS Cruise Control", "flight"),
            ("power_focus_shields", "Max power to Shields", "engineering"),
            ("power_focus_weapons", "Max power to Weapons", "engineering"),
            ("power_focus_thrusters", "Max power to Thrusters", "engineering"),
            ("power_reset_focus", "Balance power 33/33/33", "engineering"),
            ("launch_decoy", "Launch decoy flare burst", "combat"),
            ("launch_noise", "Deploy chaff/noise field", "combat"),
            ("equalize_shields", "Equalize shield quadrants", "combat"),
            ("target_nearest_hostile", "Target nearest hostile", "combat"),
            ("cycle_gimbal_mode", "Cycle weapon gimbal mode", "combat"),
            ("toggle_mining_mode", "Toggle mining operator mode", "industrial"),
            ("radar_ping", "Emit 360 scanner ping", "industrial"),
        ];
        let mut out: Vec<Value> = safe
            .iter()
            .map(|(id, desc, cat)| json!({"id": id, "action_id": id, "description": desc, "category": cat, "destructive": false, "requires_confirmation": false}))
            .collect();
        out.push(json!({"id": "eject", "action_id": "eject", "description": "Emergency pilot ejection", "category": "emergency", "destructive": true, "requires_confirmation": true}));
        out.push(json!({"id": "self_destruct", "action_id": "self_destruct", "description": "Arm self-destruct countdown", "category": "emergency", "destructive": true, "requires_confirmation": true}));
        out
    }
}
