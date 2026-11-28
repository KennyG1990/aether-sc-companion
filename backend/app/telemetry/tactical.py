"""Deterministic Star Citizen 4.x Tactical Calculators:
  1. Multi-System Quantum Route & Jump Point Fuel Planner (Stanton <-> Pyro <-> Nyx)
  2. Mining Rock Crack Feasibility, Gadget Recipe & Refined Payout Calculator
  3. 28-Hull Combat Threat & Blindspot Matchup Advisor
"""

from __future__ import annotations

from dataclasses import dataclass
import math
from typing import Any


@dataclass(frozen=True)
class AstroNode:
    key: str
    name: str
    system: str       # Stanton | Pyro | Nyx
    holo_key: str     # Canonical 3D HoloDeck planet/station node name
    x_gm: float       # System-plane X coordinate in Gigameters (Gm)
    z_gm: float       # System-plane Z coordinate in Gigameters (Gm)
    aliases: tuple[str, ...] = ()
    has_refuel: bool = True


# Authentic Star Citizen 4.x Astrographic Catalog (Stanton, Pyro, Nyx)
ASTRO_NODES: tuple[AstroNode, ...] = (
    # === STANTON SYSTEM ===
    AstroNode(
        key="hurston",
        name="Hurston (Lorville / Everus)",
        system="Stanton",
        holo_key="Hurston",
        x_gm=12.85,
        z_gm=0.0,
        aliases=("lorville", "everus", "everus harbor", "arial", "aberdeen", "magda", "ita", "hur-l1", "hur-l2"),
    ),
    AstroNode(
        key="crusader",
        name="Crusader (Orison / Seraphim)",
        system="Stanton",
        holo_key="Crusader",
        x_gm=-15.10,
        z_gm=11.60,
        aliases=("orison", "seraphim", "yela", "grim hex", "grimhex", "daymar", "cellin", "cru-l1"),
    ),
    AstroNode(
        key="arccorp",
        name="ArcCorp (Area18 / Baijini)",
        system="Stanton",
        holo_key="ArcCorp",
        x_gm=-18.40,
        z_gm=-22.10,
        aliases=("area18", "area 18", "baijini", "baijini point", "lyria", "wala", "arc-l1"),
    ),
    AstroNode(
        key="microtech",
        name="MicroTech (New Babbage / Tressler)",
        system="Stanton",
        holo_key="MicroTech",
        x_gm=22.40,
        z_gm=37.10,
        aliases=("new babbage", "babbage", "tressler", "port tressler", "calliope", "clio", "euterpe", "mic-l1"),
    ),
    AstroNode(
        key="stanton_pyro_gate",
        name="Stanton-Pyro Jump Gateway",
        system="Stanton",
        holo_key="Pyro Gateway",
        x_gm=16.50,
        z_gm=-18.20,
        aliases=("pyro gateway", "stanton pyro gate", "pyro jump point", "stanton gateway"),
    ),
    # === PYRO SYSTEM (Vast 85+ Gm High-Risk System) ===
    AstroNode(
        key="pyro_stanton_gate",
        name="Pyro-Stanton Jump Gateway",
        system="Pyro",
        holo_key="Stanton Gateway",
        x_gm=-24.00,
        z_gm=18.00,
        aliases=("pyro stanton gate", "stanton jump point"),
    ),
    AstroNode(
        key="pyro1",
        name="Pyro I",
        system="Pyro",
        holo_key="Pyro I",
        x_gm=-6.20,
        z_gm=3.80,
        aliases=("pyro 1", "pyro i"),
        has_refuel=False,
    ),
    AstroNode(
        key="monox",
        name="Monox / Checkmate (Pyro II)",
        system="Pyro",
        holo_key="Monox",
        x_gm=11.40,
        z_gm=7.90,
        aliases=("pyro ii", "pyro 2", "checkmate", "checkmate station"),
    ),
    AstroNode(
        key="bloom",
        name="Bloom / Orbituary (Pyro III)",
        system="Pyro",
        holo_key="Bloom",
        x_gm=19.80,
        z_gm=-14.60,
        aliases=("pyro iii", "pyro 3", "orbituary", "orbituary station", "pyro"),
    ),
    AstroNode(
        key="pyro5",
        name="Pyro V & Moons (Patch City)",
        system="Pyro",
        holo_key="Pyro V",
        x_gm=-34.50,
        z_gm=-26.80,
        aliases=("pyro 5", "pyro v", "pyro iv", "pyro 4", "ignis", "vatra", "adir", "fairo", "fuego", "vuur", "patch city"),
    ),
    AstroNode(
        key="terminus",
        name="Terminus / Ruin Station (Pyro VI)",
        system="Pyro",
        holo_key="Terminus",
        x_gm=48.20,
        z_gm=-41.50,
        aliases=("pyro vi", "pyro 6", "ruin", "ruin station"),
    ),
    AstroNode(
        key="pyro_nyx_gate",
        name="Pyro-Nyx Jump Gateway",
        system="Pyro",
        holo_key="Nyx Gateway",
        x_gm=-42.00,
        z_gm=31.00,
        aliases=("nyx gateway", "nyx jump point"),
    ),
    # === NYX SYSTEM ===
    AstroNode(
        key="nyx_pyro_gate",
        name="Nyx-Pyro Jump Gateway",
        system="Nyx",
        holo_key="Pyro Gateway",
        x_gm=-14.00,
        z_gm=9.50,
        aliases=("nyx gate",),
    ),
    AstroNode(
        key="glaciem",
        name="Glaciem Asteroid Ring (Nyx)",
        system="Nyx",
        holo_key="Glaciem Ring",
        x_gm=6.80,
        z_gm=-4.50,
        aliases=("glaciem ring", "nyx belt"),
        has_refuel=False,
    ),
    AstroNode(
        key="delamar",
        name="Delamar / Levski (Nyx)",
        system="Nyx",
        holo_key="Delamar",
        x_gm=16.20,
        z_gm=-11.80,
        aliases=("levski", "nyx"),
    ),
)

# Quantum Drive Size Profiles: (speed_gm_per_sec, max_range_gm_on_full_tank, spool_sec, label)
QUANTUM_DRIVE_SPECS: dict[str, tuple[float, float, float, str]] = {
    "S1": (0.165, 46.0, 6.0, "Size 1 Quantum Drive (Fighter / Small — ~46 Gm range)"),
    "S2": (0.198, 105.0, 7.5, "Size 2 Quantum Drive (Medium / Zeus / Cutlass / MOLE — ~105 Gm range)"),
    "S3": (0.245, 280.0, 9.5, "Size 3 Quantum Drive (Large / Capital / Galaxy / C2 — ~280 Gm range)"),
}


def resolve_astro_node(query: str, default_key: str = "crusader") -> AstroNode:
    q = (query or "").strip().lower()
    if q:
        for n in ASTRO_NODES:
            if q == n.key or q == n.holo_key.lower() or q == n.name.lower() or q in n.aliases:
                return n
        for n in ASTRO_NODES:
            if q in n.name.lower() or any(a in q or q in a for a in n.aliases):
                return n
    return next((n for n in ASTRO_NODES if n.key == default_key), ASTRO_NODES[1])


def _dist_gm(a: AstroNode, b: AstroNode) -> float:
    return round(math.hypot(a.x_gm - b.x_gm, a.z_gm - b.z_gm), 2)


def _node_by_key(key: str) -> AstroNode:
    return next(n for n in ASTRO_NODES if n.key == key)


def plan_quantum_route(
    origin: str,
    destination: str,
    drive_size: str = "S2",
    quantum_fuel_pct: float = 64.0,
) -> dict[str, Any]:
    """Compute multi-system Star Citizen Quantum route, Jump Gate hops, ETA & fuel sufficiency."""
    orig = resolve_astro_node(origin, default_key="crusader")
    dest = resolve_astro_node(destination, default_key="bloom")

    dsize = (drive_size or "S2").strip().upper()
    if dsize in {"1", "SIZE 1", "SMALL"}:
        dsize = "S1"
    elif dsize in {"3", "SIZE 3", "LARGE", "CAPITAL"}:
        dsize = "S3"
    elif dsize not in QUANTUM_DRIVE_SPECS:
        dsize = "S2"

    speed_gm_s, max_range_gm, spool_s, drive_label = QUANTUM_DRIVE_SPECS[dsize]
    cur_fuel = max(0.0, min(100.0, float(quantum_fuel_pct)))

    legs: list[dict[str, Any]] = []
    waypoints: list[str] = [orig.name]

    def _add_qt_leg(a: AstroNode, b: AstroNode) -> None:
        if a.key == b.key:
            return
        d = max(0.8, _dist_gm(a, b))
        sec = round(spool_s + (d / speed_gm_s) + 8.0, 1)
        fuel_pct = round((d / max_range_gm) * 100.0, 1)
        legs.append(
            {
                "kind": "QUANTUM",
                "system": a.system,
                "from": a.name,
                "to": b.name,
                "from_holo": a.holo_key,
                "to_holo": b.holo_key,
                "distance_gm": d,
                "duration_sec": sec,
                "fuel_pct": fuel_pct,
            }
        )
        waypoints.append(b.name)

    def _add_jump_gate(from_gate: AstroNode, to_gate: AstroNode) -> None:
        legs.append(
            {
                "kind": "JUMP_POINT",
                "system": f"{from_gate.system}->{to_gate.system}",
                "from": from_gate.name,
                "to": to_gate.name,
                "from_holo": from_gate.holo_key,
                "to_holo": to_gate.holo_key,
                "distance_gm": 0.0,
                "duration_sec": 85.0,
                "fuel_pct": 2.5,
            }
        )
        waypoints.append(f"[JUMP TUNNEL -> {to_gate.system.upper()}]")

    if orig.system == dest.system:
        _add_qt_leg(orig, dest)
    elif orig.system == "Stanton" and dest.system == "Pyro":
        sp_gate = _node_by_key("stanton_pyro_gate")
        ps_gate = _node_by_key("pyro_stanton_gate")
        _add_qt_leg(orig, sp_gate)
        _add_jump_gate(sp_gate, ps_gate)
        _add_qt_leg(ps_gate, dest)
    elif orig.system == "Pyro" and dest.system == "Stanton":
        ps_gate = _node_by_key("pyro_stanton_gate")
        sp_gate = _node_by_key("stanton_pyro_gate")
        _add_qt_leg(orig, ps_gate)
        _add_jump_gate(ps_gate, sp_gate)
        _add_qt_leg(sp_gate, dest)
    elif orig.system == "Pyro" and dest.system == "Nyx":
        pn_gate = _node_by_key("pyro_nyx_gate")
        np_gate = _node_by_key("nyx_pyro_gate")
        _add_qt_leg(orig, pn_gate)
        _add_jump_gate(pn_gate, np_gate)
        _add_qt_leg(np_gate, dest)
    elif orig.system == "Nyx" and dest.system == "Pyro":
        np_gate = _node_by_key("nyx_pyro_gate")
        pn_gate = _node_by_key("pyro_nyx_gate")
        _add_qt_leg(orig, np_gate)
        _add_jump_gate(np_gate, pn_gate)
        _add_qt_leg(pn_gate, dest)
    elif orig.system == "Stanton" and dest.system == "Nyx":
        sp_gate = _node_by_key("stanton_pyro_gate")
        ps_gate = _node_by_key("pyro_stanton_gate")
        pn_gate = _node_by_key("pyro_nyx_gate")
        np_gate = _node_by_key("nyx_pyro_gate")
        _add_qt_leg(orig, sp_gate)
        _add_jump_gate(sp_gate, ps_gate)
        _add_qt_leg(ps_gate, pn_gate)
        _add_jump_gate(pn_gate, np_gate)
        _add_qt_leg(np_gate, dest)
    else:  # Nyx -> Stanton
        np_gate = _node_by_key("nyx_pyro_gate")
        pn_gate = _node_by_key("pyro_nyx_gate")
        ps_gate = _node_by_key("pyro_stanton_gate")
        sp_gate = _node_by_key("stanton_pyro_gate")
        _add_qt_leg(orig, np_gate)
        _add_jump_gate(np_gate, pn_gate)
        _add_qt_leg(pn_gate, ps_gate)
        _add_jump_gate(ps_gate, sp_gate)
        _add_qt_leg(sp_gate, dest)

    total_gm = round(sum(float(lg["distance_gm"]) for lg in legs), 2)
    total_sec = int(round(sum(float(lg["duration_sec"]) for lg in legs)))
    total_fuel_pct = round(sum(float(lg["fuel_pct"]) for lg in legs), 1)
    mins, secs = divmod(total_sec, 60)
    eta_label = f"{mins}m {secs:02d}s" if mins > 0 else f"{secs}s"

    can_nonstop = total_fuel_pct <= cur_fuel
    via_jump = orig.system != dest.system

    refuel_warning: str | None = None
    if not can_nonstop:
        if dest.system == "Pyro" or orig.system == "Pyro":
            refuel_warning = (
                f"INSUFFICIENT QUANTUM FUEL ({cur_fuel:.0f}% available vs {total_fuel_pct:.0f}% required). "
                "Top off at Stanton-Pyro Gateway or Checkmate Station before crossing deep Pyro!"
            )
        else:
            refuel_warning = (
                f"INSUFFICIENT QUANTUM FUEL ({cur_fuel:.0f}% available vs {total_fuel_pct:.0f}% required). "
                "Stop at a Lagrange R&R station to refuel mid-route."
            )

    # Build 3D HoloDeck projection descriptor (focuses destination system & draws route beam!)
    target_sys = dest.system
    qt_legs_in_dest = [lg for lg in legs if lg["kind"] == "QUANTUM" and lg["system"] == target_sys]
    if qt_legs_in_dest:
        holo_from = qt_legs_in_dest[0]["from_holo"]
        holo_to = qt_legs_in_dest[-1]["to_holo"]
    else:
        holo_from = orig.holo_key
        holo_to = dest.holo_key

    return {
        "origin": orig.name,
        "origin_system": orig.system,
        "destination": dest.name,
        "destination_system": dest.system,
        "drive_size": dsize,
        "drive_label": drive_label,
        "via_jump_point": via_jump,
        "total_distance_gm": total_gm,
        "estimated_seconds": total_sec,
        "eta_label": eta_label,
        "fuel_required_pct": total_fuel_pct,
        "current_fuel_pct": cur_fuel,
        "can_complete_nonstop": can_nonstop,
        "refuel_warning": refuel_warning,
        "legs": legs,
        "waypoints": waypoints,
        "holo_route": {
            "system": target_sys,
            "from_node": holo_from,
            "to_node": holo_to,
            "distance_gm": total_gm,
            "eta_label": eta_label,
            "via_jump_point": via_jump,
            "fuel_ok": can_nonstop,
        },
    }


# Star Citizen 4.x Refined Ore Values (aUEC per refined SCU) & Volatility
ORE_CATALOG: dict[str, tuple[int, bool, str]] = {
    "quantanium": (27_800, True, "Tier-S Volatile (15:00 timer once extracted!)"),
    "bexalite": (17_400, False, "Tier-A High-Value Non-Volatile"),
    "taranite": (16_900, False, "Tier-A High-Value Non-Volatile"),
    "gold": (8_450, False, "Tier-B Precious Metal"),
    "borase": (7_800, False, "Tier-B Industrial Ore"),
    "laranite": (7_400, False, "Tier-B Industrial Ore"),
    "agricium": (6_900, False, "Tier-B Industrial Ore"),
    "beryl": (4_650, False, "Tier-C Reliable Bulk Ore"),
    "hephaestanite": (4_200, False, "Tier-C Industrial Ore"),
    "titanium": (2_450, False, "Tier-D Common Structural"),
    "tungsten": (2_100, False, "Tier-D Common Heavy"),
    "quartz": (1_550, False, "Tier-D Common Silicate"),
    "iron": (1_150, False, "Tier-D Base Metal"),
}


def analyze_mining_rock(
    ore_name: str = "Quantanium",
    mass: float = 7500.0,
    resistance_pct: float = 35.0,
    instability: float = 6.0,
    composition_pct: float = 28.0,
    ship_type: str = "Prospector",
) -> dict[str, Any]:
    """Evaluate Star Citizen rock fracture physics, laser/gadget requirements & refined SCU payout."""
    ore_clean = (ore_name or "Quantanium").strip()
    ore_info = ORE_CATALOG.get(ore_clean.lower(), (6_500, False, "Standard Mineable"))
    auec_per_scu, is_volatile, tier_note = ore_info

    clamped_mass = max(100.0, float(mass))
    clamped_res = max(0.0, min(92.0, float(resistance_pct)))
    clamped_instab = max(0.0, float(instability))
    clamped_comp = max(1.0, min(100.0, float(composition_pct)))

    # Star Citizen fracture resistance physics: higher resistance cuts energy transfer by (1 - R)
    raw_eff_mass = clamped_mass / max(0.08, 1.0 - (clamped_res / 100.0))
    # Sabir gadget cuts rock resistance by 50%
    sabir_res = clamped_res * 0.50
    sabir_eff_mass = clamped_mass / max(0.08, 1.0 - (sabir_res / 100.0))

    ship_low = (ship_type or "Prospector").lower()
    is_mole = "mole" in ship_low

    if raw_eff_mass <= 5_400:
        verdict = "SOLO_PROSPECTOR_EASY"
        recommended_setup = "Stock Arbor MH1 or Hofstede-S1 — clean solo crack."
        can_solo_prospector = True
        can_mole = True
    elif raw_eff_mass <= 9_600:
        verdict = "SOLO_PROSPECTOR_HELIX"
        recommended_setup = "Helix I (S1) + Rieger-C3 passive module."
        can_solo_prospector = True
        can_mole = True
    elif sabir_eff_mass <= 11_800:
        verdict = "SOLO_WITH_GADGET"
        recommended_setup = "Attach a Sabir (-50% Resistance) or BoreMax gadget to the rock + Helix I + Surge module."
        can_solo_prospector = True
        can_mole = True
    elif sabir_eff_mass <= 26_000:
        verdict = "REQUIRES_MOLE_OR_2_SHIPS"
        recommended_setup = "Too dense for a solo S1 Prospector — bring an ARGO MOLE (S2 Helix II + Sabir gadget) or dual Prospectors."
        can_solo_prospector = False
        can_mole = True
    else:
        verdict = "MULTI_CREW_MOLE_MAX"
        recommended_setup = "Massive boulder — requires 2-3 coordinated S2 Helix II lasers on an ARGO MOLE + Sabir gadget + Surge."
        can_solo_prospector = False
        can_mole = sabir_eff_mass <= 42_000

    if clamped_instab >= 7.5:
        instab_tip = "High instability (>7.5): pair with BoreMax or Optimum module so the charge window doesn't spike into red overcharge!"
    else:
        instab_tip = "Manageable instability — feather laser throttle at 85% as fracture sensor enters the green band."

    # ~0.02 total SCU per unit of asteroid mass in SC 4.x; Dinyx Solventation yields 95%
    pure_raw_scu = round((clamped_mass * 0.02) * (clamped_comp / 100.0), 1)
    refined_scu = round(pure_raw_scu * 0.95, 1)
    est_payout = int(round(refined_scu * auec_per_scu))

    return {
        "ore_name": ore_clean.title(),
        "tier_note": tier_note,
        "volatile_15m": is_volatile,
        "mass": round(clamped_mass, 0),
        "resistance_pct": round(clamped_res, 1),
        "instability": round(clamped_instab, 1),
        "composition_pct": round(clamped_comp, 1),
        "effective_mass_raw": round(raw_eff_mass, 0),
        "effective_mass_with_sabir": round(sabir_eff_mass, 0),
        "ship_evaluated": "ARGO MOLE" if is_mole else "MISC Prospector",
        "verdict": verdict,
        "can_crack_current_ship": can_mole if is_mole else can_solo_prospector,
        "can_solo_prospector": can_solo_prospector,
        "can_mole": can_mole,
        "recommended_setup": recommended_setup,
        "instability_advice": instab_tip,
        "estimated_pure_scu": refined_scu,
        "estimated_payout_auec": est_payout,
        "refinery_recommendation": "Dinyx Solventation (95% max yield, slowest) or Ferron Exchange (high yield, medium speed).",
    }


@dataclass(frozen=True)
class HullCombatSpec:
    name: str
    aliases: tuple[str, ...]
    role: str
    agility: int          # 1 (Capital brick) .. 10 (Interceptor/Arrow)
    shields_summary: str
    threat_notes: str
    blindspot: str
    counter_tactic: str


COMBAT_HULLS: tuple[HullCombatSpec, ...] = (
    HullCombatSpec(
        "Aegis Gladius",
        ("gladius", "pirate gladius"),
        "Light Fighter",
        9,
        "2x S1 Bubble Shields",
        "High SCM pitch/jerk rate; deadly nose-on with 3x S3 repeaters.",
        "Fragile side profile when boost-depleted.",
        "Avoid prolonged flat rate-fights in heavier ships; force back-strafe jousts or focus weapon power to pop its S1 shield quickly.",
    ),
    HullCombatSpec(
        "Anvil Arrow",
        ("arrow",),
        "Light Fighter",
        10,
        "1x S1 Bubble Shield",
        "Smallest cross-section & highest agility in Stanton, paper-thin shield.",
        "Only 1x S1 shield — vulnerable to high-velocity Laser Repeaters & EM missiles.",
        "Keep distance ~900m with decouple back-strafe; 2 seconds of sustained repeater fire strips its lone S1 shield.",
    ),
    HullCombatSpec(
        "Anvil F7A Hornet Mk II",
        ("f7a", "hornet", "f7c", "super hornet", "hornet mk ii"),
        "Medium Superiority Fighter",
        7,
        "2x S1 Shields + Heavy Armor",
        "Brutal 6-gun alpha DPS (S4 + S3 mounts); shreds medium hulls in head-on passes.",
        "Lower yaw/strafe authority than Gladius; rear-ventral pancake profile is wide.",
        "Never trade nose-to-nose! Offset 30 degrees off-bore, push into its rear dorsal arc, or kite beyond 1.4 km.",
    ),
    HullCombatSpec(
        "Anvil F8C Lightning",
        ("f8c", "f8", "lightning"),
        "Heavy Fighter",
        5,
        "2x S2 Shields",
        "8-gun heavy brawler with massive shield pool.",
        "Sluggish pitch/roll recovery in atmosphere and close-knife fights.",
        "In light/medium fighters, hug <450m in its dorsal blindspot; in large ships, focus a single S2 shield face or jump out.",
    ),
    HullCombatSpec(
        "Aegis Sabre",
        ("sabre", "sabre firebird", "firebird"),
        "Stealth Medium Fighter",
        8,
        "2x S1 Shields + Low EM/IR",
        "Drops radar lock easily past 3.5 km; Firebird variant dumps volley of S3 missiles.",
        "Large top/bottom pancake silhouette at close range.",
        "Keep Noise ready (`J`) to break stealth missile ambushes and stay inside 1.5 km so it cannot drop off radar.",
    ),
    HullCombatSpec(
        "Drake Cutlass Black",
        ("cutlass", "cutlass black", "cutty", "cutlass blue"),
        "Medium Multi-Role / Interdictor",
        5,
        "1x S2 Shield",
        "4x pilot S3s + 2x S3 dorsal turret; Cutlass Blue carries a Quantum Dampener (QED)!",
        "Fragile forward VTOL engine nacelles — losing one cripples its torque!",
        "Sub-target its front/rear engine nacelles; if it's a Cutlass Blue flashing QED, burn past 2.2 km in NAV to clear the dampener.",
    ),
    HullCombatSpec(
        "Drake Corsair",
        ("corsair",),
        "Heavy Gunship Explorer",
        3,
        "1x S3 Quadrant Shield",
        "Devastating pilot nose firepower (4x S5 + 2x S4) — melts anything directly in front of it!",
        "Slow pitch/roll & fragile asymmetric wings; weak rear-ventral coverage.",
        "NEVER sit in front of a Corsair's nose! Orbit tight behind its engines or shoot off its starboard wing.",
    ),
    HullCombatSpec(
        "RSI Constellation Andromeda",
        ("constellation", "connie", "andromeda", "taurus", "aquila", "phoenix"),
        "Heavy Multi-Crew Gunship",
        3,
        "1x S3 Quadrant Shield + 52x Missiles",
        "4x S5 pilot guns + huge missile racks.",
        "Slow turn rate; vulnerable tail & engine nacelles.",
        "Pop decoy bursts (`H`) early against missile spam and corkscrew into its rear 6 o'clock.",
    ),
    HullCombatSpec(
        "Aegis Vanguard Warden",
        ("vanguard", "warden", "sentinel", "harbinger", "hoplite"),
        "Long-Range Heavy Fighter",
        4,
        "2x S2 Shields",
        "Nose S5 + 4x S2 GVSRs; Sentinel carries EMP burst!",
        "Poor roll/pitch if caught inside 500m; vulnerable tail booms.",
        "Watch for blue EMP charge on Sentinel (boost past 1.2 km or shields take massive distortion), then knife-fight close.",
    ),
    HullCombatSpec(
        "Aegis Eclipse",
        ("eclipse", "retaliator", "tali"),
        "Stealth S9 Torpedo Bomber",
        6,
        "Stealth S1 / Heavy S2",
        "Fires lethal Size 9 Torpedoes capable of one-shotting medium/large ships!",
        "Weak sustained gun DPS once torpedoes are spoofed.",
        "IMMEDIATELY dump a 3-4 Decoy burst (`H`) + Noise (`J`) and strafe 90 degrees orthogonal to the torpedo vector!",
    ),
    HullCombatSpec(
        "Crusader Ares Ion / Inferno",
        ("ares", "ion", "inferno"),
        "Anti-Capital Heavy Fighter",
        4,
        "2x S2 Shields",
        "Single Size 7 spinal cannon/gatling built to crack S3/S4 large shields.",
        "Low projectile velocity — struggles to hit nimble fighters strafing laterally.",
        "In a large ship (Galaxy/C2/Constellation), treat Ares as Priority-1 threat! Corkscrew continuously so the S7 misses.",
    ),
    HullCombatSpec(
        "Aegis Hammerhead",
        ("hammerhead",),
        "Anti-Fighter Corvette",
        2,
        "2x S3 Quadrant Shields",
        "6x quad-S4 manned turrets — 24 guns shred light fighters inside 1.5 km!",
        "Small nose/tail deadzones; vulnerable to S5+ cannons & S9 torpedoes outside 2.0 km.",
        "Do NOT brawl a crewed Hammerhead in a solo fighter; kite at max ballistic range or disengage.",
    ),
    HullCombatSpec(
        "Aegis Polaris",
        ("polaris", "idris"),
        "Capital Torpedo Corvette / Frigate",
        1,
        "Capital S4 Quadrant Shields + PDCs",
        "Size 10 Capital Torpedoes + automated Point Defense Cannons (PDCs).",
        "Slow hull rotation; ventral aft engineering blindspot.",
        "Unless flying a coordinated bombing wing, switch to NAV immediately, pop Noise, and Quantum out!",
    ),
    HullCombatSpec(
        "RSI Zeus Mk II",
        ("zeus", "zeus mk ii", "zeus es", "zeus cl", "zeus mr"),
        "Medium Multi-Crew",
        4,
        "3x-4x S2 Shields (ES)",
        "Tanky S2 shield pool (ES) + ventral S3 turret.",
        "Only 2x S4 pilot guns — loses pure DPS races against dedicated gunships.",
        "Leverage superior shield endurance & turret arcs, or switch to NAV early if outnumbered.",
    ),
    HullCombatSpec(
        "RSI Galaxy",
        ("galaxy", "rsi galaxy", "carrack", "c2", "hercules", "caterpillar"),
        "Large Multi-Crew Cruiser / Hauler",
        2,
        "S3 Quadrant Shields + Dual S5 Remote Turrets",
        "High S3 quadrant shield pool and powerful manned/remote side & dorsal turrets.",
        "Low solo pilot turn rate — vulnerable if unmanned against nimble fighters.",
        "If solo without turret gunners, focus Power to Shields (`F5`), equalize quadrants (`Numpad 5`), pop Noise (`J`), and spool NAV Quantum!",
    ),
)


def _match_hull(query: str, fallback: str = "RSI Zeus Mk II") -> HullCombatSpec:
    q = (query or fallback).strip().lower()
    for h in COMBAT_HULLS:
        if q == h.name.lower() or any(q == a for a in h.aliases):
            return h
    for h in COMBAT_HULLS:
        if q in h.name.lower() or any(a in q or q in a for a in h.aliases):
            return h
    return COMBAT_HULLS[-2]


def analyze_combat_threat(enemy_ship: str, own_ship: str = "RSI Zeus Mk II") -> dict[str, Any]:
    """Generate a deterministic Star Citizen tactical combat matchup & countermeasure plan."""
    enemy = _match_hull(enemy_ship, fallback="Drake Cutlass Black")
    own = _match_hull(own_ship, fallback="RSI Zeus Mk II")

    agility_delta = own.agility - enemy.agility
    if "Torpedo" in enemy.role or "Capital" in enemy.role:
        verdict = "EVADE_TORPEDOES_OR_NAV_OUT"
    elif own.agility <= 3 and enemy.agility >= 6:
        verdict = "TURRET_KITE_OR_DISENGAGE_NAV"
    elif agility_delta >= 2:
        verdict = "CLOSE_ORBIT_BLINDSPOT"
    elif agility_delta <= -2:
        verdict = "DECOUPLED_BACKSTRAFE_NO_TURNFIGHT"
    else:
        verdict = "BALANCED_SCM_DUEL"

    return {
        "enemy_ship": enemy.name,
        "enemy_role": enemy.role,
        "enemy_shields": enemy.shields_summary,
        "enemy_threat": enemy.threat_notes,
        "enemy_blindspot": enemy.blindspot,
        "own_ship": own.name,
        "agility_comparison": f"{own.name} ({own.agility}/10) vs {enemy.name} ({enemy.agility}/10)",
        "verdict": verdict,
        "tactical_callout": enemy.counter_tactic,
    }
