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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PowerAnnunciatorStatus {
    pub pwr: i32,
    pub wpn: i32,
    pub thr: i32,
    pub shld: i32,
    pub cool: i32,
    pub qdrv: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShipPowerState {
    pub master_on: bool,
    pub throttle_pct: u8,
    pub preset: String,
    pub weapons_on: bool,
    pub thrusters_on: bool,
    pub shields_on: bool,
    pub weapons_pct: u8,
    pub thrusters_pct: u8,
    pub shields_pct: u8,
    pub weapons_pips: u8,
    pub thrusters_pips: u8,
    pub shields_pips: u8,
    pub max_pips_per_sys: u8,
    pub total_pip_pool: u8,
    pub shield_bias: String,
    pub telemetry_authority: String,
    #[serde(default)]
    pub annunciators: PowerAnnunciatorStatus,
}

impl Default for ShipPowerState {
    fn default() -> Self {
        Self {
            master_on: true,
            throttle_pct: 100,
            preset: "BALANCED".to_string(),
            weapons_on: true,
            thrusters_on: true,
            shields_on: true,
            weapons_pct: 33,
            thrusters_pct: 34,
            shields_pct: 33,
            weapons_pips: 4,
            thrusters_pips: 4,
            shields_pips: 4,
            max_pips_per_sys: 8,
            total_pip_pool: 12,
            shield_bias: "BALANCED".to_string(),
            telemetry_authority: "commanded_state".to_string(),
            annunciators: PowerAnnunciatorStatus::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PowerControlCommand {
    pub preset: Option<String>,
    pub master_on: Option<bool>,
    pub weapons_on: Option<bool>,
    pub thrusters_on: Option<bool>,
    pub shields_on: Option<bool>,
    pub throttle_pct: Option<i64>,
    pub weapons_pct: Option<f64>,
    pub thrusters_pct: Option<f64>,
    pub shields_pct: Option<f64>,
    pub weapons_pips: Option<i64>,
    pub thrusters_pips: Option<i64>,
    pub shields_pips: Option<i64>,
    pub delta_weapons_pips: Option<i64>,
    pub delta_thrusters_pips: Option<i64>,
    pub delta_shields_pips: Option<i64>,
    pub shield_bias: Option<String>,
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

fn default_contact_radius() -> f64 {
    1.65
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RadarContact {
    pub contact_id: String,
    #[serde(default)]
    pub callsign: String,
    pub ship_name: String,
    pub hostile: bool,
    #[serde(default)]
    pub iff: String,
    pub bearing_clock: String,
    pub distance_m: f64,
    pub speed_mps: f64,
    #[serde(default)]
    pub planet: String,
    #[serde(default)]
    pub zone: String,
    #[serde(default)]
    pub orbit_angle_rad: f64,
    #[serde(default = "default_contact_radius")]
    pub orbit_radius: f64,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub telemetry_authority: String,
}

impl Default for RadarContact {
    fn default() -> Self {
        Self {
            contact_id: String::new(),
            callsign: String::new(),
            ship_name: "Unknown Vessel".into(),
            hostile: false,
            iff: "unknown".into(),
            bearing_clock: "12 o'clock".into(),
            distance_m: 2500.0,
            speed_mps: 0.0,
            planet: "Crusader".into(),
            zone: "Crusader Orbit".into(),
            orbit_angle_rad: 0.75,
            orbit_radius: 1.65,
            locked: false,
            telemetry_authority: "simulator".into(),
        }
    }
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
    #[serde(default)]
    pub power_state: ShipPowerState,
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
            power_state: ShipPowerState::default(),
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
    pub quantum_fuel_pct: f64,
    #[serde(default = "default_100")]
    pub shield_front_pct: f64,
    #[serde(default = "default_100")]
    pub shield_back_pct: f64,
    #[serde(default = "default_100")]
    pub shield_left_pct: f64,
    #[serde(default = "default_100")]
    pub shield_right_pct: f64,
    #[serde(default = "default_100")]
    pub ammo_pct: f64,
    #[serde(default = "default_100")]
    pub health_pct: f64,
    #[serde(default = "default_100")]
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

impl Default for AllyShipState {
    fn default() -> Self {
        Self {
            callsign: String::new(),
            pilot_name: "Pilot".into(),
            ship_name: "Unknown Vessel".into(),
            ship_class: "Co-Pilot".into(),
            squad: "Party Wing".into(),
            role: "PILOT".into(),
            planet: "Crusader".into(),
            zone: "Stanton".into(),
            orbit_angle_rad: 0.4,
            orbit_radius: 1.9,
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
            telemetry_authority: "simulated".into(),
            status: "PATROL".into(),
            under_fire: false,
            incoming_missile: false,
            incapacitated: false,
            shard_id: String::new(),
            last_seen: now_epoch(),
            relay_source: "simulated".into(),
        }
    }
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
                    quantum_fuel_pct: 88.0,
                    shield_front_pct: 90.0,
                    shield_back_pct: 98.0,
                    shield_left_pct: 94.0,
                    shield_right_pct: 94.0,
                    ammo_pct: 100.0,
                    health_pct: 100.0,
                    oxygen_pct: 100.0,
                    missiles_remaining: 4,
                    missiles_max: 4,
                    weapons_summary: "4x CF-337 Panther Laser Repeater (S3)".into(),
                    missiles_summary: "4/4Dominator II (S2 EM)".into(),
                    shields_summary: "2x FR-66 (S1 Military)".into(),
                    power_summary: "BALANCED W33/T34/S33".into(),
                    telemetry_authority: "simulator".into(),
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
                    quantum_fuel_pct: 91.0,
                    shield_front_pct: 100.0,
                    shield_back_pct: 100.0,
                    shield_left_pct: 100.0,
                    shield_right_pct: 100.0,
                    ammo_pct: 100.0,
                    health_pct: 100.0,
                    oxygen_pct: 100.0,
                    missiles_remaining: 0,
                    missiles_max: 0,
                    weapons_summary: "2x AD5B + 2x Dual Rhino Turrets".into(),
                    missiles_summary: "None (Cargo Transport)".into(),
                    shields_summary: "2x FR-86 (S3 Military)".into(),
                    power_summary: "BALANCED W33/T34/S33".into(),
                    telemetry_authority: "simulator".into(),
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
        for rc in &mut self.ship.radar_contacts {
            rc.orbit_angle_rad = (rc.orbit_angle_rad + 0.0045) % std::f64::consts::TAU;
        }
    }

    pub fn seed_f16_tactical_contacts(&mut self, authority: &str) -> Vec<String> {
        self.ship
            .radar_contacts
            .retain(|c| c.telemetry_authority == "gamelog_kos");
        let auth = if authority.trim().is_empty() {
            "simulator"
        } else {
            authority.trim()
        };
        let tracks = vec![
            RadarContact {
                contact_id: "rad_f16_hostile_1".into(),
                callsign: "BANDIT-1".into(),
                ship_name: "NineTails F7A Hornet".into(),
                hostile: true,
                iff: "hostile".into(),
                bearing_clock: "12 o'clock".into(),
                distance_m: 1850.0,
                speed_mps: 410.0,
                planet: "Crusader".into(),
                zone: "Grim HEX Asteroid Belt (Yela)".into(),
                orbit_angle_rad: 0.72,
                orbit_radius: 1.52,
                locked: true,
                telemetry_authority: auth.into(),
            },
            RadarContact {
                contact_id: "rad_f16_hostile_2".into(),
                callsign: "BANDIT-2".into(),
                ship_name: "Drake Cutlass Blue".into(),
                hostile: true,
                iff: "hostile".into(),
                bearing_clock: "2 o'clock".into(),
                distance_m: 3100.0,
                speed_mps: 325.0,
                planet: "Crusader".into(),
                zone: "Yela Belt".into(),
                orbit_angle_rad: 1.48,
                orbit_radius: 1.82,
                locked: false,
                telemetry_authority: auth.into(),
            },
            RadarContact {
                contact_id: "rad_f16_friendly_1".into(),
                callsign: "UEE-NAVY-4".into(),
                ship_name: "Aegis Hammerhead".into(),
                hostile: false,
                iff: "friendly".into(),
                bearing_clock: "9 o'clock".into(),
                distance_m: 4400.0,
                speed_mps: 145.0,
                planet: "Hurston".into(),
                zone: "Everus Harbor".into(),
                orbit_angle_rad: 2.05,
                orbit_radius: 1.58,
                locked: false,
                telemetry_authority: auth.into(),
            },
            RadarContact {
                contact_id: "rad_f16_friendly_2".into(),
                callsign: "CRUS-SEC-2".into(),
                ship_name: "Crusader Ares Ion".into(),
                hostile: false,
                iff: "friendly".into(),
                bearing_clock: "10 o'clock".into(),
                distance_m: 3800.0,
                speed_mps: 220.0,
                planet: "Crusader".into(),
                zone: "Seraphim Station".into(),
                orbit_angle_rad: 3.35,
                orbit_radius: 1.62,
                locked: false,
                telemetry_authority: auth.into(),
            },
            RadarContact {
                contact_id: "rad_f16_unknown_1".into(),
                callsign: "BOGEY-7".into(),
                ship_name: "Unidentified Medium Signature".into(),
                hostile: false,
                iff: "unknown".into(),
                bearing_clock: "1 o'clock".into(),
                distance_m: 5900.0,
                speed_mps: 275.0,
                planet: "Crusader".into(),
                zone: "Yela Asteroid Belt".into(),
                orbit_angle_rad: 4.55,
                orbit_radius: 2.05,
                locked: false,
                telemetry_authority: auth.into(),
            },
            RadarContact {
                contact_id: "rad_f16_unknown_2".into(),
                callsign: "TRACK-19".into(),
                ship_name: "Uncorrelated FCR Brick".into(),
                hostile: false,
                iff: "unknown".into(),
                bearing_clock: "5 o'clock".into(),
                distance_m: 7200.0,
                speed_mps: 190.0,
                planet: "Hurston".into(),
                zone: "HUR-L1 Corridor".into(),
                orbit_angle_rad: 5.15,
                orbit_radius: 2.12,
                locked: false,
                telemetry_authority: auth.into(),
            },
        ];
        let ids: Vec<String> = tracks.iter().map(|t| t.contact_id.clone()).collect();
        self.ship.radar_contacts.extend(tracks);
        ids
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
                if self.ship.radar_contacts.is_empty() {
                    self.ship.radar_contacts.push(RadarContact {
                        contact_id: "rad_ambush_1".into(),
                        callsign: "BANDIT-1".into(),
                        ship_name: "NineTails F7A Hornet".into(),
                        hostile: true,
                        iff: "hostile".into(),
                        bearing_clock: "12 o'clock".into(),
                        distance_m: 1450.0,
                        speed_mps: 430.0,
                        planet: "Crusader".into(),
                        zone: "Yela Asteroid Belt".into(),
                        orbit_angle_rad: 0.72,
                        orbit_radius: 1.52,
                        locked: true,
                        telemetry_authority: "simulator".into(),
                    });
                }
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
                if self.ship.radar_contacts.is_empty() {
                    self.ship.radar_contacts.push(RadarContact {
                        contact_id: "rad_lock_1".into(),
                        callsign: "BANDIT-1".into(),
                        ship_name: "NineTails F7A Hornet".into(),
                        hostile: true,
                        iff: "hostile".into(),
                        bearing_clock: "4 o'clock".into(),
                        distance_m: 1800.0,
                        speed_mps: 490.0,
                        planet: self.ship.planet.clone(),
                        zone: self.ship.zone.clone(),
                        orbit_angle_rad: 1.05,
                        orbit_radius: 1.56,
                        locked: true,
                        telemetry_authority: "simulator".into(),
                    });
                }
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
                    callsign: "BANDIT-1".into(),
                    ship_name: "Drake Cutlass Blue".into(),
                    hostile: true,
                    iff: "hostile".into(),
                    bearing_clock: "2 o'clock".into(),
                    distance_m: 2600.0,
                    speed_mps: 320.0,
                    planet: self.ship.planet.clone(),
                    zone: self.ship.zone.clone(),
                    orbit_angle_rad: 0.85,
                    orbit_radius: 1.55,
                    locked: true,
                    telemetry_authority: "simulator".into(),
                }];
                "Simulated hostile Drake Cutlass Blue radar contact at 2 o'clock.".into()
            }
            "f16_iff_demo" | "tactical_contacts" => {
                let _ = self.seed_f16_tactical_contacts("simulator");
                "Seeded F-16 HSD/FCR IFF contacts (Hostile Red, Friendly Blue, Unknown Yellow).".into()
            }
            "clear_contacts" => {
                self.ship.radar_contacts.clear();
                self.ship.radar_locks.clear();
                "Cleared tactical radar contacts.".into()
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
            let (_sent, kb_msg) = profile.dispatch_to_starcitizen(action_id, 1);
            sim_msg = format!("{sim_msg} [{kb_msg}]");
        }
        (ok, sim_msg)
    }

    pub fn sync_power_derived(&mut self) {
        let p = &mut self.ship.power_state;
        p.max_pips_per_sys = 8;
        p.total_pip_pool = 12;
        if !p.master_on {
            p.weapons_pct = 0;
            p.thrusters_pct = 0;
            p.shields_pct = 0;
            p.preset = "OFFLINE".to_string();
            self.ship.power_allocation = "OFFLINE".to_string();
            return;
        }
        let w = if p.weapons_on { p.weapons_pips.clamp(1, 8) as f64 } else { 0.0 };
        let t = if p.thrusters_on { p.thrusters_pips.clamp(1, 8) as f64 } else { 0.0 };
        let s = if p.shields_on { p.shields_pips.clamp(1, 8) as f64 } else { 0.0 };
        let sum = w + t + s;
        if sum <= 0.0 {
            p.weapons_pct = 0;
            p.thrusters_pct = 0;
            p.shields_pct = 0;
            p.preset = "IDLE".to_string();
            self.ship.power_allocation = "IDLE".to_string();
            return;
        }
        let w_pct = ((w / sum) * 100.0).round() as i64;
        let t_pct = ((t / sum) * 100.0).round() as i64;
        let s_pct = (100 - w_pct - t_pct).max(0);
        p.weapons_pct = w_pct.clamp(0, 100) as u8;
        p.thrusters_pct = t_pct.clamp(0, 100) as u8;
        p.shields_pct = s_pct.clamp(0, 100) as u8;

        if p.weapons_on && p.thrusters_on && p.shields_on {
            if p.weapons_pips == 4 && p.thrusters_pips == 4 && p.shields_pips == 4 {
                p.preset = "BALANCED".to_string();
            } else if p.weapons_pips >= 7 && p.weapons_pips > p.thrusters_pips && p.weapons_pips > p.shields_pips {
                p.preset = "WEAPONS".to_string();
            } else if p.thrusters_pips >= 7 && p.thrusters_pips > p.weapons_pips && p.thrusters_pips > p.shields_pips {
                p.preset = "THRUSTERS".to_string();
            } else if p.shields_pips >= 7 && p.shields_pips > p.weapons_pips && p.shields_pips > p.thrusters_pips {
                p.preset = "SHIELDS".to_string();
            } else {
                p.preset = "CUSTOM".to_string();
            }
        } else if !p.weapons_on && !p.shields_on && p.thrusters_on {
            p.preset = "STEALTH".to_string();
        } else {
            p.preset = "CUSTOM".to_string();
        }
        self.ship.power_allocation = p.preset.clone();
    }

    pub fn apply_power_command(
        &mut self,
        cmd: &PowerControlCommand,
        keybind_bridge_enabled: bool,
        profile: &ActionMapsProfile,
    ) -> Value {
        let mut dispatched: Vec<(String, u8)> = Vec::new();
        let prev_master = self.ship.power_state.master_on;
        let prev_w_on = self.ship.power_state.weapons_on;
        let prev_t_on = self.ship.power_state.thrusters_on;
        let prev_s_on = self.ship.power_state.shields_on;
        let prev_w_pips = self.ship.power_state.weapons_pips;
        let prev_t_pips = self.ship.power_state.thrusters_pips;
        let prev_s_pips = self.ship.power_state.shields_pips;

        if let Some(ref pre) = cmd.preset {
            match pre.trim().to_uppercase().as_str() {
                "BALANCED" | "RESET" | "DEFAULT" => {
                    self.ship.power_state.master_on = true;
                    self.ship.power_state.weapons_on = true;
                    self.ship.power_state.thrusters_on = true;
                    self.ship.power_state.shields_on = true;
                    self.ship.power_state.weapons_pips = 4;
                    self.ship.power_state.thrusters_pips = 4;
                    self.ship.power_state.shields_pips = 4;
                    dispatched.push(("power_reset_focus".into(), 1));
                }
                "WEAPONS" | "ATTACK" | "OFFENSE" => {
                    self.ship.power_state.master_on = true;
                    self.ship.power_state.weapons_on = true;
                    self.ship.power_state.weapons_pips = 8;
                    self.ship.power_state.thrusters_pips = 2;
                    self.ship.power_state.shields_pips = 2;
                    dispatched.push(("power_focus_weapons".into(), 1));
                }
                "THRUSTERS" | "ENGINES" | "SPEED" | "PURSUIT" | "EVADE" => {
                    self.ship.power_state.master_on = true;
                    self.ship.power_state.thrusters_on = true;
                    self.ship.power_state.weapons_pips = 2;
                    self.ship.power_state.thrusters_pips = 8;
                    self.ship.power_state.shields_pips = 2;
                    dispatched.push(("power_focus_thrusters".into(), 1));
                }
                "SHIELDS" | "DEFENSE" | "FORTRESS" => {
                    self.ship.power_state.master_on = true;
                    self.ship.power_state.shields_on = true;
                    self.ship.power_state.weapons_pips = 2;
                    self.ship.power_state.thrusters_pips = 2;
                    self.ship.power_state.shields_pips = 8;
                    dispatched.push(("power_focus_shields".into(), 1));
                }
                "STEALTH" | "LOW_EM" | "QUIET" => {
                    self.ship.power_state.master_on = true;
                    self.ship.power_state.weapons_on = false;
                    self.ship.power_state.shields_on = false;
                    self.ship.power_state.thrusters_on = true;
                    self.ship.power_state.throttle_pct = 35;
                    self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
                    if prev_w_on {
                        dispatched.push(("power_weapons_off".into(), 1));
                    }
                    if prev_s_on {
                        dispatched.push(("power_shields_off".into(), 1));
                    }
                }
                "ALL_ON" | "RESTORE" | "FULL" => {
                    self.ship.power_state.master_on = true;
                    self.ship.power_state.weapons_on = true;
                    self.ship.power_state.thrusters_on = true;
                    self.ship.power_state.shields_on = true;
                    self.ship.power_state.throttle_pct = 100;
                    if !prev_master {
                        dispatched.push(("power_master_on".into(), 1));
                    }
                    if !prev_w_on {
                        dispatched.push(("power_weapons_on".into(), 1));
                    }
                    if !prev_t_on {
                        dispatched.push(("power_thrusters_on".into(), 1));
                    }
                    if !prev_s_on {
                        dispatched.push(("power_shields_on".into(), 1));
                    }
                }
                "COLD_DARK" | "ALL_OFF" | "OFFLINE" | "SHUTDOWN" => {
                    self.ship.power_state.master_on = false;
                    self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
                    if prev_master {
                        dispatched.push(("power_master_off".into(), 1));
                    }
                }
                _ => {}
            }
        }

        if let Some(m) = cmd.master_on {
            self.ship.power_state.master_on = m;
            if m != prev_master {
                dispatched.push((if m { "power_master_on" } else { "power_master_off" }.into(), 1));
            }
            if !m {
                self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
            }
        }
        if let Some(w) = cmd.weapons_on {
            if w {
                self.ship.power_state.master_on = true;
            }
            self.ship.power_state.weapons_on = w;
            if w != prev_w_on {
                dispatched.push((if w { "power_weapons_on" } else { "power_weapons_off" }.into(), 1));
            }
        }
        if let Some(t) = cmd.thrusters_on {
            if t {
                self.ship.power_state.master_on = true;
            }
            self.ship.power_state.thrusters_on = t;
            if t != prev_t_on {
                dispatched.push((if t { "power_thrusters_on" } else { "power_thrusters_off" }.into(), 1));
            }
        }
        if let Some(s) = cmd.shields_on {
            if s {
                self.ship.power_state.master_on = true;
                if self.ship.shields.front <= 0.0 && self.ship.shields.back <= 0.0 {
                    self.ship.shields = ShieldQuadrants { front: 75.0, back: 75.0, left: 75.0, right: 75.0 };
                }
            } else {
                self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
            }
            self.ship.power_state.shields_on = s;
            if s != prev_s_on {
                dispatched.push((if s { "power_shields_on" } else { "power_shields_off" }.into(), 1));
            }
        }
        if let Some(throt) = cmd.throttle_pct {
            let old = self.ship.power_state.throttle_pct;
            let nxt = throt.clamp(0, 100) as u8;
            self.ship.power_state.throttle_pct = nxt;
            if nxt >= 98 && old < 98 {
                dispatched.push(("power_throttle_max".into(), 1));
            } else if nxt <= 5 && old > 5 {
                dispatched.push(("power_throttle_min".into(), 1));
            } else if nxt > old {
                dispatched.push(("power_throttle_up".into(), 1));
            } else if nxt < old {
                dispatched.push(("power_throttle_down".into(), 1));
            }
        }

        // Exact percentage redistribution
        if cmd.weapons_pct.is_some() || cmd.thrusters_pct.is_some() || cmd.shields_pct.is_some() {
            self.ship.power_state.master_on = true;
            let mut w = cmd.weapons_pct.unwrap_or(self.ship.power_state.weapons_pct as f64).max(0.0);
            let mut t = cmd.thrusters_pct.unwrap_or(self.ship.power_state.thrusters_pct as f64).max(0.0);
            let mut s = cmd.shields_pct.unwrap_or(self.ship.power_state.shields_pct as f64).max(0.0);
            // If only 1 or 2 subsystems were specified, distribute remainder fairly across the rest
            let spec_cnt = [cmd.weapons_pct, cmd.thrusters_pct, cmd.shields_pct].iter().filter(|x| x.is_some()).count();
            if spec_cnt == 1 {
                if let Some(wv) = cmd.weapons_pct {
                    let rem = (100.0 - wv.clamp(0.0, 100.0)).max(0.0);
                    w = wv.clamp(0.0, 100.0);
                    t = rem / 2.0;
                    s = rem / 2.0;
                } else if let Some(tv) = cmd.thrusters_pct {
                    let rem = (100.0 - tv.clamp(0.0, 100.0)).max(0.0);
                    t = tv.clamp(0.0, 100.0);
                    w = rem / 2.0;
                    s = rem / 2.0;
                } else if let Some(sv) = cmd.shields_pct {
                    let rem = (100.0 - sv.clamp(0.0, 100.0)).max(0.0);
                    s = sv.clamp(0.0, 100.0);
                    w = rem / 2.0;
                    t = rem / 2.0;
                }
            } else if spec_cnt == 2 {
                if cmd.weapons_pct.is_some() && cmd.thrusters_pct.is_some() {
                    let wt = (w + t).min(100.0);
                    s = (100.0 - wt).max(0.0);
                } else if cmd.weapons_pct.is_some() && cmd.shields_pct.is_some() {
                    let ws = (w + s).min(100.0);
                    t = (100.0 - ws).max(0.0);
                } else if cmd.thrusters_pct.is_some() && cmd.shields_pct.is_some() {
                    let ts = (t + s).min(100.0);
                    w = (100.0 - ts).max(0.0);
                }
            }
            let total = (w + t + s).max(1.0);
            let pool = 12.0;
            self.ship.power_state.weapons_on = w > 0.0;
            self.ship.power_state.thrusters_on = t > 0.0;
            self.ship.power_state.shields_on = s > 0.0;
            self.ship.power_state.weapons_pips = if w > 0.0 { ((w / total) * pool).round().clamp(1.0, 8.0) as u8 } else { 1 };
            self.ship.power_state.thrusters_pips = if t > 0.0 { ((t / total) * pool).round().clamp(1.0, 8.0) as u8 } else { 1 };
            self.ship.power_state.shields_pips = if s > 0.0 { ((s / total) * pool).round().clamp(1.0, 8.0) as u8 } else { 1 };
        }

        // Direct pips set
        if cmd.weapons_pips.is_some() || cmd.thrusters_pips.is_some() || cmd.shields_pips.is_some() {
            self.ship.power_state.master_on = true;
            if let Some(wp) = cmd.weapons_pips {
                self.ship.power_state.weapons_on = wp > 0;
                if wp > 0 { self.ship.power_state.weapons_pips = wp.clamp(1, 8) as u8; }
            }
            if let Some(tp) = cmd.thrusters_pips {
                self.ship.power_state.thrusters_on = tp > 0;
                if tp > 0 { self.ship.power_state.thrusters_pips = tp.clamp(1, 8) as u8; }
            }
            if let Some(sp) = cmd.shields_pips {
                self.ship.power_state.shields_on = sp > 0;
                if sp > 0 { self.ship.power_state.shields_pips = sp.clamp(1, 8) as u8; }
            }
        }

        // Relative pip deltas (e.g. +2 shields, -1 weapons)
        if let Some(dw) = cmd.delta_weapons_pips {
            if dw != 0 {
                self.ship.power_state.master_on = true;
                self.ship.power_state.weapons_on = true;
                self.ship.power_state.weapons_pips =
                    (self.ship.power_state.weapons_pips as i64 + dw).clamp(1, 8) as u8;
            }
        }
        if let Some(dt) = cmd.delta_thrusters_pips {
            if dt != 0 {
                self.ship.power_state.master_on = true;
                self.ship.power_state.thrusters_on = true;
                self.ship.power_state.thrusters_pips =
                    (self.ship.power_state.thrusters_pips as i64 + dt).clamp(1, 8) as u8;
            }
        }
        if let Some(ds) = cmd.delta_shields_pips {
            if ds != 0 {
                self.ship.power_state.master_on = true;
                self.ship.power_state.shields_on = true;
                self.ship.power_state.shields_pips =
                    (self.ship.power_state.shields_pips as i64 + ds).clamp(1, 8) as u8;
            }
        }

        // Queue incremental SC engineering taps when changed manually without a preset
        if cmd.preset.is_none() {
            let dw = self.ship.power_state.weapons_pips as i16 - prev_w_pips as i16;
            let dt = self.ship.power_state.thrusters_pips as i16 - prev_t_pips as i16;
            let ds = self.ship.power_state.shields_pips as i16 - prev_s_pips as i16;
            if dw > 0 { dispatched.push(("power_weapons_inc".into(), dw.min(8) as u8)); }
            if dw < 0 { dispatched.push(("power_weapons_dec".into(), (-dw).min(8) as u8)); }
            if dt > 0 { dispatched.push(("power_thrusters_inc".into(), dt.min(8) as u8)); }
            if dt < 0 { dispatched.push(("power_thrusters_dec".into(), (-dt).min(8) as u8)); }
            if ds > 0 { dispatched.push(("power_shields_inc".into(), ds.min(8) as u8)); }
            if ds < 0 { dispatched.push(("power_shields_dec".into(), (-ds).min(8) as u8)); }
        }

        if let Some(ref bias) = cmd.shield_bias {
            let b = bias.trim().to_uppercase();
            let avg = ((self.ship.shields.front + self.ship.shields.back + self.ship.shields.left + self.ship.shields.right) / 4.0).clamp(10.0, 100.0);
            match b.as_str() {
                "FRONT" | "FORWARD" => {
                    self.ship.power_state.shield_bias = "FRONT".into();
                    self.ship.shields = ShieldQuadrants { front: (avg * 1.35).min(100.0), back: (avg * 0.65).max(15.0), left: avg, right: avg };
                    dispatched.push(("shield_raise_front".into(), 1));
                }
                "BACK" | "REAR" | "AFT" => {
                    self.ship.power_state.shield_bias = "BACK".into();
                    self.ship.shields = ShieldQuadrants { front: (avg * 0.65).max(15.0), back: (avg * 1.35).min(100.0), left: avg, right: avg };
                    dispatched.push(("shield_raise_back".into(), 1));
                }
                "LEFT" | "PORT" => {
                    self.ship.power_state.shield_bias = "LEFT".into();
                    self.ship.shields = ShieldQuadrants { front: avg, back: avg, left: (avg * 1.35).min(100.0), right: (avg * 0.65).max(15.0) };
                    dispatched.push(("shield_raise_left".into(), 1));
                }
                "RIGHT" | "STARBOARD" => {
                    self.ship.power_state.shield_bias = "RIGHT".into();
                    self.ship.shields = ShieldQuadrants { front: avg, back: avg, left: (avg * 0.65).max(15.0), right: (avg * 1.35).min(100.0) };
                    dispatched.push(("shield_raise_right".into(), 1));
                }
                "BALANCED" | "EQUAL" | "EQUALIZE" => {
                    self.ship.power_state.shield_bias = "BALANCED".into();
                    self.ship.shields = ShieldQuadrants { front: avg, back: avg, left: avg, right: avg };
                    dispatched.push(("equalize_shields".into(), 1));
                }
                _ => {}
            }
        }

        self.sync_power_derived();

        let mut kb_notes = Vec::new();
        let mut kb_sent_any = false;
        if keybind_bridge_enabled {
            for (aid, taps) in &dispatched {
                let (sent, note) = profile.dispatch_to_starcitizen(aid, *taps);
                if sent {
                    kb_sent_any = true;
                }
                kb_notes.push(note);
            }
        }

        let ps = &self.ship.power_state;
        let summary = if !ps.master_on {
            "Master reactor powered OFFLINE — Weapons, Thrusters, and Shields shut down (0/0/0%).".to_string()
        } else {
            format!(
                "Power set to {} ({}% output): Weapons {}% ({} pips, {}), Thrusters {}% ({} pips, {}), Shields {}% ({} pips, {}, {} bias).",
                ps.preset,
                ps.throttle_pct,
                ps.weapons_pct,
                ps.weapons_pips,
                if ps.weapons_on { "ON" } else { "OFF" },
                ps.thrusters_pct,
                ps.thrusters_pips,
                if ps.thrusters_on { "ON" } else { "OFF" },
                ps.shields_pct,
                ps.shields_pips,
                if ps.shields_on { "ON" } else { "OFF" },
                ps.shield_bias
            )
        };

        json!({
            "ok": true,
            "summary": summary,
            "power_state": self.ship.power_state,
            "keybind_bridge_enabled": keybind_bridge_enabled,
            "keybind_dispatched_to_game": kb_sent_any,
            "keybind_notes": kb_notes,
        })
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
                self.ship.power_state.master_on = true;
                self.ship.power_state.shields_on = true;
                self.ship.power_state.weapons_pips = 2;
                self.ship.power_state.thrusters_pips = 2;
                self.ship.power_state.shields_pips = 8;
                self.sync_power_derived();
                (true, "Power triangle prioritized to SHIELDS (17/16/67%).".into())
            }
            "power_focus_weapons" => {
                self.ship.power_state.master_on = true;
                self.ship.power_state.weapons_on = true;
                self.ship.power_state.weapons_pips = 8;
                self.ship.power_state.thrusters_pips = 2;
                self.ship.power_state.shields_pips = 2;
                self.sync_power_derived();
                (true, "Power triangle prioritized to WEAPONS (67/17/16%).".into())
            }
            "power_focus_thrusters" => {
                self.ship.power_state.master_on = true;
                self.ship.power_state.thrusters_on = true;
                self.ship.power_state.weapons_pips = 2;
                self.ship.power_state.thrusters_pips = 8;
                self.ship.power_state.shields_pips = 2;
                self.sync_power_derived();
                (true, "Power triangle prioritized to THRUSTERS (17/67/16%).".into())
            }
            "power_reset_focus" => {
                self.ship.power_state.master_on = true;
                self.ship.power_state.weapons_on = true;
                self.ship.power_state.thrusters_on = true;
                self.ship.power_state.shields_on = true;
                self.ship.power_state.weapons_pips = 4;
                self.ship.power_state.thrusters_pips = 4;
                self.ship.power_state.shields_pips = 4;
                self.sync_power_derived();
                (true, "Power balanced across Weapons, Thrusters, and Shields (4/4/4 pips).".into())
            }
            "power_master_toggle" | "power_master_on" | "power_master_off" => {
                let next = match action_id {
                    "power_master_on" => true,
                    "power_master_off" => false,
                    _ => !self.ship.power_state.master_on,
                };
                self.ship.power_state.master_on = next;
                if !next {
                    self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
                }
                self.sync_power_derived();
                (true, format!("Ship Master Power {}.", if next { "ONLINE" } else { "OFFLINE" }))
            }
            "power_weapons_toggle" | "power_weapons_on" | "power_weapons_off" => {
                let next = match action_id {
                    "power_weapons_on" => true,
                    "power_weapons_off" => false,
                    _ => !self.ship.power_state.weapons_on,
                };
                if next { self.ship.power_state.master_on = true; }
                self.ship.power_state.weapons_on = next;
                self.sync_power_derived();
                (true, format!("Weapons capacitor power {}.", if next { "ON" } else { "OFF" }))
            }
            "power_thrusters_toggle" | "power_thrusters_on" | "power_thrusters_off" => {
                let next = match action_id {
                    "power_thrusters_on" => true,
                    "power_thrusters_off" => false,
                    _ => !self.ship.power_state.thrusters_on,
                };
                if next { self.ship.power_state.master_on = true; }
                self.ship.power_state.thrusters_on = next;
                self.sync_power_derived();
                (true, format!("Thrusters power {}.", if next { "ON" } else { "OFF" }))
            }
            "power_shields_toggle" | "power_shields_on" | "power_shields_off" => {
                let next = match action_id {
                    "power_shields_on" => true,
                    "power_shields_off" => false,
                    _ => !self.ship.power_state.shields_on,
                };
                if next { self.ship.power_state.master_on = true; }
                self.ship.power_state.shields_on = next;
                if !next {
                    self.ship.shields = ShieldQuadrants { front: 0.0, back: 0.0, left: 0.0, right: 0.0 };
                }
                self.sync_power_derived();
                (true, format!("Shield generators power {}.", if next { "ON" } else { "OFF" }))
            }
            "power_weapons_inc" => {
                self.ship.power_state.master_on = true;
                self.ship.power_state.weapons_on = true;
                self.ship.power_state.weapons_pips = (self.ship.power_state.weapons_pips + 1).min(8);
                self.sync_power_derived();
                (true, format!("Weapons power raised to {} pips.", self.ship.power_state.weapons_pips))
            }
            "power_weapons_dec" => {
                self.ship.power_state.weapons_pips = self.ship.power_state.weapons_pips.saturating_sub(1).max(1);
                self.sync_power_derived();
                (true, format!("Weapons power lowered to {} pips.", self.ship.power_state.weapons_pips))
            }
            "power_thrusters_inc" => {
                self.ship.power_state.master_on = true;
                self.ship.power_state.thrusters_on = true;
                self.ship.power_state.thrusters_pips = (self.ship.power_state.thrusters_pips + 1).min(8);
                self.sync_power_derived();
                (true, format!("Thrusters power raised to {} pips.", self.ship.power_state.thrusters_pips))
            }
            "power_thrusters_dec" => {
                self.ship.power_state.thrusters_pips = self.ship.power_state.thrusters_pips.saturating_sub(1).max(1);
                self.sync_power_derived();
                (true, format!("Thrusters power lowered to {} pips.", self.ship.power_state.thrusters_pips))
            }
            "power_shields_inc" => {
                self.ship.power_state.master_on = true;
                self.ship.power_state.shields_on = true;
                self.ship.power_state.shields_pips = (self.ship.power_state.shields_pips + 1).min(8);
                self.sync_power_derived();
                (true, format!("Shields power raised to {} pips.", self.ship.power_state.shields_pips))
            }
            "power_shields_dec" => {
                self.ship.power_state.shields_pips = self.ship.power_state.shields_pips.saturating_sub(1).max(1);
                self.sync_power_derived();
                (true, format!("Shields power lowered to {} pips.", self.ship.power_state.shields_pips))
            }
            "power_throttle_up" => {
                self.ship.power_state.throttle_pct = (self.ship.power_state.throttle_pct + 10).min(100);
                (true, format!("Reactor power throttle raised to {}%.", self.ship.power_state.throttle_pct))
            }
            "power_throttle_down" => {
                self.ship.power_state.throttle_pct = self.ship.power_state.throttle_pct.saturating_sub(10);
                (true, format!("Reactor power throttle lowered to {}%.", self.ship.power_state.throttle_pct))
            }
            "power_throttle_max" => {
                self.ship.power_state.throttle_pct = 100;
                (true, "Reactor power throttle set to 100%.".into())
            }
            "power_throttle_min" => {
                self.ship.power_state.throttle_pct = 0;
                (true, "Reactor power throttle set to 0%.".into())
            }
            "shield_raise_front" => {
                self.ship.power_state.shield_bias = "FRONT".into();
                (true, "Reinforced forward shield face.".into())
            }
            "shield_raise_back" => {
                self.ship.power_state.shield_bias = "BACK".into();
                (true, "Reinforced rear shield face.".into())
            }
            "shield_raise_left" => {
                self.ship.power_state.shield_bias = "LEFT".into();
                (true, "Reinforced port shield face.".into())
            }
            "shield_raise_right" => {
                self.ship.power_state.shield_bias = "RIGHT".into();
                (true, "Reinforced starboard shield face.".into())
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
            ("power_master_toggle", "Toggle Master Ship Power", "engineering"),
            ("power_weapons_toggle", "Toggle Weapons Power", "engineering"),
            ("power_thrusters_toggle", "Toggle Thrusters Power", "engineering"),
            ("power_shields_toggle", "Toggle Shields Power", "engineering"),
            ("shield_raise_front", "Boost Front Shield", "combat"),
            ("shield_raise_back", "Boost Rear Shield", "combat"),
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
