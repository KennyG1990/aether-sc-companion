"""Pydantic models for Star Citizen telemetry, fleet allies, and proactive events."""

from __future__ import annotations

import time
from typing import Any
from pydantic import BaseModel, Field


class ShieldQuadrants(BaseModel):
    front: float = 100.0
    back: float = 100.0
    left: float = 100.0
    right: float = 100.0


class PlayerVitals(BaseModel):
    health_pct: float = 100.0
    oxygen_pct: float = 100.0
    hydration_pct: float = 92.0
    hunger_pct: float = 88.0
    heart_rate_bpm: float = 72.0
    body_temp_c: float = 37.0
    locomotion: str = "PILOT_SEAT"  # ON_FOOT | PILOT_SEAT | GUNNER | EVA


class RadarLockThreat(BaseModel):
    source_name: str = "Unknown Hostile"
    bearing_clock: str = "four o'clock high"
    bearing_deg: float = 120.0
    distance_m: float = 2800.0
    closing_speed_mps: float = 240.0
    lock_type: str = "RADAR"  # RADAR | MISSILE_LOCK


class IncomingMissileThreat(BaseModel):
    missile_id: str = "msl_1"
    missile_type: str = "IR"  # IR | EM | CS | TORPEDO
    bearing_clock: str = "five o'clock low"
    bearing_deg: float = 155.0
    distance_m: float = 2600.0
    speed_mps: float = 680.0
    eta_sec: float = 3.8


class RadarContact(BaseModel):
    contact_id: str = "rad_1"
    label: str = "Hostile Cutlass Black"
    ship_name: str = "Drake Cutlass Black"
    hostile: bool = True
    bearing_clock: str = "two o'clock"
    distance_m: float = 3800.0
    speed_mps: float = 220.0


class ScannerSignature(BaseModel):
    scan_id: str = "scn_1"
    kind: str = "MINING_DEPOSIT"  # MINING_DEPOSIT | QUANTANIUM | SALVAGE_PANELS | GEM_CLUSTER | DERELICT
    label: str = "Quantanium Asteroid Cluster"
    ore_name: str = "Quantanium"
    bearing_clock: str = "twelve o'clock"
    distance_m: float = 1450.0
    mass: float = 6800.0
    instability: float = 6.4
    overcharge_pct: float = 0.0  # > 80 triggers mining overcharge warning!
    volatile_timer_sec: float | None = None


class IncomingCommCall(BaseModel):
    call_id: str = "call_1"
    caller_name: str = "Steve"
    caller_type: str = "PLAYER"  # PLAYER | ATC | NPC | DISTRESS_BEACON
    channel: str = "Direct Hail"


class ShipTelemetry(BaseModel):
    timestamp: float = Field(default_factory=time.time)
    source: str = "simulator"  # simulator | grpc_live
    zone: str = "Crusader Orbit"
    planet: str = "Crusader"
    speed_mps: float = 185.0
    vertical_speed_mps: float = 0.0
    radar_altitude_m: float = 4250.0
    pitch_deg: float = 0.0
    roll_deg: float = 0.0
    yaw_deg: float = 142.0
    g_force: float = 1.0
    hydrogen_fuel_pct: float = 78.0
    quantum_fuel_pct: float = 64.0
    hull_pct: float = 100.0
    ammo_pct: float = 100.0
    shields: ShieldQuadrants = Field(default_factory=ShieldQuadrants)
    master_mode: str = "SCM"  # SCM | NAV
    landing_gear_down: bool = False
    exterior_lights_on: bool = False
    vtol_enabled: bool = False
    doors_open: bool = False
    quantum_spooling: bool = False
    in_quantum: bool = False
    flight_assist: bool = True
    cruise_control: bool = False
    mining_mode: bool = False
    power_allocation: str = "BALANCED"  # BALANCED | SHIELDS | WEAPONS | THRUSTERS
    gimbal_mode: str = "AUTO"  # AUTO | FIXED | TARGET_LOCK
    decoy_count: int = 48
    noise_count: int = 24
    under_fire: bool = False
    radar_locks: list[RadarLockThreat] = Field(default_factory=list)
    incoming_missiles: list[IncomingMissileThreat] = Field(default_factory=list)
    radar_contacts: list[RadarContact] = Field(default_factory=list)
    scanner_signatures: list[ScannerSignature] = Field(default_factory=list)
    incoming_calls: list[IncomingCommCall] = Field(default_factory=list)
    alert_level: str = "NOMINAL"  # NOMINAL | CAUTION | COMBAT
    vitals: PlayerVitals = Field(default_factory=PlayerVitals)


class AllyShipState(BaseModel):
    """Strictly structured ally game-state telemetry — ZERO chat, prompts, or voice transcripts!"""

    callsign: str
    pilot_name: str
    ship_name: str
    ship_class: str = "Fighter"  # Capital | Fighter | Medical | Freight | Recon
    squad: str = "Alpha"
    role: str = "PILOT"
    planet: str = "Crusader"  # Hurston | Crusader | ArcCorp | MicroTech | Stanton
    zone: str = "Yela / Grim HEX"
    orbit_angle_rad: float = 0.0
    orbit_radius: float = 2.6
    shields_pct: float = 100.0
    hull_pct: float = 100.0
    fuel_pct: float = 85.0
    ammo_pct: float = 100.0
    health_pct: float = 100.0
    oxygen_pct: float = 100.0
    master_mode: str = "SCM"
    status: str = "PATROL"  # PATROL | COMBAT | QUANTUM | DOCKED | DISTRESS
    under_fire: bool = False
    radar_locked: bool = False
    incoming_missile: bool = False
    incapacitated: bool = False
    shard_id: str = ""
    kos_alert_handle: str = ""
    last_seen: float = Field(default_factory=time.time)
    relay_source: str = "simulated"


class TelemetryTriggerEvent(BaseModel):
    event_id: str
    event_type: str
    severity: str  # INFO | CAUTION | CRITICAL
    summary: str
    data: dict[str, Any] = Field(default_factory=dict)
    timestamp: float = Field(default_factory=time.time)
